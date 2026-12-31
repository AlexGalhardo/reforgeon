//! The evidence store: append, tolerant read, validation and concurrent appends.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::io::Write;
use std::time::{Duration, Instant};

use reforgeon_core::{
	BuildId, CompatLevel, DataDirLayout, EvidenceKind, EvidenceRecord, EvidenceStore, GameId,
	HasErrorCode, MAX_EVIDENCE_RECORDS, Method,
};
use serde_json::json;

const GAME: &str = "SLUS-21672";

fn setup() -> (tempfile::TempDir, DataDirLayout, EvidenceStore, GameId) {
	let dir = tempfile::tempdir().expect("temp dir");
	let layout = DataDirLayout::new(dir.path());
	let id = GameId::new(GAME).expect("id");
	let store = EvidenceStore::new(&layout, &id, Duration::from_secs(10));
	(dir, layout, store, id)
}

fn record(n: u8, kind: EvidenceKind) -> EvidenceRecord {
	BuildId::parse("bld-20261128T120000Z-a1b2c3d4").expect("build id");
	EvidenceRecord {
		game_id: GAME.into(),
		build_id: "bld-20261128T120000Z-a1b2c3d4".into(),
		engine_ref: reforgeon_core::ManifestEngine {
			kind: "reforgeon-ps2".into(),
			version: "0.0.0".into(),
			player_sha256: "b".repeat(64),
		},
		level: CompatLevel::new(n).expect("level"),
		kind,
		method: Method::Manual,
		recorded_at: "2026-11-28T12:00:00Z".into(),
		evidence: json!({"frames_sampled": 120, "non_black_frames": 90, "aborted": false}),
		notes: None,
	}
}

fn evidence_path(layout: &DataDirLayout, id: &GameId) -> std::path::PathBuf {
	layout.reports_dir(id).join("evidence.jsonl")
}

#[test]
fn append_then_read_returns_the_records_in_order() {
	let (_dir, _layout, store, _id) = setup();
	assert_eq!(store.read().expect("read").records.len(), 0);
	let first = record(4, EvidenceKind::FirstFrame);
	let mut second = record(4, EvidenceKind::FirstFrame);
	second.recorded_at = "2026-11-28T13:00:00Z".into();
	store.append(&first).expect("append");
	store.append(&second).expect("append");
	let read = store.read().expect("read");
	assert_eq!(read.records, vec![first, second]);
	assert_eq!(read.skipped, 0);
}

#[test]
fn a_truncated_last_line_is_skipped_and_counted() {
	let (_dir, layout, store, id) = setup();
	store
		.append(&record(4, EvidenceKind::FirstFrame))
		.expect("append");
	let mut file = fs::OpenOptions::new()
		.append(true)
		.open(evidence_path(&layout, &id))
		.expect("open");
	file.write_all(br#"{"game_id":"SLUS-21672","build_id":"20261"#)
		.expect("partial line");
	drop(file);
	let read = store.read().expect("read");
	assert_eq!(read.records.len(), 1);
	assert_eq!(read.skipped, 1);
}

#[test]
fn an_invalid_level_or_kind_is_rejected_and_nothing_is_written() {
	let (_dir, layout, store, id) = setup();
	// Level C6 with the kind of C4.
	let err = store
		.append(&record(6, EvidenceKind::FirstFrame))
		.expect_err("mismatch");
	assert_eq!(err.code(), Some("RF-CFG-002"));
	// An unsupported record is not at C4.
	let err = store
		.append(&record(4, EvidenceKind::Unsupported))
		.expect_err("unsupported at C4");
	assert_eq!(err.code(), Some("RF-CFG-002"));
	// Content that would not support C4: every sampled frame is black.
	let mut black = record(4, EvidenceKind::FirstFrame);
	black.evidence = json!({"frames_sampled": 120, "non_black_frames": 0, "aborted": false});
	assert_eq!(
		store.append(&black).expect_err("black").code(),
		Some("RF-CFG-002")
	);
	// A record of another game.
	let mut other = record(4, EvidenceKind::FirstFrame);
	other.game_id = "SLES-12345".into();
	assert!(store.append(&other).is_err());
	// A build id that could name another path.
	let mut bad = record(4, EvidenceKind::FirstFrame);
	bad.build_id = "../x".into();
	assert!(store.append(&bad).is_err());
	assert!(!evidence_path(&layout, &id).exists());
}

#[test]
fn concurrent_appends_keep_every_line_intact() {
	let (_dir, layout, store, id) = setup();
	let per_thread = 50;
	std::thread::scope(|scope| {
		for t in 0..2 {
			let store = store.clone();
			scope.spawn(move || {
				for i in 0..per_thread {
					let mut r = record(4, EvidenceKind::FirstFrame);
					r.notes = Some(format!("thread {t} record {i}"));
					store.append(&r).expect("append");
				}
			});
		}
	});
	let text = fs::read_to_string(evidence_path(&layout, &id)).expect("read file");
	assert_eq!(text.lines().count(), 2 * per_thread);
	let read = store.read().expect("read");
	assert_eq!(read.records.len(), 2 * per_thread);
	assert_eq!(read.skipped, 0);
}

#[test]
fn reading_is_capped_at_ten_thousand_records_and_stays_fast() {
	let (_dir, layout, store, id) = setup();
	let line = serde_json::to_string(&record(4, EvidenceKind::FirstFrame)).expect("json");
	let mut text = String::new();
	for _ in 0..(MAX_EVIDENCE_RECORDS + 5) {
		text.push_str(&line);
		text.push('\n');
	}
	fs::create_dir_all(layout.reports_dir(&id)).expect("dir");
	fs::write(evidence_path(&layout, &id), text).expect("file");
	let started = Instant::now();
	let read = store.read().expect("read");
	assert!(started.elapsed() < Duration::from_secs(10));
	assert_eq!(read.records.len(), MAX_EVIDENCE_RECORDS);
	assert_eq!(read.skipped, 5);
}

#[test]
fn hostile_lines_are_skipped_without_a_panic() {
	let (_dir, layout, store, id) = setup();
	fs::create_dir_all(layout.reports_dir(&id)).expect("dir");
	let mut bytes: Vec<u8> = b"not json\n\xff\xfe\n[]\n{}\n".to_vec();
	bytes.extend(std::iter::repeat_n(b'a', 100_000));
	bytes.push(b'\n');
	fs::write(evidence_path(&layout, &id), bytes).expect("file");
	let read = store.read().expect("read");
	assert_eq!(read.records.len(), 0);
	assert_eq!(read.skipped, 5);
}
