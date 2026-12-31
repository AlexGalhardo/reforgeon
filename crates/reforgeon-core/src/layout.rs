//! The data directory layout of SDD-000 section 11.2 and path confinement.

use std::fs;
use std::path::{Component, Path, PathBuf};

use reforgeon_disc::GameId;

use crate::error::{CoreError, ErrorCode};
use crate::saves::BackupId;

/// Directories created when the data directory is opened.
const FIXED_DIRS: &[&[&str]] = &[
	&["games"],
	&["builds"],
	&["cache"],
	&["cache", "locks"],
	&["logs"],
	&["diagnostics"],
];

/// Paths inside one data directory.
///
/// Game-scoped helpers take a validated [`GameId`], so they cannot leave the root.
/// Strings from other sources go through [`DataDirLayout::confine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDirLayout {
	root: PathBuf,
}

impl DataDirLayout {
	#[must_use]
	pub fn new(root: impl Into<PathBuf>) -> Self {
		Self { root: root.into() }
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.root
	}

	#[must_use]
	pub fn config_path(&self) -> PathBuf {
		self.root.join("config.toml")
	}

	#[must_use]
	pub fn library_path(&self) -> PathBuf {
		self.root.join("library.json")
	}

	#[must_use]
	pub fn games_dir(&self) -> PathBuf {
		self.root.join("games")
	}

	#[must_use]
	pub fn game_dir(&self, id: &GameId) -> PathBuf {
		self.games_dir().join(id.as_str())
	}

	#[must_use]
	pub fn identity_path(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("identity.json")
	}

	#[must_use]
	pub fn analysis_path(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("analysis.json")
	}

	#[must_use]
	pub fn settings_path(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("settings.toml")
	}

	#[must_use]
	pub fn reports_dir(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("reports")
	}

	#[must_use]
	pub fn saves_dir(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("saves")
	}

	/// `games/<GameId>/saves/backups`, inside [`DataDirLayout::saves_dir`].
	#[must_use]
	pub fn backups_dir(&self, id: &GameId) -> PathBuf {
		self.saves_dir(id).join("backups")
	}

	/// The directory of one backup; the identifier grammar has no separator.
	#[must_use]
	pub fn backup_dir(&self, id: &GameId, backup: &BackupId) -> PathBuf {
		self.backups_dir(id).join(backup.to_string())
	}

	#[must_use]
	pub fn patches_dir(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("patches")
	}

	#[must_use]
	pub fn mods_dir(&self, id: &GameId) -> PathBuf {
		self.game_dir(id).join("mods")
	}

	#[must_use]
	pub fn builds_dir(&self, id: &GameId) -> PathBuf {
		self.root.join("builds").join(id.as_str())
	}

	#[must_use]
	pub fn cache_dir(&self) -> PathBuf {
		self.root.join("cache")
	}

	#[must_use]
	pub fn locks_dir(&self) -> PathBuf {
		self.cache_dir().join("locks")
	}

	#[must_use]
	pub fn logs_dir(&self) -> PathBuf {
		self.root.join("logs")
	}

	#[must_use]
	pub fn diagnostics_dir(&self) -> PathBuf {
		self.root.join("diagnostics")
	}

	/// Resolves `candidate` (relative to the root, or an absolute path under it) to a path
	/// inside the root.
	///
	/// The check is lexical for `..`, root and prefix components, and it refuses any existing
	/// symbolic link on the way, because the core never follows links for writes or deletes.
	///
	/// # Errors
	/// `RF-IO-004` when the path escapes the root or crosses a symbolic link.
	pub fn confine(&self, candidate: &Path) -> Result<PathBuf, CoreError> {
		let relative = if candidate.is_absolute() {
			candidate
				.strip_prefix(&self.root)
				.map_err(|_| escape_error("path is outside the data directory"))?
		} else {
			candidate
		};
		let mut resolved = self.root.clone();
		for component in relative.components() {
			match component {
				Component::Normal(part) => {
					resolved.push(part);
					if let Ok(meta) = fs::symlink_metadata(&resolved)
						&& meta.file_type().is_symlink()
					{
						return Err(escape_error("path crosses a symbolic link"));
					}
				}
				Component::CurDir => {}
				Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
					return Err(escape_error("path leaves the data directory"));
				}
			}
		}
		Ok(resolved)
	}

	/// Creates the root and the fixed directories, with user-only permissions on Unix.
	///
	/// # Errors
	/// `RF-IO-006` when the root cannot be created or is not a directory,
	/// other `RF-IO-*` codes for the sub-directories.
	pub fn ensure_dirs(&self) -> Result<(), CoreError> {
		create_private_dir(&self.root).map_err(|e| {
			CoreError::storage(
				ErrorCode::IO_DATA_DIR,
				format!("data directory: {}", e.kind()),
			)
		})?;
		for parts in FIXED_DIRS {
			let mut path = self.root.clone();
			for part in *parts {
				path.push(part);
				refuse_link(&path)?;
			}
			create_private_dir(&path).map_err(|e| CoreError::from_io(&e, "create directory"))?;
			// A link planted between the check and the creation is caught here.
			refuse_link(&path)?;
		}
		Ok(())
	}
}

/// Refuses a symbolic link or Windows junction (`std` reports both as symlinks) at `path`.
/// The data-directory root itself is not checked: a user may point `--data-dir` at a link.
fn refuse_link(path: &Path) -> Result<(), CoreError> {
	match fs::symlink_metadata(path) {
		Ok(meta) if meta.file_type().is_symlink() => {
			Err(escape_error("a fixed data directory is a link"))
		}
		_ => Ok(()),
	}
}

fn escape_error(message: &str) -> CoreError {
	CoreError::storage(ErrorCode::IO_ESCAPE, message)
}

/// Creates `path` and missing parents; new directories get mode 0700 on Unix.
pub(crate) fn create_private_dir(path: &Path) -> std::io::Result<()> {
	let mut builder = fs::DirBuilder::new();
	builder.recursive(true);
	#[cfg(unix)]
	{
		use std::os::unix::fs::DirBuilderExt;
		builder.mode(0o700);
	}
	builder.create(path)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::HasErrorCode;

	fn id() -> GameId {
		GameId::new("SLUS-21672").expect("valid id")
	}

	fn layout() -> (tempfile::TempDir, DataDirLayout) {
		let dir = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(dir.path());
		(dir, layout)
	}

	#[test]
	fn every_helper_stays_inside_the_root() {
		let (_dir, l) = layout();
		let g = id();
		let paths = [
			l.config_path(),
			l.library_path(),
			l.games_dir(),
			l.game_dir(&g),
			l.identity_path(&g),
			l.analysis_path(&g),
			l.settings_path(&g),
			l.reports_dir(&g),
			l.saves_dir(&g),
			l.backups_dir(&g),
			l.backup_dir(&g, &BackupId::parse("20261128T120000Z-2").expect("id")),
			l.patches_dir(&g),
			l.mods_dir(&g),
			l.builds_dir(&g),
			l.cache_dir(),
			l.locks_dir(),
			l.logs_dir(),
			l.diagnostics_dir(),
		];
		for p in paths {
			assert!(p.starts_with(l.root()), "{}", p.display());
			assert!(!p.components().any(|c| c == Component::ParentDir));
		}
		assert!(
			l.identity_path(&g)
				.ends_with(Path::new("games").join("SLUS-21672").join("identity.json"))
		);
	}

	#[test]
	fn confine_accepts_paths_inside() {
		let (_dir, l) = layout();
		assert_eq!(
			l.confine(Path::new("games/x/./y")).expect("inside"),
			l.root().join("games").join("x").join("y")
		);
		let abs = l.root().join("cache").join("f");
		assert_eq!(l.confine(&abs).expect("inside"), abs);
	}

	#[test]
	fn confine_refuses_parent_and_foreign_paths() {
		let (dir, l) = layout();
		let outside = dir.path().parent().expect("parent").join("elsewhere");
		for bad in [
			PathBuf::from("../x"),
			PathBuf::from("games/../../x"),
			PathBuf::from("games/../.."),
			outside,
		] {
			let code = l.confine(&bad).err().and_then(|e| e.code());
			assert_eq!(code, Some("RF-IO-004"), "{}", bad.display());
		}
	}

	#[cfg(unix)]
	#[test]
	fn confine_refuses_symlinks() {
		let (dir, l) = layout();
		let target = tempfile::tempdir().expect("target");
		std::os::unix::fs::symlink(target.path(), dir.path().join("games")).expect("symlink");
		let code = l
			.confine(Path::new("games/SLUS-21672/identity.json"))
			.err()
			.and_then(|e| e.code());
		assert_eq!(code, Some("RF-IO-004"));
	}

	#[test]
	fn ensure_dirs_creates_the_layout() {
		let (dir, _l) = layout();
		let nested = DataDirLayout::new(dir.path().join("a").join("b"));
		nested.ensure_dirs().expect("create");
		nested.ensure_dirs().expect("idempotent");
		for sub in ["games", "builds", "cache/locks", "logs", "diagnostics"] {
			assert!(nested.root().join(sub).is_dir(), "{sub}");
		}
	}

	#[cfg(unix)]
	#[test]
	fn directories_are_user_only_on_unix() {
		use std::os::unix::fs::PermissionsExt;
		let (dir, _l) = layout();
		let l = DataDirLayout::new(dir.path().join("data"));
		l.ensure_dirs().expect("create");
		let mode = fs::metadata(l.root()).expect("meta").permissions().mode();
		assert_eq!(mode & 0o077, 0);
		let mode = fs::metadata(l.locks_dir())
			.expect("meta")
			.permissions()
			.mode();
		assert_eq!(mode & 0o077, 0);
	}

	/// Plants a link of the platform's kind at `link` pointing to `target`; false when it
	/// cannot be made (printed, and a failure under `CI`).
	fn plant_link(target: &Path, link: &Path) -> bool {
		crate::test_links::link_made_or_skip(crate::test_links::try_dir_link(target, link))
	}

	#[cfg(any(unix, windows))]
	#[test]
	fn a_link_in_place_of_a_fixed_directory_is_refused_with_io_004() {
		for parts in FIXED_DIRS {
			let (dir, _l) = layout();
			let outside = dir.path().join("outside");
			fs::create_dir_all(&outside).expect("outside");
			let l = DataDirLayout::new(dir.path().join("data"));
			// Every parent of the fixed directory is a real directory except the last
			// one, which is the link.
			let mut path = l.root().to_path_buf();
			fs::create_dir_all(&path).expect("root");
			for (i, part) in parts.iter().enumerate() {
				path.push(part);
				if i + 1 < parts.len() {
					fs::create_dir_all(&path).expect("parent");
				}
			}
			if !plant_link(&outside, &path) {
				return;
			}
			let code = l.ensure_dirs().err().and_then(|e| e.code());
			assert_eq!(code, Some("RF-IO-004"), "{parts:?}");
			assert_eq!(
				fs::read_dir(&outside).expect("outside").count(),
				0,
				"{parts:?}"
			);
		}
	}

	#[cfg(any(unix, windows))]
	#[test]
	fn a_link_as_the_data_directory_root_is_allowed() {
		let (dir, _l) = layout();
		let real = dir.path().join("real");
		fs::create_dir_all(&real).expect("real");
		let link = dir.path().join("link");
		if !plant_link(&real, &link) {
			return;
		}
		DataDirLayout::new(&link)
			.ensure_dirs()
			.expect("root link allowed");
		assert!(real.join("games").is_dir());
	}

	#[test]
	fn cmd_metacharacters_in_a_path_are_detected() {
		use crate::test_links::cmd_metacharacter;
		for bad in [
			"a&b", "a|b", "a^b", "a%b", "a<b", "a>b", "a(b", "a)b", "a\"b",
		] {
			assert!(cmd_metacharacter(Path::new(bad)).is_some(), "{bad}");
		}
		assert!(cmd_metacharacter(Path::new(r"Z:\Users\a b\x-1_2.tmp")).is_none());
	}

	#[test]
	fn cmd_is_taken_from_the_system_directory_only() {
		use crate::test_links::system_cmd_exe;
		assert!(system_cmd_exe(None).is_err());
		assert!(system_cmd_exe(Some("relative".into())).is_err());
		let dir = tempfile::tempdir().expect("tempdir");
		assert!(system_cmd_exe(Some(dir.path().as_os_str().to_owned())).is_err());
		fs::create_dir_all(dir.path().join("System32")).expect("System32");
		fs::write(dir.path().join("System32").join("cmd.exe"), b"").expect("cmd");
		let cmd = system_cmd_exe(Some(dir.path().as_os_str().to_owned())).expect("found");
		assert!(cmd.is_absolute() && cmd.ends_with("cmd.exe"));
	}

	#[test]
	fn a_link_that_cannot_be_made_fails_under_ci_and_skips_elsewhere() {
		use crate::test_links::{link_made_or_skip, link_skip_is_allowed};
		assert!(link_skip_is_allowed(false));
		assert!(!link_skip_is_allowed(true));
		assert!(link_made_or_skip(Ok(())));
	}

	#[test]
	fn a_file_in_place_of_the_root_gives_io_006() {
		let (dir, _l) = layout();
		let file = dir.path().join("file");
		fs::write(&file, b"x").expect("write");
		let code = DataDirLayout::new(&file)
			.ensure_dirs()
			.err()
			.and_then(|e| e.code());
		assert_eq!(code, Some("RF-IO-006"));
	}
}
