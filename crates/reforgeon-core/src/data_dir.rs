//! The one place that chooses the data directory for both programs, and migrates the directory
//! of the old name (ADR-0019 rules 2 and 3, EPIC-028).
//!
//! Order of choice: `--data-dir`, then `REFORGEON_DATA_DIR` (or its deprecated spelling), then the
//! per-user location of the system. Only the default location is ever migrated: an explicit
//! directory is used as given and never triggers a migration.
//!
//! Migration, only when the default `reforgeon` directory is missing and the sibling `ps2-reforge`
//! exists:
//!
//! 1. refuse when the old directory or the target is a link or a reparse point;
//! 2. write a marker file inside the old directory, so that a crash can be resumed;
//! 3. rename the old directory to the new name, which is one atomic step because both share a
//!    parent. Nothing is copied and nothing is deleted. If the rename fails the old directory
//!    keeps being used and the reason is reported;
//! 4. rewrite the absolute paths that the stored files keep and that point into the old
//!    directory (`image_path` of the library, `paths.library_dirs` of the settings), each with
//!    the atomic writer. Then remove the marker. A crash before that is finished by the next
//!    start.
//!
//! Folders of the removed external engine (`engine/`) move with the directory and are not
//! looked at. A marker written by an earlier version has other content; only its presence counts.
//!
//! If both directories exist the new one is used and the old one is only reported (`doctor`).
//!
//! Programs that start together take turns through a lock file next to both directories (inside
//! the directory it would stop the rename on Windows). It is exclusive while one of them
//! migrates, so the others wait until the stored paths are rewritten. A program that keeps the
//! old directory holds it shared until it exits ([`Resolved::in_use`]), so no other one renames
//! the directory under it. A version from before the rename does not know this lock, so a job
//! lock it holds inside the old directory stops the migration too.
//! The caller shows [`Migration`] to the user; the fixed sentences never repeat a path.

use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crate::atomic::write_atomic;
use crate::env_fallback;
use crate::error::CoreError;
use crate::layout::DataDirLayout;
use crate::library::LibraryStore;
use crate::locks::{LockManager, LockName};
use crate::schema::presence;
use crate::settings::MAX_FILE_BYTES;

/// Name of the data directory.
pub const DIR_NAME: &str = "reforgeon";
/// Name the directory had before ADR-0019; kept only to find and report it.
pub const LEGACY_DIR_NAME: &str = "ps2-reforge";
/// Name of the marker file that makes a half-finished migration resumable.
const MARKER_NAME: &str = ".reforgeon-migration";
/// Name of the lock file next to both directories. It is removed when the migration is done.
const TURN_NAME: &str = ".reforgeon-migration.lock";
/// How long a start waits for the one that is migrating: longer than its two lock timeouts.
const TURN_TIMEOUT: Duration = Duration::from_secs(30);
const TURN_POLL: Duration = Duration::from_millis(10);
/// Name of the environment variable that chooses the directory.
pub const DATA_DIR_VAR: &str = "REFORGEON_DATA_DIR";

/// Operating system family, for the per-user location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
	Windows,
	Linux,
	MacOs,
}

impl Platform {
	/// The platform this binary was built for. Other targets use the Linux layout.
	#[must_use]
	pub fn current() -> Self {
		if cfg!(windows) {
			Self::Windows
		} else if cfg!(target_os = "macos") {
			Self::MacOs
		} else {
			Self::Linux
		}
	}
}

/// Why no directory could be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocateError {
	/// `--data-dir` was given with an empty value (BUG-008).
	EmptyFlag,
	/// The variable the default location is built from is not set.
	MissingBase(&'static str),
}

impl std::fmt::Display for LocateError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::EmptyFlag => f.write_str("--data-dir requires a non-empty value"),
			Self::MissingBase(var) => write!(
				f,
				"cannot choose a data directory: {var} is not set; pass --data-dir or set {DATA_DIR_VAR}"
			),
		}
	}
}

impl std::error::Error for LocateError {}

/// The directory chosen from the flag, the environment and the platform, before any file system
/// access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
	pub path: PathBuf,
	/// True for `--data-dir` and `REFORGEON_DATA_DIR`: such a directory is never migrated.
	pub explicit: bool,
	/// Warnings about a deprecated variable name that was read.
	pub warnings: Vec<String>,
}

/// What happened to the old directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Migration {
	/// An explicit directory, or no old directory to look at.
	NotNeeded,
	/// The old directory was renamed (or a half-finished migration was resumed).
	Migrated {
		/// Stored paths that were rewritten from the old directory to the new one.
		paths_rewritten: usize,
		/// True when a stored file could not be rewritten; the next start tries again.
		paths_pending: bool,
	},
	/// The old directory keeps being used; nothing was moved.
	Kept(KeptReason),
	/// Both directories exist: the new one is used and the old one is left untouched.
	LegacyLeftover,
}

impl Migration {
	/// The sentence to show the user, when there is one. It never repeats a path.
	#[must_use]
	pub fn notice(&self) -> Option<String> {
		match self {
			Self::NotNeeded | Self::LegacyLeftover => None,
			Self::Migrated { paths_pending, .. } => {
				let mut text = String::from(
					"the data directory was renamed to reforgeon (nothing was copied or deleted)",
				);
				if *paths_pending {
					text.push_str(
						"; some stored paths could not be updated yet and are tried again at the next start",
					);
				}
				Some(text)
			}
			Self::Kept(reason) => Some(format!(
				"warning: {}; the old directory keeps being used",
				reason.as_str()
			)),
		}
	}
}

/// Why the old directory was not renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptReason {
	/// The old directory is a link or a reparse point.
	SourceIsLink,
	/// The new name is a dangling link or a reparse point.
	TargetIsLink,
	/// The old directory cannot be inspected or the marker cannot be written into it.
	NotWritable,
	/// Another program is using the old directory.
	InUse,
	/// The rename failed; the kind is the operating system's reason.
	RenameFailed(io::ErrorKind),
}

impl KeptReason {
	/// A fixed sentence that never repeats a path.
	#[must_use]
	pub fn as_str(&self) -> &'static str {
		match self {
			Self::SourceIsLink => "the old data directory is a link, so it was not renamed",
			Self::TargetIsLink => "the new data directory name is a link, so nothing was renamed",
			Self::NotWritable => "the old data directory cannot be written, so it was not renamed",
			Self::InUse => "another program is using the old data directory, so it was not renamed",
			Self::RenameFailed(_) => "the old data directory could not be renamed",
		}
	}
}

/// The directory to use and what the migration did.
#[derive(Debug)]
pub struct Resolved {
	pub path: PathBuf,
	pub migration: Migration,
	pub warnings: Vec<String>,
	/// Set when the old directory keeps being used. The caller keeps it until it no longer uses
	/// the directory: while it lives, no other program renames the directory.
	pub in_use: Option<File>,
}

/// Chooses the directory without touching the file system.
///
/// `get` reads one environment variable. An empty value counts as unset.
///
/// # Errors
/// [`LocateError`] when the flag is empty or the default location cannot be built.
pub fn locate(
	flag: Option<&Path>,
	get: &dyn Fn(&str) -> Option<String>,
	platform: Platform,
) -> Result<Location, LocateError> {
	if let Some(dir) = flag {
		if dir.as_os_str().is_empty() {
			return Err(LocateError::EmptyFlag);
		}
		return Ok(Location {
			path: dir.to_path_buf(),
			explicit: true,
			warnings: Vec::new(),
		});
	}
	if let Some(found) = env_fallback::lookup(get, DATA_DIR_VAR) {
		return Ok(Location {
			path: PathBuf::from(found.value),
			explicit: true,
			warnings: found.warning.into_iter().collect(),
		});
	}
	let need = |var: &'static str| {
		get(var)
			.filter(|v| !v.is_empty())
			.map(PathBuf::from)
			.ok_or(LocateError::MissingBase(var))
	};
	let path = match platform {
		Platform::Windows => need("LOCALAPPDATA")?.join(DIR_NAME),
		Platform::MacOs => need("HOME")?
			.join("Library")
			.join("Application Support")
			.join(DIR_NAME),
		Platform::Linux => match get("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
			// The XDG specification says a relative path is invalid and shall be ignored. The check
			// is textual so that it gives the same answer on every host.
			Some(base) if base.starts_with('/') => PathBuf::from(base).join(DIR_NAME),
			_ => need("HOME")?.join(".local").join("share").join(DIR_NAME),
		},
	};
	Ok(Location {
		path,
		explicit: false,
		warnings: Vec::new(),
	})
}

/// [`locate`] followed by [`migrate`]: the single resolver of both programs.
///
/// # Errors
/// [`LocateError`], as [`locate`].
pub fn resolve(
	flag: Option<&Path>,
	get: &dyn Fn(&str) -> Option<String>,
	platform: Platform,
) -> Result<Resolved, LocateError> {
	Ok(migrate(&locate(flag, get, platform)?))
}

/// The old directory next to `new`, when `new` is the default directory.
#[must_use]
pub fn legacy_sibling(new: &Path) -> Option<PathBuf> {
	if new.file_name() != Some(OsStr::new(DIR_NAME)) {
		return None;
	}
	Some(new.parent()?.join(LEGACY_DIR_NAME))
}

#[derive(Debug, PartialEq, Eq)]
enum Entry {
	Missing,
	Dir,
	/// A link, a reparse point, or anything that must not be followed.
	Link,
	/// A file or something else that is not a directory.
	Other,
	Unreadable,
}

fn is_reparse(meta: &fs::Metadata) -> bool {
	#[cfg(windows)]
	{
		use std::os::windows::fs::MetadataExt;
		const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
		meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
	}
	#[cfg(not(windows))]
	{
		let _ = meta;
		false
	}
}

fn probe(path: &Path) -> Entry {
	match fs::symlink_metadata(path) {
		Ok(meta) if meta.file_type().is_symlink() || is_reparse(&meta) => Entry::Link,
		Ok(meta) if meta.is_dir() => Entry::Dir,
		Ok(_) => Entry::Other,
		Err(e) if e.kind() == io::ErrorKind::NotFound => Entry::Missing,
		Err(_) => Entry::Unreadable,
	}
}

/// What to do about the two names.
enum Plan {
	/// Use the new directory; there is nothing to migrate.
	Settled(Migration),
	/// Keep using the old directory.
	Keep(KeptReason),
	Rename,
	/// The rename is done; the stored paths may not be.
	Resume,
}

fn plan(old: &Path, new: &Path) -> Plan {
	// The old name is looked at first: a rename in between shows both names, never neither.
	let (old_entry, new_entry) = (probe(old), probe(new));
	match (new_entry, old_entry) {
		(Entry::Dir, _) if new.join(MARKER_NAME).is_file() => Plan::Resume,
		// A link that leads to a directory (or a directory that is a reparse point, such as a
		// cloud placeholder) is a new directory in use: both exist.
		(Entry::Link, Entry::Dir) if !new.is_dir() => Plan::Keep(KeptReason::TargetIsLink),
		(Entry::Dir | Entry::Other | Entry::Link, Entry::Dir | Entry::Link | Entry::Other) => {
			Plan::Settled(Migration::LegacyLeftover)
		}
		(Entry::Missing, Entry::Dir) => Plan::Rename,
		(Entry::Missing, Entry::Link) => Plan::Keep(KeptReason::SourceIsLink),
		(Entry::Missing, Entry::Unreadable) => Plan::Keep(KeptReason::NotWritable),
		_ => Plan::Settled(Migration::NotNeeded),
	}
}

/// Opens the lock file next to `new`. A link in its place is not followed.
fn open_turn(new: &Path) -> Option<(PathBuf, File)> {
	let path = new.with_file_name(TURN_NAME);
	if !matches!(probe(&path), Entry::Missing | Entry::Other) {
		return None;
	}
	let mut options = fs::OpenOptions::new();
	options.read(true).write(true).create(true).truncate(false);
	#[cfg(unix)]
	{
		use std::os::unix::fs::OpenOptionsExt;
		options.mode(0o600);
	}
	let file = options.open(&path).ok()?;
	Some((path, file))
}

/// True when a program holds a job lock inside `old`.
fn has_running_job(old: &Path) -> bool {
	let layout = DataDirLayout::new(old);
	let Ok(entries) = layout
		.confine(&layout.locks_dir())
		.and_then(|dir| fs::read_dir(dir).map_err(|e| CoreError::from_io(&e, "read locks")))
	else {
		return false;
	};
	entries.flatten().any(|entry| {
		let name = entry.file_name();
		let name = name.to_string_lossy();
		(name.ends_with(".lock") || name.ends_with(".alive"))
			&& entry.file_type().is_ok_and(|kind| kind.is_file())
			&& fs::OpenOptions::new()
				.read(true)
				.write(true)
				.open(entry.path())
				.is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
	})
}

/// Migrates the old directory when the location is the default one. See the module comment.
#[must_use]
pub fn migrate(location: &Location) -> Resolved {
	let new = &location.path;
	let resolved = |path: &Path, migration, in_use| Resolved {
		path: path.to_path_buf(),
		migration,
		warnings: location.warnings.clone(),
		in_use,
	};
	let old = match legacy_sibling(new) {
		Some(old) if !location.explicit => old,
		_ => return resolved(new, Migration::NotNeeded, None),
	};
	let deadline = Instant::now() + TURN_TIMEOUT;
	loop {
		if let Plan::Settled(migration) = plan(&old, new) {
			return resolved(new, migration, None);
		}
		let Some((turn_path, turn)) = open_turn(new) else {
			break;
		};
		let reason = match turn.try_lock() {
			Ok(()) => {
				let outcome = match plan(&old, new) {
					Plan::Settled(migration) => resolved(new, migration, None),
					Plan::Resume => resolved(new, finish(&old, new), None),
					Plan::Rename => rename_old_to_new(&old, new, location),
					Plan::Keep(reason) => resolved(&old, Migration::Kept(reason), None),
				};
				let Migration::Kept(reason) = outcome.migration else {
					// Whoever waits on the removed file finds the new directory in place.
					let _ = fs::remove_file(turn_path);
					return outcome;
				};
				// An exclusive lock cannot become a shared one in one step, so another start may
				// migrate in between: the names are looked at again below.
				let _ = turn.unlock();
				while turn.try_lock_shared().is_err() && Instant::now() < deadline {
					thread::sleep(TURN_POLL);
				}
				reason
			}
			Err(TryLockError::WouldBlock) if turn.try_lock_shared().is_ok() => {
				// Nobody is migrating: the other holders keep using the old directory.
				KeptReason::InUse
			}
			Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
				thread::sleep(TURN_POLL);
				continue;
			}
			Err(_) => break,
		};
		return match plan(&old, new) {
			Plan::Settled(migration) => resolved(new, migration, None),
			Plan::Resume => resolved(new, finish(&old, new), None),
			Plan::Keep(reason) => resolved(&old, Migration::Kept(reason), Some(turn)),
			Plan::Rename => resolved(&old, Migration::Kept(reason), Some(turn)),
		};
	}
	// There is no turn to take (a parent that cannot be written, a file system without locks, or
	// a start that hangs while it migrates), so nothing is renamed.
	match plan(&old, new) {
		Plan::Settled(migration) => resolved(new, migration, None),
		Plan::Resume => resolved(new, finish(&old, new), None),
		Plan::Keep(reason) => resolved(&old, Migration::Kept(reason), None),
		Plan::Rename => resolved(&old, Migration::Kept(KeptReason::NotWritable), None),
	}
}

/// The part of the migration after the rename. Each stored file has its own lock, and doing it
/// twice changes nothing.
fn finish(old: &Path, new: &Path) -> Migration {
	let paths = rewrite_stored_paths(new, old);
	if paths.complete {
		let _ = fs::remove_file(new.join(MARKER_NAME));
	}
	Migration::Migrated {
		paths_rewritten: paths.rewritten,
		paths_pending: !paths.complete,
	}
}

/// Writes a new marker, replacing one that an earlier attempt left behind.
fn write_marker(marker: &Path) -> io::Result<()> {
	match fs::remove_file(marker) {
		Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
		_ => {}
	}
	let file = fs::OpenOptions::new()
		.write(true)
		.create_new(true)
		.open(marker)?;
	// The rename must not reach the disk before the marker.
	file.sync_all()
}

fn rename_old_to_new(old: &Path, new: &Path, location: &Location) -> Resolved {
	let kept = |reason| Resolved {
		path: old.to_path_buf(),
		migration: Migration::Kept(reason),
		warnings: location.warnings.clone(),
		in_use: None,
	};
	if has_running_job(old) {
		return kept(KeptReason::InUse);
	}
	let marker = old.join(MARKER_NAME);
	if write_marker(&marker).is_err() {
		// Half a marker in a directory that is kept would be of no use.
		let _ = fs::remove_file(&marker);
		return lost_race(old, new, location).unwrap_or_else(|| kept(KeptReason::NotWritable));
	}
	if let Err(e) = fs::rename(old, new) {
		let _ = fs::remove_file(&marker);
		return lost_race(old, new, location)
			.unwrap_or_else(|| kept(KeptReason::RenameFailed(e.kind())));
	}
	Resolved {
		path: new.to_path_buf(),
		migration: finish(old, new),
		warnings: location.warnings.clone(),
		in_use: None,
	}
}

/// Another program renamed the old directory or created the new one between the probe and this
/// call. The new one wins; using an old name that is gone would make the core create an empty
/// directory under it.
fn lost_race(old: &Path, new: &Path, location: &Location) -> Option<Resolved> {
	(probe(new) == Entry::Dir).then(|| Resolved {
		path: new.to_path_buf(),
		migration: if probe(old) == Entry::Missing {
			Migration::NotNeeded
		} else {
			Migration::LegacyLeftover
		},
		warnings: location.warnings.clone(),
		in_use: None,
	})
}

struct Rewrite {
	rewritten: usize,
	complete: bool,
}

/// Rewrites the stored absolute paths that point into `old` so that they point into `new`.
/// Idempotent: a path that no longer starts with `old` is left alone.
fn rewrite_stored_paths(new: &Path, old: &Path) -> Rewrite {
	let layout = DataDirLayout::new(new);
	let mut outcome = Rewrite {
		rewritten: 0,
		complete: true,
	};
	for step in [
		rewrite_settings(&layout, new, old),
		rewrite_library(&layout, new, old),
	] {
		match step {
			Ok(count) => outcome.rewritten += count,
			Err(()) => outcome.complete = false,
		}
	}
	outcome
}

fn rewrite_settings(layout: &DataDirLayout, new: &Path, old: &Path) -> Result<usize, ()> {
	let path = layout.config_path();
	// A file that cannot be looked at is not an absent one: the step is then left for the next start.
	if !presence(fs::symlink_metadata(&path).map(|_| ())).map_err(|_| ())? {
		return Ok(0);
	}
	// Taken before the read: a setting changed while this waits for the lock must be kept.
	let _lock = LockManager::new(layout)
		.acquire(&LockName::Settings)
		.map_err(|_| ())?;
	let meta = fs::metadata(&path).map_err(|_| ())?;
	if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
		return Err(());
	}
	let text = fs::read_to_string(&path).map_err(|_| ())?;
	let mut table: toml::Table = text.parse().map_err(|_| ())?;
	let mut count = 0;
	if let Some(toml::Value::Table(paths)) = table.get_mut("paths")
		&& let Some(toml::Value::Array(dirs)) = paths.get_mut("library_dirs")
	{
		for dir in dirs.iter_mut() {
			if let toml::Value::String(text) = dir
				&& let Some(rebased) = rebase(text, old, new)
			{
				*text = rebased;
				count += 1;
			}
		}
	}
	if count > 0 {
		let bytes = toml::to_string(&table).map_err(|_| ())?;
		write_atomic(&path, bytes.as_bytes()).map_err(|_| ())?;
	}
	Ok(count)
}

fn rewrite_library(layout: &DataDirLayout, new: &Path, old: &Path) -> Result<usize, ()> {
	if !presence(fs::symlink_metadata(layout.library_path()).map(|_| ())).map_err(|_| ())? {
		return Ok(0);
	}
	let store = LibraryStore::unchecked(layout);
	let _lock = store.locks.acquire(&LockName::Library).map_err(|_| ())?;
	let mut index = store.load_index().map_err(|_| ())?;
	let mut count = 0;
	for entry in &mut index.games {
		if let Some(rebased) = rebase(&entry.image_path, old, new) {
			entry.image_path = rebased;
			count += 1;
		}
	}
	if count > 0 {
		store.save_index(&index).map_err(|_| ())?;
	}
	Ok(count)
}

fn same_component(a: Component<'_>, b: Component<'_>) -> bool {
	if cfg!(windows) {
		a.as_os_str()
			.to_string_lossy()
			.eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
	} else {
		a == b
	}
}

/// `stored` with the leading `old` replaced by `new`, when it points into `old`.
fn rebase(stored: &str, old: &Path, new: &Path) -> Option<String> {
	let mut rest = Path::new(stored).components();
	for expected in old.components() {
		if !same_component(rest.next()?, expected) {
			return None;
		}
	}
	Some(new.join(rest.as_path()).to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn reader<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
		move |key| {
			pairs
				.iter()
				.find(|(k, _)| *k == key)
				.map(|(_, v)| (*v).to_owned())
		}
	}

	#[test]
	fn locate_uses_the_per_user_location_of_each_system() {
		let get = reader(&[
			("LOCALAPPDATA", "C:\\Users\\u\\AppData\\Local"),
			("HOME", "/home/u"),
		]);
		let at = |platform| locate(None, &get, platform).map(|l| (l.path, l.explicit));
		assert_eq!(
			at(Platform::Windows),
			Ok((
				PathBuf::from("C:\\Users\\u\\AppData\\Local").join("reforgeon"),
				false
			))
		);
		assert_eq!(
			at(Platform::Linux),
			Ok((
				PathBuf::from("/home/u").join(".local/share/reforgeon"),
				false
			))
		);
		assert_eq!(
			at(Platform::MacOs),
			Ok((
				PathBuf::from("/home/u").join("Library/Application Support/reforgeon"),
				false
			))
		);
	}

	#[test]
	fn locate_prefers_an_absolute_xdg_data_home_and_ignores_a_relative_one() {
		let get = reader(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/u")]);
		assert_eq!(
			locate(None, &get, Platform::Linux).map(|l| l.path),
			Ok(PathBuf::from("/data").join("reforgeon"))
		);
		let get = reader(&[("XDG_DATA_HOME", "relative"), ("HOME", "/home/u")]);
		assert_eq!(
			locate(None, &get, Platform::Linux).map(|l| l.path),
			Ok(PathBuf::from("/home/u").join(".local/share/reforgeon"))
		);
	}

	#[test]
	fn locate_precedence_is_flag_then_environment_then_default() {
		let get = reader(&[("REFORGEON_DATA_DIR", "from-env"), ("HOME", "/h")]);
		let flag = PathBuf::from("from-flag");
		let by_flag = locate(Some(&flag), &get, Platform::Linux);
		assert_eq!(by_flag.map(|l| (l.path, l.explicit)), Ok((flag, true)));
		let by_env = locate(None, &get, Platform::Linux);
		assert_eq!(
			by_env.map(|l| (l.path, l.explicit)),
			Ok((PathBuf::from("from-env"), true))
		);
		let get = reader(&[("REFORGEON_DATA_DIR", ""), ("HOME", "/h")]);
		assert_eq!(
			locate(None, &get, Platform::Linux).map(|l| (l.path, l.explicit)),
			Ok((PathBuf::from("/h").join(".local/share/reforgeon"), false))
		);
	}

	#[test]
	fn locate_errors_keep_their_sentences() {
		let get = reader(&[]);
		assert_eq!(
			locate(Some(Path::new("")), &get, Platform::Linux),
			Err(LocateError::EmptyFlag)
		);
		let err = locate(None, &get, Platform::Windows).unwrap_err();
		assert_eq!(
			err.to_string(),
			"cannot choose a data directory: LOCALAPPDATA is not set; pass --data-dir or set REFORGEON_DATA_DIR"
		);
	}

	use crate::compat::CompatLevel;
	use crate::records::{LibraryEntry, LibraryFile};
	use crate::schema::Extra;
	use crate::state::GameState;

	/// A parent directory with the new and old names inside it. Every test works under it, never
	/// under the real per-user location.
	struct Parent {
		_dir: tempfile::TempDir,
		new: PathBuf,
		old: PathBuf,
	}

	fn parent() -> Parent {
		let dir = tempfile::tempdir().expect("temporary parent");
		let root = dir.path().to_path_buf();
		Parent {
			new: root.join(DIR_NAME),
			old: root.join(LEGACY_DIR_NAME),
			_dir: dir,
		}
	}

	/// A migration that rewrote `paths_rewritten` paths.
	fn migrated(paths_rewritten: usize, paths_pending: bool) -> Migration {
		Migration::Migrated {
			paths_rewritten,
			paths_pending,
		}
	}

	fn default_location(new: &Path) -> Location {
		Location {
			path: new.to_path_buf(),
			explicit: false,
			warnings: Vec::new(),
		}
	}

	fn write(path: &Path, text: &str) {
		fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
		fs::write(path, text).expect("write");
	}

	fn entry(image_path: &str) -> LibraryEntry {
		LibraryEntry {
			game_id: "SCUS-97481".to_owned(),
			title: None,
			image_path: image_path.to_owned(),
			image_sha256: "0".repeat(64),
			image_format: "iso".to_owned(),
			added_at: "2026-01-01T00:00:00Z".to_owned(),
			state: GameState::Imported,
			base_state: None,
			last_error: None,
			latest_build_id: None,
			compat_level: CompatLevel::new(1).expect("level"),
			last_played_at: None,
			extra: Extra::new(),
		}
	}

	fn store_library(root: &Path, image_paths: &[String]) {
		let store = LibraryStore::unchecked(&DataDirLayout::new(root));
		let mut file = LibraryFile::empty("2026-01-01T00:00:00Z".to_owned());
		for (index, path) in image_paths.iter().enumerate() {
			let mut item = entry(path);
			item.game_id = format!("SCUS-9748{index}");
			file.games.push(item);
		}
		fs::create_dir_all(root).expect("root");
		store.save_index(&file).expect("save the library");
	}

	fn stored_paths(root: &Path) -> Vec<String> {
		let store = LibraryStore::unchecked(&DataDirLayout::new(root));
		let index = store.load_index().expect("load the library");
		index.games.into_iter().map(|g| g.image_path).collect()
	}

	#[test]
	fn data_dir_old_only_is_renamed_and_keeps_its_content() {
		let p = parent();
		write(&p.old.join("games/SCUS-97481/note.txt"), "kept");
		write(&p.old.join("config.toml"), "[engine]\njobs = 4\n");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.new);
		assert_eq!(resolved.migration, migrated(0, false));
		assert!(
			!p.old.exists(),
			"the old name is gone: it was renamed, not copied"
		);
		assert_eq!(
			fs::read_to_string(p.new.join("games/SCUS-97481/note.txt")).expect("moved"),
			"kept"
		);
		assert_eq!(
			fs::read_to_string(p.new.join("config.toml")).expect("moved"),
			"[engine]\njobs = 4\n"
		);
		assert!(!p.new.join(MARKER_NAME).exists(), "the marker is removed");
	}

	#[test]
	fn data_dir_new_only_is_left_alone() {
		let p = parent();
		write(&p.new.join("config.toml"), "x = 1\n");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.new);
		assert_eq!(resolved.migration, Migration::NotNeeded);
		assert!(!p.old.exists());
	}

	#[test]
	fn data_dir_neither_directory_is_not_created() {
		let p = parent();
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, Migration::NotNeeded);
		assert!(!p.new.exists() && !p.old.exists());
	}

	#[test]
	fn data_dir_both_exist_uses_the_new_one_and_touches_neither() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		write(&p.new.join("library.json"), "new");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.new);
		assert_eq!(resolved.migration, Migration::LegacyLeftover);
		assert_eq!(
			fs::read_to_string(p.old.join("library.json")).expect("old"),
			"old"
		);
		assert_eq!(
			fs::read_to_string(p.new.join("library.json")).expect("new"),
			"new"
		);
		assert!(!p.old.join(MARKER_NAME).exists() && !p.new.join(MARKER_NAME).exists());
	}

	#[test]
	fn data_dir_explicit_directory_never_migrates_the_default_one() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		// The flag and the variable both name a directory that is called like the default one.
		let flag = locate(Some(&p.new), &reader(&[]), Platform::Linux).expect("flag");
		assert!(flag.explicit);
		let var = p.new.to_string_lossy().into_owned();
		let pairs = [("REFORGEON_DATA_DIR", var.as_str())];
		let get = reader(&pairs);
		let env = locate(None, &get, Platform::Linux).expect("env");
		assert!(env.explicit);
		for location in [flag, env] {
			let resolved = migrate(&location);
			assert_eq!(resolved.path, p.new);
			assert_eq!(resolved.migration, Migration::NotNeeded);
		}
		assert!(
			p.old.join("library.json").is_file(),
			"the old directory was not moved"
		);
		assert!(!p.new.exists());
	}

	#[test]
	fn data_dir_the_deprecated_variable_is_explicit_too_and_warns() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		let var = p.new.to_string_lossy().into_owned();
		let pairs = [("REFORGE_DATA_DIR", var.as_str())];
		let get = reader(&pairs);
		let resolved = resolve(None, &get, Platform::Linux).expect("resolve");
		assert_eq!(resolved.migration, Migration::NotNeeded);
		assert_eq!(resolved.warnings.len(), 1);
		assert!(p.old.is_dir() && !p.new.exists());
	}

	#[test]
	fn data_dir_a_refused_rename_keeps_using_the_old_directory() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		// On Windows a directory cannot be renamed while a file inside it is open without delete
		// sharing; on Unix the parent loses its write permission.
		#[cfg(windows)]
		let _guard = {
			use std::os::windows::fs::OpenOptionsExt;
			fs::OpenOptions::new()
				.read(true)
				.share_mode(1) // FILE_SHARE_READ only
				.open(p.old.join("library.json"))
				.expect("hold the file open")
		};
		#[cfg(unix)]
		let _restore = {
			use std::os::unix::fs::PermissionsExt;
			struct Restore(PathBuf);
			impl Drop for Restore {
				fn drop(&mut self) {
					let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
				}
			}
			let parent_dir = p.old.parent().expect("parent").to_path_buf();
			fs::set_permissions(&parent_dir, fs::Permissions::from_mode(0o555)).expect("lock");
			Restore(parent_dir)
		};
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.old, "the old directory keeps being used");
		assert!(
			matches!(resolved.migration, Migration::Kept(_)),
			"{:?}",
			resolved.migration
		);
		assert!(!p.new.exists());
		assert!(p.old.join("library.json").is_file());
		assert!(
			!p.old.join(MARKER_NAME).exists(),
			"no marker is left behind"
		);
	}

	#[cfg(unix)]
	#[test]
	fn data_dir_refuses_a_link_as_source_or_target() {
		use std::os::unix::fs::symlink;
		let elsewhere = tempfile::tempdir().expect("elsewhere");
		let p = parent();
		symlink(elsewhere.path(), &p.old).expect("link as the old directory");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(
			resolved.migration,
			Migration::Kept(KeptReason::SourceIsLink)
		);
		assert!(!p.new.exists());
		fs::remove_file(&p.old).expect("unlink");
		write(&p.old.join("library.json"), "old");
		symlink(elsewhere.path().join("dangling"), &p.new).expect("dangling target");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(
			resolved.migration,
			Migration::Kept(KeptReason::TargetIsLink)
		);
		assert_eq!(resolved.path, p.old);
		assert!(p.old.join("library.json").is_file());
	}

	#[test]
	fn data_dir_stored_paths_into_the_old_directory_are_rewritten_and_others_are_not() {
		let p = parent();
		let inside = p
			.old
			.join("elsewhere-inside")
			.to_string_lossy()
			.into_owned();
		let outside = tempfile::tempdir().expect("outside");
		let outside_text = outside
			.path()
			.join("disc.iso")
			.to_string_lossy()
			.into_owned();
		let lookalike = format!("{}-other/disc.iso", p.old.to_string_lossy());
		store_library(
			&p.old,
			&[inside.clone(), outside_text.clone(), lookalike.clone()],
		);
		let config = format!(
			"[paths]\nlibrary_dirs = [{}, {}]\n",
			toml::Value::String(inside.clone()),
			toml::Value::String(outside_text.clone())
		);
		write(&p.old.join("config.toml"), &config);
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(2, false));
		let moved = p
			.new
			.join("elsewhere-inside")
			.to_string_lossy()
			.into_owned();
		assert_eq!(
			stored_paths(&p.new),
			vec![moved.clone(), outside_text.clone(), lookalike]
		);
		let text = fs::read_to_string(p.new.join("config.toml")).expect("config");
		let table: toml::Table = text.parse().expect("toml");
		let dirs = table["paths"]["library_dirs"].as_array().expect("array");
		assert_eq!(dirs[0].as_str(), Some(moved.as_str()));
		assert_eq!(dirs[1].as_str(), Some(outside_text.as_str()));
		// Running the rewrite again changes nothing.
		let again = rewrite_stored_paths(&p.new, &p.old);
		assert_eq!((again.rewritten, again.complete), (0, true));
	}

	#[test]
	fn data_dir_no_stored_path_points_into_the_old_directory_in_the_usual_case() {
		let p = parent();
		let outside = tempfile::tempdir().expect("outside");
		let disc = outside
			.path()
			.join("disc.iso")
			.to_string_lossy()
			.into_owned();
		store_library(&p.old, std::slice::from_ref(&disc));
		write(
			&p.old.join("config.toml"),
			&format!(
				"[paths]\nlibrary_dirs = [{}]\n",
				toml::Value::String(disc.clone())
			),
		);
		let before_library = fs::read(p.old.join("library.json")).expect("library");
		let before_config = fs::read(p.old.join("config.toml")).expect("config");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(0, false));
		// No path pointed in, so no file was rewritten: the bytes are the same.
		assert_eq!(
			fs::read(p.new.join("library.json")).expect("library"),
			before_library
		);
		assert_eq!(
			fs::read(p.new.join("config.toml")).expect("config"),
			before_config
		);
	}

	#[test]
	fn data_dir_an_interrupted_migration_is_finished_by_the_next_start() {
		let p = parent();
		let inside = p.old.join("inside").to_string_lossy().into_owned();
		store_library(&p.new, std::slice::from_ref(&inside));
		// The state after a crash between the rename and the rewrite: the directory has its new
		// name, the marker is still there and the stored path still names the old directory.
		write(&p.new.join(MARKER_NAME), "");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(1, false));
		assert_eq!(
			stored_paths(&p.new),
			vec![p.new.join("inside").to_string_lossy().into_owned()]
		);
		assert!(!p.new.join(MARKER_NAME).exists());
		assert_eq!(
			migrate(&default_location(&p.new)).migration,
			Migration::NotNeeded
		);
	}

	#[test]
	fn data_dir_an_unreadable_stored_file_leaves_the_marker_for_the_next_start() {
		let p = parent();
		write(&p.old.join("library.json"), "{ not json");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(0, true));
		assert_eq!(resolved.path, p.new, "the directory itself was moved");
		assert!(
			p.new.join(MARKER_NAME).is_file(),
			"kept so the rewrite is tried again"
		);
		assert_eq!(
			fs::read_to_string(p.new.join("library.json")).expect("untouched"),
			"{ not json"
		);
	}

	#[test]
	fn data_dir_losing_the_race_to_another_process_uses_the_new_directory() {
		let p = parent();
		// The state after the other process renamed: no old directory, the new one is there.
		write(&p.new.join("library.json"), "new");
		let resolved = rename_old_to_new(&p.old, &p.new, &default_location(&p.new));
		assert_eq!(
			resolved.path, p.new,
			"never the old name, which no longer exists"
		);
		assert_eq!(resolved.migration, Migration::NotNeeded);
		assert!(!p.old.exists(), "no empty old directory is created");
	}

	/// A start that keeps the old directory for a reason that goes away later: a directory is in
	/// the place of the marker. Works the same on every system and for every user.
	fn keep_old_once(p: &Parent) -> Resolved {
		let obstacle = p.old.join(MARKER_NAME);
		fs::create_dir(&obstacle).expect("obstacle");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.old);
		fs::remove_dir(&obstacle).expect("remove the obstacle");
		resolved
	}

	#[test]
	fn data_dir_is_not_renamed_under_a_running_program_that_kept_the_old_one() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		let running = keep_old_once(&p);
		let second = migrate(&default_location(&p.new));
		assert!(running.path.is_dir(), "renamed under a running program");
		assert_eq!(second.path, p.old);
		assert!(matches!(second.migration, Migration::Kept(_)));
		drop((running, second));
		let third = migrate(&default_location(&p.new));
		assert_eq!(third.path, p.new);
		assert!(!p.old.exists() && p.new.join("library.json").is_file());
	}

	#[test]
	fn data_dir_concurrent_starts_agree_on_one_directory_and_lose_nothing() {
		const STARTS: usize = 8;
		for round in 0..40 {
			let p = parent();
			let inside = p.old.join("inside").to_string_lossy().into_owned();
			store_library(&p.old, std::slice::from_ref(&inside));
			write(&p.old.join("games/SCUS-97480/saves/card.ps2"), "save");
			let barrier = std::sync::Barrier::new(STARTS);
			let opened: Vec<(Resolved, Vec<String>)> = std::thread::scope(|scope| {
				let starts: Vec<_> = (0..STARTS)
					.map(|_| {
						scope.spawn(|| {
							barrier.wait();
							let resolved = migrate(&default_location(&p.new));
							// What opening the core does first: it creates the directory.
							DataDirLayout::new(&resolved.path)
								.ensure_dirs()
								.expect("open");
							let seen = stored_paths(&resolved.path);
							(resolved, seen)
						})
					})
					.collect();
				starts
					.into_iter()
					.map(|start| start.join().expect("a start panicked"))
					.collect()
			});
			assert!(
				p.old.exists() != p.new.exists(),
				"round {round}: two directories"
			);
			let live = if p.new.exists() { &p.new } else { &p.old };
			let expected = live.join("inside").to_string_lossy().into_owned();
			for (resolved, seen) in &opened {
				assert_eq!(&resolved.path, live, "round {round}");
				assert_eq!(seen, std::slice::from_ref(&expected), "round {round}");
			}
			assert!(live.join("games/SCUS-97480/saves/card.ps2").is_file());
			assert!(!live.join(MARKER_NAME).exists(), "round {round}: marker");
			drop(opened);
			if p.new.exists() {
				let names: Vec<_> = fs::read_dir(p.new.parent().expect("parent"))
					.expect("list")
					.map(|e| e.expect("entry").file_name())
					.collect();
				assert_eq!(names, [DIR_NAME], "round {round}: nothing is left behind");
			}
		}
	}

	#[test]
	fn data_dir_with_a_job_running_in_the_old_directory_is_not_renamed() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		// A version from before the rename holds this lock while a game runs; the running game
		// saves to an absolute path inside the old directory.
		let id = "SCUS-97481".parse().expect("id");
		let running = LockManager::new(&DataDirLayout::new(&p.old))
			.acquire(&LockName::Game(id))
			.expect("game lock");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.old);
		assert_eq!(resolved.migration, Migration::Kept(KeptReason::InUse));
		assert!(!p.new.exists() && !p.old.join(MARKER_NAME).exists());
		drop((resolved, running));
		assert_eq!(migrate(&default_location(&p.new)).path, p.new);
	}

	#[test]
	fn data_dir_a_refused_rename_uses_the_new_directory_when_it_appeared_meanwhile() {
		let p = parent();
		write(&p.old.join("library.json"), "old");
		write(&p.new.join("library.json"), "new");
		let resolved = rename_old_to_new(&p.old, &p.new, &default_location(&p.new));
		assert_eq!(resolved.path, p.new, "both exist, so the new one wins");
		assert_eq!(resolved.migration, Migration::LegacyLeftover);
		for (dir, text) in [(&p.old, "old"), (&p.new, "new")] {
			let found = fs::read_to_string(dir.join("library.json")).expect("untouched");
			assert_eq!(found, text);
		}
		assert!(!p.old.join(MARKER_NAME).exists());
	}

	#[test]
	fn data_dir_the_path_rewrite_keeps_a_setting_changed_while_it_waits_for_the_lock() {
		let p = parent();
		let inside = p.old.join("inside").to_string_lossy().into_owned();
		let config = |jobs: u8| {
			format!(
				"[engine]\njobs = {jobs}\n\n[paths]\nlibrary_dirs = [{}]\n",
				toml::Value::String(inside.clone())
			)
		};
		write(&p.new.join("config.toml"), &config(4));
		write(&p.new.join(MARKER_NAME), "");
		let guard = LockManager::new(&DataDirLayout::new(&p.new))
			.acquire(&LockName::Settings)
			.expect("settings lock");
		std::thread::scope(|scope| {
			let start = scope.spawn(|| migrate(&default_location(&p.new)));
			std::thread::sleep(std::time::Duration::from_millis(300));
			write(&p.new.join("config.toml"), &config(7));
			drop(guard);
			start.join().expect("start");
		});
		let text = fs::read_to_string(p.new.join("config.toml")).expect("config");
		let table: toml::Table = text.parse().expect("toml");
		assert_eq!(table["engine"]["jobs"].as_integer(), Some(7), "{text}");
		assert!(!text.contains(LEGACY_DIR_NAME), "{text}");
	}

	#[test]
	fn data_dir_an_oversized_settings_file_is_not_read_and_stays_pending() {
		let p = parent();
		let inside = p.old.join("inside").to_string_lossy().into_owned();
		let mut config = format!(
			"[paths]\nlibrary_dirs = [{}]\n#",
			toml::Value::String(inside)
		);
		let limit = usize::try_from(crate::settings::MAX_FILE_BYTES).expect("limit");
		config.push_str(&"x".repeat(limit));
		write(&p.old.join("config.toml"), &config);
		assert_eq!(
			migrate(&default_location(&p.new)).migration,
			migrated(0, true)
		);
		let after = fs::read_to_string(p.new.join("config.toml")).expect("config");
		assert_eq!(after, config, "untouched");
	}

	#[test]
	fn data_dir_a_new_directory_behind_a_working_link_wins_over_the_old_one() {
		let target = tempfile::tempdir().expect("target");
		let p = parent();
		write(&p.old.join("library.json"), "old");
		write(&target.path().join("library.json"), "new");
		let made = crate::test_links::try_dir_link(target.path(), &p.new);
		if !crate::test_links::link_made_or_skip(made) {
			return;
		}
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.path, p.new, "both exist, so the new one wins");
		assert_eq!(resolved.migration, Migration::LegacyLeftover);
		assert!(p.old.join("library.json").is_file());
		assert!(!p.old.join(MARKER_NAME).exists());
		// Only the link itself goes away.
		#[cfg(windows)]
		fs::remove_dir(&p.new).expect("remove the link");
		#[cfg(unix)]
		fs::remove_file(&p.new).expect("remove the link");
		assert!(target.path().join("library.json").is_file());
	}

	#[test]
	fn data_dir_folders_of_the_removed_engine_move_and_stay_as_they_are() {
		let p = parent();
		let record = "engine/955a12562134/.reforge-prepared.json";
		write(&p.old.join(record), "record");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(0, false));
		assert_eq!(
			fs::read_to_string(p.new.join(record)).expect("moved"),
			"record"
		);
		let notice = resolved.migration.notice().expect("a notice");
		assert!(!notice.contains("engine"), "{notice}");
	}

	#[test]
	fn data_dir_a_marker_of_an_earlier_version_is_finished_and_removed() {
		let p = parent();
		let inside = p.old.join("a.iso").to_string_lossy().into_owned();
		store_library(&p.new, &[inside]);
		write(&p.new.join(MARKER_NAME), r#"{"955a12562134":"00"}"#);
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(1, false));
		assert!(!p.new.join(MARKER_NAME).exists());
	}

	#[test]
	fn data_dir_a_marker_left_by_a_failed_attempt_is_replaced() {
		let p = parent();
		write(&p.old.join(MARKER_NAME), "left by an earlier attempt");
		let resolved = migrate(&default_location(&p.new));
		assert_eq!(resolved.migration, migrated(0, false));
		assert!(!p.new.join(MARKER_NAME).exists());
	}

	#[test]
	fn data_dir_a_marker_that_is_a_link_is_not_followed() {
		let outside = tempfile::tempdir().expect("outside");
		write(&outside.path().join("keep.txt"), "keep");
		let p = parent();
		write(&p.old.join("note.txt"), "kept");
		let made = crate::test_links::try_dir_link(outside.path(), &p.old.join(MARKER_NAME));
		if !crate::test_links::link_made_or_skip(made) {
			return;
		}
		let resolved = migrate(&default_location(&p.new));
		let names: Vec<_> = fs::read_dir(outside.path())
			.expect("outside")
			.map(|e| e.expect("entry").file_name())
			.collect();
		assert_eq!(names, ["keep.txt"]);
		assert_eq!(
			fs::read_to_string(outside.path().join("keep.txt")).expect("untouched"),
			"keep"
		);
		// The link itself was replaced, or it could not be and nothing was renamed.
		if !matches!(resolved.migration, Migration::Migrated { .. }) {
			assert_eq!(resolved.migration, Migration::Kept(KeptReason::NotWritable));
		}
	}

	#[test]
	fn rebase_follows_components_not_text_prefixes() {
		let old = Path::new("/base/ps2-reforge");
		let new = Path::new("/base/reforgeon");
		assert_eq!(
			rebase("/base/ps2-reforge/engine/x", old, new).map(PathBuf::from),
			Some(PathBuf::from("/base/reforgeon/engine/x"))
		);
		assert_eq!(rebase("/base/ps2-reforge-other/x", old, new), None);
		assert_eq!(rebase("/elsewhere/x", old, new), None);
		assert_eq!(rebase("/base", old, new), None);
	}

	/// Files that cannot be looked at are not missing: the step must stay open, or the marker is
	/// removed and the stored paths keep the old name for good (BUG-016).
	#[cfg(unix)]
	#[test]
	fn data_dir_stored_files_that_cannot_be_looked_at_leave_the_rewrite_open() {
		use std::os::unix::fs::PermissionsExt;
		let dir = tempfile::tempdir().expect("tempdir");
		let (old, new) = (dir.path().join("old"), dir.path().join("new"));
		let layout = DataDirLayout::new(&new);
		layout.ensure_dirs().expect("layout");
		let mode = |m| fs::set_permissions(&new, fs::Permissions::from_mode(m)).expect("chmod");
		assert!(
			rewrite_stored_paths(&new, &old).complete,
			"both are missing"
		);
		mode(0o000);
		// Root ignores the mode: the failure cannot be made then.
		let blocked = fs::symlink_metadata(layout.config_path())
			.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied);
		let settings = rewrite_settings(&layout, &new, &old);
		let library = rewrite_library(&layout, &new, &old);
		mode(0o700);
		if blocked {
			assert_eq!((settings, library), (Err(()), Err(())));
		}
	}
}
