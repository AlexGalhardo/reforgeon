//! Advisory locks in `cache/locks/`, shared by every process that uses the data directory.
//!
//! Locks are `File::try_lock` handles polled until a timeout. The operating system drops a
//! lock when its holder dies, so a killed process never leaves one behind.
//!
//! Lock order (D-11): `settings` or `library`, then `game`. A thread that
//! asks for a lock of a lower or equal rank than one it already holds gets `RF-LIB-006`
//! instead of a possible deadlock. The check runs in every build, not only in debug builds.

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::marker::PhantomData;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use reforgeon_disc::GameId;

use crate::error::{CoreError, ErrorCode};
use crate::layout::{DataDirLayout, create_private_dir};

/// How long [`LockManager::acquire`] waits by default.
pub const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(10);

const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// A lock of the data directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockName {
	Settings,
	Library,
	Game(GameId),
}

impl LockName {
	/// Position in the lock order; a thread may only take a strictly higher rank than it holds.
	#[must_use]
	pub fn rank(&self) -> u8 {
		match self {
			Self::Settings | Self::Library => 0,
			Self::Game(_) => 1,
		}
	}

	/// The lock file name inside `cache/locks/`.
	#[must_use]
	pub fn file_name(&self) -> String {
		match self {
			Self::Settings => "settings.lock".to_owned(),
			Self::Library => "library.lock".to_owned(),
			Self::Game(id) => format!("game-{id}.lock"),
		}
	}

	fn label(&self) -> &'static str {
		match self {
			Self::Settings => "settings",
			Self::Library => "library",
			Self::Game(_) => "game",
		}
	}
}

thread_local! {
	/// Ranks of the locks the current thread holds, in acquisition order.
	static HELD: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn check_order(name: &LockName) -> Result<(), CoreError> {
	let violated = HELD.with(|held| held.borrow().iter().any(|&r| r >= name.rank()));
	if violated {
		return Err(
			CoreError::library(ErrorCode::LIB_CONFLICT, "lock requested out of order")
				.with_detail(format!("lock order violation taking {}", name.label())),
		);
	}
	Ok(())
}

/// A held lock. Dropping it releases the lock.
///
/// The guard stays on the thread that took it, because the order check is per thread.
#[derive(Debug)]
pub struct LockGuard {
	file: File,
	rank: u8,
	not_send: PhantomData<*const ()>,
}

impl Drop for LockGuard {
	fn drop(&mut self) {
		// Closing the handle also releases the lock, so a failure here is harmless.
		let _ = self.file.unlock();
		HELD.with(|held| {
			let mut held = held.borrow_mut();
			if let Some(pos) = held.iter().rposition(|&r| r == self.rank) {
				held.remove(pos);
			}
		});
	}
}

/// Takes locks under one data directory.
#[derive(Debug, Clone)]
pub struct LockManager {
	dir: PathBuf,
	timeout: Duration,
}

impl LockManager {
	#[must_use]
	pub fn new(layout: &DataDirLayout) -> Self {
		Self {
			dir: layout.locks_dir(),
			timeout: DEFAULT_LOCK_TIMEOUT,
		}
	}

	#[must_use]
	pub fn with_timeout(mut self, timeout: Duration) -> Self {
		self.timeout = timeout;
		self
	}

	/// Takes `name`, polling until the timeout.
	///
	/// # Errors
	/// `RF-LIB-006` when the lock stays held elsewhere past the timeout or when the order is
	/// violated; an `RF-IO-*` code when the lock file cannot be opened.
	pub fn acquire(&self, name: &LockName) -> Result<LockGuard, CoreError> {
		check_order(name)?;
		create_private_dir(&self.dir)
			.map_err(|e| CoreError::from_io(&e, "create lock directory"))?;
		let path = self.dir.join(name.file_name());
		let file = OpenOptions::new()
			.read(true)
			.write(true)
			.create(true)
			.truncate(false)
			.open(&path)
			.map_err(|e| CoreError::from_io(&e, "open lock file"))?;

		let started = Instant::now();
		loop {
			match file.try_lock() {
				Ok(()) => break,
				Err(TryLockError::WouldBlock) => {
					if started.elapsed() >= self.timeout {
						return Err(CoreError::library(
							ErrorCode::LIB_CONFLICT,
							"lock is held by another job or process",
						)
						.with_detail(format!("timed out waiting for the {} lock", name.label())));
					}
					thread::sleep(POLL_INTERVAL);
				}
				Err(TryLockError::Error(e)) => return Err(CoreError::from_io(&e, "lock file")),
			}
		}
		HELD.with(|held| held.borrow_mut().push(name.rank()));
		Ok(LockGuard {
			file,
			rank: name.rank(),
			not_send: PhantomData,
		})
	}

	/// Counts the lock files in the directory, held or not. Used by `doctor`.
	///
	/// # Errors
	/// `RF-IO-*` when the directory cannot be read.
	pub fn count_lock_files(&self) -> Result<usize, CoreError> {
		match fs::read_dir(&self.dir) {
			Ok(entries) => Ok(entries
				.flatten()
				.filter(|e| e.file_name().to_string_lossy().ends_with(".lock"))
				.count()),
			Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
			Err(e) => Err(CoreError::from_io(&e, "read lock directory")),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::HasErrorCode;

	fn manager() -> (tempfile::TempDir, LockManager) {
		let dir = tempfile::tempdir().expect("tempdir");
		let m = LockManager::new(&DataDirLayout::new(dir.path()))
			.with_timeout(Duration::from_millis(80));
		(dir, m)
	}

	fn game() -> LockName {
		LockName::Game(GameId::new("SLUS-21672").expect("id"))
	}

	#[test]
	fn a_lock_excludes_a_second_taker_until_released() {
		let (_dir, m) = manager();
		let first = m.acquire(&LockName::Library).expect("first");
		let err = m.acquire(&LockName::Library).expect_err("held");
		assert_eq!(err.code(), Some("RF-LIB-006"));
		assert!(err.detail().is_some_and(|d| d.contains("library")));
		drop(first);
		assert!(m.acquire(&LockName::Library).is_ok());
	}

	#[test]
	fn different_locks_do_not_exclude_each_other() {
		let (_dir, m) = manager();
		let _l = m.acquire(&LockName::Library).expect("library");
		assert!(m.acquire(&game()).is_ok());
	}

	#[test]
	fn correct_order_is_accepted() {
		let (_dir, m) = manager();
		let _a = m.acquire(&LockName::Settings).expect("settings");
		let _b = m.acquire(&game()).expect("game");
	}

	#[test]
	fn library_after_game_and_a_repeat_are_ordering_errors() {
		let (_dir, m) = manager();
		let g = m.acquire(&game()).expect("game");
		assert!(m.acquire(&LockName::Library).is_err());
		assert!(m.acquire(&LockName::Settings).is_err());
		drop(g);
		let _l = m.acquire(&LockName::Library).expect("library");
		assert!(m.acquire(&LockName::Settings).is_err());
	}

	#[test]
	fn dropping_a_guard_restores_the_order_state() {
		let (_dir, m) = manager();
		drop(m.acquire(&game()).expect("game"));
		assert!(m.acquire(&game()).is_ok());
	}

	#[test]
	fn lock_files_live_in_cache_locks_with_stable_names() {
		let (dir, m) = manager();
		let _g = m.acquire(&game()).expect("game");
		assert!(
			dir.path()
				.join("cache")
				.join("locks")
				.join("game-SLUS-21672.lock")
				.is_file()
		);
		assert_eq!(m.count_lock_files().expect("count"), 1);
	}
}
