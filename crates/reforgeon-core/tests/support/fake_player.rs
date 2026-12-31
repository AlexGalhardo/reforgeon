//! Test helper: stands in for `reforgeon-player`. Never distributed.
//!
//! A built game is a copy of this program, so a test steers it with files next to the disc image
//! it is given: `<disc>.player` holds `exit <code>` (the default is `exit 0`), `gate` (wait for
//! `<disc>.release`) or `hang` (wait to be killed). Every start appends one line to
//! `<disc>.started`: `PS2_SCALE` and the arguments, separated by tabs.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

fn beside(disc: &Path, suffix: &str) -> PathBuf {
	let mut name = OsString::from(disc);
	name.push(suffix);
	PathBuf::from(name)
}

fn main() -> ExitCode {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let Some(disc) = args
		.iter()
		.position(|a| a == "--disc")
		.and_then(|i| args.get(i + 1))
		.map(PathBuf::from)
	else {
		return ExitCode::from(2);
	};
	let scale = std::env::var("PS2_SCALE").unwrap_or_default();
	let line = format!("{scale}\t{}\n", args.join("\t"));
	let written = OpenOptions::new()
		.create(true)
		.append(true)
		.open(beside(&disc, ".started"))
		.and_then(|mut file| file.write_all(line.as_bytes()));
	if written.is_err() {
		return ExitCode::from(2);
	}
	let script = fs::read_to_string(beside(&disc, ".player")).unwrap_or_default();
	let pause = Duration::from_millis(10);
	match script.trim() {
		"gate" => {
			while !beside(&disc, ".release").exists() {
				thread::sleep(pause);
			}
		}
		// Bounded, so that a test that fails leaves no process behind for ever.
		"hang" => thread::sleep(Duration::from_secs(120)),
		other => {
			if let Some(code) = other
				.strip_prefix("exit ")
				.and_then(|c| c.parse::<u8>().ok())
			{
				return ExitCode::from(code);
			}
		}
	}
	ExitCode::SUCCESS
}
