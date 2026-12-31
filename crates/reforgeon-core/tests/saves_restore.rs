//! `Core::saves().restore`: verify, back up the current files, overlay, keep the rest.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use reforgeon_core::{BackupId, HasErrorCode, SaveKind};
use serde_json::{Value, json};

#[path = "support/bounded.rs"]
mod bounded;
#[path = "support/games.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod games;
#[path = "support/links.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod links;
#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;
#[path = "support/saves_rig.rs"]
#[allow(dead_code, reason = "shared with the other saves tests")]
mod saves_rig;

use saves_rig::{GAME, LockHolder, Rig, TestFaults, pattern, sha256_hex};

fn id(text: &str) -> BackupId {
	BackupId::parse(text).expect("backup id")
}

fn backup_names(rig: &Rig) -> Vec<String> {
	let mut names: Vec<String> = fs::read_dir(rig.backups()).map_or_default(|d| {
		d.flatten()
			.map(|e| e.file_name().to_string_lossy().into_owned())
			.collect()
	});
	names.sort();
	names
}

/// A backup directory with a hand-written manifest, for the hostile cases.
fn raw_backup(rig: &Rig, backup: &str, manifest: &Value, files: &[(&str, &[u8])]) -> PathBuf {
	let dir = rig.backups().join(backup);
	fs::create_dir_all(&dir).expect("dir");
	for (name, bytes) in files {
		fs::write(dir.join(name), bytes).expect("file");
	}
	fs::write(
		dir.join("backup-manifest.json"),
		serde_json::to_vec_pretty(manifest).expect("json"),
	)
	.expect("manifest");
	dir
}

fn manifest_of(backup: &str, files: &[(&str, &[u8])]) -> Value {
	json!({
		"schema_version": 1,
		"backup_id": backup,
		"created_at": "2026-11-28T12:00:00Z",
		"reason": "manual",
		"game_id": GAME,
		"build_id": null,
		"files": files.iter().map(|(n, b)| json!({
			"name": n, "size": b.len(), "sha256": sha256_hex(b),
		})).collect::<Vec<_>>(),
	})
}

fn ticking_rig() -> (Rig, std::sync::Arc<TestFaults>) {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	(rig, faults)
}

#[test]
fn backup_change_restore_gives_the_original_bytes_and_a_pre_restore_backup() {
	let (rig, _faults) = ticking_rig();
	let original = pattern(3000, 1);
	rig.write("card.ps2", &original);
	let backup = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	let changed = pattern(2000, 8);
	rig.write("card.ps2", &changed);

	let summary = rig
		.core()
		.saves()
		.restore(&rig.id, &backup)
		.expect("restore");
	assert_eq!(rig.read("card.ps2"), original);
	assert_eq!(summary.backup_id, backup);
	assert_eq!(summary.restored, ["card.ps2"]);
	assert_eq!(summary.kept.len(), 0);
	let previous = summary.previous_backup.expect("pre-restore backup");
	assert_eq!(
		fs::read(rig.backups().join(previous.to_string()).join("card.ps2")).expect("copy"),
		changed
	);
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let reasons: Vec<_> = listing
		.entries
		.iter()
		.filter(|e| e.kind == SaveKind::Backup)
		.filter_map(|e| e.backup.as_ref().and_then(|b| b.reason))
		.collect();
	assert_eq!(reasons.len(), 2);
	assert!(rig.tree().iter().all(|p| !p.contains(".tmp-")));
}

#[test]
fn a_tampered_backup_file_is_rf_save_003_and_nothing_changes() {
	let (rig, _faults) = ticking_rig();
	rig.write("card.ps2", &pattern(100, 1));
	let backup = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	let file = rig.backups().join(backup.to_string()).join("card.ps2");
	let mut bytes = fs::read(&file).expect("read");
	bytes[50] ^= 1;
	fs::write(&file, bytes).expect("tamper");
	rig.write("card.ps2", &pattern(100, 5));
	let before = rig.tree();

	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &backup)
		.expect_err("tampered");
	assert_eq!(err.code(), Some("RF-SAVE-003"));
	assert_eq!(rig.read("card.ps2"), pattern(100, 5));
	assert_eq!(rig.tree(), before, "no new backup");
}

#[test]
fn a_missing_or_resized_backup_file_is_rf_save_003() {
	let rig = Rig::new();
	let a = raw_backup(
		&rig,
		"20261128T120000Z",
		&manifest_of("20261128T120000Z", &[("card.ps2", b"12345678")]),
		&[("card.ps2", b"12345678")],
	);
	fs::remove_file(a.join("card.ps2")).expect("remove");
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id("20261128T120000Z"))
		.expect_err("missing");
	assert_eq!(err.code(), Some("RF-SAVE-003"));
	let b = raw_backup(
		&rig,
		"20261128T120001Z",
		&manifest_of("20261128T120001Z", &[("card.ps2", b"12345678")]),
		&[("card.ps2", b"12345678")],
	);
	fs::write(b.join("card.ps2"), b"123").expect("resize");
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id("20261128T120001Z"))
		.expect_err("resized");
	assert_eq!(err.code(), Some("RF-SAVE-003"));
}

#[test]
fn an_unknown_id_is_rf_save_001_and_a_backup_without_a_manifest_is_rf_lib_003() {
	let rig = Rig::new();
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id("20261128T120000Z"))
		.expect_err("unknown");
	assert_eq!(err.code(), Some("RF-SAVE-001"));
	let half = rig.backups().join("20261128T120001Z");
	fs::create_dir_all(&half).expect("half");
	fs::write(half.join("card.ps2"), b"x").expect("file");
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id("20261128T120001Z"))
		.expect_err("incomplete");
	assert_eq!(err.code(), Some("RF-LIB-003"));
}

#[test]
fn hostile_manifests_are_refused_and_change_nothing() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(20, 1));
	let before = rig.tree();
	let content: &[u8] = b"content";
	for (n, bad) in [
		"../card.ps2",
		"backup-manifest.json",
		"backups",
		"a/b",
		"CON",
	]
	.into_iter()
	.enumerate()
	{
		let backup = format!("20261128T1200{n:02}Z");
		raw_backup(&rig, &backup, &manifest_of(&backup, &[(bad, content)]), &[]);
		let err = rig
			.core()
			.saves()
			.restore(&rig.id, &id(&backup))
			.expect_err(bad);
		assert_eq!(err.code(), Some("RF-IO-004"), "{bad}");
	}
	assert_eq!(
		rig.tree()
			.into_iter()
			.filter(|p| !p.starts_with("backups"))
			.collect::<Vec<_>>(),
		before
	);
	assert_eq!(rig.read("card.ps2"), pattern(20, 1));
}

#[test]
fn manifests_with_duplicates_extra_files_or_over_the_caps_are_refused() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(20, 1));
	let content: &[u8] = b"content";
	// Duplicate and case-colliding names.
	for (n, names) in [["a.bin", "a.bin"], ["a.bin", "A.BIN"]]
		.into_iter()
		.enumerate()
	{
		let backup = format!("20261128T1201{n:02}Z");
		let files: Vec<(&str, &[u8])> = names.iter().map(|n| (*n, content)).collect();
		raw_backup(&rig, &backup, &manifest_of(&backup, &files), &[]);
		let err = rig
			.core()
			.saves()
			.restore(&rig.id, &id(&backup))
			.expect_err("collision");
		assert_eq!(err.code(), Some("RF-LIB-003"), "{names:?}");
	}
	// A directory that holds a file the manifest does not list.
	let extra = "20261128T120200Z";
	raw_backup(
		&rig,
		extra,
		&manifest_of(extra, &[("a.bin", content)]),
		&[("a.bin", content), ("stray.bin", b"x")],
	);
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id(extra))
		.expect_err("extra");
	assert_eq!(err.code(), Some("RF-LIB-003"));
	// Too many files, and a file over the cap in the manifest.
	let many = "20261128T120300Z";
	let mut manifest = manifest_of(many, &[]);
	manifest["files"] = json!(
		(0..65)
			.map(|i| json!({
				"name": format!("f{i}.bin"), "size": 1, "sha256": "0".repeat(64),
			}))
			.collect::<Vec<_>>()
	);
	raw_backup(&rig, many, &manifest, &[]);
	assert_eq!(
		rig.core()
			.saves()
			.restore(&rig.id, &id(many))
			.expect_err("count")
			.code(),
		Some("RF-LIB-003")
	);
	let big = "20261128T120400Z";
	let mut manifest = manifest_of(big, &[]);
	manifest["files"] =
		json!([{ "name": "big.bin", "size": 64 * 1024 * 1024 + 1, "sha256": "0".repeat(64) }]);
	raw_backup(&rig, big, &manifest, &[]);
	assert_eq!(
		rig.core()
			.saves()
			.restore(&rig.id, &id(big))
			.expect_err("size")
			.code(),
		Some("RF-LIB-003")
	);
	assert_eq!(rig.read("card.ps2"), pattern(20, 1));
}

#[test]
fn with_retention_one_restoring_a_creates_b_and_both_remain() {
	let (rig, _faults) = ticking_rig();
	rig.core()
		.settings()
		.set("saves.backup_retention", "1", Some(&rig.id))
		.expect("retention");
	rig.write("card.ps2", &pattern(100, 1));
	let a = rig.core().saves().backup(&rig.id).expect("a").backup_id;
	rig.write("card.ps2", &pattern(100, 2));
	let summary = rig.core().saves().restore(&rig.id, &a).expect("restore");
	assert_eq!(summary.pruned.len(), 0, "both are protected");
	assert_eq!(backup_names(&rig).len(), 2);
	// The next manual backup prunes down to one.
	let next = rig.core().saves().backup(&rig.id).expect("next");
	assert_eq!(next.pruned.len(), 2);
	assert_eq!(backup_names(&rig), [next.backup_id.to_string()]);
}

#[test]
fn restoring_into_an_empty_saves_folder_needs_no_previous_backup() {
	let (rig, _faults) = ticking_rig();
	let original = pattern(64, 3);
	rig.write("card.ps2", &original);
	let a = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	fs::remove_file(rig.saves().join("card.ps2")).expect("delete the card");
	let summary = rig.core().saves().restore(&rig.id, &a).expect("restore");
	assert_eq!(summary.previous_backup, None);
	assert_eq!(rig.read("card.ps2"), original);
	assert_eq!(backup_names(&rig).len(), 1);

	// A missing saves folder is created.
	fs::remove_dir_all(rig.saves()).expect("remove saves");
	fs::create_dir_all(rig.backups()).expect("backups only");
	// (the backup went with the folder, so make one again)
	raw_backup(
		&rig,
		"20261201T000000Z",
		&manifest_of("20261201T000000Z", &[("card.ps2", &original)]),
		&[("card.ps2", &original)],
	);
	rig.core()
		.saves()
		.restore(&rig.id, &id("20261201T000000Z"))
		.expect("restore into a new folder");
	assert_eq!(rig.read("card.ps2"), original);
}

#[test]
fn a_manifest_name_that_exists_as_a_directory_is_refused_before_anything_is_staged() {
	let (rig, faults) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	rig.write("keep.bin", b"keep");
	let backup = "20261128T120000Z";
	raw_backup(
		&rig,
		backup,
		&manifest_of(backup, &[("data", b"payload")]),
		&[("data", b"payload")],
	);
	fs::create_dir(rig.saves().join("data")).expect("a directory with the name");
	faults.reset_counters();
	let before = rig.tree();
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id(backup))
		.expect_err("directory");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(rig.tree(), before, "nothing staged, no pre-restore backup");
	assert_eq!(rig.read("card.ps2"), pattern(20, 1));
}

#[test]
fn a_manifest_name_that_differs_from_a_current_one_only_by_case_is_refused() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(20, 1));
	let backup = "20261128T120000Z";
	raw_backup(
		&rig,
		backup,
		&manifest_of(backup, &[("Card.PS2", b"payload")]),
		&[("Card.PS2", b"payload")],
	);
	let before = rig.tree();
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id(backup))
		.expect_err("case");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(rig.tree(), before);
	assert_eq!(rig.read("card.ps2"), pattern(20, 1));
}

#[test]
fn a_current_extra_file_survives_is_kept_and_is_in_the_pre_restore_backup() {
	let (rig, _faults) = ticking_rig();
	rig.write("card.ps2", &pattern(40, 1));
	let a = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	rig.write("card.ps2", &pattern(40, 2));
	rig.write("side.bin", b"engine side file");
	let summary = rig.core().saves().restore(&rig.id, &a).expect("restore");
	assert_eq!(summary.kept, ["side.bin"]);
	assert_eq!(rig.read("side.bin"), b"engine side file");
	let previous = summary.previous_backup.expect("previous");
	let dir = rig.backups().join(previous.to_string());
	assert_eq!(
		fs::read(dir.join("side.bin")).expect("in backup"),
		b"engine side file"
	);
}

#[test]
fn a_rename_that_fails_part_way_names_the_previous_backup_and_can_be_undone() {
	for fail_at_restore_rename in [1_usize, 2] {
		let (rig, faults) = ticking_rig();
		let files: [(&str, Vec<u8>); 3] = [
			("a.bin", pattern(30, 1)),
			("b.bin", pattern(40, 2)),
			("card.ps2", pattern(50, 3)),
		];
		for (name, bytes) in &files {
			rig.write(name, bytes);
		}
		let source = rig
			.core()
			.saves()
			.backup(&rig.id)
			.expect("backup")
			.backup_id;
		let changed: Vec<Vec<u8>> = (0..3).map(|i| pattern(20 + i, 9)).collect();
		for ((name, _), bytes) in files.iter().zip(&changed) {
			rig.write(name, bytes);
		}
		faults.reset_counters();
		// Three file commits and the manifest belong to the pre-restore backup.
		faults
			.fail_commit_at
			.store(4 + fail_at_restore_rename, Ordering::SeqCst);
		let err = rig
			.core()
			.saves()
			.restore(&rig.id, &source)
			.expect_err("rename fails");
		assert_eq!(err.code(), Some("RF-IO-005"));
		let detail = err.detail().expect("detail").to_owned();
		assert!(
			detail.contains(&format!(
				"{} of 3 files already restored",
				fail_at_restore_rename - 1
			)),
			"{detail}"
		);
		let previous = detail
			.split_whitespace()
			.find_map(|w| BackupId::parse(w.trim_end_matches(';')).ok())
			.expect("previous_backup in the detail");
		assert!(
			rig.tree().iter().all(|p| !p.contains(".tmp-")),
			"staged files are removed"
		);

		faults.fail_commit_at.store(0, Ordering::SeqCst);
		rig.core()
			.saves()
			.restore(&rig.id, &previous)
			.expect("undo");
		for ((name, _), bytes) in files.iter().zip(&changed) {
			assert_eq!(&rig.read(name), bytes, "{name} is back to the state before");
		}
	}
}

#[test]
fn restore_is_refused_while_the_game_lock_is_held_and_nothing_changes() {
	let (rig, _faults) = ticking_rig();
	rig.write("card.ps2", &pattern(40, 1));
	let a = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	rig.write("card.ps2", &pattern(40, 2));
	let before = rig.tree();
	let holder = LockHolder::hold(rig.core().data_dir(), &rig.id);
	let err = rig.core().saves().restore(&rig.id, &a).expect_err("busy");
	assert_eq!(err.code(), Some("RF-LIB-006"));
	assert_eq!(rig.tree(), before);
	assert_eq!(rig.read("card.ps2"), pattern(40, 2));
	drop(holder);
}

#[test]
fn a_saves_folder_over_the_caps_fails_with_the_escape_in_the_detail() {
	let (rig, _faults) = ticking_rig();
	rig.write("card.ps2", &pattern(40, 1));
	let a = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	let big = fs::File::create(rig.saves().join("big.bin")).expect("big");
	big.set_len(64 * 1024 * 1024 + 1).expect("sparse");
	drop(big);
	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &a)
		.expect_err("over the cap");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(
		err.detail()
			.is_some_and(|d| d.contains("export the files to keep"))
	);
	assert_eq!(rig.read("card.ps2"), pattern(40, 1));
}
