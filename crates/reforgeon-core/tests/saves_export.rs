//! `Core::saves().export`: one save file out to a path the user chose.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use reforgeon_core::HasErrorCode;

#[path = "support/bounded.rs"]
mod bounded;
#[path = "support/games.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod games;
#[path = "support/links.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod links;
#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;
#[path = "support/saves_rig.rs"]
#[allow(dead_code, reason = "shared with the other saves tests")]
mod saves_rig;

use saves_rig::{LockHolder, Rig, dir_names, pattern, relative_from_cwd, sha256_hex};

fn outside(rig: &Rig) -> PathBuf {
	let dir = rig.games.dir.path().join("out");
	fs::create_dir_all(&dir).expect("out dir");
	dir
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
	fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
		for entry in fs::read_dir(dir).expect("dir") {
			let path = entry.expect("entry").path();
			if path.is_dir() {
				walk(&path, base, out);
			} else if let Ok(bytes) = fs::read(&path) {
				let rel = path.strip_prefix(base).expect("inside");
				out.push((rel.to_string_lossy().into_owned(), bytes));
			}
		}
	}
	let mut out = Vec::new();
	walk(dir, dir, &mut out);
	out.sort();
	out
}

#[test]
fn the_exported_file_equals_the_source() {
	let rig = Rig::new();
	let card = pattern(5000, 1);
	rig.write("card.ps2", &card);
	let dest = outside(&rig).join("copy.ps2");
	let summary = rig
		.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect("export");
	assert_eq!(fs::read(&dest).expect("copy"), card);
	assert_eq!(summary.name, "card.ps2");
	assert_eq!(summary.size, 5000);
	assert_eq!(summary.sha256, sha256_hex(&card));
	assert_eq!(dir_names(&outside(&rig)), ["copy.ps2"], "no temporary file");
	assert_eq!(rig.read("card.ps2"), card);
}

#[test]
fn an_unknown_name_is_rf_save_001_and_bad_names_are_refused_before_any_read() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("x.ps2");
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "missing.ps2", &dest, false)
		.expect_err("unknown");
	assert_eq!(err.code(), Some("RF-SAVE-001"));
	for bad in ["../x", "backups", "CON", "backup-manifest.json", "a/b", ""] {
		let err = rig
			.core()
			.saves()
			.export(&rig.id, bad, &dest, false)
			.expect_err(bad);
		assert_eq!(err.code(), Some("RF-IO-004"), "{bad:?}");
	}
	assert!(!dest.exists());
	// The refusals came before any open of a source.
	assert_eq!(faults.opens.load(Ordering::SeqCst), 0);
}

#[test]
fn a_link_in_saves_is_not_exportable() {
	let rig = Rig::new();
	let real = rig.games.dir.path().join("real.bin");
	fs::write(&real, b"real").expect("real");
	if !links::link_made_or_skip(links::try_file_symlink(
		&real,
		&rig.saves().join("linked.bin"),
	)) {
		return;
	}
	let dest = outside(&rig).join("x.bin");
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "linked.bin", &dest, false)
		.expect_err("link");
	assert_eq!(err.code(), Some("RF-SAVE-001"));
	assert!(!dest.exists());
}

#[test]
fn an_existing_destination_needs_overwrite() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("copy.ps2");
	fs::write(&dest, b"mine").expect("existing");
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect_err("exists");
	assert_eq!(err.code(), Some("RF-SAVE-002"));
	assert_eq!(fs::read(&dest).expect("unchanged"), b"mine");
	rig.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, true)
		.expect("overwrite");
	assert_eq!(fs::read(&dest).expect("replaced"), pattern(10, 1));
	assert_eq!(dir_names(&outside(&rig)), ["copy.ps2"]);
}

#[test]
fn a_destination_that_is_a_directory_is_rf_io_007() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("adir");
	fs::create_dir_all(&dest).expect("dir");
	for overwrite in [false, true] {
		let err = rig
			.core()
			.saves()
			.export(&rig.id, "card.ps2", &dest, overwrite)
			.expect_err("directory");
		assert_eq!(err.code(), Some("RF-IO-007"));
	}
}

#[test]
fn a_destination_created_between_staging_and_commit_is_not_clobbered() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("copy.ps2");
	*faults.race_before_commit.lock().expect("lock") = Some(dest.clone());
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect_err("raced");
	assert_eq!(err.code(), Some("RF-SAVE-002"));
	assert_eq!(fs::read(&dest).expect("racing file"), b"the racing file");
	assert_eq!(dir_names(&outside(&rig)), ["copy.ps2"], "no temporary file");
}

#[test]
fn a_full_disk_is_rf_io_003_with_no_temporary_file_in_the_destination() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(1000, 1));
	*faults.disk_full_after.lock().expect("lock") = Some(10);
	let dest = outside(&rig).join("copy.ps2");
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect_err("disk full");
	assert_eq!(err.code(), Some("RF-IO-003"));
	assert_eq!(dir_names(&outside(&rig)).len(), 0);
}

#[test]
fn destinations_inside_the_data_directory_are_refused_and_change_nothing() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let other = rig.games.add("SLES_500.01", "SLES-50001");
	let other_saves = rig.core().layout().saves_dir(&other);
	fs::create_dir_all(&other_saves).expect("other saves");
	fs::write(other_saves.join("card.ps2"), b"other game").expect("other card");
	let data = rig.core().data_dir().to_path_buf();
	fs::write(data.join("settings.toml"), b"[x]").expect("settings");
	fs::create_dir_all(data.join("cache").join("locks")).expect("locks");

	let before = snapshot(&data);
	let targets = [
		rig.saves().join("copy.ps2"),
		rig.saves().join("card.ps2"),
		other_saves.join("card.ps2"),
		data.join("library.json"),
		data.join("settings.toml"),
		data.join("cache")
			.join("locks")
			.join("game-SLUS-21672.lock"),
	];
	for target in &targets {
		for overwrite in [false, true] {
			let err = rig
				.core()
				.saves()
				.export(&rig.id, "card.ps2", target, overwrite)
				.expect_err("inside the data directory");
			assert_eq!(err.code(), Some("RF-IO-004"), "{}", target.display());
		}
	}
	assert_eq!(snapshot(&data), before, "nothing changed");
}

#[cfg(windows)]
#[test]
fn a_verbatim_or_differently_cased_destination_is_refused_the_same_way() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let target = rig.saves().join("copy.ps2");
	let text = target.to_string_lossy().into_owned();
	let verbatim = format!(
		"{}{}",
		"\u{5c}\u{5c}?\u{5c}",
		text.trim_start_matches("\u{5c}\u{5c}?\u{5c}")
	);
	let shouting = text.to_uppercase();
	for form in [verbatim, shouting] {
		let err = rig
			.core()
			.saves()
			.export(&rig.id, "card.ps2", Path::new(&form), false)
			.expect_err(&form);
		assert_eq!(err.code(), Some("RF-IO-004"), "{form}");
	}
	assert!(!target.exists());
}

#[test]
fn a_destination_outside_the_data_directory_works_also_as_a_relative_path() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("copy.ps2");
	let Some(relative) = relative_from_cwd(&dest) else {
		eprintln!(
			"skipped: the working directory and the temporary directory have different roots"
		);
		return;
	};
	rig.core()
		.saves()
		.export(&rig.id, "card.ps2", &relative, false)
		.expect("relative destination");
	assert_eq!(fs::read(&dest).expect("copy"), pattern(10, 1));
}

#[test]
fn a_missing_destination_folder_is_an_io_error_not_a_creation() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("no-such-dir").join("copy.ps2");
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect_err("missing folder");
	assert_eq!(err.code(), Some("RF-IO-001"));
	assert!(!outside(&rig).join("no-such-dir").exists());
}

#[test]
fn export_is_refused_while_the_game_lock_is_held() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(10, 1));
	let dest = outside(&rig).join("copy.ps2");
	let holder = LockHolder::hold(rig.core().data_dir(), &rig.id);
	let err = rig
		.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect_err("busy");
	assert_eq!(err.code(), Some("RF-LIB-006"));
	assert_eq!(err.detail(), Some("job active"));
	assert!(!dest.exists());
	drop(holder);
	rig.core()
		.saves()
		.export(&rig.id, "card.ps2", &dest, false)
		.expect("free again");
}

#[cfg(windows)]
mod windows_paths {
	use super::*;

	fn bs(text: &str) -> PathBuf {
		PathBuf::from(text.replace('~', "\u{5c}"))
	}

	#[test]
	fn every_refused_form_is_rf_io_004_before_any_open_or_create() {
		let (rig, faults) = Rig::with_faults();
		rig.write("card.ps2", &pattern(10, 1));
		let before = snapshot(rig.core().data_dir());
		let corpus = [
			"~??~C:~x",
			"~~??~C:~x",
			"~??~UNC~h~s~x",
			"~~?~UNC~h~s~x",
			"//?/UNC/h/s/x",
			"~/?~UNC~h~s",
			"~~?~GLOBALROOT~Device~Mup~h~s~x",
			"~~.~C:~x",
			"~~.~pipe~x",
			"~~h~s~x",
			"NUL",
			"C:~dir~CON",
			"C:~dir~nul.txt",
			"C:~dir~a?b.ps2",
			"C:~di*r~a.ps2",
			"C:~dir~x.ps2:s",
			"C:~di:r~x.ps2",
			"~~?~C:",
			"~~?~C:~",
			"~~?~C:~a~..~b",
		];
		for text in corpus {
			for overwrite in [false, true] {
				let err = rig
					.core()
					.saves()
					.export(&rig.id, "card.ps2", &bs(text), overwrite)
					.expect_err(text);
				assert_eq!(err.code(), Some("RF-IO-004"), "{text}");
				assert!(!err.to_string().contains("card.ps2"), "{text}");
			}
		}
		assert_eq!(snapshot(rig.core().data_dir()), before);
		assert_eq!(
			faults.opens.load(Ordering::SeqCst),
			0,
			"no source was opened"
		);
	}

	#[test]
	fn the_accepted_forms_pass_the_screen() {
		let rig = Rig::new();
		rig.write("card.ps2", &pattern(10, 1));
		let probe = outside(&rig);
		let drive = probe
			.to_string_lossy()
			.trim_start_matches("\u{5c}\u{5c}?\u{5c}")
			.chars()
			.next()
			.expect("drive letter");
		for text in [
			format!("{drive}:~no-such-dir~x.ps2"),
			format!("~~?~{drive}:~no-such-dir~x.ps2"),
			format!("//?/{drive}:/no-such-dir/x.ps2"),
		] {
			let err = rig
				.core()
				.saves()
				.export(&rig.id, "card.ps2", &bs(&text), false)
				.expect_err(&text);
			assert_eq!(err.code(), Some("RF-IO-001"), "passed the screen: {text}");
		}
	}
}
