//! `Core::saves().list`: metadata only, never fails on a damaged backup, never writes.

use std::fs;

use reforgeon_core::{
	DataDirLayout, GameId, HasErrorCode, LockManager, LockName, MAX_MANIFEST_BYTES,
	MAX_SCANNED_ENTRIES, SaveKind,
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

use saves_rig::{GAME, Rig, dir_names, pattern};

const A: &str = "20261128T120000Z";
const B: &str = "20261128T120000Z-2";
const C: &str = "20261129T080000Z";

#[test]
fn two_cards_and_three_backups_list_as_five_entries_newest_backup_first() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(8, 1));
	rig.write("second.bin", &pattern(20, 2));
	rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	rig.make_backup(B, "pre-import", &[("card.ps2", &pattern(8, 3))]);
	rig.make_backup_for(
		C,
		"pre-run",
		Some("bld-1"),
		&[
			("card.ps2", &pattern(8, 4)),
			("second.bin", &pattern(20, 5)),
		],
	);

	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert_eq!(listing.game_id, GAME);
	assert_eq!(listing.quick_saves, "unavailable");
	assert_eq!(listing.skipped, 0);
	assert!(!listing.truncated);
	let shown: Vec<(SaveKind, &str, u64)> = listing
		.entries
		.iter()
		.map(|e| (e.kind, e.name.as_str(), e.size))
		.collect();
	assert_eq!(
		shown,
		[
			(SaveKind::Card, "card.ps2", 8),
			(SaveKind::Other, "second.bin", 20),
			(SaveKind::Backup, "backups/20261129T080000Z", 28),
			(SaveKind::Backup, "backups/20261128T120000Z-2", 8),
			(SaveKind::Backup, "backups/20261128T120000Z", 8),
		]
	);
	assert!(listing.entries.iter().all(|e| e.modified_at.is_some()));
	assert!(listing.entries.iter().all(|e| !e.damaged));
	let run = listing.entries[2].backup.as_ref().expect("backup info");
	assert_eq!(run.build_id.as_deref(), Some("bld-1"));
	assert_eq!(run.files, 2);
	assert_eq!(run.created_at.as_deref(), Some("2026-11-29T08:00:00Z"));
	let json = serde_json::to_value(&listing).expect("json");
	assert_eq!(json["entries"][0]["kind"], "card");
	assert_eq!(json["entries"][2]["backup"]["reason"], "pre-run");
	assert_eq!(json["entries"][2]["backup"]["id"], C);
}

#[test]
fn an_unknown_game_is_rf_lib_001_and_a_missing_saves_folder_is_empty() {
	let rig = Rig::new();
	let other = GameId::new("SLES-00001").expect("id");
	let err = rig.core().saves().list(&other).expect_err("unknown");
	assert_eq!(err.code(), Some("RF-LIB-001"));

	fs::remove_dir_all(rig.saves()).expect("remove saves");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert_eq!(listing.entries.len(), 0);
	assert_eq!(listing.skipped, 0);
}

#[test]
fn a_file_symlink_is_skipped_and_counted() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(8, 1));
	let outside = rig.games.dir.path().join("outside.bin");
	fs::write(&outside, b"outside").expect("outside");
	if !links::link_made_or_skip(links::try_file_symlink(
		&outside,
		&rig.saves().join("linked.bin"),
	)) {
		return;
	}
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let names: Vec<&str> = listing.entries.iter().map(|e| e.name.as_str()).collect();
	assert_eq!(names, ["card.ps2"]);
	assert_eq!(listing.skipped, 1);
}

#[test]
fn a_directory_link_in_backups_is_skipped_and_not_entered() {
	let rig = Rig::new();
	let real = rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	fs::create_dir_all(rig.games.dir.path().join("elsewhere")).expect("elsewhere");
	let target = rig.games.dir.path().join("elsewhere");
	for entry in fs::read_dir(&real).expect("dir") {
		let entry = entry.expect("entry");
		fs::copy(entry.path(), target.join(entry.file_name())).expect("copy");
	}
	if !links::link_made_or_skip(links::try_dir_link(
		&target,
		&rig.backups().join("20261130T000000Z"),
	)) {
		return;
	}
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let names: Vec<&str> = listing.entries.iter().map(|e| e.name.as_str()).collect();
	assert_eq!(names, ["backups/20261128T120000Z"]);
	assert_eq!(listing.skipped, 1);
}

#[test]
fn a_backup_without_a_manifest_is_damaged_and_the_listing_still_succeeds() {
	let rig = Rig::new();
	rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	let half = rig.backups().join(B);
	fs::create_dir_all(&half).expect("half");
	fs::write(half.join("card.ps2"), b"partial").expect("file");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert_eq!(listing.entries.len(), 2);
	assert!(listing.entries[0].damaged, "{:?}", listing.entries[0]);
	assert!(
		listing.entries[0]
			.backup
			.as_ref()
			.is_some_and(|b| b.reason.is_none())
	);
	assert!(!listing.entries[1].damaged);
}

#[test]
fn a_manifest_of_a_newer_version_is_damaged_and_never_rewritten() {
	let rig = Rig::new();
	let dir = rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	let path = dir.join("backup-manifest.json");
	let text = fs::read_to_string(&path)
		.expect("manifest")
		.replace("\"schema_version\": 1", "\"schema_version\": 2");
	fs::write(&path, &text).expect("write");
	let before = dir_names(&dir);
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert!(listing.entries[0].damaged);
	assert_eq!(fs::read_to_string(&path).expect("again"), text);
	assert_eq!(dir_names(&dir), before, "no .bak appeared");
}

#[test]
fn a_manifest_that_is_a_link_is_damaged() {
	let rig = Rig::new();
	let dir = rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	let path = dir.join("backup-manifest.json");
	let real = rig.games.dir.path().join("real-manifest.json");
	fs::rename(&path, &real).expect("move");
	if !links::link_made_or_skip(links::try_file_symlink(&real, &path)) {
		return;
	}
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert!(listing.entries[0].damaged);
}

#[test]
fn an_oversized_or_sparse_manifest_is_damaged_without_being_read() {
	let rig = Rig::new();
	let over = rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	let manifest = over.join("backup-manifest.json");
	let mut text = fs::read_to_string(&manifest).expect("manifest");
	text.push_str(&" ".repeat(usize::try_from(MAX_MANIFEST_BYTES).expect("cap")));
	fs::write(&manifest, text).expect("pad");
	assert!(fs::metadata(&manifest).expect("meta").len() > MAX_MANIFEST_BYTES);

	let sparse = rig.make_backup(B, "manual", &[("card.ps2", &pattern(8, 0))]);
	let file = fs::OpenOptions::new()
		.write(true)
		.open(sparse.join("backup-manifest.json"))
		.expect("open");
	file.set_len(512 * 1024 * 1024).expect("extend");
	drop(file);

	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert_eq!(listing.entries.len(), 2);
	assert!(listing.entries.iter().all(|e| e.damaged));

	// One byte at the cap is still read (and then fails only as JSON with trailing text).
	let at_cap = rig.make_backup(C, "manual", &[("card.ps2", &pattern(8, 0))]);
	let manifest = at_cap.join("backup-manifest.json");
	let text = fs::read_to_string(&manifest).expect("manifest");
	let padded = format!(
		"{text}{}",
		" ".repeat(usize::try_from(MAX_MANIFEST_BYTES).expect("cap") - text.len())
	);
	assert_eq!(padded.len() as u64, MAX_MANIFEST_BYTES);
	fs::write(&manifest, padded).expect("pad to the cap");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert!(!listing.entries[0].damaged, "{:?}", listing.entries[0]);
}

#[test]
fn many_files_stop_at_the_scan_cap_and_say_so() {
	let rig = Rig::new();
	for i in 0..5000 {
		fs::write(rig.saves().join(format!("f{i}.bin")), b"x").expect("file");
	}
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert!(listing.truncated);
	assert!(listing.entries.len() <= MAX_SCANNED_ENTRIES);
	assert!(listing.entries.len() > 4000);
}

#[test]
fn list_never_hashes_but_checks_the_set_and_sizes_of_the_files() {
	let rig = Rig::new();
	// Same size, other bytes: not damaged, because list never reads file contents.
	let same = rig.make_backup(A, "manual", &[("card.ps2", &pattern(8, 0))]);
	fs::write(same.join("card.ps2"), pattern(8, 9)).expect("tamper");
	// A missing file, a different size and an unlisted extra file: damaged.
	let missing = rig.make_backup(B, "manual", &[("card.ps2", &pattern(8, 0))]);
	fs::remove_file(missing.join("card.ps2")).expect("remove");
	let resized = rig.make_backup(C, "manual", &[("card.ps2", &pattern(8, 0))]);
	fs::write(resized.join("card.ps2"), pattern(9, 0)).expect("resize");
	let extra = rig.make_backup(
		"20261130T000000Z",
		"manual",
		&[("card.ps2", &pattern(8, 0))],
	);
	fs::write(extra.join("stray.bin"), b"x").expect("stray");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let state: Vec<(&str, bool)> = listing
		.entries
		.iter()
		.map(|e| (e.name.as_str(), e.damaged))
		.collect();
	assert_eq!(
		state,
		[
			("backups/20261130T000000Z", true),
			("backups/20261129T080000Z", true),
			("backups/20261128T120000Z-2", true),
			("backups/20261128T120000Z", false),
		]
	);
}

#[test]
fn reserved_and_unacceptable_names_are_skipped_and_counted() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(8, 1));
	rig.write("backup-manifest.json", b"{}");
	rig.write("Backups", b"not a directory");
	rig.write("BACKUPS.json", b"a control: listed");
	rig.write(".hidden", b"x");
	rig.write(".copy.tmp-1-1", b"x");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let names: Vec<&str> = listing.entries.iter().map(|e| e.name.as_str()).collect();
	assert_eq!(names, ["card.ps2", "BACKUPS.json"]);
	assert!(listing.skipped >= 3, "{}", listing.skipped);
}

#[test]
fn list_takes_no_lock_and_works_while_the_game_lock_is_held() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(8, 1));
	let layout = DataDirLayout::new(rig.core().data_dir());
	let _held = LockManager::new(&layout)
		.acquire(&LockName::Game(rig.id.clone()))
		.expect("hold the game lock");
	let listing = rig.core().saves().list(&rig.id).expect("list while locked");
	assert_eq!(listing.entries.len(), 1);
}
