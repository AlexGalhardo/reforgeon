//! The fake player of `fake_player.rs` as the tests use it.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use reforgeon_core::BuildOptions;

/// The program a test build copies.
pub fn exe() -> PathBuf {
	PathBuf::from(env!("CARGO_BIN_EXE_fake_player"))
}

/// Build options that copy the fake player.
#[expect(
	clippy::unnecessary_wraps,
	reason = "the value is what `Core::build` takes"
)]
pub fn options() -> Option<BuildOptions> {
	Some(BuildOptions {
		player: Some(exe()),
	})
}

fn beside(disc: &Path, suffix: &str) -> PathBuf {
	let mut name = OsString::from(disc);
	name.push(suffix);
	PathBuf::from(name)
}

/// What the game of `disc` does when it is run: `exit <code>`, `gate` or `hang`.
pub fn script(disc: &Path, line: &str) {
	fs::write(beside(disc, ".player"), line).expect("write the script");
}

/// Lets a game scripted with `gate` end.
pub fn release(disc: &Path) {
	fs::write(beside(disc, ".release"), b"").expect("release the game");
}

/// One line for every start of the game of `disc`: `PS2_SCALE` and the arguments.
pub fn starts(disc: &Path) -> Vec<String> {
	fs::read_to_string(beside(disc, ".started"))
		.unwrap_or_default()
		.lines()
		.map(str::to_owned)
		.collect()
}

/// Waits until the game of `disc` has started.
pub fn wait_started(disc: &Path) {
	let deadline = Instant::now() + Duration::from_secs(30);
	while starts(disc).is_empty() {
		assert!(Instant::now() < deadline, "the game did not start");
		thread::sleep(Duration::from_millis(10));
	}
}
