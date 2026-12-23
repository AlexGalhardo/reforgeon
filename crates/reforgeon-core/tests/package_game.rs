//! What `package_game` writes and what the player accepts as its manifest. The tests live here
//! because the disc and executable builders are test support of other crates.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::{Path, PathBuf};

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::ps2::{GameManifest, PackageConfig, package_game};
use reforgeon_disc::test_support::IsoBuilder;
use tempfile::TempDir;

/// A folder with a disc image and a stand-in for the player.
fn workspace(parent: &Path, serial: &str) -> TempDir {
	let dir = tempfile::tempdir_in(parent).expect("temp dir");
	let boot = ElfBuilder::new().exec_segment(0x0010_0000, &[0; 8]).build();
	let iso = IsoBuilder::new().serial(serial).boot_bytes(boot).build();
	fs::write(dir.path().join("disc.iso"), iso).expect("image");
	fs::write(dir.path().join("player"), b"player").expect("player");
	dir
}

/// Packages the disc of `folder` and returns the game's executable.
fn package(folder: &Path, output: &Path, title: &str) -> PathBuf {
	let config = PackageConfig {
		iso_path: folder.join("disc.iso"),
		output_dir: output.to_path_buf(),
		game_title: title.to_owned(),
		player_exe: folder.join("player"),
	};
	package_game(&config, |_| {})
		.expect("packaged")
		.executable_path
		.expect("executable")
}

#[test]
fn games_whose_titles_have_no_latin_letters_do_not_replace_each_other() {
	let base = std::env::temp_dir();
	let first = workspace(&base, "SLPM_123.45");
	let second = workspace(&base, "SLPM_543.21");
	let game_of = |exe: &Path| GameManifest::load(exe).expect("manifest").game_id;

	for (title, other) in [("ゲーム 2", "遊戯 2"), ("***", "!!!")] {
		let out = tempfile::tempdir().expect("out");
		let one = package(first.path(), out.path(), title);
		let two = package(second.path(), out.path(), other);
		assert_ne!(one, two);
		assert_eq!(
			(game_of(&one), game_of(&two)),
			("SLPM-12345".to_owned(), "SLPM-54321".to_owned())
		);
	}
}

#[test]
fn the_player_refuses_a_manifest_that_is_too_large_or_of_another_version() {
	let dir = workspace(&std::env::temp_dir(), "SLUS_216.72");
	let executable = package(dir.path(), dir.path(), "Some Game");
	let path = GameManifest::path_for(&executable);
	let text = fs::read_to_string(&path).expect("text");
	assert!(GameManifest::load(&executable).is_some());

	let newer = text.replace("\"schema_version\": 1", "\"schema_version\": 2");
	assert_ne!(newer, text);
	for refused in [newer, format!("{text}{}", " ".repeat(1024 * 1024))] {
		fs::write(&path, refused).expect("write");
		assert!(GameManifest::load(&executable).is_none());
	}
}

#[test]
fn a_relative_disc_path_is_recorded_in_full() {
	let here = std::env::current_dir().expect("working folder");
	let dir = workspace(&here, "SLUS_216.72");
	let folder = dir.path().strip_prefix(&here).expect("inside");
	assert!(folder.is_relative());

	let executable = package(folder, &folder.join("out"), "Some Game");

	// The player starts in another folder, so only a full path still names the disc.
	let manifest = GameManifest::load(&executable).expect("manifest");
	assert!(manifest.disc_path.is_absolute(), "{manifest:?}");
	assert!(manifest.disc_path.is_file());
}
