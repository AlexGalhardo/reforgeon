//! The `patch` command group through the real dispatcher: exit codes of every `RF-PATCH-*`
//! code, the lookup gates, and the privacy of outputs. Fixtures are synthetic text written
//! from test code.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;

#[path = "support/elf.rs"]
mod elf;
#[path = "support/harness.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod harness;
#[path = "support/iso.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod iso;
#[path = "support/normalise.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod normalise;
#[path = "support/privacy.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod privacy;

use harness::{GAME, Rig, Run};

fn rig(offline: bool) -> Rig {
	let rig = Rig::new(offline);
	let image = rig.game_image();
	let add = rig.cli(&["library", "add", &image]);
	assert_eq!(add.code, 0, "{}", add.stderr);
	rig
}

fn patch_file(rig: &Rig, name: &str, bytes: &[u8]) -> String {
	let dir = rig.dir.path().join("user-patches");
	fs::create_dir_all(&dir).expect("dir");
	let path = dir.join(name);
	fs::write(&path, bytes).expect("write");
	path.to_str().expect("utf-8 path").to_owned()
}

fn failed(run: &Run, code: &str, exit: u8) {
	assert_eq!(run.code, exit, "{}{}", run.stdout, run.stderr);
	assert!(
		run.stderr.contains(&format!("[{code}]")),
		"{code} in {}",
		run.stderr
	);
}

fn failed_json(run: &Run, code: &str, exit: u8) {
	assert_eq!(run.code, exit, "{}{}", run.stdout, run.stderr);
	assert_eq!(run.json_code().as_deref(), Some(code), "{}", run.stdout);
}

#[test]
fn a_patch_goes_from_add_to_remove_with_the_documented_exit_codes() {
	let rig = rig(false);
	let file = patch_file(&rig, "synthetic-a.pnach", b"synthetic-line-1\n");
	let add = rig.cli(&["patch", "add", GAME, &file]);
	assert_eq!(add.code, 0, "{}", add.stderr);
	assert!(add.stdout.contains("Stored disabled"));

	let show = rig.cli(&["--json", "patch", "show", GAME, "SYNTHETIC-A.PNACH"]);
	assert_eq!(show.code, 0, "{}", show.stderr);
	assert_eq!(show.last()["data"]["enabled"], false);

	assert_eq!(
		rig.cli(&["patch", "enable", GAME, "synthetic-a.pnach"])
			.code,
		0
	);
	let list = rig.cli(&["--json", "patch", "list", GAME]);
	let data = &list.last()["data"];
	assert_eq!(data["patches"][0]["enabled"], true);
	assert!(data["patch_set_sha256"].is_string());
	assert_eq!(
		rig.cli(&["patch", "disable", GAME, "synthetic-a.pnach"])
			.code,
		0
	);

	let dest = rig.dir.path().join("user-patches").join("copy.pnach");
	let dest = dest.to_str().expect("utf-8 path");
	let export = rig.cli(&["--json", "patch", "export", GAME, "synthetic-a.pnach", dest]);
	assert_eq!(export.code, 0, "{}", export.stderr);
	assert_eq!(export.last()["data"]["bytes"], 17);
	assert_eq!(fs::read(dest).expect("exported"), b"synthetic-line-1\n");

	// A refused confirmation is a parse failure, so it runs through the real binary.
	let no_yes = rig.binary(&["patch", "remove", GAME, "synthetic-a.pnach"]);
	failed(&no_yes, "RF-CFG-004", 2);
	let removed = rig.cli(&[
		"--json",
		"patch",
		"remove",
		GAME,
		"synthetic-a.pnach",
		"--yes",
	]);
	assert_eq!(removed.code, 0, "{}", removed.stderr);
	assert_eq!(removed.last()["data"]["removed"], "synthetic-a.pnach");
	assert_eq!(removed.last()["data"]["game_id"], GAME);
}

#[test]
fn every_patch_error_code_exits_1_in_both_modes() {
	let rig = rig(false);
	let good = patch_file(&rig, "synthetic-a.pnach", b"synthetic-line-1\n");
	assert_eq!(rig.cli(&["patch", "add", GAME, &good]).code, 0);

	// RF-PATCH-001: a bad line names the file and the line.
	let bad = patch_file(&rig, "synthetic-bad.pnach", b"ok\nok\nb\0d\n");
	let rejected = rig.cli(&["patch", "add", GAME, &bad]);
	failed(&rejected, "RF-PATCH-001", 1);
	assert!(rejected.stderr.contains("line 3"), "{}", rejected.stderr);
	failed_json(
		&rig.cli(&["--json", "patch", "add", GAME, &bad]),
		"RF-PATCH-001",
		1,
	);

	// RF-PATCH-002: not stored.
	failed(
		&rig.cli(&["patch", "show", GAME, "synthetic-zzz.pnach"]),
		"RF-PATCH-002",
		1,
	);
	failed_json(
		&rig.cli(&["--json", "patch", "show", GAME, "synthetic-zzz.pnach"]),
		"RF-PATCH-002",
		1,
	);

	// RF-PATCH-003: the name is taken (any case).
	let same = patch_file(&rig, "Synthetic-A.pnach", b"other\n");
	failed(&rig.cli(&["patch", "add", GAME, &same]), "RF-PATCH-003", 1);

	// RF-PATCH-004: no provider (see the lookup test for the gates before it).
	// RF-PATCH-005: the destination exists.
	let dest = rig.dir.path().join("user-patches").join("copy.pnach");
	let dest = dest.to_str().expect("utf-8 path");
	assert_eq!(
		rig.cli(&["patch", "export", GAME, "synthetic-a.pnach", dest])
			.code,
		0
	);
	failed(
		&rig.cli(&["patch", "export", GAME, "synthetic-a.pnach", dest]),
		"RF-PATCH-005",
		1,
	);
	failed_json(
		&rig.cli(&["--json", "patch", "export", GAME, "synthetic-a.pnach", dest]),
		"RF-PATCH-005",
		1,
	);

	// RF-PATCH-006: a changed file cannot be enabled.
	let stored = rig
		.data()
		.join("games")
		.join(GAME)
		.join("patches")
		.join("synthetic-a.pnach");
	fs::write(stored, b"tampered\n").expect("tamper");
	failed(
		&rig.cli(&["patch", "enable", GAME, "synthetic-a.pnach"]),
		"RF-PATCH-006",
		1,
	);
	failed_json(
		&rig.cli(&["--json", "patch", "enable", GAME, "synthetic-a.pnach"]),
		"RF-PATCH-006",
		1,
	);
}

#[test]
fn the_lookup_is_gated_and_stops_at_the_missing_provider() {
	// Offline: exit 50 with the offline wording, even with both switches on.
	let offline = rig(true);
	assert_eq!(
		offline
			.cli(&["config", "set", "network.allow_patch_lookup", "true"])
			.code,
		0
	);
	let run = offline.cli(&["patch", "lookup", GAME, "--yes"]);
	failed(&run, "RF-NET-001", 50);
	assert!(run.stderr.contains("offline"), "{}", run.stderr);
	failed_json(
		&offline.cli(&["--json", "patch", "lookup", GAME, "--yes"]),
		"RF-NET-001",
		50,
	);

	// Online with the defaults, and with the global switch only: still exit 50.
	let rig = rig(false);
	failed(
		&rig.cli(&["patch", "lookup", GAME, "--yes"]),
		"RF-NET-001",
		50,
	);
	assert_eq!(
		rig.cli(&["config", "set", "network.allow_patch_lookup", "true"])
			.code,
		0
	);
	let one = rig.cli(&["patch", "lookup", GAME, "--yes"]);
	failed(&one, "RF-NET-001", 50);
	assert!(one.stderr.contains("this game"), "{}", one.stderr);

	// Both on and no provider in this build: exit 1 with RF-PATCH-004.
	assert_eq!(
		rig.cli(&[
			"config",
			"set",
			"network.allow_patch_lookup",
			"true",
			"--game",
			GAME
		])
		.code,
		0
	);
	failed(
		&rig.cli(&["patch", "lookup", GAME, "--yes"]),
		"RF-PATCH-004",
		1,
	);
	failed_json(
		&rig.cli(&["--json", "patch", "lookup", GAME, "--yes"]),
		"RF-PATCH-004",
		1,
	);
	// Without --yes the gates and the provider check still come first.
	failed(&rig.cli(&["patch", "lookup", GAME]), "RF-PATCH-004", 1);
}

#[test]
fn hostile_text_is_refused_and_never_reaches_the_terminal_raw() {
	let rig = rig(false);
	let file = patch_file(&rig, "synthetic-a.pnach", b"synthetic-line-1\n");
	let run = rig.cli(&[
		"patch",
		"add",
		GAME,
		&file,
		"--description",
		"bad\u{202e}text\u{1b}[31m",
	]);
	failed(&run, "RF-PATCH-001", 1);
	for text in [&run.stdout, &run.stderr] {
		assert!(!text.contains('\u{202e}'));
		assert!(!text.contains('\u{1b}'));
	}
	let list = rig.cli(&["patch", "list", GAME]);
	assert!(list.stdout.starts_with("No patches"), "{}", list.stdout);
}

#[test]
fn no_patch_output_holds_a_host_path_and_errors_hold_no_hash() {
	let rig = rig(false);
	let file = patch_file(&rig, "synthetic-a.pnach", b"synthetic-line-1\n");
	let dest = rig.dir.path().join("user-patches").join("copy.pnach");
	let dest = dest.to_str().expect("utf-8 path").to_owned();
	let bad = patch_file(&rig, "synthetic-bad.pnach", b"b\0d\n");
	let image = rig.dir.path().join("game.iso");
	let image = image.to_str().expect("utf-8 path").to_owned();
	let runs: Vec<(Vec<&str>, Vec<&str>)> = vec![
		(vec!["patch", "add", GAME, &file], vec![&file]),
		(vec!["patch", "add", GAME, &bad], vec![&bad]),
		(vec!["patch", "add", GAME, &file], vec![&file]),
		(vec!["patch", "enable", GAME, "synthetic-a.pnach"], vec![]),
		(vec!["patch", "list", GAME], vec![]),
		(vec!["patch", "show", GAME, "synthetic-a.pnach"], vec![]),
		(
			vec!["patch", "export", GAME, "synthetic-a.pnach", &dest],
			vec![&dest],
		),
		(
			vec!["patch", "export", GAME, "synthetic-a.pnach", &dest],
			vec![&dest],
		),
		(vec!["patch", "lookup", GAME, "--yes"], vec![]),
		(vec!["--json", "patch", "list", GAME], vec![]),
		(
			vec!["--json", "patch", "show", GAME, "synthetic-a.pnach"],
			vec![],
		),
	];
	for (args, typed) in runs {
		let run = rig.cli(&args);
		// The patch hashes are the user's own data and may appear on standard output only.
		let allowed = privacy::hashes(&run.stdout);
		let mut typed = typed;
		typed.push(&image);
		let found = privacy::violation(rig.dir.path(), &typed, &allowed, &run);
		assert_eq!(found, None, "{args:?}");
	}
}
