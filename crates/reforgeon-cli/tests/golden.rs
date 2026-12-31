//! Golden outputs of every command in human and JSON modes, and the privacy scan of those
//! outputs.
//!
//! The scenario runs in process, and its build copies the fake player of the tests; `--help` and
//! `--version` are goldens of the real binary. Timestamps, job and build ids, durations, process
//! ids, the player's hash and name and the temporary directory are normalised before comparing.
//! `REFORGEON_BLESS_GOLDEN=1` rewrites the files and then fails the test on purpose; it is
//! refused when `CI` is set.

#![expect(
	clippy::expect_used,
	clippy::panic,
	reason = "test helpers fail loudly by design"
)]

#[path = "support/elf.rs"]
mod elf;
#[path = "support/harness.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod harness;
#[path = "support/iso.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod iso;
#[path = "support/normalise.rs"]
mod normalise;
#[path = "support/privacy.rs"]
mod privacy;

use std::fs;
use std::path::PathBuf;

use harness::{GAME, Rig, Run};

/// One step of the scenario: a name for the golden file and the arguments after the mode flag.
const STEPS: &[(&str, &[&str])] = &[
	("identify", &["identify", "@image"]),
	("library-add", &["library", "add", "@image"]),
	("library-list", &["library", "list"]),
	("library-show", &["library", "show", GAME]),
	("analyze", &["analyze", GAME]),
	("config-set", &["config", "set", "run.scale", "2"]),
	("config-get", &["config", "get", "run.scale"]),
	("config-list", &["config", "list"]),
	("build", &["build", GAME]),
	("run", &["run", GAME]),
	("report", &["report", GAME]),
	("doctor", &["doctor"]),
	("config-unset", &["config", "unset", "run.scale"]),
	("library-remove", &["library", "remove", GAME, "--yes"]),
	("!forget-starts", &[]),
	(
		"config-set-library-dirs",
		&["config", "set", "paths.library_dirs", "@dir"],
	),
	("library-scan", &["library", "scan"]),
];

/// Patch steps run while the game is still in the library; they need synthetic files that the
/// scenario writes (`@patch`) and a destination (`@export`).
const PATCH_STEPS: &[(&str, &[&str])] = &[
	(
		"patch-add",
		&[
			"patch",
			"add",
			GAME,
			"@patch",
			"--description",
			"synthetic description",
		],
	),
	(
		"patch-enable",
		&["patch", "enable", GAME, "synthetic-a.pnach"],
	),
	("patch-list", &["patch", "list", GAME]),
	(
		"patch-export",
		&["patch", "export", GAME, "synthetic-a.pnach", "@export"],
	),
];

/// Saves steps run after the patch steps, while the game is still in the library. A name that
/// starts with `!` is not a command but an action on the data directory: `!card-N` writes the
/// synthetic card number N, `!pause` waits until the next second so that two backups never share
/// one (their identifiers then carry no suffix, and the aligned table is the same on every run).
/// `@backup` is the oldest backup of the game, `@backup-name` the same as `backups/<id>`.
const SAVES_STEPS: &[(&str, &[&str])] = &[
	("!card-1", &[]),
	("saves-list-card", &["saves", "list", GAME]),
	("saves-backup", &["saves", "backup", GAME]),
	("!card-2", &[]),
	(
		"saves-export",
		&["saves", "export", GAME, "card.ps2", "@export-card"],
	),
	("!pause", &[]),
	("saves-import", &["saves", "import", GAME, "@export-card"]),
	("saves-list", &["saves", "list", GAME]),
	(
		"saves-restore",
		&["saves", "restore", GAME, "@backup", "--yes"],
	),
	(
		"saves-delete",
		&["saves", "delete", GAME, "card.ps2", "--yes"],
	),
	(
		"saves-delete-backup",
		&["saves", "delete", GAME, "@backup-name", "--yes"],
	),
];

/// The synthetic card of the saves steps: a repeating pattern, never a real memory card.
fn synthetic_card(seed: u8) -> Vec<u8> {
	(0..214_u8).map(|i| i.wrapping_add(seed)).collect()
}

fn oldest_backup(rig: &Rig) -> String {
	let dir = rig
		.data()
		.join("games")
		.join(GAME)
		.join("saves")
		.join("backups");
	let mut names: Vec<String> = fs::read_dir(dir)
		.expect("backups")
		.flatten()
		.map(|e| e.file_name().to_string_lossy().into_owned())
		.collect();
	names.sort();
	names.into_iter().next().expect("a backup")
}

fn saves_action(rig: &Rig, action: &str) {
	match action {
		"card-1" | "card-2" => {
			let seed = if action == "card-1" { 1 } else { 2 };
			let dir = rig.data().join("games").join(GAME).join("saves");
			fs::create_dir_all(&dir).expect("saves dir");
			fs::write(dir.join("card.ps2"), synthetic_card(seed)).expect("card");
		}
		"pause" => std::thread::sleep(std::time::Duration::from_millis(1100)),
		// The fake player notes each start next to the image; the scan must not list that note.
		"forget-starts" => {
			fs::remove_file(rig.dir.path().join("game.iso.started")).expect("the start note");
		}
		other => panic!("unknown action {other}"),
	}
}

fn golden_dir() -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("tests")
		.join("golden")
}

/// Runs the whole scenario in one mode over a fresh data directory.
fn scenario(json: bool) -> (Rig, Vec<(String, Vec<String>, Run)>) {
	let rig = Rig::new(false);
	let image = rig.game_image();
	let mut runs = Vec::new();
	let patch_dir = rig.dir.path().join("user-patches");
	std::fs::create_dir_all(&patch_dir).expect("patch dir");
	let patch_file = patch_dir.join("synthetic-a.pnach");
	std::fs::write(
		&patch_file,
		b"synthetic-line-1
synthetic-line-2
",
	)
	.expect("patch file");
	let export_file = patch_dir.join("exported.pnach");
	let export_card = patch_dir.join("exported-card.ps2");
	let steps: Vec<&(&str, &[&str])> = STEPS
		.iter()
		.take_while(|(n, _)| *n != "library-remove")
		.chain(PATCH_STEPS)
		.chain(SAVES_STEPS)
		.chain(STEPS.iter().skip_while(|(n, _)| *n != "library-remove"))
		.collect();
	for (name, args) in steps {
		if let Some(action) = name.strip_prefix('!') {
			saves_action(&rig, action);
			continue;
		}
		let mut words: Vec<String> = Vec::new();
		if json {
			words.push("--json".to_owned());
		}
		words.extend(args.iter().map(|a| {
			if *a == "@image" {
				image.clone()
			} else if *a == "@patch" {
				patch_file.to_str().expect("utf-8 path").to_owned()
			} else if *a == "@export" {
				export_file.to_str().expect("utf-8 path").to_owned()
			} else if *a == "@export-card" {
				export_card.to_str().expect("utf-8 path").to_owned()
			} else if *a == "@backup" {
				oldest_backup(&rig)
			} else if *a == "@backup-name" {
				format!("backups/{}", oldest_backup(&rig))
			} else if *a == "@dir" {
				rig.dir.path().to_str().expect("utf-8 path").to_owned()
			} else {
				(*a).to_owned()
			}
		}));
		let refs: Vec<&str> = words.iter().map(String::as_str).collect();
		let run = rig.cli(&refs);
		runs.push(((*name).to_owned(), words, run));
	}
	(rig, runs)
}

fn render(rig: &Rig, words: &[String], run: &Run) -> String {
	let command = slash_tmp_paths(&normalise::text(rig, &words.join(" ")));
	format!(
		"$ reforgeon {command}\nexit: {}\n--- stdout ---\n{}--- stderr ---\n{}",
		run.code,
		slash_tmp_paths(&normalise::text(rig, &run.stdout)),
		slash_tmp_paths(&normalise::text(rig, &run.stderr)),
	)
}

/// Writes the separators of every path under `<TMP>` as `/`, so one golden file serves Windows
/// and Unix. A JSON-escaped separator (`\\`) counts as one. The path ends at whitespace, a quote
/// or a closing bracket.
fn slash_tmp_paths(text: &str) -> String {
	const TMP: &str = "<TMP>";
	let mut out = String::with_capacity(text.len());
	let mut rest = text;
	while let Some(at) = rest.find(TMP) {
		out.push_str(&rest[..at + TMP.len()]);
		rest = &rest[at + TMP.len()..];
		let end = rest
			.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ']' | ')'))
			.unwrap_or(rest.len());
		out.push_str(&rest[..end].replace("\\\\", "/").replace('\\', "/"));
		rest = &rest[end..];
	}
	out.push_str(rest);
	out
}

/// Compares `actual` with the golden file; with the bless switch it writes the file instead.
/// Returns true when a file was written.
fn check(name: &str, actual: &str) -> bool {
	let path = golden_dir().join(name);
	if std::env::var_os("REFORGEON_BLESS_GOLDEN").is_some() {
		assert!(
			std::env::var_os("CI").is_none(),
			"REFORGEON_BLESS_GOLDEN is set while CI is set; refusing to bless"
		);
		fs::create_dir_all(golden_dir()).expect("golden dir");
		fs::write(&path, actual).expect("bless");
		return true;
	}
	let golden = fs::read_to_string(&path).unwrap_or_else(|e| panic!("golden {name}: {e}"));
	assert_eq!(actual, golden.replace("\r\n", "\n"), "{name}");
	false
}

fn finish(blessed: bool) {
	assert!(
		!blessed,
		"goldens were rewritten; unset REFORGEON_BLESS_GOLDEN and rerun to verify them"
	);
}

#[test]
fn every_command_matches_its_golden_in_both_modes() {
	let mut blessed = false;
	for (json, suffix) in [(false, "human"), (true, "json")] {
		let (rig, runs) = scenario(json);
		for (name, words, run) in &runs {
			assert!(
				run.code == 0,
				"{name} ({suffix}) exited {}: {}",
				run.code,
				run.stderr
			);
			blessed |= check(&format!("{name}.{suffix}.txt"), &render(&rig, words, run));
		}
	}
	finish(blessed);
}

#[test]
fn help_and_version_of_the_real_binary_match_their_goldens() {
	let rig = Rig::new(false);
	let mut blessed = false;
	for (name, args) in [
		("help.human.txt", vec!["--help"]),
		("version.human.txt", vec!["--version"]),
		("version.json.txt", vec!["--version", "--json"]),
	] {
		let run = rig.binary(&args);
		assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
		blessed |= check(name, &render(&rig, &args.map_owned(), &run));
	}
	finish(blessed);
}

trait MapOwned {
	fn map_owned(&self) -> Vec<String>;
}

impl MapOwned for Vec<&str> {
	fn map_owned(&self) -> Vec<String> {
		self.iter().map(|s| (*s).to_owned()).collect()
	}
}

/// `player_sha256` of the manifest a build prints.
fn player_hash(run: &Run) -> String {
	const KEY: &str = "\"player_sha256\":\"";
	let at = run.stdout.find(KEY).expect("the player hash") + KEY.len();
	run.stdout[at..at + 64].to_owned()
}

/// The hashes a patch command shows about the user's own patch (its file hash and the hash of
/// the enabled set), read from the output of that command.
fn patch_hashes(run: &harness::Run, json: bool) -> Vec<String> {
	fn collect(value: &serde_json::Value, out: &mut Vec<String>) {
		match value {
			serde_json::Value::Object(map) => {
				for (key, v) in map {
					if matches!(key.as_str(), "sha256" | "patch_set_sha256")
						&& let Some(text) = v.as_str()
					{
						out.push(text.to_owned());
					}
					collect(v, out);
				}
			}
			serde_json::Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
			_ => {}
		}
	}
	let mut out = Vec::new();
	if json {
		collect(&run.last(), &mut out);
	} else {
		for line in run.stdout.lines() {
			if let Some(rest) = line.strip_prefix("Enabled set hash:") {
				out.push(rest.trim().to_owned());
			}
			if let Some(rest) = line.strip_prefix("SHA-256") {
				out.push(rest.trim().to_owned());
			}
		}
	}
	out
}

#[test]
fn no_output_holds_a_host_path_a_foreign_hash_or_a_disc_file_name() {
	for json in [false, true] {
		let (rig, runs) = scenario(json);
		let image_hash = runs
			.iter()
			.find(|(name, _, _)| name == "identify")
			.map(|(_, _, run)| {
				if json {
					run.last()["result"]["image"]["sha256"]
						.as_str()
						.map(str::to_owned)
				} else {
					run.stdout
						.lines()
						.find_map(|l| l.strip_prefix("SHA-256"))
						.map(|rest| rest.trim().to_owned())
				}
			})
			.expect("the identify step")
			.expect("the image hash");
		assert!(
			image_hash.len() == 64
				&& image_hash
					.bytes()
					.all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
			"the extracted image hash is 64 lowercase hex digits: {image_hash:?}"
		);
		let mode = if json { "json" } else { "human" };
		for (name, _, run) in &runs {
			// The image path is what the user typed, so the output may repeat it.
			let image = rig.dir.path().join("game.iso");
			let export = rig.dir.path().join("user-patches").join("exported.pnach");
			let mut typed = vec![image.to_str().expect("utf-8 path")];
			if name == "patch-export" {
				typed.push(export.to_str().expect("utf-8 path"));
			}
			let export_card = rig
				.dir
				.path()
				.join("user-patches")
				.join("exported-card.ps2");
			if name == "saves-export" || name == "saves-import" {
				typed.push(export_card.to_str().expect("utf-8 path"));
			}
			if name == "config-set-library-dirs" {
				typed.push(rig.dir.path().to_str().expect("utf-8 path"));
			}
			let mut allowed = vec![image_hash.clone()];
			if name.starts_with("patch-") || name.starts_with("saves-") {
				allowed.extend(patch_hashes(run, json));
			}
			// The build names the player it copied, a program of the release, by its hash.
			if name == "build" {
				allowed.push(player_hash(run));
			}
			let found = privacy::violation(rig.dir.path(), &typed, &allowed, run);
			assert_eq!(found, None, "{name} ({mode})");
		}
	}
}
