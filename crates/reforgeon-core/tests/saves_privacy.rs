//! Saves stay out of reports and diagnostic bundles, and do not depend on builds.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::{Path, PathBuf};

use reforgeon_core::{RemoveScope, SaveKind};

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

use bounded::WaitBounded;
use saves_rig::{Rig, pattern};

const SENTINEL: &str = "SAVE-SENTINEL-4f9c1d7e";
const BACKUP: &str = "20200102T030405Z";

/// A built game with a card and a backup that both carry the sentinel.
fn rig_with_saves() -> Rig {
	let rig = Rig::new();
	rig.games.build(&rig.id);
	let mut card = pattern(256, 1);
	card.extend_from_slice(SENTINEL.as_bytes());
	rig.write("card.ps2", &card);
	rig.write("quick-extra.bin", SENTINEL.as_bytes());
	rig.make_backup(BACKUP, "manual", &[("card.ps2", &card)]);
	rig
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
	let mut out = Vec::new();
	let Ok(entries) = fs::read_dir(dir) else {
		return out;
	};
	for entry in entries.flatten() {
		let path = entry.path();
		if path.is_dir() {
			out.extend(files_under(&path));
		} else {
			out.push(path);
		}
	}
	out
}

/// Every file of `dirs` is read; none may hold the sentinel or a name that exists in `saves/`.
fn assert_no_saves_in(dirs: &[PathBuf], rig: &Rig) -> usize {
	let forbidden = [SENTINEL, BACKUP, "card.ps2", "quick-extra.bin"];
	let mut scanned = 0;
	for dir in dirs {
		for file in files_under(dir) {
			let text = String::from_utf8_lossy(&fs::read(&file).expect("read")).into_owned();
			for needle in forbidden {
				assert!(
					!text.contains(needle),
					"{} holds {needle}",
					file.strip_prefix(rig.core().data_dir())
						.unwrap_or(&file)
						.display()
				);
			}
			scanned += 1;
		}
	}
	scanned
}

#[test]
fn a_diagnostic_bundle_and_a_report_never_hold_saves() {
	let rig = rig_with_saves();
	rig.core().doctor_bundle().expect("doctor bundle");
	rig.core()
		.report(&rig.id)
		.expect("submit the report")
		.wait_bounded()
		.expect("report");
	let layout = rig.core().layout();
	let dirs = [layout.diagnostics_dir(), layout.reports_dir(&rig.id)];
	let scanned = assert_no_saves_in(&dirs, &rig);
	assert!(scanned >= 2, "the scan looked at {scanned} files");
	let bundle_files = files_under(&layout.diagnostics_dir());
	assert!(
		bundle_files.iter().any(|p| p.ends_with("summary.json")),
		"the bundle exists, so the scan is not empty by accident"
	);
	let report_files = files_under(&layout.reports_dir(&rig.id));
	assert!(!report_files.is_empty(), "a report was written");
}

#[test]
fn saves_are_independent_of_builds() {
	let rig = rig_with_saves();
	let before = snapshot(&rig.saves());
	assert!(before.len() >= 3);
	let layout = rig.core().layout();
	for dir in [layout.builds_dir(&rig.id), layout.root().join("builds")] {
		if dir.exists() {
			fs::remove_dir_all(&dir).expect("remove the builds");
		}
	}
	assert!(!layout.builds_dir(&rig.id).exists());
	assert_eq!(snapshot(&rig.saves()), before, "saves/ is byte-identical");
	let listing = rig.core().saves().list(&rig.id).expect("list");
	assert_eq!(
		listing
			.entries
			.iter()
			.filter(|e| e.kind == SaveKind::Backup)
			.count(),
		1
	);
}

#[test]
fn removing_a_game_keeps_saves_unless_everything_is_asked() {
	let rig = rig_with_saves();
	let before = snapshot(&rig.saves());
	rig.core()
		.library()
		.remove(&rig.id, RemoveScope::Entry)
		.expect("remove the entry");
	assert_eq!(
		snapshot(&rig.saves()),
		before,
		"the entry removal keeps saves"
	);

	let rig = rig_with_saves();
	rig.core()
		.library()
		.remove(&rig.id, RemoveScope::Everything)
		.expect("remove everything");
	assert!(!rig.saves().exists(), "everything removes saves too");
	assert!(!rig.core().layout().game_dir(&rig.id).exists());
}

#[test]
fn index_recovery_keeps_saves() {
	let rig = rig_with_saves();
	let before = snapshot(&rig.saves());
	fs::write(rig.core().layout().library_path(), b"{ not json").expect("corrupt the index");
	rig.core().library().recover_index().expect("recover");
	assert_eq!(snapshot(&rig.saves()), before);
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
	let mut out: Vec<(String, Vec<u8>)> = files_under(dir)
		.into_iter()
		.map(|p| {
			let rel = p
				.strip_prefix(dir)
				.expect("inside")
				.to_string_lossy()
				.into_owned();
			(rel, fs::read(&p).expect("read"))
		})
		.collect();
	out.sort();
	out
}
