//! Cross-process lock tests through the `lock_holder` helper binary.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

use reforgeon_core::{CoreError, DataDirLayout, GameId, HasErrorCode, LockManager, LockName};

const GAME: &str = "SLUS-21672";

struct Holder {
	child: Child,
	stdout: BufReader<ChildStdout>,
}

impl Holder {
	fn spawn(dir: &Path, lock: &str, timeout_ms: u64) -> Self {
		let mut child = Command::new(env!("CARGO_BIN_EXE_lock_holder"))
			.arg(dir)
			.arg(lock)
			.arg(timeout_ms.to_string())
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.spawn()
			.expect("spawn helper");
		let stdout = BufReader::new(child.stdout.take().expect("stdout"));
		Self { child, stdout }
	}

	/// Waits until the helper reports the lock; false when it exited without it.
	fn wait_locked(&mut self) -> bool {
		let mut line = String::new();
		self.stdout.read_line(&mut line).expect("read") > 0 && line.trim() == "locked"
	}

	/// Kills the helper the hard way, as a crash would.
	fn kill(mut self) {
		self.child.kill().expect("kill");
		self.child.wait().expect("wait");
	}

	/// Closes stdin so the helper releases the lock and exits by itself.
	fn release(mut self) -> i32 {
		drop(self.child.stdin.take());
		self.child.wait().expect("wait").code().expect("exit code")
	}
}

fn manager(dir: &Path) -> LockManager {
	LockManager::new(&DataDirLayout::new(dir)).with_timeout(Duration::from_millis(150))
}

fn lock_names() -> Vec<(String, LockName)> {
	vec![
		("settings".into(), LockName::Settings),
		("library".into(), LockName::Library),
		(
			format!("game-{GAME}"),
			LockName::Game(GameId::new(GAME).expect("id")),
		),
	]
}

fn code<T>(r: Result<T, CoreError>) -> Option<&'static str> {
	r.err().and_then(|e| e.code())
}

#[test]
fn a_lock_held_by_another_process_blocks_us_for_every_lock() {
	for (arg, name) in lock_names() {
		let dir = tempfile::tempdir().expect("tempdir");
		let mut holder = Holder::spawn(dir.path(), &arg, 2000);
		assert!(holder.wait_locked(), "{arg}");
		assert_eq!(
			code(manager(dir.path()).acquire(&name)),
			Some("RF-LIB-006"),
			"{arg}"
		);
		assert_eq!(holder.release(), 0, "{arg}");
		assert!(
			manager(dir.path()).acquire(&name).is_ok(),
			"{arg}: free after release"
		);
	}
}

#[test]
fn a_killed_holder_releases_its_lock() {
	for (arg, name) in lock_names() {
		let dir = tempfile::tempdir().expect("tempdir");
		let mut holder = Holder::spawn(dir.path(), &arg, 2000);
		assert!(holder.wait_locked(), "{arg}");
		holder.kill();
		assert!(
			manager(dir.path()).acquire(&name).is_ok(),
			"{arg}: free after kill"
		);
	}
}

#[test]
fn two_helper_processes_contend_and_the_loser_times_out() {
	let dir = tempfile::tempdir().expect("tempdir");
	let mut first = Holder::spawn(dir.path(), "library", 2000);
	assert!(first.wait_locked());
	let mut second = Holder::spawn(dir.path(), "library", 100);
	assert!(
		!second.wait_locked(),
		"the second helper must not get the lock"
	);
	assert_eq!(second.child.wait().expect("wait").code(), Some(3));
	assert_eq!(first.release(), 0);
}

#[test]
fn library_after_a_game_returns_the_ordering_error() {
	let dir = tempfile::tempdir().expect("tempdir");
	let m = manager(dir.path());
	let _game = m
		.acquire(&LockName::Game(GameId::new(GAME).expect("id")))
		.expect("game");
	let err = m.acquire(&LockName::Library).expect_err("out of order");
	assert_eq!(err.code(), Some("RF-LIB-006"));
	assert!(err.detail().is_some_and(|d| d.contains("order")));
}
