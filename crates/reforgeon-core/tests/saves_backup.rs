//! `Core::saves().backup`: copies, manifest last, retention, hostile names.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use reforgeon_core::{
	BackupId, BackupReason, HasErrorCode, MAX_BACKUP_FILES, MAX_SAVE_FILE_BYTES, SaveKind,
};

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

use saves_rig::{Rig, TestFaults, dir_names, pattern, sha256_hex};

fn set_retention(rig: &Rig, n: u32) {
	rig.core()
		.settings()
		.set("saves.backup_retention", &n.to_string(), Some(&rig.id))
		.expect("retention");
}

fn fix_clock(faults: &TestFaults, utc: &str) {
	*faults.clock.lock().expect("lock") = Some(utc.to_owned());
}

fn backup_ids(rig: &Rig) -> Vec<String> {
	let mut names: Vec<String> = fs::read_dir(rig.backups()).map_or_default(|d| {
		d.flatten()
			.map(|e| e.file_name().to_string_lossy().into_owned())
			.collect()
	});
	names.sort();
	names
}

fn no_bak_anywhere(dir: &Path) -> bool {
	fs::read_dir(dir).expect("dir").flatten().all(|e| {
		let path = e.path();
		let name = e.file_name().to_string_lossy().into_owned();
		!name.contains(".bak") && (!path.is_dir() || no_bak_anywhere(&path))
	})
}

#[test]
fn a_backup_equals_the_card_byte_for_byte_and_the_manifest_hash_matches() {
	let rig = Rig::new();
	let card = pattern(3000, 1);
	rig.write("card.ps2", &card);
	rig.write("second.bin", b"other");
	let summary = rig.core().saves().backup(&rig.id).expect("backup");
	assert_eq!(summary.reason, BackupReason::Manual);
	assert_eq!(summary.files.len(), 2);
	assert_eq!(summary.pruned.len(), 0);
	let dir = rig.backups().join(summary.backup_id.to_string());
	assert_eq!(fs::read(dir.join("card.ps2")).expect("copy"), card);
	let listed = summary
		.files
		.iter()
		.find(|f| f.name == "card.ps2")
		.expect("file");
	assert_eq!(listed.size, 3000);
	assert_eq!(listed.sha256, sha256_hex(&card));
	let manifest = fs::read_to_string(dir.join("backup-manifest.json")).expect("manifest");
	assert!(manifest.contains(&sha256_hex(&card)));
	assert!(manifest.contains("\"schema_version\": 1"));
	assert_eq!(
		dir_names(&dir),
		["backup-manifest.json", "card.ps2", "second.bin"]
	);
	assert_eq!(rig.read("card.ps2"), card, "the card is unchanged");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let backup = listing
		.entries
		.iter()
		.find(|e| e.kind == SaveKind::Backup)
		.expect("entry");
	assert!(!backup.damaged);
	assert_eq!(backup.size, 3005);
}

#[test]
fn with_retention_three_the_fourth_backup_removes_the_oldest() {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	rig.write("card.ps2", &pattern(100, 1));
	set_retention(&rig, 3);
	let mut ids = Vec::new();
	let mut last = None;
	for _ in 0..4 {
		let s = rig.core().saves().backup(&rig.id).expect("backup");
		ids.push(s.backup_id.to_string());
		last = Some(s);
	}
	assert_eq!(backup_ids(&rig), ids[1..]);
	let last = last.expect("last");
	assert_eq!(last.pruned, [BackupId::parse(&ids[0]).expect("id")]);
	assert_eq!(rig.read("card.ps2"), pattern(100, 1));
}

#[test]
fn two_backups_in_one_second_get_a_suffix() {
	let (rig, faults) = Rig::with_faults();
	fix_clock(&faults, "2026-11-28T12:00:00Z");
	rig.write("card.ps2", &pattern(10, 1));
	let a = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("a")
		.backup_id
		.to_string();
	let b = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("b")
		.backup_id
		.to_string();
	let c = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("c")
		.backup_id
		.to_string();
	assert_eq!(
		[a.as_str(), b.as_str(), c.as_str()],
		[
			"20261128T120000Z",
			"20261128T120000Z-2",
			"20261128T120000Z-3"
		]
	);
}

#[test]
fn a_clock_that_runs_backwards_still_sorts_the_new_backup_last() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(10, 1));
	fix_clock(&faults, "2026-11-28T12:00:05Z");
	rig.core().saves().backup(&rig.id).expect("first");
	fix_clock(&faults, "2026-11-28T12:00:00Z");
	let second = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("second")
		.backup_id;
	assert_eq!(second.to_string(), "20261128T120005Z-2");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let newest = listing
		.entries
		.iter()
		.find(|e| e.kind == SaveKind::Backup)
		.expect("entry");
	assert_eq!(newest.name, "backups/20261128T120005Z-2");
}

#[test]
fn the_last_suffix_is_999_and_the_counter_never_wraps() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(10, 1));
	fix_clock(&faults, "2026-11-28T12:00:00Z");
	fs::create_dir_all(rig.backups().join("20261128T120000Z-999")).expect("taken");
	let err = rig.core().saves().backup(&rig.id).expect_err("exhausted");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(err.detail().is_some_and(|d| d.contains("exhausted")));
	assert_eq!(backup_ids(&rig), ["20261128T120000Z-999"]);
	// The next second is free again.
	fix_clock(&faults, "2026-11-28T12:00:01Z");
	rig.core().saves().backup(&rig.id).expect("later");
}

#[test]
fn too_many_files_or_one_over_the_cap_create_nothing() {
	let rig = Rig::new();
	for i in 0..=MAX_BACKUP_FILES {
		rig.write(&format!("f{i}.bin"), b"x");
	}
	let err = rig.core().saves().backup(&rig.id).expect_err("65 files");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(!rig.backups().exists());

	let rig = Rig::new();
	rig.write("card.ps2", b"x");
	let big = fs::File::create(rig.saves().join("big.bin")).expect("big");
	big.set_len(MAX_SAVE_FILE_BYTES + 1).expect("sparse");
	drop(big);
	let err = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect_err("over the cap");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(!rig.backups().exists());
	assert_eq!(rig.read("card.ps2"), b"x");
}

#[test]
fn no_card_and_no_files_is_rf_save_001() {
	let rig = Rig::new();
	let err = rig.core().saves().backup(&rig.id).expect_err("empty");
	assert_eq!(err.code(), Some("RF-SAVE-001"));
	assert_eq!(err.exit_code(), 1);
	assert!(!rig.backups().exists());
}

#[test]
fn a_failure_after_two_files_leaves_no_manifest_and_nothing_behind() {
	let (rig, faults) = Rig::with_faults();
	rig.write("a.bin", &pattern(50, 1));
	rig.write("b.bin", &pattern(60, 2));
	rig.write("card.ps2", &pattern(70, 3));
	let before = rig.tree();
	faults.fail_open_at.store(3, Ordering::SeqCst);
	let err = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect_err("third open fails");
	assert!(err.code().is_some_and(|c| c.starts_with("RF-IO-")));
	assert_eq!(
		rig.tree()
			.iter()
			.filter(|p| p.starts_with("backups/") && p.ends_with("manifest.json"))
			.count(),
		0
	);
	assert!(
		backup_ids(&rig).is_empty(),
		"the begun directory was removed"
	);
	assert!(rig.tree().iter().all(|p| !p.contains(".tmp-")));
	assert_eq!(
		rig.tree()
			.into_iter()
			.filter(|p| !p.starts_with("backups"))
			.collect::<Vec<_>>(),
		before
	);

	// A failing read does the same.
	faults.fail_open_at.store(0, Ordering::SeqCst);
	faults.fail_read_at.store(2, Ordering::SeqCst);
	faults.reset_counters();
	rig.core()
		.saves()
		.backup(&rig.id)
		.expect_err("second read fails");
	assert_eq!(backup_ids(&rig).len(), 0);
	assert_eq!(rig.read("card.ps2"), pattern(70, 3));
}

#[test]
fn the_next_backup_removes_an_incomplete_directory_once_it_is_old() {
	let (rig, faults) = Rig::with_faults();
	fix_clock(&faults, "2026-11-28T12:00:10Z");
	rig.write("card.ps2", &pattern(10, 1));
	let half = rig.backups().join("20261128T120000Z");
	fs::create_dir_all(&half).expect("half");
	fs::write(half.join("card.ps2"), b"partial").expect("partial");
	// Fresh: kept (a backup may be in progress in another process).
	let first = rig.core().saves().backup(&rig.id).expect("first");
	assert_eq!(first.pruned.len(), 0);
	assert!(half.exists());
	// Old: removed after the next successful backup.
	*faults.stale_age.lock().expect("lock") = Some(Duration::ZERO);
	std::thread::sleep(Duration::from_millis(30));
	fix_clock(&faults, "2026-11-28T12:00:20Z");
	let second = rig.core().saves().backup(&rig.id).expect("second");
	assert_eq!(
		second.pruned,
		[BackupId::parse("20261128T120000Z").expect("id")]
	);
	assert!(!half.exists());
	assert_eq!(backup_ids(&rig).len(), 2);
}

#[test]
fn hostile_names_are_skipped_not_backed_up_and_no_bak_appears() {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	rig.write("card.ps2", &pattern(10, 1));
	let first = rig.core().saves().backup(&rig.id).expect("first");
	let first_manifest = fs::read(
		rig.backups()
			.join(first.backup_id.to_string())
			.join("backup-manifest.json"),
	)
	.expect("manifest");

	rig.write("backup-manifest.json", b"forged");
	rig.write("BACKUPS.json", b"a control, not reserved");
	let second = rig.core().saves().backup(&rig.id).expect("second");
	let names: Vec<&str> = second.files.iter().map(|f| f.name.as_str()).collect();
	assert_eq!(names, ["BACKUPS.json", "card.ps2"]);
	assert_eq!(rig.read("backup-manifest.json"), b"forged");
	assert_eq!(
		fs::read(
			rig.backups()
				.join(first.backup_id.to_string())
				.join("backup-manifest.json")
		)
		.expect("again"),
		first_manifest,
		"no existing manifest is touched"
	);
	assert!(no_bak_anywhere(&rig.saves()));
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert!(listing.skipped >= 1);
}

#[test]
fn a_regular_file_named_backups_fails_the_backup_and_creates_nothing() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	rig.write("backups", b"not a directory");
	let err = rig.core().saves().backup(&rig.id).expect_err("refused");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(err.detail().is_some_and(|d| d.contains("not a directory")));
	assert_eq!(rig.read("backups"), b"not a directory");
	assert_eq!(rig.names(), ["backups", "card.ps2"]);
}

#[test]
fn a_manifest_that_already_exists_in_the_new_directory_fails_the_commit() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(10, 1));
	*faults.on_dir_created.lock().expect("lock") = Some(Box::new(|dir| {
		fs::write(dir.join("backup-manifest.json"), b"planted").expect("plant");
	}));
	let err = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect_err("create-new refuses");
	assert_eq!(err.code(), Some("RF-SAVE-002"));
	assert_eq!(backup_ids(&rig).len(), 0, "no committed backup is left");
	assert!(no_bak_anywhere(&rig.saves()));
}

#[test]
fn names_equal_after_the_case_fold_are_refused() {
	let rig = Rig::new();
	rig.write("card.ps2", b"lower");
	rig.write("Card.ps2", b"upper");
	if rig.names().len() < 2 {
		eprintln!("skipped: this file system keeps one of two names that differ by case");
		return;
	}
	let err = rig.core().saves().backup(&rig.id).expect_err("collision");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(err.detail().is_some_and(|d| d.contains("case")));
	assert!(!rig.backups().exists());
}

#[test]
fn retention_leaves_foreign_and_linked_directories_alone() {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	rig.write("card.ps2", &pattern(10, 1));
	set_retention(&rig, 1);
	rig.core().saves().backup(&rig.id).expect("first");
	let notes = rig.backups().join("notes");
	fs::create_dir_all(&notes).expect("notes");
	fs::write(notes.join("keep.txt"), b"keep").expect("keep");

	let outside = rig.games.dir.path().join("outside-backup");
	fs::create_dir_all(&outside).expect("outside");
	fs::write(outside.join("backup-manifest.json"), b"{}").expect("outside file");
	let linked = links::link_made_or_skip(links::try_dir_link(
		&outside,
		&rig.backups().join("20260101T000000Z"),
	));

	let second = rig.core().saves().backup(&rig.id).expect("second");
	assert_eq!(second.pruned.len(), 1, "only the older real backup goes");
	assert_eq!(fs::read(notes.join("keep.txt")).expect("kept"), b"keep");
	if linked {
		assert_eq!(
			fs::read(outside.join("backup-manifest.json")).expect("target"),
			b"{}",
			"the link target is untouched"
		);
	}
}

#[test]
fn a_failed_backup_prunes_nothing() {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	rig.write("card.ps2", &pattern(10, 1));
	set_retention(&rig, 1);
	rig.core().saves().backup(&rig.id).expect("one");
	let before = backup_ids(&rig);
	assert_eq!(before.len(), 1);
	// Raise the count above the limit by hand, then fail.
	set_retention(&rig, 1);
	let extra = rig.backups().join("20200101T000000Z");
	fs::create_dir_all(&extra).expect("extra");
	faults.fail_open_at.store(1, Ordering::SeqCst);
	faults.reset_counters();
	rig.core().saves().backup(&rig.id).expect_err("fails");
	assert_eq!(backup_ids(&rig).len(), 2, "nothing was pruned");
}

#[test]
fn a_full_disk_during_a_backup_is_rf_io_003_and_leaves_nothing() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(1000, 1));
	*faults.disk_full_after.lock().expect("lock") = Some(10);
	let err = rig.core().saves().backup(&rig.id).expect_err("disk full");
	assert_eq!(err.code(), Some("RF-IO-003"));
	assert_eq!(backup_ids(&rig).len(), 0);
	assert_eq!(rig.read("card.ps2"), pattern(1000, 1));
}

#[test]
fn backup_of_a_32_mib_card_is_timed_for_the_evidence() {
	let rig = Rig::new();
	let card = pattern(32 * 1024 * 1024, 4);
	rig.write("card.ps2", &card);
	let started = Instant::now();
	let summary = rig.core().saves().backup(&rig.id).expect("backup");
	println!("backup of 32 MiB took {:?}", started.elapsed());
	assert_eq!(summary.files[0].size, 32 * 1024 * 1024);
	assert_eq!(summary.files[0].sha256, sha256_hex(&card));
}
