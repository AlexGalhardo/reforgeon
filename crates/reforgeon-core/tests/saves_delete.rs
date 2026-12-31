//! `Core::saves().delete`: one save file (backed up first) or one backup.

use std::fs;
use std::sync::atomic::Ordering;

use reforgeon_core::{BackupId, HasErrorCode, MAX_SAVE_FILE_BYTES};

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

use saves_rig::{LockHolder, Rig, TestFaults, pattern};

fn ticking_rig() -> (Rig, std::sync::Arc<TestFaults>) {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	(rig, faults)
}

#[test]
fn a_wrong_confirmation_changes_nothing() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let before = rig.tree();
	for confirmed in ["", "card", "CARD.PS2", "card.ps2 "] {
		let err = rig
			.core()
			.saves()
			.delete(&rig.id, "card.ps2", confirmed)
			.expect_err(confirmed);
		assert_eq!(err.code(), Some("RF-CFG-004"), "{confirmed:?}");
	}
	assert_eq!(rig.tree(), before);
}

#[test]
fn deleting_the_card_leaves_a_pre_delete_backup_that_restores_it() {
	let (rig, _f) = ticking_rig();
	let original = pattern(500, 2);
	rig.write("card.ps2", &original);
	let summary = rig
		.core()
		.saves()
		.delete(&rig.id, "card.ps2", "card.ps2")
		.expect("delete");
	assert_eq!(summary.deleted, "card.ps2");
	let backup = summary.backup.expect("a pre-delete backup");
	assert!(!rig.saves().join("card.ps2").exists());
	let restored = rig
		.core()
		.saves()
		.restore(&rig.id, &backup)
		.expect("restore");
	assert_eq!(
		restored.previous_backup, None,
		"the saves folder held no file"
	);
	assert_eq!(rig.read("card.ps2"), original);
}

#[test]
fn a_pre_delete_backup_holds_only_the_deleted_file() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	rig.write("other.bin", &pattern(30, 2));
	let summary = rig
		.core()
		.saves()
		.delete(&rig.id, "other.bin", "other.bin")
		.expect("delete");
	let dir = rig
		.backups()
		.join(summary.backup.expect("backup").to_string());
	let mut names: Vec<String> = fs::read_dir(&dir)
		.expect("dir")
		.flatten()
		.map(|e| e.file_name().to_string_lossy().into_owned())
		.collect();
	names.sort();
	assert_eq!(names, ["backup-manifest.json", "other.bin"]);
	assert_eq!(rig.read("card.ps2"), pattern(20, 1));
}

#[test]
fn the_other_files_over_the_total_cap_do_not_block_a_pre_delete_backup() {
	let (rig, _f) = ticking_rig();
	rig.write("small.bin", &pattern(30, 2));
	for i in 0..5 {
		let big = fs::File::create(rig.saves().join(format!("big{i}.bin"))).expect("big");
		big.set_len(MAX_SAVE_FILE_BYTES).expect("sparse");
	}
	let summary = rig
		.core()
		.saves()
		.delete(&rig.id, "small.bin", "small.bin")
		.expect("delete");
	assert!(summary.backup.is_some());
	assert!(!rig.saves().join("small.bin").exists());
}

#[test]
fn a_file_over_the_size_cap_is_deleted_without_a_backup_and_the_result_says_so() {
	let (rig, _f) = ticking_rig();
	let big = fs::File::create(rig.saves().join("huge.bin")).expect("huge");
	big.set_len(MAX_SAVE_FILE_BYTES + 1).expect("sparse");
	drop(big);
	let summary = rig
		.core()
		.saves()
		.delete(&rig.id, "huge.bin", "huge.bin")
		.expect("delete");
	assert_eq!(summary.backup, None);
	assert!(!rig.saves().join("huge.bin").exists());
	assert!(!rig.backups().exists());
}

#[test]
fn deleting_a_backup_removes_only_it() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let a = rig.core().saves().backup(&rig.id).expect("a").backup_id;
	let b = rig.core().saves().backup(&rig.id).expect("b").backup_id;
	let name = format!("backups/{a}");
	let summary = rig
		.core()
		.saves()
		.delete(&rig.id, &name, &name)
		.expect("delete");
	assert_eq!(summary.deleted, name);
	assert_eq!(summary.backup, None);
	assert!(!rig.backups().join(a.to_string()).exists());
	assert!(rig.backups().join(b.to_string()).join("card.ps2").exists());
	assert_eq!(rig.read("card.ps2"), pattern(20, 1));
	// The last remaining backup may be deleted too.
	let last = format!("backups/{b}");
	rig.core()
		.saves()
		.delete(&rig.id, &last, &last)
		.expect("last");
	assert_eq!(fs::read_dir(rig.backups()).expect("dir").count(), 0);
}

#[test]
fn unknown_and_hostile_names_are_refused() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let before = rig.tree();
	let cases = [
		("missing.bin", "RF-SAVE-001"),
		("backups/20261128T120000Z", "RF-SAVE-001"),
		("../card.ps2", "RF-IO-004"),
		("backups", "RF-IO-004"),
		("backup-manifest.json", "RF-IO-004"),
		("CON", "RF-IO-004"),
		("a/b", "RF-IO-004"),
		("backups/../card.ps2", "RF-CFG-004"),
		("backups/", "RF-CFG-004"),
		("backups/notanid", "RF-CFG-004"),
	];
	for (name, code) in cases {
		let err = rig
			.core()
			.saves()
			.delete(&rig.id, name, name)
			.expect_err(name);
		assert_eq!(err.code(), Some(code), "{name}");
	}
	assert_eq!(rig.tree(), before);
}

#[test]
fn delete_is_refused_while_the_lock_is_held_for_a_file_and_for_a_backup() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let a = rig.core().saves().backup(&rig.id).expect("a").backup_id;
	let before = rig.tree();
	let holder = LockHolder::hold(rig.core().data_dir(), &rig.id);
	let backup_name = format!("backups/{a}");
	for name in ["card.ps2", backup_name.as_str()] {
		let err = rig
			.core()
			.saves()
			.delete(&rig.id, name, name)
			.expect_err(name);
		assert_eq!(err.code(), Some("RF-LIB-006"), "{name}");
		assert_eq!(err.detail(), Some("job active"));
	}
	assert_eq!(rig.tree(), before);
	drop(holder);
}

#[test]
fn a_symlink_in_place_of_the_card_is_not_deleted_through_and_its_target_survives() {
	let (rig, _f) = ticking_rig();
	let outside = rig.games.dir.path().join("outside.bin");
	fs::write(&outside, b"outside").expect("outside");
	if !links::link_made_or_skip(links::try_file_symlink(
		&outside,
		&rig.saves().join("card.ps2"),
	)) {
		return;
	}
	let err = rig
		.core()
		.saves()
		.delete(&rig.id, "card.ps2", "card.ps2")
		.expect_err("a link is not a save file");
	assert_eq!(err.code(), Some("RF-SAVE-001"));
	assert_eq!(fs::read(&outside).expect("target"), b"outside");
}

#[test]
fn a_backup_directory_that_is_a_link_is_not_entered_and_not_removed() {
	let (rig, _f) = ticking_rig();
	let target = rig.games.dir.path().join("elsewhere");
	fs::create_dir_all(&target).expect("target");
	fs::write(target.join("backup-manifest.json"), b"{}").expect("target file");
	fs::write(target.join("card.ps2"), b"precious").expect("target card");
	let link = rig.backups().join("20261128T120000Z");
	fs::create_dir_all(rig.backups()).expect("backups");
	if !links::link_made_or_skip(links::try_dir_link(&target, &link)) {
		return;
	}
	let err = rig
		.core()
		.saves()
		.delete(
			&rig.id,
			"backups/20261128T120000Z",
			"backups/20261128T120000Z",
		)
		.expect_err("a link");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(
		fs::read(target.join("card.ps2")).expect("target"),
		b"precious"
	);
	assert!(fs::symlink_metadata(&link).is_ok(), "the link itself stays");
}

#[test]
fn nothing_is_deleted_or_restored_through_a_backups_folder_that_is_a_link() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let id = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	let outside = rig.games.dir.path().join("outside-backups");
	fs::rename(rig.backups(), &outside).expect("move the backups out");
	if !links::link_made_or_skip(links::try_dir_link(&outside, &rig.backups())) {
		return;
	}
	let copy = outside.join(id.to_string()).join("card.ps2");
	let before = fs::read(&copy).expect("copy");
	rig.write("card.ps2", &pattern(20, 2));

	let name = format!("backups/{id}");
	let err = rig
		.core()
		.saves()
		.delete(&rig.id, &name, &name)
		.expect_err("delete through the link");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(fs::read(&copy).expect("still there"), before);

	let err = rig
		.core()
		.saves()
		.restore(&rig.id, &id)
		.expect_err("restore through the link");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(
		rig.read("card.ps2"),
		pattern(20, 2),
		"the card is unchanged"
	);
}

#[test]
fn a_backup_with_a_real_subdirectory_is_left_in_place_and_reported() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let a = rig.core().saves().backup(&rig.id).expect("a").backup_id;
	let dir = rig.backups().join(a.to_string());
	fs::create_dir(dir.join("nested")).expect("nested");
	fs::write(dir.join("nested").join("x"), b"x").expect("x");
	let name = format!("backups/{a}");
	let err = rig
		.core()
		.saves()
		.delete(&rig.id, &name, &name)
		.expect_err("nested");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(err.detail(), Some("unexpected directory in backup"));
	assert!(dir.join("card.ps2").exists());
	assert!(dir.join("backup-manifest.json").exists());
	assert_eq!(fs::read(dir.join("nested").join("x")).expect("x"), b"x");
}

#[test]
fn a_link_inside_a_backup_is_unlinked_and_its_target_stays() {
	let (rig, _f) = ticking_rig();
	rig.write("card.ps2", &pattern(20, 1));
	let a = rig.core().saves().backup(&rig.id).expect("a").backup_id;
	let dir = rig.backups().join(a.to_string());
	let outside = rig.games.dir.path().join("outside.bin");
	fs::write(&outside, b"outside").expect("outside");
	if !links::link_made_or_skip(links::try_file_symlink(&outside, &dir.join("link.bin"))) {
		return;
	}
	let name = format!("backups/{a}");
	rig.core()
		.saves()
		.delete(&rig.id, &name, &name)
		.expect("delete");
	assert!(!dir.exists());
	assert_eq!(fs::read(&outside).expect("target"), b"outside");
}

#[test]
fn retention_is_applied_after_a_delete() {
	let (rig, _f) = ticking_rig();
	rig.core()
		.settings()
		.set("saves.backup_retention", "1", Some(&rig.id))
		.expect("retention");
	rig.write("card.ps2", &pattern(20, 1));
	let first = rig
		.core()
		.saves()
		.backup(&rig.id)
		.expect("backup")
		.backup_id;
	let summary = rig
		.core()
		.saves()
		.delete(&rig.id, "card.ps2", "card.ps2")
		.expect("delete");
	let kept = summary.backup.expect("pre-delete");
	assert!(!rig.backups().join(first.to_string()).exists());
	assert!(rig.backups().join(kept.to_string()).exists());
	let _ = BackupId::parse(&kept.to_string()).expect("a valid id");
}
