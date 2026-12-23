//! Real-binary tests of the stream contract: what goes to standard output and standard error,
//! that nothing reads standard input, and that nothing is written to disk.

// Test helpers run outside #[test] functions, where clippy.toml does not relax unwrap_used.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

/// Runs the binary with closed input, a clean `REFORGEON_*` environment and an empty working
/// directory unless `cwd` is given.
fn reforgeon_in(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
	let mut command = Command::new(env!("CARGO_BIN_EXE_reforgeon"));
	command
		.args(args)
		.current_dir(cwd)
		.stdin(Stdio::null())
		.env_remove("REFORGEON_DATA_DIR")
		.env_remove("REFORGE_DATA_DIR")
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.env_remove("REFORGEON_LOG")
		.env_remove("REFORGE_LOG")
		.env_remove("NO_COLOR");
	for (k, v) in env {
		command.env(k, v);
	}
	command.output().unwrap()
}

fn reforgeon(args: &[&str]) -> Output {
	let dir = tempfile::tempdir().unwrap();
	let data = dir.path().join("data");
	reforgeon_in(
		dir.path(),
		args,
		&[("REFORGEON_DATA_DIR", data.to_str().unwrap())],
	)
}

fn text(bytes: &[u8]) -> String {
	String::from_utf8(bytes.to_vec()).unwrap()
}

fn json_lines(bytes: &[u8]) -> Vec<Value> {
	text(bytes)
		.lines()
		.map(|l| serde_json::from_str(l).unwrap())
		.collect()
}

#[test]
fn version_json_is_one_document_with_schema_versions() {
	let out = reforgeon(&["--version", "--json"]);
	assert_eq!(out.status.code(), Some(0));
	assert_eq!(text(&out.stderr), "");
	let docs = json_lines(&out.stdout);
	assert_eq!(docs.len(), 1);
	let doc = &docs[0];
	assert_eq!(doc["schema_version"], 1);
	assert_eq!(doc["ok"], true);
	assert_eq!(doc["data"]["version"], env!("CARGO_PKG_VERSION"));
	for (key, version) in [
		("library", 1),
		("identity", 1),
		("analysis", 1),
		("build_manifest", 2),
		("compat_report", 2),
		("event", 1),
	] {
		assert_eq!(doc["data"]["schemas"][key], version, "{key}");
	}
}

#[test]
fn json_flag_position_does_not_matter_for_version() {
	for args in [
		&["--json", "--version"][..],
		&["--version", "--json"],
		&["-V", "--json"],
	] {
		let out = reforgeon(args);
		assert_eq!(out.status.code(), Some(0), "{args:?}");
		assert_eq!(
			json_lines(&out.stdout)[0]["data"]["version"],
			env!("CARGO_PKG_VERSION")
		);
	}
}

#[test]
fn help_in_json_mode_is_one_document_holding_the_plain_text() {
	let plain = text(&reforgeon(&["--help"]).stdout);
	for args in [
		&["--json", "--help"][..],
		&["--help", "--json"],
		&["-h", "--json"],
	] {
		let out = reforgeon(args);
		assert_eq!(out.status.code(), Some(0), "{args:?}");
		assert_eq!(text(&out.stderr), "");
		let docs = json_lines(&out.stdout);
		assert_eq!(docs.len(), 1, "{args:?}");
		assert_eq!(docs[0]["schema_version"], 1);
		assert_eq!(docs[0]["ok"], true);
		assert_eq!(docs[0]["data"]["help"], plain.as_str());
	}
}

#[test]
fn json_mode_standard_output_is_only_json_or_empty() {
	for args in [
		&["--json", "--version"][..],
		&["--json", "frobnicate"],
		&["--json", "identify"],
		&["--json", "--verbose", "--quiet", "doctor"],
		&["--json", "library", "remove", "SLUS-21672"],
		&["--json", "identify", "disc.iso"],
		&["--json", "config", "list"],
	] {
		let out = reforgeon(args);
		// Every line is a JSON value, or there are none (the interim marker goes to stderr).
		let stdout = text(&out.stdout);
		for line in stdout.lines() {
			serde_json::from_str::<Value>(line)
				.unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {line}"));
		}
	}
}

#[test]
fn usage_errors_human_mode_use_standard_error_only() {
	for args in [
		&[][..],
		&["frobnicate"],
		&["identify"],
		&["--no-such-flag"],
		&["--verbose", "--quiet", "doctor"],
		&["build", "bad-id"],
	] {
		let out = reforgeon(args);
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		assert_eq!(text(&out.stdout), "", "{args:?}");
		let err = text(&out.stderr);
		assert!(err.starts_with("error: "), "{err}");
		assert!(err.contains("[RF-CFG-004]"), "{err}");
	}
}

#[test]
fn usage_errors_json_mode_write_an_error_document_to_standard_output() {
	for args in [
		&["--json", "frobnicate"][..],
		&["--json", "identify"],
		&["--json", "--verbose", "--quiet", "doctor"],
		&["--json", "--no-such-flag"],
		&["--json"],
	] {
		let out = reforgeon(args);
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		assert_eq!(text(&out.stderr), "", "{args:?}");
		let docs = json_lines(&out.stdout);
		assert_eq!(docs.len(), 1, "{args:?}");
		assert_eq!(docs[0]["schema_version"], 1);
		assert_eq!(docs[0]["ok"], false);
		assert_eq!(docs[0]["error"]["code"], "RF-CFG-004");
		assert_eq!(docs[0]["error"]["exit_code"], 2);
	}
}

#[test]
fn verbose_with_quiet_exits_2() {
	let out = reforgeon(&["--verbose", "--quiet", "doctor"]);
	assert_eq!(out.status.code(), Some(2));
	assert!(text(&out.stderr).contains("--verbose and --quiet"));
}

#[test]
fn library_remove_without_yes_exits_2_and_with_yes_reaches_the_command() {
	for args in [
		&["library", "remove", "SLUS-21672"][..],
		&["--json", "library", "remove", "SLUS-21672"],
		&["--quiet", "library", "remove", "SLUS-21672"],
	] {
		let out = reforgeon(args);
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		assert!(
			text(&out.stderr).contains("RF-CFG-004") || text(&out.stdout).contains("RF-CFG-004"),
			"{args:?}"
		);
	}
	// With the confirmation the command runs and the library answers: the game is not there.
	let out = reforgeon(&[
		"--data-dir",
		"d",
		"library",
		"remove",
		"SLUS-21672",
		"--yes",
	]);
	assert_eq!(out.status.code(), Some(1));
	assert!(text(&out.stderr).contains("RF-LIB-001"));
}

#[test]
fn no_command_waits_for_standard_input() {
	// Standard input stays open and silent; a command that tried to read it would block.
	let cases: [&[&str]; 4] = [
		&["library", "remove", "SLUS-21672"],
		&["--json", "library", "remove", "SLUS-21672"],
		&["identify", "disc.iso"],
		&["doctor"],
	];
	for args in cases {
		let dir = tempfile::tempdir().unwrap();
		let mut child = Command::new(env!("CARGO_BIN_EXE_reforgeon"))
			.args(args)
			.current_dir(dir.path())
			.env("REFORGEON_DATA_DIR", dir.path().join("data"))
			.stdin(Stdio::piped())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.unwrap();
		let started = Instant::now();
		let status = loop {
			if let Some(status) = child.try_wait().unwrap() {
				break Some(status);
			}
			if started.elapsed() > Duration::from_secs(20) {
				child.kill().unwrap();
				child.wait().unwrap();
				break None;
			}
			std::thread::sleep(Duration::from_millis(20));
		};
		assert!(status.is_some(), "{args:?} blocked on standard input");
	}
}

#[test]
fn nothing_is_written_to_the_working_directory_or_the_data_directory() {
	let work = tempfile::tempdir().unwrap();
	let data = work.path().join("data-not-created");
	let data_arg = data.to_str().unwrap();
	for args in [
		vec!["--help"],
		vec!["--version"],
		vec!["--json", "--version"],
		vec!["--data-dir", data_arg, "--help"],
		vec!["--data-dir", data_arg, "--version"],
		vec!["--data-dir", data_arg, "frobnicate"],
		vec!["--data-dir", data_arg, "--verbose", "--quiet", "doctor"],
		vec!["--data-dir", data_arg, "library", "remove", "SLUS-21672"],
		vec![
			"--data-dir",
			data_arg,
			"--json",
			"library",
			"remove",
			"SLUS-21672",
		],
	] {
		let out = reforgeon_in(work.path(), &args, &[]);
		assert!(out.status.code().is_some(), "{args:?}");
	}
	let left: Vec<_> = std::fs::read_dir(work.path()).unwrap().collect();
	assert_eq!(left.len(), 0, "files appeared: {left:?}");
	assert!(!data.exists());

	// A command that runs opens the data directory and writes only inside it.
	let out = reforgeon_in(work.path(), &["--data-dir", data_arg, "doctor"], &[]);
	assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
	assert!(data.is_dir());
	let left: Vec<_> = std::fs::read_dir(work.path()).unwrap().collect();
	assert_eq!(left.len(), 1, "files outside the data directory: {left:?}");
}

#[test]
fn help_and_version_ignore_a_bad_environment_but_commands_reject_it() {
	let work = tempfile::tempdir().unwrap();
	let bad = [("REFORGEON_OFFLINE", "maybe")];
	for args in [&["--help"][..], &["--version"]] {
		let out = reforgeon_in(work.path(), args, &bad);
		assert_eq!(out.status.code(), Some(0), "{args:?}");
	}
	let out = reforgeon_in(work.path(), &["doctor"], &bad);
	assert_eq!(out.status.code(), Some(2));
	assert!(text(&out.stderr).contains("[RF-CFG-002]"));
	let out = reforgeon_in(work.path(), &["--json", "doctor"], &bad);
	assert_eq!(out.status.code(), Some(2));
	assert_eq!(json_lines(&out.stdout)[0]["error"]["code"], "RF-CFG-002");
	let out = reforgeon_in(work.path(), &["doctor"], &[("REFORGEON_LOG", "loud")]);
	assert_eq!(out.status.code(), Some(2));
}

#[test]
fn an_invalid_offline_environment_value_is_rejected_even_with_the_flag() {
	let work = tempfile::tempdir().unwrap();
	let out = reforgeon_in(
		work.path(),
		&["--offline", "--data-dir", "d", "doctor"],
		&[("REFORGEON_OFFLINE", "maybe")],
	);
	// The core validates REFORGEON_OFFLINE itself, even when the flag is given, so the invalid
	// value is reported (exit 2). The CLI cannot change that without a core change.
	assert_eq!(out.status.code(), Some(2), "{}", text(&out.stderr));
	assert!(text(&out.stderr).contains("RF-CFG-002"));
}

#[test]
fn the_flag_wins_over_a_valid_offline_environment_value() {
	let work = tempfile::tempdir().unwrap();
	let key = "network.allow_patch_lookup";
	let set = reforgeon_in(
		work.path(),
		&["--data-dir", "d", "config", "set", key, "true"],
		&[],
	);
	assert_eq!(set.status.code(), Some(0), "{}", text(&set.stderr));
	let out = reforgeon_in(
		work.path(),
		&[
			"--json",
			"--offline",
			"--data-dir",
			"d",
			"config",
			"get",
			key,
		],
		&[("REFORGEON_OFFLINE", "0")],
	);
	assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
	let body = text(&out.stdout);
	assert!(
		body.contains("false"),
		"offline must force the key off: {body}"
	);
	assert!(body.contains("flag"), "the source must be the flag: {body}");
}

fn offline_source(args: &[&str], env: &[(&str, &str)]) -> (String, String) {
	let work = tempfile::tempdir().unwrap();
	let mut full = vec!["--json"];
	full.extend_from_slice(args);
	full.extend([
		"--data-dir",
		"d",
		"config",
		"get",
		"network.allow_patch_lookup",
	]);
	let out = reforgeon_in(work.path(), &full, env);
	assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
	let doc = &json_lines(&out.stdout)[0];
	let data = &doc["data"];
	(
		data["value"].to_string(),
		data["source"].as_str().unwrap().to_owned(),
	)
}

#[test]
fn the_offline_source_is_env_flag_or_flag_when_both_are_set() {
	let env_only = offline_source(&[], &[("REFORGEON_OFFLINE", "1")]);
	assert_eq!(env_only, ("false".to_owned(), "env".to_owned()));
	let flag_only = offline_source(&["--offline"], &[]);
	assert_eq!(flag_only, ("false".to_owned(), "flag".to_owned()));
	let both = offline_source(&["--offline"], &[("REFORGEON_OFFLINE", "1")]);
	assert_eq!(both, ("false".to_owned(), "flag".to_owned()));
	let empty = offline_source(&[], &[("REFORGEON_OFFLINE", "")]);
	assert_ne!(empty.1, "env");
	assert_ne!(empty.1, "flag");
}

#[test]
fn help_lists_every_global_flag_and_exit_code() {
	let out = reforgeon(&["--help"]);
	let help = text(&out.stdout);
	for word in [
		"--json",
		"--data-dir",
		"--offline",
		"--verbose",
		"--quiet",
		"--help",
		"--version",
		"50 network needed but disabled",
	] {
		assert!(help.contains(word), "{word}");
	}
	assert_eq!(text(&out.stderr), "");
}

#[test]
fn no_ansi_colour_when_output_is_not_a_terminal() {
	for args in [&["--help"][..], &["frobnicate"], &["doctor"]] {
		let out = reforgeon(args);
		assert!(!text(&out.stdout).contains('\u{1b}'), "{args:?}");
		assert!(!text(&out.stderr).contains('\u{1b}'), "{args:?}");
	}
}
