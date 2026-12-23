//! Settings of a game that is not in the library are an error, not the global values.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;

use reforgeon_core::{Core, CoreOptions, GameId, HasErrorCode, SettingsStore};
use serde_json::json;

fn game() -> GameId {
	GameId::new("SLUS-21672").expect("id")
}

fn options(dir: &std::path::Path) -> CoreOptions {
	CoreOptions {
		data_dir: dir.join("data"),
		offline: false,
	}
}

#[test]
fn get_and_list_for_an_unknown_game_are_lib_001() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let settings = core.settings();
	let err = settings
		.get("run.scale", Some(&game()))
		.expect_err("unknown game");
	assert_eq!(err.code(), Some("RF-LIB-001"));
	assert_eq!(err.exit_code(), 1);
	let err = settings.list(Some(&game())).expect_err("unknown game");
	assert_eq!(err.code(), Some("RF-LIB-001"));
}

#[test]
fn a_known_game_without_a_file_shows_global_values() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let id = game();
	fs::create_dir_all(core.layout().game_dir(&id)).expect("game dir");
	let settings: &SettingsStore = core.settings();
	settings.set("run.scale", "2", None).expect("set global");
	let got = settings.get("run.scale", Some(&id)).expect("get");
	assert_eq!((got.value, got.source.as_str()), (json!(2), "global"));
	let all = settings.list(Some(&id)).expect("list");
	assert_eq!(all.len(), 39);
	// Without a game nothing changes.
	assert_eq!(
		settings.get("run.scale", None).expect("get").value,
		json!(2)
	);
}

#[test]
fn run_options_for_a_removed_game_is_lib_001() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let id = game();
	let dir = core.layout().game_dir(&id);
	fs::create_dir_all(&dir).expect("game dir");
	core.run_options(&id)
		.expect("options while the game exists");
	fs::remove_dir_all(&dir).expect("remove");
	let err = core.run_options(&id).expect_err("removed game");
	assert_eq!(err.code(), Some("RF-LIB-001"));
}
