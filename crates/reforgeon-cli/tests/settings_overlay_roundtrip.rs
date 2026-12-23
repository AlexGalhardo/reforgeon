//! The 29 keys of the in-game menu through the real dispatcher: set, get, list with sources,
//! unset, and the errors with their exit codes (EPIC-021, TASK-381).

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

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

/// One key: a valid text and its value, whether a game may hold its own, and texts the key
/// refuses. Order matters where a rule ties two keys (the floor comes before the limit and
/// before dynamic resolution).
struct Case {
	key: &'static str,
	text: &'static str,
	value: Value,
	per_game: bool,
	bad: &'static [&'static str],
}

fn cases() -> Vec<Case> {
	let c = |key, text, value, per_game, bad| Case {
		key,
		text,
		value,
		per_game,
		bad,
	};
	vec![
		c("overlay.enabled", "false", json!(false), true, &["yes"]),
		c("overlay.hotkey", "F2", json!("F2"), false, &["F13", "f2"]),
		c(
			"overlay.gamepad_chord",
			"l1+r1",
			json!("l1+r1"),
			false,
			&["l1+l1", "a+b"],
		),
		c("overlay.pause_on_open", "false", json!(false), true, &["1"]),
		c("overlay.hud", "compact", json!("compact"), true, &["on"]),
		c(
			"overlay.hud_position",
			"bottom-right",
			json!("bottom-right"),
			false,
			&["middle"],
		),
		c("overlay.scale", "150", json!(150), false, &["49", "301"]),
		c("overlay.opacity", "55", json!(55), false, &["29", "101"]),
		c("overlay.reduced_motion", "true", json!(true), false, &["x"]),
		c("overlay.high_contrast", "true", json!(true), false, &["x"]),
		c(
			"video.window_mode",
			"borderless",
			json!("borderless"),
			true,
			&["maximised"],
		),
		c(
			"video.resolution",
			"1920x1080",
			json!("1920x1080"),
			true,
			&["1920X1080", "639x480"],
		),
		c("video.aspect", "16:9", json!("16:9"), true, &["21:9"]),
		c("video.vsync", "false", json!(false), true, &["off"]),
		c("video.fps_floor", "30", json!(30), true, &["14", "121"]),
		c("video.fps_limit", "90", json!(90), true, &["19", "361"]),
		c(
			"video.dynamic_resolution",
			"true",
			json!(true),
			true,
			&["maybe"],
		),
		c(
			"video.frame_pacing",
			"late",
			json!("late"),
			true,
			&["never"],
		),
		c("video.min_scale", "70", json!(70), true, &["49", "101"]),
		c("video.upscale", "fsr1", json!("fsr1"), true, &["dlss"]),
		c("video.sharpness", "80", json!(80), true, &["101", "-1"]),
		c(
			"video.texture_filter",
			"bilinear",
			json!("bilinear"),
			true,
			&["trilinear"],
		),
		c("video.anisotropy", "8", json!("8"), true, &["3", "32"]),
		c("video.msaa", "4", json!("4"), true, &["16", "1"]),
		c("video.fxaa", "true", json!(true), true, &["x"]),
		c("audio.volume", "40", json!(40), true, &["101", "loud"]),
		c(
			"audio.mute_when_unfocused",
			"false",
			json!(false),
			false,
			&["x"],
		),
		c("audio.latency_ms", "120", json!(120), true, &["501"]),
		c(
			"audio.output_device",
			"Speakers",
			json!("Speakers"),
			false,
			&[],
		),
	]
}

fn rig_with_game() -> Rig {
	let rig = Rig::new(false);
	let image = rig.game_image();
	let add = rig.cli(&["library", "add", &image]);
	assert_eq!(add.code, 0, "{}", add.stderr);
	rig
}

fn data(run: &Run) -> Value {
	assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
	run.last()["data"].clone()
}

fn pair(run: &Run) -> (Value, String) {
	let d = data(run);
	(
		d["value"].clone(),
		d["source"].as_str().expect("source").to_owned(),
	)
}

#[test]
fn every_key_sets_gets_lists_and_unsets_with_its_source() {
	let rig = rig_with_game();
	let default_of = |key: &str| {
		let r = rig.cli(&["--json", "config", "get", key]);
		data(&r)["value"].clone()
	};
	for case in cases() {
		let Case {
			key,
			text,
			ref value,
			per_game,
			..
		} = case;
		let default = default_of(key);
		if key == "video.dynamic_resolution" {
			// The key needs a non-zero floor, which the case before it has already reset.
			assert_eq!(rig.cli(&["config", "set", "video.fps_floor", "30"]).code, 0);
		}
		let set = rig.cli(&["--json", "config", "set", key, text]);
		assert_eq!(pair(&set), (value.clone(), "global".to_owned()), "{key}");
		let get = rig.cli(&["--json", "config", "get", key, "--game", GAME]);
		assert_eq!(pair(&get), (value.clone(), "global".to_owned()), "{key}");
		if per_game {
			let other = rig.cli(&["--json", "config", "set", key, text, "--game", GAME]);
			assert_eq!(pair(&other), (value.clone(), "game".to_owned()), "{key}");
			let back = rig.cli(&["--json", "config", "unset", key, "--game", GAME]);
			assert_eq!(pair(&back), (value.clone(), "global".to_owned()), "{key}");
		} else {
			let refused = rig.cli(&["--json", "config", "set", key, text, "--game", GAME]);
			assert_eq!(refused.code, 2, "{key}: {}", refused.stdout);
			assert_eq!(refused.json_code().as_deref(), Some("RF-CFG-004"), "{key}");
			let unset = rig.cli(&["--json", "config", "unset", key, "--game", GAME]);
			assert_eq!(unset.json_code().as_deref(), Some("RF-CFG-004"), "{key}");
		}
		let reset = rig.cli(&["--json", "config", "unset", key]);
		assert_eq!(pair(&reset), (default, "default".to_owned()), "{key}");
		if key == "video.dynamic_resolution" {
			assert_eq!(rig.cli(&["config", "unset", "video.fps_floor"]).code, 0);
		}
	}
	assert!(
		!rig.data()
			.join("games")
			.join(GAME)
			.join("settings.toml")
			.exists()
			|| std::fs::read_to_string(rig.data().join("games").join(GAME).join("settings.toml"))
				.expect("file")
				.trim()
				.is_empty(),
		"a global-only key reached the game's file"
	);
}

#[test]
fn invalid_values_are_rejected_with_exit_2_and_leave_the_files_alone() {
	let rig = rig_with_game();
	let set = rig.cli(&["--json", "config", "set", "video.fps_floor", "30"]);
	assert_eq!(set.code, 0);
	let before = std::fs::read(rig.data().join("config.toml")).expect("config");
	for case in cases() {
		for bad in case.bad {
			let run = rig.cli(&["--json", "config", "set", case.key, bad]);
			assert_eq!(run.code, 2, "{} = {bad}: {}", case.key, run.stdout);
			assert_eq!(
				run.json_code().as_deref(),
				Some("RF-CFG-002"),
				"{} = {bad}",
				case.key
			);
		}
	}
	assert_eq!(
		std::fs::read(rig.data().join("config.toml")).expect("config"),
		before
	);
	for key in ["overlay.nope", "video.", "audio.master", "overlay.scale.x"] {
		let run = rig.cli(&["--json", "config", "set", key, "1"]);
		assert_eq!(run.code, 2, "{key}");
		assert_eq!(run.json_code().as_deref(), Some("RF-CFG-001"), "{key}");
	}
}

#[test]
fn the_cross_key_rules_exit_2() {
	let rig = rig_with_game();
	let run = |args: &[&str]| {
		let mut all = vec!["--json", "config"];
		all.extend_from_slice(args);
		rig.cli(&all)
	};
	let refused = run(&["set", "video.dynamic_resolution", "true"]);
	assert_eq!(refused.code, 2);
	assert_eq!(refused.json_code().as_deref(), Some("RF-CFG-002"));
	assert_eq!(run(&["set", "video.fps_limit", "60"]).code, 0);
	let refused = run(&["set", "video.fps_floor", "90"]);
	assert_eq!(refused.code, 2);
	assert_eq!(run(&["set", "video.fps_floor", "45"]).code, 0);
	assert_eq!(run(&["set", "video.dynamic_resolution", "true"]).code, 0);
}

#[test]
fn list_groups_the_menu_keys_in_registry_order_and_shows_each_source() {
	let rig = rig_with_game();
	assert_eq!(
		rig.cli(&[
			"--json",
			"config",
			"set",
			"audio.volume",
			"10",
			"--game",
			GAME
		])
		.code,
		0
	);
	assert_eq!(
		rig.cli(&["--json", "config", "set", "overlay.scale", "200"])
			.code,
		0
	);
	let listed = rig.cli(&["--json", "config", "list", "--game", GAME]);
	let rows = data(&listed);
	let rows = rows.as_array().expect("rows");
	assert_eq!(rows.len(), 39);
	let keys: Vec<&str> = rows
		.iter()
		.map(|r| r["key"].as_str().expect("key"))
		.collect();
	let prefix = |k: &str| k.split('.').next().expect("prefix").to_owned();
	let mut groups: Vec<String> = keys.iter().map(|k| prefix(k)).collect();
	groups.dedup();
	assert_eq!(
		groups,
		[
			"paths", "network", "run", "ui", "saves", "overlay", "video", "audio"
		],
		"each group is one contiguous block"
	);
	let row = |key: &str| rows.iter().find(|r| r["key"] == key).expect("row").clone();
	assert_eq!(row("audio.volume")["source"], "game");
	assert_eq!(row("audio.volume")["value"], 10);
	assert_eq!(row("overlay.scale")["source"], "global");
	assert_eq!(row("video.vsync")["source"], "default");
	// The human table shows the same keys under the same headers.
	let human = rig.cli(&["config", "list", "--game", GAME]);
	assert_eq!(human.code, 0, "{}", human.stderr);
	for key in keys
		.iter()
		.filter(|k| k.starts_with("overlay.") || k.starts_with("video."))
	{
		assert!(human.stdout.contains(key), "{key} missing from the table");
	}
}

#[test]
fn a_window_mode_decides_run_fullscreen_and_list_says_where_it_came_from() {
	let rig = rig_with_game();
	let get = |key: &str| pair(&rig.cli(&["--json", "config", "get", key, "--game", GAME]));
	assert_eq!(
		rig.cli(&["config", "set", "run.fullscreen", "true"]).code,
		0
	);
	assert_eq!(get("run.fullscreen"), (json!(true), "global".to_owned()));
	assert_eq!(
		rig.cli(&[
			"config",
			"set",
			"video.window_mode",
			"borderless",
			"--game",
			GAME
		])
		.code,
		0
	);
	assert_eq!(get("run.fullscreen"), (json!(false), "game".to_owned()));
}
