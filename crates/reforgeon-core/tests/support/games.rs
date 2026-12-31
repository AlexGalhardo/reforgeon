//! Synthetic games in a temporary data directory, for the settings and scan tests.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::{Core, CoreDeps, CoreOptions, GameId, GameRef};
use reforgeon_disc::test_support::IsoBuilder;
use tempfile::TempDir;

use crate::bounded::WaitBounded;
use crate::player;

/// A disc image with a valid boot executable; `serial` is a boot file name such as
/// `SLUS_216.72` (game id `SLUS-21672`).
pub fn iso_bytes(serial: &str) -> Vec<u8> {
	IsoBuilder::new()
		.serial(serial)
		.boot_bytes(
			ElfBuilder::new()
				.exec_segment(0x0010_0000, &[0; 32])
				.build(),
		)
		.build()
}

pub struct Games {
	pub dir: TempDir,
	pub core: Core,
}

impl Games {
	pub fn new() -> Self {
		Self::with_deps(|deps| deps)
	}

	/// Like [`Games::new`], with `adjust` applied to the collaborators of the core.
	pub fn with_deps(adjust: impl FnOnce(CoreDeps) -> CoreDeps) -> Self {
		let dir = tempfile::tempdir().expect("temp dir");
		let deps = adjust(CoreDeps::default().with_lock_timeout(Duration::from_millis(300)));
		let core = Core::open_with(
			CoreOptions {
				data_dir: dir.path().join("data"),
				offline: false,
			},
			deps,
		)
		.expect("open");
		Self { dir, core }
	}

	/// Writes an image under `user files/` and adds it to the library.
	pub fn add(&self, serial: &str, id: &str) -> GameId {
		let folder = self.dir.path().join("user files");
		fs::create_dir_all(&folder).expect("user dir");
		let image: PathBuf = folder.join(format!("{id}.iso"));
		fs::write(&image, iso_bytes(serial)).expect("image");
		self.core
			.library_add(&image)
			.expect("submit")
			.wait_bounded()
			.expect("added");
		GameId::new(id).expect("game id")
	}

	pub fn build(&self, id: &GameId) {
		self.core
			.build(&GameRef::Id(id.clone()), player::options())
			.expect("submit")
			.wait_bounded()
			.expect("built");
	}

	pub fn run(&self, id: &GameId) {
		self.core
			.run(&GameRef::Id(id.clone()), None)
			.expect("submit")
			.wait_bounded()
			.expect("ran");
	}

	/// The image [`Games::add`] wrote for `id`.
	pub fn image(&self, id: &GameId) -> PathBuf {
		self.dir
			.path()
			.join("user files")
			.join(format!("{}.iso", id.as_str()))
	}

	pub fn data(&self) -> &Path {
		self.core.data_dir()
	}
}
