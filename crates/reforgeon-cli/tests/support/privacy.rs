//! The privacy scan shared by the goldens and the exit-code matrix: no output holds a host
//! path, a foreign 64-digit hash or the name of a file of the disc.

use std::path::Path;

use crate::harness::Run;
use crate::normalise::path_forms;

/// The `RF-DISC-003` message that names `SYSTEM.CNF` (`NotPs2Reason::SystemCnfMissing`).
const NOT_PS2_MESSAGE: &str = "SYSTEM.CNF not found in the root directory";

/// Every 64-digit hexadecimal run of `text`.
pub fn hashes(text: &str) -> Vec<String> {
	let mut found = Vec::new();
	let mut run = String::new();
	for c in text.chars().chain(std::iter::once(' ')) {
		if c.is_ascii_hexdigit() {
			run.push(c);
		} else {
			if run.len() == 64 {
				found.push(run.clone());
			}
			run.clear();
		}
	}
	found
}

/// The first privacy violation of the output of `run`, or `None` when it is clean.
///
/// `typed` are the paths the user typed on the command line: the output may repeat them, so
/// they are removed before the scan. `host` is the temporary directory that holds them.
/// `allowed` are the only hashes the output may print.
pub fn violation(host: &Path, typed: &[&str], allowed: &[String], run: &Run) -> Option<String> {
	let mut text = format!("{}\n{}", run.stdout, run.stderr);
	let mut typed: Vec<&str> = typed.to_vec();
	typed.sort_by_key(|t| std::cmp::Reverse(t.len()));
	for path in typed {
		for form in path_forms(Path::new(path)) {
			text = text.replace(&form, "");
		}
	}
	for form in path_forms(host) {
		if text.contains(&form) {
			return Some("holds the host path".to_owned());
		}
	}
	let drive = text
		.as_bytes()
		.windows(3)
		.any(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && matches!(w[2], b'\\' | b'/'));
	if drive {
		return Some("holds a drive path".to_owned());
	}
	for hash in hashes(&text) {
		if !allowed.contains(&hash) {
			return Some(format!("holds the hash {hash}"));
		}
	}
	// `RF-DISC-003` says which required file is missing (SDD-000 section 8.1); that exact message
	// is the format's own name, not one read from the disc. Only it is exempt.
	if text
		.replace(NOT_PS2_MESSAGE, "")
		.to_ascii_uppercase()
		.contains("SYSTEM.CNF")
	{
		return Some("names a file of the disc".to_owned());
	}
	None
}
