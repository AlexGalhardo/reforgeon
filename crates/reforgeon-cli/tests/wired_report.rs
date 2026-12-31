//! `report` through the dispatcher and a `CoreBackend` over a built game.

#[path = "support/elf.rs"]
mod elf;
#[path = "support/harness.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod harness;
#[path = "support/iso.rs"]
#[allow(dead_code, reason = "shared with the other wired tests")]
mod iso;

use harness::{GAME, Rig};
use serde_json::Value;

fn rig_with_game() -> Rig {
	let rig = Rig::new(false);
	let image = rig.game_image();
	assert_eq!(rig.cli(&["library", "add", &image]).code, 0);
	rig
}

#[test]
fn report_writes_the_files_and_finishes_with_the_summary() {
	let rig = rig_with_game();
	assert_eq!(rig.cli(&["build", GAME]).code, 0);
	let out = rig.cli(&["--json", "report", GAME]);
	assert_eq!(out.code, 0, "{}", out.stderr);
	let last = out.last();
	assert_eq!(last["event"], "job.finished");
	let result = &last["result"];
	assert!(result["level"].as_str().is_some(), "{last}");
	let json_path = result["paths"]["json"].as_str().expect("json path");
	assert!(rig.data().join(json_path).is_file(), "{json_path}");
	let human = rig.cli(&["report", GAME]);
	assert_eq!(human.code, 0, "{}", human.stderr);
	assert!(
		!human.stderr.contains("not implemented"),
		"{}",
		human.stderr
	);
}

#[test]
fn report_without_a_build_exits_22_and_an_unknown_game_exits_1() {
	let rig = rig_with_game();
	let none = rig.cli(&["--json", "report", GAME]);
	assert_eq!(none.code, 22, "{}", none.stdout);
	assert_eq!(
		serde_json::from_str::<Value>(none.stdout.lines().next().expect("doc")).expect("JSON")["error"]
			["code"],
		"RF-LIB-004"
	);
	let unknown = rig.cli(&["--json", "report", "SLUS-99999"]);
	assert_eq!(unknown.code, 1);
	assert!(unknown.stdout.contains("RF-LIB-001"), "{}", unknown.stdout);
}
