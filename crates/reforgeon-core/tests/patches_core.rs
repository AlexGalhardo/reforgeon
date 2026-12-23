//! `Core::patches()` with the rest of the core: library removal and the privacy of reports and
//! the diagnostic bundle. Fixtures are synthetic text written from test code.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;

use reforgeon_core::{GameRef, HasErrorCode, NewPatch, RemoveScope};

#[path = "support/bounded.rs"]
mod bounded;
use bounded::WaitBounded;

#[path = "support/games.rs"]
#[allow(dead_code, reason = "shared with the settings tests")]
mod games;
#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;
use games::Games;

const NAME: &str = "synthetic-needle-name.pnach";
const DESCRIPTION: &str = "synthetic-needle-description";
const AUTHOR: &str = "synthetic-needle-author";

fn store_one(games: &Games, id: &reforgeon_core::GameId) -> (String, PathBuf) {
	let source = games.dir.path().join("user files").join(NAME);
	fs::write(&source, b"synthetic-line-1\nsynthetic-line-2\n").expect("source");
	let view = games
		.core
		.patches()
		.add(
			id,
			&source,
			NewPatch {
				description: DESCRIPTION.to_owned(),
				author: AUTHOR.to_owned(),
			},
		)
		.expect("add");
	games
		.core
		.patches()
		.set_enabled(id, NAME, true)
		.expect("enable");
	(view.sha256, games.core.layout().patches_dir(id))
}

#[test]
fn removing_a_game_entry_keeps_its_patches_and_blocks_new_ones() {
	let games = Games::new();
	let id = games.add("SLUS_216.72", "SLUS-21672");
	let (_, dir) = store_one(&games, &id);

	games
		.core
		.library()
		.remove(&id, RemoveScope::Entry)
		.expect("remove entry");
	assert!(dir.join(NAME).is_file(), "the entry removal keeps patches");

	let source = games
		.dir
		.path()
		.join("user files")
		.join("synthetic-b.pnach");
	fs::write(&source, b"synthetic\n").expect("source");
	let add = games
		.core
		.patches()
		.add(&id, &source, NewPatch::default())
		.expect_err("a game outside the library cannot be patched");
	assert_eq!(add.code(), Some("RF-LIB-001"));
	let list = games.core.patches().list(&id).expect_err("unknown game");
	assert_eq!(list.code(), Some("RF-LIB-001"));
}

#[test]
fn removing_everything_deletes_the_patches() {
	let games = Games::new();
	let id = games.add("SLUS_216.72", "SLUS-21672");
	let (_, dir) = store_one(&games, &id);
	games
		.core
		.library()
		.remove(&id, RemoveScope::Everything)
		.expect("remove everything");
	assert!(!dir.exists());
}

#[test]
fn reports_and_the_bundle_hold_no_patch_data() {
	let games = Games::new();
	let id = games.add("SLUS_216.72", "SLUS-21672");
	games
		.core
		.analyze(&GameRef::Id(id.clone()))
		.expect("submit")
		.wait_bounded()
		.expect("analysis");
	games.build(&id);
	let (sha, _) = store_one(&games, &id);

	games
		.core
		.report(&id)
		.expect("submit")
		.wait_bounded()
		.expect("report");
	let bundle = games.core.doctor_bundle().expect("bundle");
	let bundle_dir = PathBuf::from(bundle.bundle_path.expect("bundle path"));

	let mut texts = vec![fs::read_to_string(bundle_dir.join("summary.json")).expect("summary")];
	let reports = games.core.layout().reports_dir(&id);
	let mut report_files = 0;
	for entry in fs::read_dir(reports).expect("reports dir").flatten() {
		report_files += 1;
		texts.push(fs::read_to_string(entry.path()).expect("report text"));
	}
	assert!(report_files >= 2, "the JSON and Markdown reports exist");
	for text in &texts {
		for needle in [
			NAME,
			"synthetic-needle",
			DESCRIPTION,
			AUTHOR,
			sha.as_str(),
			".pnach",
			"patch_set_sha256",
			"\"patches\"",
		] {
			assert!(!text.contains(needle), "output leaks {needle:?}");
		}
	}
}
