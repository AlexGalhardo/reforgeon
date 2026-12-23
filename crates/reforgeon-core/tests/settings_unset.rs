//! `SettingsStore::unset`: reset a stored value so the key resolves from the next level.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::sync::Arc;
use std::thread;

use reforgeon_core::{DataDirLayout, GameId, HasErrorCode, SettingsStore, Source};
use serde_json::json;
use tempfile::TempDir;

fn rig() -> (TempDir, DataDirLayout, GameId) {
	let dir = tempfile::tempdir().expect("tempdir");
	let layout = DataDirLayout::new(dir.path());
	layout.ensure_dirs().expect("layout");
	let game = GameId::new("SLUS-21672").expect("id");
	fs::create_dir_all(layout.game_dir(&game)).expect("game dir");
	(dir, layout, game)
}

fn store(layout: &DataDirLayout) -> SettingsStore {
	SettingsStore::with_env(layout, false, None).expect("store")
}

#[test]
fn unsetting_a_game_value_returns_the_global_source_then_the_default() {
	let (_dir, layout, game) = rig();
	let s = store(&layout);
	s.set("run.scale", "3", None).expect("global");
	s.set("run.scale", "2", Some(&game)).expect("game");
	assert_eq!(
		s.get("run.scale", Some(&game)).expect("get").source,
		Source::Game
	);

	let r = s.unset("run.scale", Some(&game)).expect("unset game");
	assert_eq!((r.value, r.source), (json!(3), Source::Global));
	let r = s.unset("run.scale", None).expect("unset global");
	assert_eq!((r.value, r.source), (json!(1), Source::Default));
	assert_eq!(r.key, "run.scale");
	assert!(!r.not_applied);
}

#[test]
fn unsetting_a_key_that_is_not_stored_leaves_the_bytes_alone() {
	let (_dir, layout, game) = rig();
	let s = store(&layout);
	// No file at all: nothing is created.
	let r = s.unset("ui.theme", None).expect("unset");
	assert_eq!(r.source, Source::Default);
	assert!(!layout.config_path().exists());
	let r = s.unset("run.scale", Some(&game)).expect("unset game");
	assert_eq!(r.source, Source::Default);
	assert!(!layout.settings_path(&game).exists());

	s.set("ui.language", "de", None).expect("set");
	let before = fs::read(layout.config_path()).expect("file");
	s.unset("ui.theme", None).expect("unset again");
	assert_eq!(fs::read(layout.config_path()).expect("file"), before);
}

#[test]
fn other_keys_are_kept() {
	let (_dir, layout, _game) = rig();
	let s = store(&layout);
	s.set("ui.theme", "dark", None).expect("set");
	s.set("ui.language", "de", None).expect("set");
	s.set("run.scale", "2", None).expect("set");
	s.unset("ui.language", None).expect("unset");
	let fresh = store(&layout);
	assert_eq!(
		fresh.get("ui.theme", None).expect("get").value,
		json!("dark")
	);
	assert_eq!(fresh.get("run.scale", None).expect("get").value, json!(2));
	assert_eq!(
		fresh.get("ui.language", None).expect("get").source,
		Source::Default
	);
}

#[test]
fn errors_follow_the_rules_of_set() {
	let (_dir, layout, game) = rig();
	let s = store(&layout);
	s.set("ui.theme", "dark", None).expect("set");
	let before = fs::read(layout.config_path()).expect("file");

	let err = s.unset("ui.theme", Some(&game)).expect_err("global only");
	assert_eq!(err.code(), Some("RF-CFG-004"));
	let err = s.unset("ui.colour", None).expect_err("unknown key");
	assert_eq!(err.code(), Some("RF-CFG-001"));
	let ghost = GameId::new("SLUS-99999").expect("id");
	let err = s
		.unset("run.scale", Some(&ghost))
		.expect_err("unknown game");
	assert_eq!(err.code(), Some("RF-LIB-001"));
	assert!(!layout.game_dir(&ghost).exists(), "no game directory made");
	assert_eq!(fs::read(layout.config_path()).expect("file"), before);
}

#[test]
fn two_threads_unsetting_different_keys_keep_both_effects() {
	let (_dir, layout, _game) = rig();
	let s = Arc::new(store(&layout));
	for (k, v) in [
		("ui.language", "de"),
		("run.scale", "2"),
		("ui.theme", "dark"),
	] {
		s.set(k, v, None).expect("set");
	}
	let handles: Vec<_> = ["ui.language", "run.scale"]
		.into_iter()
		.map(|key| {
			let s = Arc::clone(&s);
			thread::spawn(move || s.unset(key, None).expect("unset"))
		})
		.collect();
	for h in handles {
		h.join().expect("thread");
	}
	let fresh = store(&layout);
	for key in ["ui.language", "run.scale"] {
		assert_eq!(fresh.get(key, None).expect("get").source, Source::Default);
	}
	assert_eq!(
		fresh.get("ui.theme", None).expect("get").value,
		json!("dark")
	);
}
