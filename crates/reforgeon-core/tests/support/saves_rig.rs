//! A game with a `saves/` folder, and builders for synthetic save files and backups.
//!
//! Everything here is synthetic: repeating patterns and a sentinel text, never a real memory
//! card. Needs the `bounded`, `games` and `player` support modules in the including test.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fmt::Write;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reforgeon_core::{Core, CoreDeps, GameId, SavesFaults};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::games::Games;

pub const GAME: &str = "SLUS-21672";

pub struct Rig {
	pub games: Games,
	pub id: GameId,
}

impl Rig {
	pub fn new() -> Self {
		Self::with_deps(|deps| deps)
	}

	pub fn with_deps(adjust: impl FnOnce(CoreDeps) -> CoreDeps) -> Self {
		// No saves test waits for a lock to time out (the operations use a zero timeout), so the
		// short deadline of `Games`, meant for the tests of a refused job, is not used here.
		let games = Games::with_deps(|deps| {
			adjust(deps.with_lock_timeout(reforgeon_core::DEFAULT_LOCK_TIMEOUT))
		});
		let id = games.add("SLUS_216.72", GAME);
		fs::create_dir_all(games.core.layout().saves_dir(&id)).expect("saves dir");
		Self { games, id }
	}

	pub fn core(&self) -> &Core {
		&self.games.core
	}

	pub fn saves(&self) -> PathBuf {
		self.core().layout().saves_dir(&self.id)
	}

	pub fn backups(&self) -> PathBuf {
		self.core().layout().backups_dir(&self.id)
	}

	pub fn write(&self, name: &str, bytes: &[u8]) {
		fs::write(self.saves().join(name), bytes).expect("write a save file");
	}

	pub fn read(&self, name: &str) -> Vec<u8> {
		fs::read(self.saves().join(name)).expect("read a save file")
	}

	/// Names of the entries of `saves/`, sorted.
	pub fn names(&self) -> Vec<String> {
		dir_names(&self.saves())
	}

	/// A backup written the way the core writes one, for tests of the readers.
	pub fn make_backup(&self, id: &str, reason: &str, files: &[(&str, &[u8])]) -> PathBuf {
		self.make_backup_for(id, reason, None, files)
	}

	pub fn make_backup_for(
		&self,
		id: &str,
		reason: &str,
		build_id: Option<&str>,
		files: &[(&str, &[u8])],
	) -> PathBuf {
		let dir = self.backups().join(id);
		fs::create_dir_all(&dir).expect("backup dir");
		let mut listed = Vec::new();
		for (name, bytes) in files {
			fs::write(dir.join(name), bytes).expect("backup file");
			listed.push(json!({
				"name": name, "size": bytes.len(), "sha256": sha256_hex(bytes),
			}));
		}
		let manifest = json!({
			"schema_version": 1,
			"backup_id": id,
			"created_at": format!(
				"{}-{}-{}T{}:{}:{}Z",
				&id[0..4], &id[4..6], &id[6..8], &id[9..11], &id[11..13], &id[13..15]
			),
			"reason": reason,
			"game_id": GAME,
			"build_id": build_id,
			"files": listed,
		});
		fs::write(
			dir.join("backup-manifest.json"),
			serde_json::to_vec_pretty(&manifest).expect("json"),
		)
		.expect("manifest");
		dir
	}
}

pub fn sha256_hex(bytes: &[u8]) -> String {
	Sha256::digest(bytes)
		.iter()
		.fold(String::new(), |mut out, b| {
			let _ = write!(out, "{b:02x}");
			out
		})
}

pub fn dir_names(dir: &Path) -> Vec<String> {
	let mut names: Vec<String> = fs::read_dir(dir)
		.expect("read dir")
		.map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
		.collect();
	names.sort();
	names
}

/// A repeating pattern with a sentinel, `len` bytes long.
pub fn pattern(len: usize, seed: u8) -> Vec<u8> {
	let mut bytes: Vec<u8> = (0..len)
		.map(|i| u8::try_from(i % 251).unwrap_or(0).wrapping_add(seed))
		.collect();
	let sentinel = b"SYNTHETIC-SAVE";
	let n = sentinel.len().min(bytes.len());
	bytes[..n].copy_from_slice(&sentinel[..n]);
	bytes
}

type Hook = Box<dyn Fn(&Path) + Send + Sync>;

/// Faults for the saves operations; every field is changed through a shared reference.
#[derive(Default)]
pub struct TestFaults {
	/// A fixed clock (RFC 3339 UTC).
	pub clock: Mutex<Option<String>>,
	/// When set, the clock runs one second per call from 2026-11-28T12:00:00Z.
	pub ticking: AtomicBool,
	pub ticks: AtomicUsize,
	/// The nth open of a source fails (1-based; 0 never).
	pub fail_open_at: AtomicUsize,
	pub opens: AtomicUsize,
	/// The nth wrapped reader fails on its first read (1-based; 0 never).
	pub fail_read_at: AtomicUsize,
	pub readers: AtomicUsize,
	/// The nth commit fails (1-based; 0 never).
	pub fail_commit_at: AtomicUsize,
	pub commits: AtomicUsize,
	/// A path created just before the next commit, as a racing process would.
	pub race_before_commit: Mutex<Option<PathBuf>>,
	/// Every wrapped reader yields this many extra bytes at the end, as a growing file would.
	pub extra_bytes: AtomicUsize,
	/// Temporary files report a full disk after this many bytes.
	pub disk_full_after: Mutex<Option<usize>>,
	/// Age after which a manifest-less backup directory is stale.
	pub stale_age: Mutex<Option<Duration>>,
	/// Called with each directory the core creates.
	pub on_dir_created: Mutex<Option<Hook>>,
}

struct FailingReader;

impl Read for FailingReader {
	fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
		Err(io::Error::other("injected read failure"))
	}
}

impl SavesFaults for TestFaults {
	fn clock(&self) -> Option<String> {
		if let Some(t) = self.clock.lock().expect("lock").clone() {
			return Some(t);
		}
		if self.ticking.load(Ordering::SeqCst) {
			let n = self.ticks.fetch_add(1, Ordering::SeqCst);
			return Some(format!("2026-11-28T12:{:02}:{:02}Z", n / 60, n % 60));
		}
		None
	}

	fn before_open(&self, _name: &str) -> io::Result<()> {
		let n = self.opens.fetch_add(1, Ordering::SeqCst) + 1;
		if n == self.fail_open_at.load(Ordering::SeqCst) {
			return Err(io::Error::other("injected open failure"));
		}
		Ok(())
	}

	fn wrap_reader(&self, _name: &str, reader: Box<dyn Read>) -> Box<dyn Read> {
		let n = self.readers.fetch_add(1, Ordering::SeqCst) + 1;
		if n == self.fail_read_at.load(Ordering::SeqCst) {
			return Box::new(FailingReader);
		}
		let extra = self.extra_bytes.load(Ordering::SeqCst) as u64;
		if extra > 0 {
			return Box::new(reader.chain(io::repeat(7).take(extra)));
		}
		reader
	}

	fn after_dir_created(&self, dir: &Path) {
		if let Some(hook) = self.on_dir_created.lock().expect("lock").as_ref() {
			hook(dir);
		}
	}

	fn before_commit(&self, _target: &Path) -> io::Result<()> {
		if let Some(path) = self.race_before_commit.lock().expect("lock").take() {
			fs::write(path, b"the racing file").expect("race file");
		}
		let n = self.commits.fetch_add(1, Ordering::SeqCst) + 1;
		if n == self.fail_commit_at.load(Ordering::SeqCst) {
			return Err(io::Error::other("injected commit failure"));
		}
		Ok(())
	}

	fn stale_age(&self) -> Option<Duration> {
		*self.stale_age.lock().expect("lock")
	}

	fn disk_full_after(&self) -> Option<usize> {
		*self.disk_full_after.lock().expect("lock")
	}
}

impl TestFaults {
	/// Resets the counters, so a test can count from the next operation.
	pub fn reset_counters(&self) {
		for c in [&self.opens, &self.readers, &self.commits] {
			c.store(0, Ordering::SeqCst);
		}
	}
}

impl Rig {
	/// A rig whose core has the given faults installed.
	pub fn with_faults() -> (Self, Arc<TestFaults>) {
		let faults = Arc::new(TestFaults::default());
		let rig = Self::with_deps(|deps| deps.with_saves_faults(faults.clone()));
		(rig, faults)
	}

	/// Every path under `saves/`, relative, sorted: names, for a snapshot comparison.
	pub fn tree(&self) -> Vec<String> {
		fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
			for entry in fs::read_dir(dir).expect("read dir") {
				let path = entry.expect("entry").path();
				let rel = path
					.strip_prefix(base)
					.expect("inside")
					.to_string_lossy()
					.replace('\u{5c}', "/");
				out.push(rel);
				if path.is_dir() {
					walk(&path, base, out);
				}
			}
		}
		let mut out = Vec::new();
		walk(&self.saves(), &self.saves(), &mut out);
		out.sort();
		out
	}
}

/// Holds the game lock of `id` on another thread until dropped, as a running game would.
pub struct LockHolder {
	release: Option<std::sync::mpsc::Sender<()>>,
	thread: Option<std::thread::JoinHandle<()>>,
}

impl LockHolder {
	pub fn hold(data_dir: &Path, id: &GameId) -> Self {
		let (release, wait) = std::sync::mpsc::channel::<()>();
		let (held_tx, held_rx) = std::sync::mpsc::channel::<()>();
		let (dir, id) = (data_dir.to_path_buf(), id.clone());
		let thread = std::thread::spawn(move || {
			let layout = reforgeon_core::DataDirLayout::new(dir);
			let _guard = reforgeon_core::LockManager::new(&layout)
				.acquire(&reforgeon_core::LockName::Game(id))
				.expect("hold the game lock");
			held_tx.send(()).expect("announce");
			let _ = wait.recv();
		});
		held_rx.recv().expect("the lock is held");
		Self {
			release: Some(release),
			thread: Some(thread),
		}
	}
}

impl Drop for LockHolder {
	fn drop(&mut self) {
		drop(self.release.take());
		if let Some(t) = self.thread.take() {
			let _ = t.join();
		}
	}
}

/// `path` written relative to the working directory (with `..` hops), when both share a root.
pub fn relative_from_cwd(path: &Path) -> Option<PathBuf> {
	let cwd = std::env::current_dir().ok()?;
	let parts: Vec<_> = path.components().collect();
	if cwd.components().next() != parts.first().copied() {
		return None;
	}
	let mut relative = PathBuf::new();
	for _ in 1..cwd.components().count() {
		relative.push("..");
	}
	for part in &parts[1..] {
		relative.push(part.as_os_str());
	}
	Some(relative)
}
