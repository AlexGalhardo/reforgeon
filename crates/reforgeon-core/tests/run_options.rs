//! The run options reach the built game through the real run path, in the priority the settings
//! give them. The fake player records its arguments and `PS2_SCALE`.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use reforgeon_core::{GameId, GameRef, HasErrorCode, Source, registry};

#[path = "support/bounded.rs"]
mod bounded;
#[path = "support/games.rs"]
#[allow(dead_code, reason = "shared with the scan tests")]
mod games;
#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;

use games::Games;

const A: (&str, &str) = ("SLUS_216.72", "SLUS-21672");
const B: (&str, &str) = ("SLUS_200.01", "SLUS-20001");

/// Runs the game and returns its scale and whether it was asked to fill the screen.
fn run_and_look(g: &Games, id: &GameId) -> (String, bool) {
	g.run(id);
	let starts = player::starts(&g.image(id));
	let last = starts.last().expect("a start");
	let mut fields = last.split('\t');
	let scale = fields.next().expect("scale").to_owned();
	(scale, fields.any(|f| f == "--fullscreen"))
}

#[test]
fn the_default_is_scale_one_in_a_window() {
	let g = Games::new();
	let a = g.add(A.0, A.1);
	g.build(&a);
	assert_eq!(run_and_look(&g, &a), ("1".to_owned(), false));
}

#[test]
fn a_game_value_beats_the_global_one_and_unset_returns_to_it() {
	let g = Games::new();
	let a = g.add(A.0, A.1);
	let b = g.add(B.0, B.1);
	g.build(&a);
	g.build(&b);
	let s = g.core.settings();
	s.set("run.fullscreen", "true", None).expect("global");
	s.set("run.scale", "2", None).expect("global");
	s.set("run.fullscreen", "false", Some(&a)).expect("game");
	s.set("run.scale", "3", Some(&a)).expect("game");
	assert_eq!(run_and_look(&g, &a), ("3".to_owned(), false));
	assert_eq!(run_and_look(&g, &b), ("2".to_owned(), true));
	s.unset("run.fullscreen", Some(&a)).expect("unset");
	s.unset("run.scale", Some(&a)).expect("unset");
	assert_eq!(run_and_look(&g, &a), ("2".to_owned(), true));
}

#[test]
fn a_stored_window_mode_decides_full_screen_and_a_game_value_beats_it() {
	let g = Games::new();
	let a = g.add(A.0, A.1);
	g.build(&a);
	let s = g.core.settings();
	s.set("run.fullscreen", "true", None).expect("set");
	assert!(run_and_look(&g, &a).1, "run.fullscreen alone");
	// D-10: a stored window mode decides, in either direction.
	s.set("video.window_mode", "windowed", None).expect("mode");
	assert!(!run_and_look(&g, &a).1, "windowed beats run.fullscreen");
	s.set("run.fullscreen", "false", None).expect("set");
	s.set("video.window_mode", "fullscreen", None)
		.expect("mode");
	assert!(run_and_look(&g, &a).1, "the mode fullscreen");
	// A game value of the window mode beats the global one.
	s.set("video.window_mode", "borderless", Some(&a))
		.expect("game mode");
	assert!(!run_and_look(&g, &a).1, "a game mode beats the global mode");
	assert_eq!(
		s.get("run.fullscreen", Some(&a)).expect("get").source,
		Source::Game
	);
}

#[test]
fn every_scale_of_the_setting_reaches_the_game_unchanged() {
	// The player stops at 4; the setting allows 8 and the core passes it as it is.
	let g = Games::new();
	let a = g.add(A.0, A.1);
	g.build(&a);
	let s = g.core.settings();
	for scale in 1..=8 {
		s.set("run.scale", &scale.to_string(), None).expect("set");
		assert_eq!(run_and_look(&g, &a).0, scale.to_string());
	}
}

/// Settings files that must be refused, with the error code of each. `mark` stands for private
/// text.
fn bad_settings(mark: &str) -> Vec<(String, &'static str)> {
	let value = "RF-CFG-002";
	let file = "RF-CFG-003";
	let backend = |v: &str| {
		format!(
			"[run]
backend = {v}
"
		)
	};
	let mut cases = vec![
		(backend(&format!("\"dx12 --{mark}\"")), value),
		(backend(&format!("[\"{mark}\"]")), value),
		(backend(&format!("\"{}\"", "x".repeat(1 << 19))), value),
		(backend(&format!("\"{}\"", "x".repeat(1 << 20))), file),
		(
			backend(
				"\"auto\"
backend = \"dx12\"",
			),
			file,
		),
		(
			"[run
backend = "
				.to_owned(),
			file,
		),
		(
			format!(
				"[run]
fullscreen = \"{mark}\"
"
			),
			value,
		),
		(
			format!(
				"[video]
window_mode = \"{mark}\"
"
			),
			value,
		),
		(
			"[run]
fullscreen = 1
"
			.to_owned(),
			value,
		),
	];
	cases.extend(["\"DX12\"", "\"\"", "1"].map(|v| (backend(v), value)));
	cases.extend(["9", "-1", "1.5", "4294967297"].map(|n| {
		(
			format!(
				"[run]
scale = {n}
"
			),
			value,
		)
	}));
	cases
}

/// A stored value is untrusted: whatever it holds, it is one of the fixed choices or the run is
/// refused before a job exists. The errors hold no path and do not repeat the value.
#[test]
fn a_damaged_or_very_large_stored_value_starts_no_job_and_is_not_repeated() {
	let g = Games::new();
	let a = g.add(A.0, A.1);
	g.build(&a);
	let mark = "PRIVATE-MARK";
	let cases = bad_settings(mark);
	let data = g.data().to_string_lossy().into_owned();
	for file in [
		g.core.layout().config_path(),
		g.core.layout().settings_path(&a),
	] {
		let before = std::fs::read(&file).ok();
		for (text, code) in &cases {
			std::fs::write(&file, text).expect("hand-edited file");
			let short: String = text.chars().take(60).collect();
			let sub = g.core.subscribe();
			let Err(err) = g.core.run(&GameRef::Id(a.clone()), None) else {
				panic!("{short}: the run must be refused before a job starts");
			};
			assert_eq!(err.code(), Some(*code), "{short}");
			let shown = format!("{err:?} {err}");
			assert!(!shown.contains(mark), "{short}: {shown}");
			assert!(!shown.contains(&data), "{short}: {shown}");
			assert!(shown.len() < 2000, "{short}: {} bytes", shown.len());
			assert!(player::starts(&g.image(&a)).is_empty(), "{short}");
			assert!(
				sub.recv_timeout(std::time::Duration::from_millis(20))
					.is_none(),
				"{short}: an event was sent"
			);
		}
		match before {
			Some(bytes) => std::fs::write(&file, bytes).expect("restore"),
			None => std::fs::remove_file(&file).expect("restore"),
		}
	}
	// With the files as they were, the same game runs.
	g.run(&a);
}

#[test]
fn scale_and_full_screen_are_applied_and_the_back_end_and_menu_keys_are_not() {
	let marked: Vec<&str> = registry()
		.iter()
		.filter(|k| !k.applied)
		.map(|k| k.name)
		.collect();
	assert!(!marked.contains(&"run.fullscreen"), "{marked:?}");
	assert!(!marked.contains(&"run.scale"), "{marked:?}");
	// The player reads neither the back end nor the 29 keys of the in-game menu.
	assert!(marked.contains(&"run.backend"), "{marked:?}");
	assert_eq!(marked.len(), 30, "{marked:?}");
}

#[test]
fn run_options_return_what_config_get_prints() {
	let g = Games::new();
	let a = g.add(A.0, A.1);
	let s = g.core.settings();
	s.set("run.scale", "5", Some(&a)).expect("scale");
	s.set("run.fullscreen", "true", None).expect("fullscreen");
	let options = g.core.run_options(&a).expect("options");
	assert_eq!(
		serde_json::json!(options.scale),
		s.get("run.scale", Some(&a)).expect("get").value
	);
	assert_eq!(
		serde_json::json!(options.fullscreen),
		s.get("run.fullscreen", Some(&a)).expect("get").value
	);
}
