//! The settings flow through the real dispatcher: set, sources, reset, errors and exit codes.
//! The AC-15 run uses the real binary on the same data directory.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;

use serde_json::{Value, json};

#[path = "support/elf.rs"]
mod elf;
#[path = "support/harness.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod harness;
#[path = "support/iso.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod iso;

use harness::{GAME, Rig, Run};

/// The data of a one-document JSON answer, checked for the documented shape.
fn entry(run: &Run) -> Value {
	assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
	let doc = run.last();
	assert_eq!(doc["ok"], true, "{doc}");
	let data = doc["data"].clone();
	shape(&data);
	data
}

fn shape(data: &Value) {
	let mut keys: Vec<&str> = data
		.as_object()
		.expect("an object")
		.keys()
		.map(String::as_str)
		.collect();
	keys.sort_unstable();
	assert_eq!(keys, ["key", "not_applied", "source", "value"], "{data}");
}

fn rig_with_game() -> Rig {
	let rig = Rig::new(false);
	let image = rig.game_image();
	let add = rig.cli(&["library", "add", &image]);
	assert_eq!(add.code, 0, "{}", add.stderr);
	rig
}

fn config_file(rig: &Rig) -> Option<Vec<u8>> {
	fs::read(rig.data().join("config.toml")).ok()
}

#[test]
fn the_source_goes_default_global_game_and_back() {
	let rig = rig_with_game();
	let get = |args: &[&str]| entry(&rig.cli(args));

	let d = get(&["--json", "config", "get", "run.scale", "--game", GAME]);
	assert_eq!(
		(d["value"].clone(), d["source"].clone()),
		(json!(1), json!("default"))
	);

	let g = get(&["--json", "config", "set", "run.scale", "3"]);
	assert_eq!(
		(g["value"].clone(), g["source"].clone()),
		(json!(3), json!("global"))
	);
	let seen = get(&["--json", "config", "get", "run.scale", "--game", GAME]);
	assert_eq!(seen["source"], "global");

	let set_game = get(&["--json", "config", "set", "run.scale", "2", "--game", GAME]);
	assert_eq!(
		(set_game["value"].clone(), set_game["source"].clone()),
		(json!(2), json!("game"))
	);

	let listed = rig.cli(&["--json", "config", "list", "--game", GAME]);
	assert_eq!(listed.code, 0);
	let rows = listed.last()["data"].as_array().expect("array").clone();
	assert_eq!(rows.len(), 39);
	rows.iter().for_each(shape);
	let scale = rows.iter().find(|r| r["key"] == "run.scale").expect("row");
	assert_eq!(scale["source"], "game");
	let other = rows.iter().find(|r| r["key"] == "ui.theme").expect("row");
	assert_eq!(other["source"], "default");

	let back = get(&["--json", "config", "unset", "run.scale", "--game", GAME]);
	assert_eq!(
		(back["value"].clone(), back["source"].clone()),
		(json!(3), json!("global"))
	);
	let reset = get(&["--json", "config", "unset", "run.scale"]);
	assert_eq!(
		(reset["value"].clone(), reset["source"].clone()),
		(json!(1), json!("default"))
	);

	let listed = rig.cli(&["--json", "config", "list", "--game", GAME]);
	let rows = listed.last()["data"].as_array().expect("array").clone();
	let scale = rows.iter().find(|r| r["key"] == "run.scale").expect("row");
	assert_eq!(scale["source"], "default");

	// Resetting what is not stored is not an error.
	let again = get(&["--json", "config", "unset", "run.scale"]);
	assert_eq!(again["source"], "default");
}

#[test]
fn an_unknown_game_is_a_library_error_for_every_game_command() {
	let rig = rig_with_game();
	for args in [
		&["--json", "config", "list", "--game", "SLUS-99999"][..],
		&[
			"--json",
			"config",
			"get",
			"run.scale",
			"--game",
			"SLUS-99999",
		],
		&[
			"--json",
			"config",
			"set",
			"run.scale",
			"2",
			"--game",
			"SLUS-99999",
		],
		&[
			"--json",
			"config",
			"unset",
			"run.scale",
			"--game",
			"SLUS-99999",
		],
	] {
		let run = rig.cli(args);
		assert_eq!(run.code, 1, "{args:?}: {}", run.stdout);
		assert_eq!(run.json_code().as_deref(), Some("RF-LIB-001"), "{args:?}");
	}
	assert!(!rig.data().join("games").join("SLUS-99999").exists());
}

#[test]
fn an_invalid_value_exits_2_and_leaves_the_file_unchanged() {
	let rig = rig_with_game();
	entry(&rig.cli(&["--json", "config", "set", "audio.latency_ms", "4"]));
	let before = config_file(&rig);
	assert!(before.is_some());
	for args in [
		&["--json", "config", "set", "run.scale", "99"][..],
		&["--json", "config", "set", "audio.latency_ms", "-1"],
		&["--json", "config", "set", "ui.theme", "sepia"],
	] {
		let run = rig.cli(args);
		assert_eq!(run.code, 2, "{args:?}");
		assert_eq!(run.json_code().as_deref(), Some("RF-CFG-002"), "{args:?}");
	}
	assert_eq!(config_file(&rig), before);
	let unknown = rig.cli(&["--json", "config", "unset", "no.such.key"]);
	assert_eq!(unknown.code, 2);
	assert_eq!(unknown.json_code().as_deref(), Some("RF-CFG-001"));
	let global_only = rig.cli(&["--json", "config", "unset", "ui.theme", "--game", GAME]);
	assert_eq!(global_only.code, 2);
	assert_eq!(global_only.json_code().as_deref(), Some("RF-CFG-004"));
}

#[test]
fn a_bad_settings_file_names_itself_and_exits_with_the_config_code() {
	let rig = rig_with_game();
	fs::write(rig.data().join("config.toml"), "this is = = not toml").expect("write");
	let run = rig.cli(&["--json", "config", "list"]);
	assert_eq!(run.json_code().as_deref(), Some("RF-CFG-003"));
	assert_ne!(run.code, 0);
	let text = format!("{}{}", run.stdout, run.stderr);
	assert!(text.contains("config.toml"), "{text}");
	assert!(
		!text.contains(rig.dir.path().to_str().expect("utf-8")),
		"{text}"
	);
}

#[test]
fn a_game_scale_set_reset_cycle_runs_through_the_real_binary() {
	let rig = rig_with_game();
	let run = |args: &[&str]| {
		let mut all = vec!["--json"];
		all.extend_from_slice(args);
		rig.binary(&all)
	};
	let set = run(&["config", "set", "run.scale", "2", "--game", GAME]);
	assert_eq!(set.code, 0, "{}", set.stderr);
	let listed = run(&["config", "list", "--game", GAME]);
	assert_eq!(listed.code, 0, "{}", listed.stderr);
	let scale = listed.last()["data"]
		.as_array()
		.expect("array")
		.iter()
		.find(|r| r["key"] == "run.scale")
		.cloned()
		.expect("row");
	assert_eq!(
		(scale["value"].clone(), scale["source"].clone()),
		(json!(2), json!("game"))
	);
	let unset = run(&["config", "unset", "run.scale", "--game", GAME]);
	assert_eq!(unset.code, 0, "{}", unset.stderr);
	assert_eq!(unset.last()["data"]["source"], "default");
	assert_eq!(unset.last()["data"]["value"], 1);
}
