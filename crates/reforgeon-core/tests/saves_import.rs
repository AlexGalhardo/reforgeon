//! `Core::saves().import`: replace the card with a file the user chose, after a backup.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use reforgeon_core::{BackupReason, CardPolicy, HasErrorCode, SaveKind};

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

use saves_rig::{Rig, TestFaults, dir_names, pattern, relative_from_cwd, sha256_hex};

fn user_dir(rig: &Rig) -> PathBuf {
	let dir = rig.games.dir.path().join("user");
	fs::create_dir_all(&dir).expect("user dir");
	dir
}

fn source(rig: &Rig, bytes: &[u8]) -> PathBuf {
	let path = user_dir(rig).join("card-from-elsewhere.bin");
	fs::write(&path, bytes).expect("source");
	path
}

fn rig_with_policy(policy: CardPolicy) -> Rig {
	Rig::with_deps(|deps| deps.with_card_policy(policy))
}

fn backups(rig: &Rig) -> Vec<String> {
	fs::read_dir(rig.backups()).map_or_default(|d| {
		d.flatten()
			.map(|e| e.file_name().to_string_lossy().into_owned())
			.collect()
	})
}

#[test]
fn export_then_import_gives_a_byte_identical_card_and_a_pre_import_backup() {
	let rig = Rig::new();
	let original = pattern(4096, 1);
	rig.write("card.ps2", &original);
	let exported = user_dir(&rig).join("out.ps2");
	rig.core()
		.saves()
		.export(&rig.id, "card.ps2", &exported, false)
		.expect("export");
	let changed = pattern(2048, 9);
	rig.write("card.ps2", &changed);

	let summary = rig
		.core()
		.saves()
		.import(&rig.id, &exported)
		.expect("import");
	assert_eq!(rig.read("card.ps2"), original);
	assert_eq!(summary.name, "card.ps2");
	assert_eq!(summary.size, 4096);
	assert_eq!(summary.sha256, sha256_hex(&original));
	let previous = summary
		.previous_backup
		.expect("a backup of the previous card");
	let dir = rig.backups().join(previous.to_string());
	assert_eq!(fs::read(dir.join("card.ps2")).expect("backup"), changed);
	let listing = rig.core().saves().list(&rig.id).expect("list");
	let entry = listing
		.entries
		.iter()
		.find(|e| e.kind == SaveKind::Backup)
		.expect("backup entry");
	assert_eq!(
		entry.backup.as_ref().and_then(|b| b.reason),
		Some(BackupReason::PreImport)
	);
	assert_eq!(rig.names(), ["backups", "card.ps2"]);
}

#[test]
fn with_no_existing_card_no_backup_is_made() {
	let rig = Rig::new();
	let src = source(&rig, &pattern(64, 2));
	let summary = rig.core().saves().import(&rig.id, &src).expect("import");
	assert_eq!(summary.previous_backup, None);
	assert_eq!(rig.read("card.ps2"), pattern(64, 2));
	assert!(!rig.backups().exists());
}

#[test]
fn the_source_name_is_irrelevant_and_the_card_name_is_fixed() {
	let rig = Rig::new();
	let path = user_dir(&rig).join("whatever.name.txt");
	fs::write(&path, pattern(10, 3)).expect("source");
	rig.core().saves().import(&rig.id, &path).expect("import");
	assert_eq!(rig.names(), ["card.ps2"]);
}

#[test]
fn bad_sources_are_rf_io_007_and_change_nothing() {
	let rig = rig_with_policy(CardPolicy {
		max_bytes: 100,
		accepted_sizes: Some(vec![16, 32]),
	});
	let card = pattern(16, 5);
	rig.write("card.ps2", &card);
	let before = rig.tree();

	let directory = user_dir(&rig).join("adir");
	fs::create_dir_all(&directory).expect("dir");
	let empty = user_dir(&rig).join("empty.bin");
	fs::write(&empty, b"").expect("empty");
	let over = source(&rig, &[1_u8; 101]);
	let wrong_size = user_dir(&rig).join("wrong.bin");
	fs::write(&wrong_size, [1_u8; 17]).expect("wrong size");
	for (what, path) in [
		("directory", directory),
		("empty", empty),
		("one byte over the cap", over),
		("size outside the accepted list", wrong_size),
	] {
		let err = rig.core().saves().import(&rig.id, &path).expect_err(what);
		assert_eq!(err.code(), Some("RF-IO-007"), "{what}");
	}
	let real = user_dir(&rig).join("real.bin");
	fs::write(&real, [1_u8; 16]).expect("real");
	let link = user_dir(&rig).join("link.bin");
	if links::link_made_or_skip(links::try_file_symlink(&real, &link)) {
		let err = rig.core().saves().import(&rig.id, &link).expect_err("link");
		assert_eq!(err.code(), Some("RF-IO-007"));
		assert!(
			err.detail()
				.is_some_and(|d| d.contains("cloud placeholder"))
		);
	}
	assert_eq!(rig.read("card.ps2"), card);
	assert_eq!(rig.tree(), before, "no backup, no temporary file");
}

#[test]
fn a_sparse_source_one_byte_over_the_default_cap_is_refused() {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(16, 5));
	let big = user_dir(&rig).join("big.bin");
	let file = fs::File::create(&big).expect("big");
	file.set_len(64 * 1024 * 1024 + 1).expect("sparse");
	drop(file);
	let err = rig.core().saves().import(&rig.id, &big).expect_err("over");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(rig.read("card.ps2"), pattern(16, 5));
}

#[test]
fn a_missing_source_is_an_io_error_in_the_not_found_family() {
	let rig = Rig::new();
	let err = rig
		.core()
		.saves()
		.import(&rig.id, &user_dir(&rig).join("nothing.bin"))
		.expect_err("missing");
	assert_eq!(err.code(), Some("RF-IO-001"));
}

#[test]
fn a_source_that_grows_while_it_is_read_is_cut_off_at_the_cap() {
	let (rig, faults): (Rig, std::sync::Arc<TestFaults>) = {
		let faults = std::sync::Arc::new(TestFaults::default());
		let f = faults.clone();
		(
			Rig::with_deps(move |deps| {
				deps.with_saves_faults(f).with_card_policy(CardPolicy {
					max_bytes: 100,
					accepted_sizes: None,
				})
			}),
			faults,
		)
	};
	rig.write("card.ps2", &pattern(16, 5));
	let src = source(&rig, &[3_u8; 100]);
	faults.extra_bytes.store(5000, Ordering::SeqCst);
	let err = rig.core().saves().import(&rig.id, &src).expect_err("grew");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(rig.read("card.ps2"), pattern(16, 5));
	assert!(
		rig.tree().iter().all(|p| !p.contains(".tmp-")),
		"no temporary file"
	);
}

#[test]
fn a_failed_copy_leaves_the_old_card() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(16, 5));
	let src = source(&rig, &pattern(5000, 6));
	// Commits 1 and 2 are the backup (file, manifest); 3 is the card itself.
	faults.fail_commit_at.store(3, Ordering::SeqCst);
	let err = rig
		.core()
		.saves()
		.import(&rig.id, &src)
		.expect_err("the card commit fails");
	assert!(err.code().is_some());
	assert_eq!(rig.read("card.ps2"), pattern(16, 5));
	assert_eq!(backups(&rig).len(), 1, "the backup of the old card stays");
	assert!(rig.tree().iter().all(|p| !p.contains(".tmp-")));
}

#[test]
fn a_failed_backup_aborts_the_import() {
	let (rig, faults) = Rig::with_faults();
	rig.write("card.ps2", &pattern(16, 5));
	let src = source(&rig, &pattern(64, 6));
	// Open 1 is the source, open 2 the card for the backup.
	faults.fail_open_at.store(2, Ordering::SeqCst);
	rig.core()
		.saves()
		.import(&rig.id, &src)
		.expect_err("the backup fails");
	assert_eq!(rig.read("card.ps2"), pattern(16, 5));
	assert_eq!(backups(&rig).len(), 0);
}

#[test]
fn retention_is_applied_after_an_import() {
	let (rig, faults) = Rig::with_faults();
	faults.ticking.store(true, Ordering::SeqCst);
	rig.core()
		.settings()
		.set("saves.backup_retention", "2", Some(&rig.id))
		.expect("retention");
	rig.write("card.ps2", &pattern(16, 5));
	let src = source(&rig, &pattern(64, 6));
	let mut last = None;
	for _ in 0..4 {
		last = Some(rig.core().saves().import(&rig.id, &src).expect("import"));
	}
	assert_eq!(backups(&rig).len(), 2);
	assert_eq!(last.expect("last").pruned.len(), 1);
}

#[test]
fn an_ordinary_relative_source_path_is_accepted() {
	let rig = Rig::new();
	let src = source(&rig, &pattern(32, 7));
	let Some(relative) = relative_from_cwd(&src) else {
		eprintln!(
			"skipped: the working directory and the temporary directory have different roots"
		);
		return;
	};
	rig.core()
		.saves()
		.import(&rig.id, &relative)
		.expect("import");
	assert_eq!(rig.read("card.ps2"), pattern(32, 7));
	assert_eq!(dir_names(&rig.saves()), ["card.ps2"]);
}

#[cfg(windows)]
mod windows_paths {
	use std::path::Path;

	use super::*;

	fn bs(text: &str) -> PathBuf {
		PathBuf::from(text.replace('~', "\u{5c}"))
	}

	#[test]
	fn every_refused_form_is_rf_io_004_before_any_open() {
		let (rig, faults) = Rig::with_faults();
		rig.write("card.ps2", &pattern(16, 5));
		let before = rig.tree();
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
			let err = rig
				.core()
				.saves()
				.import(&rig.id, &bs(text))
				.expect_err(text);
			assert_eq!(err.code(), Some("RF-IO-004"), "{text}");
		}
		assert_eq!(
			faults.opens.load(Ordering::SeqCst),
			0,
			"no source was opened"
		);
		assert_eq!(rig.tree(), before, "the card and saves are unchanged");
		assert_eq!(backups(&rig).len(), 0);
	}

	#[test]
	fn the_accepted_forms_pass_the_screen() {
		let rig = Rig::new();
		let src = source(&rig, &pattern(32, 7));
		let text = src.to_string_lossy().into_owned();
		let plain = text.trim_start_matches("\u{5c}\u{5c}?\u{5c}").to_owned();
		let forward = plain.replace('\u{5c}', "/");
		for form in [
			plain.clone(),
			format!("{}{}", "\u{5c}\u{5c}?\u{5c}", plain),
			format!("//?/{forward}"),
		] {
			rig.core()
				.saves()
				.import(&rig.id, Path::new(&form))
				.unwrap_or_else(|e| panic!("{form}: {e}"));
		}
	}
}
