// Test helpers run outside #[test] functions, where clippy.toml does not relax unwrap_used.
#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};

/// Every run gets its own data directory: wired commands open it, and a test must never touch
/// the real one.
fn reforgeon(args: &[&str]) -> Output {
	let dir = tempfile::tempdir().unwrap();
	Command::new(env!("CARGO_BIN_EXE_reforgeon"))
		.args(args)
		.env("REFORGEON_DATA_DIR", dir.path().join("data"))
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.output()
		.unwrap()
}

fn text(bytes: &[u8]) -> String {
	String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn version_prints_and_succeeds() {
	let out = reforgeon(&["--version"]);
	assert_eq!(out.status.code(), Some(0));
	assert_eq!(
		text(&out.stdout).trim(),
		format!("reforgeon {}", env!("CARGO_PKG_VERSION"))
	);
}

#[test]
fn help_lists_every_command() {
	let out = reforgeon(&["--help"]);
	assert_eq!(out.status.code(), Some(0));
	let help = text(&out.stdout);
	for word in [
		"identify",
		"analyze",
		"library",
		"build",
		"run",
		"report",
		"config",
		"doctor",
		"--json",
		"--data-dir",
		"--offline",
	] {
		assert!(help.contains(word), "help is missing {word}");
	}
}

#[test]
fn every_command_is_wired_and_report_answers_from_the_core() {
	// `unimplemented_commands_fail_explicitly` pinned the interim "not implemented" answer of
	// `report`; with the report module wired, the real binary answers with the core's error.
	let out = reforgeon(&["--json", "report", "SLUS-21672"]);
	assert_eq!(out.status.code(), Some(1));
	let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
	assert_eq!(doc["error"]["code"], "RF-LIB-001");
	assert!(!text(&out.stderr).contains("not implemented"));
}

#[test]
fn usage_errors_exit_2() {
	for args in [
		&[][..],
		&["frobnicate"],
		&["identify"],
		&["build", "bad-id"],
		&["--no-such-flag"],
		&["library", "add"],
	] {
		let out = reforgeon(args);
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		assert!(!out.stderr.is_empty(), "{args:?}");
	}
}

fn non_unicode_arg() -> std::ffi::OsString {
	#[cfg(unix)]
	{
		use std::os::unix::ffi::OsStringExt;
		std::ffi::OsString::from_vec(b"caf\xe9.iso".to_vec())
	}
	#[cfg(windows)]
	{
		use std::os::windows::ffi::OsStringExt;
		std::ffi::OsString::from_wide(&[0x0061, 0xD800, 0x0062])
	}
}

#[test]
fn non_unicode_argument_is_a_coded_usage_error_never_a_panic() {
	for json in [false, true] {
		let dir = tempfile::tempdir().unwrap();
		let mut cmd = Command::new(env!("CARGO_BIN_EXE_reforgeon"));
		if json {
			cmd.arg("--json");
		}
		let out = cmd
			.arg("identify")
			.arg(non_unicode_arg())
			.env("REFORGEON_DATA_DIR", dir.path().join("data"))
			.output()
			.unwrap();
		assert_eq!(out.status.code(), Some(2), "json={json}");
		let all = format!("{}{}", text(&out.stdout), text(&out.stderr));
		assert!(all.contains("RF-CFG-004"), "json={json}: {all}");
		assert!(!all.contains("panicked"), "json={json}: {all}");
	}
}

#[test]
fn empty_data_dir_flag_exits_2_and_creates_nothing() {
	for args in [
		&["--data-dir", "", "library", "list"][..],
		&["--data-dir=", "library", "list"],
	] {
		let cwd = tempfile::tempdir().unwrap();
		let out = Command::new(env!("CARGO_BIN_EXE_reforgeon"))
			.args(args)
			.current_dir(cwd.path())
			.env_remove("REFORGEON_DATA_DIR")
			.env_remove("REFORGE_DATA_DIR")
			.env_remove("REFORGEON_OFFLINE")
			.env_remove("REFORGE_OFFLINE")
			.output()
			.unwrap();
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		assert!(text(&out.stderr).contains("RF-CFG-004"), "{args:?}");
		assert_eq!(
			std::fs::read_dir(cwd.path()).unwrap().count(),
			0,
			"{args:?}"
		);
	}
}

fn reforgeon_in(dir: &std::path::Path, args: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_reforgeon"))
		.args(args)
		.env("REFORGEON_DATA_DIR", dir.join("data"))
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.output()
		.unwrap()
}

fn error_code(out: &Output) -> String {
	let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
	doc["error"]["code"].as_str().unwrap_or_default().to_owned()
}

#[test]
fn negative_value_reaches_validation_and_changes_nothing() {
	let dir = tempfile::tempdir().unwrap();
	let ok = reforgeon_in(dir.path(), &["config", "set", "audio.latency_ms", "4"]);
	assert_eq!(ok.status.code(), Some(0));
	let file = dir.path().join("data").join("config.toml");
	let before = std::fs::read(&file).unwrap();

	for args in [
		&["--json", "config", "set", "audio.latency_ms", "-1"][..],
		&["--json", "config", "set", "--", "audio.latency_ms", "-1"],
		&[
			"--json",
			"config",
			"set",
			"run.scale",
			"-2",
			"--game",
			"SLUS-21672",
		],
	] {
		let out = reforgeon_in(dir.path(), args);
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		let code = error_code(&out);
		// A game that does not exist is checked after the value, which is already invalid.
		assert_eq!(code, "RF-CFG-002", "{args:?}");
	}
	assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[test]
fn negative_value_rules_keep_flags_and_other_commands_strict() {
	let dir = tempfile::tempdir().unwrap();
	for args in [
		&["--json", "config", "set", "audio.latency_ms", "--verbose"][..],
		&["--json", "config", "set", "--game", "-1", "run.scale", "2"],
		&["--json", "config", "set", "-1", "5"],
		&["--json", "identify", "-1"],
		&["--json", "config", "get", "-1"],
		&["--json", "config", "set", "audio.latency_ms", "-x"],
	] {
		let out = reforgeon_in(dir.path(), args);
		let code = error_code(&out);
		assert_eq!(out.status.code(), Some(2), "{args:?}");
		assert_eq!(code, "RF-CFG-004", "{args:?}");
	}
	assert!(!dir.path().join("data").join("config.toml").exists());
}

#[test]
fn env_fallback_old_variable_name_works_and_warns_once_on_stderr() {
	let dir = tempfile::tempdir().unwrap();
	let out = Command::new(env!("CARGO_BIN_EXE_reforgeon"))
		.args(["--json", "config", "list"])
		.env_remove("REFORGEON_DATA_DIR")
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.env("REFORGE_DATA_DIR", dir.path().join("data"))
		.output()
		.unwrap();
	assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
	let stderr = text(&out.stderr);
	assert_eq!(stderr.matches("REFORGE_DATA_DIR").count(), 1, "{stderr}");
	assert!(stderr.contains("REFORGEON_DATA_DIR"), "{stderr}");
	assert!(
		dir.path().join("data").is_dir(),
		"the old name chose the directory"
	);
	assert!(
		!text(&out.stdout).contains("deprecated"),
		"stdout stays data only"
	);
}

#[test]
fn env_fallback_new_variable_name_wins_and_does_not_warn() {
	let new_dir = tempfile::tempdir().unwrap();
	let old_dir = tempfile::tempdir().unwrap();
	let out = Command::new(env!("CARGO_BIN_EXE_reforgeon"))
		.args(["--json", "config", "list"])
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.env("REFORGEON_DATA_DIR", new_dir.path().join("data"))
		.env("REFORGE_DATA_DIR", old_dir.path().join("data"))
		.output()
		.unwrap();
	assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
	assert!(text(&out.stderr).is_empty(), "{}", text(&out.stderr));
	assert!(new_dir.path().join("data").is_dir());
	assert!(!old_dir.path().join("data").exists());
}

/// Runs the program with every location variable pointing into `home`, so that the default data
/// directory is inside the temporary directory and never the real one.
fn reforgeon_with_home(home: &std::path::Path, args: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_reforgeon"))
		.args(args)
		.env_remove("REFORGEON_DATA_DIR")
		.env_remove("REFORGE_DATA_DIR")
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.env_remove("XDG_DATA_HOME")
		.env("LOCALAPPDATA", home)
		.env("HOME", home)
		.output()
		.unwrap()
}

/// The directory that holds the data directory when only `home` is set.
fn default_parent(home: &std::path::Path) -> std::path::PathBuf {
	if cfg!(windows) {
		home.to_path_buf()
	} else if cfg!(target_os = "macos") {
		home.join("Library").join("Application Support")
	} else {
		home.join(".local").join("share")
	}
}

#[test]
fn data_dir_default_location_migrates_the_old_directory_for_a_command() {
	let home = tempfile::tempdir().unwrap();
	let parent = default_parent(home.path());
	let old = parent.join("ps2-reforge");
	std::fs::create_dir_all(&old).unwrap();
	std::fs::write(old.join("note.txt"), "kept").unwrap();
	let out = reforgeon_with_home(home.path(), &["--json", "config", "list"]);
	assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
	assert!(!old.exists(), "renamed, not copied");
	assert_eq!(
		std::fs::read_to_string(parent.join("reforgeon").join("note.txt")).unwrap(),
		"kept"
	);
	let stderr = text(&out.stderr);
	assert_eq!(stderr.lines().count(), 1, "{stderr}");
	assert!(stderr.contains("renamed"), "{stderr}");
	assert!(
		!text(&out.stdout).contains("renamed"),
		"stdout stays data only"
	);
}

#[test]
fn data_dir_version_and_help_never_touch_the_default_location() {
	let home = tempfile::tempdir().unwrap();
	let parent = default_parent(home.path());
	let old = parent.join("ps2-reforge");
	std::fs::create_dir_all(&old).unwrap();
	for args in [&["--version"][..], &["--help"]] {
		let out = reforgeon_with_home(home.path(), args);
		assert_eq!(out.status.code(), Some(0), "{args:?}");
		assert!(text(&out.stderr).is_empty(), "{args:?}");
	}
	assert!(old.is_dir(), "the old directory is where it was");
	assert!(!parent.join("reforgeon").exists());
}
