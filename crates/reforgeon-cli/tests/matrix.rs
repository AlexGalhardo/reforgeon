//! The exit-code matrix of SDD-000 section 6.3 and the build slice of the roadmap release gate,
//! end to end.
//!
//! Every case says whether it spawns the real binary (`binary`) or runs the dispatcher in process
//! (`in process`); the built game is a copy of the fake player of the tests.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

#[path = "support/elf.rs"]
mod elf;
#[path = "support/harness.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod harness;
#[path = "support/held_lock.rs"]
mod held_lock;
#[path = "support/iso.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod iso;
#[path = "support/normalise.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod normalise;
#[path = "support/privacy.rs"]
mod privacy;

use harness::{GAME, Rig, Run};

/// Where a case ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
	Binary,
	InProcess,
}

/// The two runs of one case, human and JSON.
fn both(rig: &Rig, via: Via, args: &[&str]) -> (Run, Run) {
	let mut json_args = vec!["--json"];
	json_args.extend_from_slice(args);
	match via {
		Via::Binary => (rig.binary(args), rig.binary(&json_args)),
		Via::InProcess => (rig.cli(args), rig.cli(&json_args)),
	}
}

/// The `(code, exit)` rows of SDD-000 section 8.1, read the way the core's own registry test
/// reads them.
fn sdd_registry() -> Vec<(String, String)> {
	let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../docs/sdds/000-shared-definitions.md");
	let text = std::fs::read_to_string(path).expect("SDD-000");
	let start = text.find("### 8.1 Initial registry").expect("section 8.1");
	let end = text[start..]
		.find("### 8.2")
		.map(|i| start + i)
		.expect("section 8.2");
	text[start..end]
		.lines()
		.filter(|l| l.starts_with("| `RF-"))
		.map(|l| {
			let cells: Vec<&str> = l.split('|').map(str::trim).collect();
			let code = cells[1].trim_matches('`').to_owned();
			let exit = cells[cells.len() - 2].to_owned();
			(code, exit)
		})
		.collect()
}

/// Asserts that SDD-000 section 8.1 lists `rf` with the exit `code` it produced.
fn assert_in_registry(rf: &str, code: u8) {
	let registry = sdd_registry();
	assert!(registry.len() >= 42, "section 8.1 was not parsed");
	assert!(
		registry
			.iter()
			.any(|(c, exits)| c == rf && exits.split_whitespace().any(|e| e == code.to_string())),
		"{rf} with exit {code} is not in SDD-000 section 8.1"
	);
}

/// The paths of `args` that live under the rig's temporary directory: what the user typed.
fn typed<'a>(rig: &Rig, args: &[&'a str]) -> Vec<&'a str> {
	args.iter()
		.copied()
		.filter(|a| std::path::Path::new(a).starts_with(rig.dir.path()))
		.collect()
}

/// Asserts the privacy scan finds nothing in either output of a case.
fn assert_private(rig: &Rig, args: &[&str], runs: [&Run; 2]) {
	let typed = typed(rig, args);
	for run in runs {
		assert_eq!(
			privacy::violation(rig.dir.path(), &typed, &[], run),
			None,
			"{args:?}"
		);
	}
}

/// Asserts the exit code in both modes and, when `rf` is given, the registry code in the text
/// on standard error and in the JSON output, its row in SDD-000 section 8.1, and the privacy of
/// both outputs.
fn check(rig: &Rig, args: &[&str], human: &Run, json: &Run, code: u8, rf: Option<&str>) {
	assert_eq!(human.code, code, "human {args:?}: {}", human.stderr);
	assert_eq!(json.code, code, "json {args:?}: {}", json.stdout);
	assert_private(rig, args, [human, json]);
	if let Some(rf) = rf {
		assert!(
			human.stderr.contains(rf),
			"human {args:?} lacks {rf}: {}",
			human.stderr
		);
		assert_eq!(json.json_code().as_deref(), Some(rf), "json {args:?}");
		assert_in_registry(rf, code);
	}
}

fn expect(rig: &Rig, via: Via, args: &[&str], code: u8, rf: Option<&str>) {
	let (human, json) = both(rig, via, args);
	check(rig, args, &human, &json, code, rf);
}

#[test]
fn exit_0_success_binary() {
	let rig = Rig::new(false);
	expect(&rig, Via::Binary, &["library", "list"], 0, None);
	expect(&rig, Via::Binary, &["doctor"], 0, None);
}

#[test]
fn exit_1_unknown_game_binary() {
	let rig = Rig::new(false);
	expect(&rig, Via::Binary, &["report", GAME], 1, Some("RF-LIB-001"));
}

#[test]
fn exit_2_usage_binary() {
	let rig = Rig::new(false);
	expect(
		&rig,
		Via::Binary,
		&["library", "show", "not-an-id"],
		2,
		Some("RF-CFG-004"),
	);
	expect(
		&rig,
		Via::Binary,
		&["config", "get", "no.such.key"],
		2,
		Some("RF-CFG-001"),
	);
}

#[test]
fn exit_10_11_12_unreadable_images_binary() {
	let rig = Rig::new(false);
	let missing = rig.dir.path().join("missing.iso");
	let missing = missing.to_str().expect("utf-8 path");
	expect(
		&rig,
		Via::Binary,
		&["identify", missing],
		10,
		Some("RF-DISC-001"),
	);
	let raw = rig.image("raw.bin", &iso::raw_dump());
	expect(
		&rig,
		Via::Binary,
		&["identify", &raw],
		11,
		Some("RF-DISC-002"),
	);
	let no_cnf = rig.image("plain.iso", &iso::iso("SLUS_216.72", &[7; 64], false));
	expect(
		&rig,
		Via::Binary,
		&["identify", &no_cnf],
		12,
		Some("RF-DISC-003"),
	);
}

#[test]
fn exit_20_missing_player_binary_and_in_process() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	assert_eq!(rig.cli(&["library", "add", &image]).code, 0);
	let missing = rig.dir.path().join("no-player");
	let missing = missing.to_str().expect("utf-8 path");
	for via in [Via::Binary, Via::InProcess] {
		expect(
			&rig,
			via,
			&["build", GAME, "--player", missing],
			20,
			Some("RF-ENGINE-010"),
		);
	}
}

/// Without `--player` the player is the one in the folder of the running `reforgeon`.
#[test]
fn the_player_next_to_the_command_line_is_the_one_copied() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	assert_eq!(rig.cli(&["library", "add", &image]).code, 0);
	let folder = tempfile::tempdir().expect("temp dir");
	let place = |from: &std::path::Path, name: &str| {
		let to = folder
			.path()
			.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
		// A link needs no write handle on the program that is about to run.
		if std::fs::hard_link(from, &to).is_err() {
			std::fs::copy(from, &to).expect("copy a program");
		}
		to
	};
	let cli = place(
		std::path::Path::new(env!("CARGO_BIN_EXE_reforgeon")),
		"reforgeon",
	);
	let build = || harness::spawn_program(&cli, &["--json", "build", GAME], Some(&rig.data()), &[]);

	let without = build();
	assert_eq!(without.code, 20, "{}{}", without.stdout, without.stderr);
	assert_eq!(without.json_code().as_deref(), Some("RF-ENGINE-010"));

	place(&harness::fake_player(), "reforgeon-player");
	let with = build();
	assert_eq!(with.code, 0, "{}{}", with.stdout, with.stderr);
	assert_eq!(with.last()["result"]["outcome"], "succeeded");
}

#[test]
fn exit_21_failed_build_in_process() {
	let rig = Rig::new(false);
	// A disc whose boot file is not an executable.
	let image = rig.image("game.iso", &iso::game_iso());
	assert_eq!(rig.cli(&["library", "add", &image]).code, 0);
	expect(
		&rig,
		Via::InProcess,
		&["build", GAME],
		21,
		Some("RF-ENGINE-004"),
	);
}

#[test]
fn exit_22_failed_run_in_process_and_run_without_build_binary() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	assert_eq!(rig.binary(&["library", "add", &image]).code, 0);
	expect(&rig, Via::Binary, &["run", GAME], 22, Some("RF-LIB-004"));

	assert_eq!(rig.cli(&["build", GAME]).code, 0);
	rig.script_game("exit 1");
	expect(
		&rig,
		Via::InProcess,
		&["run", GAME],
		22,
		Some("RF-ENGINE-006"),
	);
}

#[test]
fn exit_30_unusable_data_directory_binary() {
	// The data directory would have to be created below a regular file.
	let rig = Rig::new(false);
	let blocker = rig.image("blocker", b"a file, not a directory");
	let below = std::path::Path::new(&blocker).join("data");
	let below = below.to_str().expect("utf-8 path");
	let human_args = ["--data-dir", below, "doctor"];
	let json_args = ["--data-dir", below, "--json", "doctor"];
	let human = harness::spawn(&human_args, None, &[]);
	let json = harness::spawn(&json_args, None, &[]);
	check(&rig, &human_args, &human, &json, 30, Some("RF-IO-006"));
}

#[test]
fn exit_1_doctor_on_a_read_only_data_directory_reports_instead_of_aborting() {
	// SDD-050 section 6.9: the doctor must report data-dir-writable as failed (exit 1), not abort
	// with RF-IO-006. A directory named like the write probe makes the probe fail on every host.
	let rig = Rig::new(false);
	let data = tempfile::tempdir().expect("tempdir");
	assert_eq!(harness::spawn(&["doctor"], Some(data.path()), &[]).code, 0);
	std::fs::create_dir(data.path().join(".reforgeon-write-probe")).expect("block the probe");
	for json in [false, true] {
		let args: &[&str] = if json {
			&["--json", "doctor"]
		} else {
			&["doctor"]
		};
		let run = harness::spawn(args, Some(data.path()), &[]);
		assert_eq!(run.code, 1, "{args:?}: {}{}", run.stdout, run.stderr);
		assert_private(&rig, args, [&run, &run]);
		if json {
			let doc = &run.lines()[0];
			assert_eq!(doc["data"]["checks"][0]["id"], "data-dir-writable");
			assert_eq!(doc["data"]["checks"][0]["status"], "fail");
		} else {
			assert!(run.stdout.starts_with("fail  RF-IO-006"), "{}", run.stdout);
			assert!(run.stdout.contains("1 failure"), "{}", run.stdout);
		}
	}
	// Other commands still need a writable directory.
	let run = harness::spawn(&["library", "list"], Some(data.path()), &[]);
	assert_eq!(run.code, 30, "{}{}", run.stdout, run.stderr);
}

#[test]
fn exit_40_cancelled_through_the_marker_in_process() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	assert_eq!(rig.cli(&["library", "add", &image]).code, 0);
	assert_eq!(rig.cli(&["build", GAME]).code, 0);
	rig.script_game("hang");
	// SDD-000 section 8.2 rule 4: a cancellation has no code, so no output may carry one.
	for json in [true, false] {
		let args: &[&str] = if json {
			&["--json", "run", GAME]
		} else {
			&["run", GAME]
		};
		let run = rig.cli_cancelled(args);
		assert_eq!(run.code, 40, "{}{}", run.stdout, run.stderr);
		assert_private(&rig, args, [&run, &run]);
		if json {
			let last = run.last();
			assert_eq!(last["event"], "job.finished");
			assert_eq!(last["state"], "cancelled");
			assert_eq!(run.json_code(), None, "{}", run.stdout);
			assert!(last["error"].is_null(), "{last}");
			assert!(!run.stdout.contains("RF-"), "{}", run.stdout);
		} else {
			assert!(!run.stderr.contains("RF-"), "{}", run.stderr);
		}
	}
}

#[test]
fn exit_50_offline_patch_lookup_in_process() {
	let rig = Rig::new(true);
	let image = rig.game_image();
	assert_eq!(rig.cli(&["library", "add", &image]).code, 0);
	expect(
		&rig,
		Via::InProcess,
		&["patch", "lookup", GAME, "--yes"],
		50,
		Some("RF-NET-001"),
	);
}

/// The roadmap release gate, in process: identify, library add, analyze, build, run and report,
/// each in JSON mode with a terminal event and exit 0.
#[test]
fn the_slice_from_disc_to_report_runs_end_to_end_in_process() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	let step = |args: &[&str]| {
		let run = rig.cli(args);
		assert_eq!(run.code, 0, "{args:?}: {}{}", run.stdout, run.stderr);
		let events = run.lines();
		assert_eq!(
			events
				.iter()
				.filter(|e| e["event"] == "job.started")
				.count(),
			1,
			"{args:?}"
		);
		let last = events.last().expect("events").clone();
		assert_eq!(last["event"], "job.finished", "{args:?}");
		assert_eq!(last["state"], "succeeded", "{args:?}");
		last["result"].clone()
	};

	let identity = step(&["--json", "identify", &image]);
	assert_eq!(identity["game_id"], GAME);
	let added = step(&["--json", "library", "add", &image]);
	assert_eq!(added["outcome"], "added");

	let analysis = step(&["--json", "analyze", GAME]);
	assert_eq!(analysis["evidence"]["level"], "C2");
	assert_eq!(analysis["evidence"]["satisfied"], true);

	let build = step(&["--json", "build", GAME]);
	assert_eq!(build["outcome"], "succeeded");
	assert_eq!(build["fallback_kind"], "interpreter");
	let ran = step(&["--json", "run", GAME]);
	assert_eq!(ran["exit_code"], 0);

	let report = step(&["--json", "report", GAME]);
	assert_eq!(report["level"], "C3");
	assert_eq!(report["first_failing"]["level"], "C4");
	for key in ["json", "markdown"] {
		let path = rig
			.data()
			.join(report["paths"][key].as_str().expect("path"));
		assert!(path.is_file(), "{key} report is missing");
	}
}

/// The same slice with the real binary: it builds with a player named on the command line and
/// runs what it built.
#[test]
fn the_slice_runs_with_the_real_binary() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	let player = harness::fake_player();
	let player = player.to_str().expect("utf-8 path");
	for args in [
		vec!["--json", "identify", &image],
		vec!["--json", "library", "add", &image],
		vec!["--json", "analyze", GAME],
		vec!["--json", "build", GAME, "--player", player],
		vec!["--json", "run", GAME],
	] {
		let run = rig.binary(&args);
		assert_eq!(run.code, 0, "{args:?}: {}{}", run.stdout, run.stderr);
		let last = run.last();
		assert_eq!(last["event"], "job.finished", "{args:?}");
		assert_eq!(last["state"], "succeeded", "{args:?}");
	}
}

/// The privacy scan itself must be able to fail: a planted host path and a planted foreign
/// hash are both found, and the user's own typed path is tolerated.
#[test]
fn the_privacy_scan_fails_on_a_planted_host_path_and_a_planted_foreign_hash() {
	let rig = Rig::new(false);
	let run = |stdout: String| Run {
		code: 1,
		stdout,
		stderr: String::new(),
	};
	let host = rig.dir.path();
	let secret = host.join("secret").to_string_lossy().into_owned();
	let foreign = "0123456789abcdef".repeat(4);

	let clean = run("{\"event\":\"job.failed\"}\n".to_owned());
	assert_eq!(privacy::violation(host, &[], &[], &clean), None);
	let path = run(format!("failed to read {secret}\n"));
	assert_eq!(
		privacy::violation(host, &[], &[], &path).as_deref(),
		Some("holds the host path")
	);
	let hash = run(format!("{{\"sha256\":\"{foreign}\"}}\n"));
	assert_eq!(
		privacy::violation(host, &[], &[], &hash),
		Some(format!("holds the hash {foreign}"))
	);
	assert_eq!(
		privacy::violation(host, &[], std::slice::from_ref(&foreign), &hash),
		None
	);
	// The path the user typed may be repeated; any other path below the host may not.
	let typed = host.join("typed.iso").to_string_lossy().into_owned();
	let echoed = run(format!("cannot open {typed}\n"));
	assert_eq!(privacy::violation(host, &[&typed], &[], &echoed), None);
	let other = run(format!("cannot open {typed} and {secret}\n"));
	assert!(privacy::violation(host, &[&typed], &[], &other).is_some());

	// `RF-DISC-003` may name the file it misses, with its exact message and nothing more.
	let message = "SYSTEM.CNF not found in the root directory";
	let own = run(format!(
		"error: {message} [RF-DISC-003]
"
	));
	assert_eq!(privacy::violation(host, &[], &[], &own), None);
	let leak = run(format!(
		"error: {message} [RF-DISC-003]
read SYSTEM.CNF of the disc
"
	));
	assert_eq!(
		privacy::violation(host, &[], &[], &leak).as_deref(),
		Some("names a file of the disc")
	);
}

/// The saves commands and their codes, with the real binary: every `RF-SAVE-*` code, the new
/// `RF-IO-007`, and the codes saves reuse (`RF-LIB-006`, `RF-IO-004`, `RF-CFG-004`), each with
/// the exit code of SDD-000 section 6.3 and its row in section 8.1.
#[test]
fn exit_codes_of_the_saves_commands_binary() {
	let rig = Rig::new(false);
	let image = rig.game_image();
	assert_eq!(rig.binary(&["library", "add", &image]).code, 0);
	let saves = rig.data().join("games").join(GAME).join("saves");
	std::fs::create_dir_all(&saves).expect("saves dir");
	std::fs::write(saves.join("card.ps2"), [7_u8; 64]).expect("card");

	// Exit 1: RF-SAVE-001 (unknown backup, unknown name).
	expect(
		&rig,
		Via::Binary,
		&["saves", "restore", GAME, "20200101T000000Z", "--yes"],
		1,
		Some("RF-SAVE-001"),
	);
	expect(
		&rig,
		Via::Binary,
		&["saves", "delete", GAME, "missing.bin", "--yes"],
		1,
		Some("RF-SAVE-001"),
	);

	// Exit 1: RF-SAVE-002 (the destination exists).
	let existing = rig.image("existing.bin", b"mine");
	expect(
		&rig,
		Via::Binary,
		&["saves", "export", GAME, "card.ps2", &existing],
		1,
		Some("RF-SAVE-002"),
	);

	// Exit 1: RF-SAVE-003 (a backup that no longer matches its manifest).
	let backup = rig.binary(&["--json", "saves", "backup", GAME]);
	assert_eq!(backup.code, 0, "{}", backup.stderr);
	let id = backup.last()["data"]["backup_id"]
		.as_str()
		.expect("id")
		.to_owned();
	std::fs::write(saves.join("backups").join(&id).join("card.ps2"), [8_u8; 64]).expect("tamper");
	expect(
		&rig,
		Via::Binary,
		&["saves", "restore", GAME, &id, "--yes"],
		1,
		Some("RF-SAVE-003"),
	);

	// Exit 30: RF-IO-007 (an empty source), RF-IO-004 (a destination inside the data directory).
	let empty = rig.image("empty.bin", b"");
	expect(
		&rig,
		Via::Binary,
		&["saves", "import", GAME, &empty],
		30,
		Some("RF-IO-007"),
	);
	let inside = rig.data().join("inside.ps2");
	let inside = inside.to_str().expect("utf-8 path");
	expect(
		&rig,
		Via::Binary,
		&["saves", "export", GAME, "card.ps2", inside],
		30,
		Some("RF-IO-004"),
	);

	// Exit 2: a restore or delete without --yes.
	expect(
		&rig,
		Via::Binary,
		&["saves", "restore", GAME, &id],
		2,
		Some("RF-CFG-004"),
	);
	expect(
		&rig,
		Via::Binary,
		&["saves", "delete", GAME, "card.ps2"],
		2,
		Some("RF-CFG-004"),
	);

	// Exit 1: RF-LIB-006 while the game lock is held.
	let held = held_lock::Held::new(&rig);
	expect(
		&rig,
		Via::Binary,
		&["saves", "backup", GAME],
		1,
		Some("RF-LIB-006"),
	);
	expect(
		&rig,
		Via::Binary,
		&["library", "remove", GAME, "--everything", "--yes"],
		1,
		Some("RF-LIB-006"),
	);
	drop(held);

	// An unknown game is RF-LIB-001 for every saves command.
	for sub in ["list", "backup"] {
		expect(
			&rig,
			Via::Binary,
			&["saves", sub, "SLES-00001"],
			1,
			Some("RF-LIB-001"),
		);
	}
}
