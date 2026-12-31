//! The saves commands and `library remove --everything`, end to end: the real `reforgeon` binary
//! against a temporary data directory, with synthetic cards (a repeating pattern and a sentinel,
//! never a real memory card).

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;

#[path = "support/elf.rs"]
mod elf;
#[path = "support/harness.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod harness;
#[path = "support/held_lock.rs"]
mod held_lock;
#[path = "support/iso.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod iso;
#[path = "support/normalise.rs"]
#[allow(dead_code, reason = "shared helpers; each test file uses some")]
mod normalise;
#[path = "support/privacy.rs"]
mod privacy;

use harness::{GAME, Rig};
use held_lock::Held;

fn rig_with_game() -> Rig {
	let rig = Rig::new(false);
	let image = rig.game_image();
	let added = rig.binary(&["library", "add", &image]);
	assert_eq!(added.code, 0, "{}", added.stderr);
	rig
}

fn saves_dir(rig: &Rig) -> PathBuf {
	rig.data().join("games").join(GAME).join("saves")
}

fn card_bytes(seed: u8) -> Vec<u8> {
	let mut bytes: Vec<u8> = (0..200_u8).map(|i| i.wrapping_add(seed)).collect();
	bytes.extend_from_slice(b"SYNTHETIC-CARD");
	bytes
}

fn write_card(rig: &Rig, seed: u8) {
	let dir = saves_dir(rig);
	fs::create_dir_all(&dir).expect("saves dir");
	fs::write(dir.join("card.ps2"), card_bytes(seed)).expect("card");
}

#[test]
fn library_remove_without_everything_keeps_the_card_and_the_backups_and_says_so() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	let backup = rig.binary(&["--json", "saves", "backup", GAME]);
	assert_eq!(backup.code, 0, "{}", backup.stderr);

	let human = rig.binary(&["library", "remove", GAME, "--yes"]);
	assert_eq!(human.code, 0, "{}", human.stderr);
	assert!(
		human
			.stdout
			.contains("saves, patches, mods and settings kept")
	);
	assert_eq!(
		fs::read(saves_dir(&rig).join("card.ps2")).expect("the card is kept"),
		card_bytes(1)
	);
	assert_eq!(
		fs::read_dir(saves_dir(&rig).join("backups"))
			.expect("backups")
			.count(),
		1
	);
	let listing = rig.binary(&["--json", "library", "list"]);
	assert_eq!(
		listing.last()["data"]["games"].as_array().map(Vec::len),
		Some(0)
	);
}

#[test]
fn library_remove_with_everything_and_yes_deletes_the_game_directory() {
	let rig = rig_with_game();
	write_card(&rig, 2);
	let run = rig.binary(&["--json", "library", "remove", GAME, "--everything", "--yes"]);
	assert_eq!(run.code, 0, "{}", run.stderr);
	assert_eq!(run.lines().len(), 1, "one document");
	assert_eq!(run.last()["data"]["removed"], GAME);
	assert_eq!(run.last()["data"]["everything"], true);
	assert!(!rig.data().join("games").join(GAME).exists());

	let again = rig_with_game();
	write_card(&again, 3);
	let human = again.binary(&["library", "remove", GAME, "--everything", "--yes"]);
	assert_eq!(human.code, 0, "{}", human.stderr);
	assert!(human.stdout.contains("everything stored for it"));
	assert!(human.stdout.contains("saves"));
	assert!(!again.data().join("games").join(GAME).exists());
}

#[test]
fn everything_without_yes_exits_2_and_removes_nothing() {
	let rig = rig_with_game();
	write_card(&rig, 4);
	for args in [
		&["library", "remove", GAME, "--everything"][..],
		&["--json", "library", "remove", GAME, "--everything"],
		&["--quiet", "library", "remove", GAME, "--everything"],
	] {
		let run = rig.binary(args);
		assert_eq!(run.code, 2, "{args:?}");
		let text = format!("{}{}", run.stdout, run.stderr);
		assert!(
			text.contains("RF-CFG-004") && text.contains("--yes"),
			"{text}"
		);
	}
	assert!(saves_dir(&rig).join("card.ps2").exists());
	let listing = rig.binary(&["--json", "library", "list"]);
	assert_eq!(
		listing.last()["data"]["games"].as_array().map(Vec::len),
		Some(1)
	);
}

#[test]
fn everything_is_refused_while_the_game_lock_is_held() {
	let rig = rig_with_game();
	write_card(&rig, 5);
	let held = Held::new(&rig);
	let run = rig.binary(&["--json", "library", "remove", GAME, "--everything", "--yes"]);
	assert_eq!(run.code, 1);
	assert_eq!(run.json_code().as_deref(), Some("RF-LIB-006"));
	assert!(saves_dir(&rig).join("card.ps2").exists());
	drop(held);
	let ok = rig.binary(&["library", "remove", GAME, "--everything", "--yes"]);
	assert_eq!(ok.code, 0, "{}", ok.stderr);
}

/// The card of the rig, as it is on disk.
fn card_on_disk(rig: &Rig) -> Vec<u8> {
	fs::read(saves_dir(rig).join("card.ps2")).expect("the card")
}

fn first_backup(rig: &Rig) -> String {
	let mut names: Vec<String> = fs::read_dir(saves_dir(rig).join("backups"))
		.expect("backups")
		.flatten()
		.map(|e| e.file_name().to_string_lossy().into_owned())
		.collect();
	names.sort();
	names.into_iter().next().expect("a backup")
}

fn sha256_values(value: &serde_json::Value, out: &mut Vec<String>) {
	match value {
		serde_json::Value::Object(map) => {
			for (key, v) in map {
				if key == "sha256"
					&& let Some(text) = v.as_str()
				{
					out.push(text.to_owned());
				}
				sha256_values(v, out);
			}
		}
		serde_json::Value::Array(items) => items.iter().for_each(|v| sha256_values(v, out)),
		_ => {}
	}
}

fn user_file(rig: &Rig, name: &str, bytes: &[u8]) -> String {
	rig.image(name, bytes)
}

#[test]
fn list_shows_the_card_and_the_backups_with_size_and_time_in_both_modes() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	fs::write(saves_dir(&rig).join("second.bin"), b"other save").expect("second");
	assert_eq!(rig.binary(&["saves", "backup", GAME]).code, 0);

	let json = rig.binary(&["--json", "saves", "list", GAME]);
	assert_eq!(json.code, 0, "{}", json.stderr);
	assert_eq!(json.lines().len(), 1);
	let data = &json.last()["data"];
	assert_eq!(data["game_id"], GAME);
	assert_eq!(data["quick_saves"], "unavailable");
	assert_eq!(data["truncated"], false);
	let entries = data["entries"].as_array().expect("entries");
	assert_eq!(entries.len(), 3, "the card, the other file and one backup");
	assert_eq!(entries[0]["kind"], "card");
	assert_eq!(entries[0]["size"], card_bytes(1).len());
	assert!(entries.iter().all(|e| e["modified_at"].is_string()));
	assert_eq!(entries[2]["kind"], "backup");
	assert_eq!(entries[2]["backup"]["reason"], "manual");
	assert_eq!(entries[2]["damaged"], false);

	let human = rig.binary(&["saves", "list", GAME]);
	assert_eq!(human.code, 0, "{}", human.stderr);
	assert!(human.stdout.contains("card.ps2"));
	assert!(human.stdout.contains("second.bin"));
	assert!(human.stdout.contains("backups/"));
	assert!(human.stdout.contains("manual"));
	assert!(human.stdout.contains("Quick saves: unavailable."));
}

#[test]
fn backup_change_then_restore_gives_the_original_card_and_keeps_a_pre_restore_backup() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	let backup = rig.binary(&["--json", "saves", "backup", GAME]);
	assert_eq!(backup.code, 0, "{}", backup.stderr);
	let id = backup.last()["data"]["backup_id"]
		.as_str()
		.expect("id")
		.to_owned();
	assert_eq!(backup.last()["data"]["reason"], "manual");
	write_card(&rig, 9);

	let run = rig.binary(&["--json", "saves", "restore", GAME, &id, "--yes"]);
	assert_eq!(run.code, 0, "{}", run.stderr);
	assert_eq!(card_on_disk(&rig), card_bytes(1));
	let data = &run.last()["data"];
	assert_eq!(data["backup_id"], id.as_str());
	assert_eq!(data["restored"][0], "card.ps2");
	let previous = data["previous_backup"]
		.as_str()
		.expect("pre-restore backup");
	let kept = fs::read(
		saves_dir(&rig)
			.join("backups")
			.join(previous)
			.join("card.ps2"),
	)
	.expect("the changed card is in the pre-restore backup");
	assert_eq!(kept, card_bytes(9));

	let human = rig.binary(&["saves", "restore", GAME, &id, "--yes"]);
	assert_eq!(human.code, 0, "{}", human.stderr);
	assert!(human.stdout.contains("Restored backup"));
}

#[test]
fn restore_without_yes_exits_2_and_changes_nothing() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	assert_eq!(rig.binary(&["saves", "backup", GAME]).code, 0);
	let id = first_backup(&rig);
	write_card(&rig, 7);
	for args in [
		vec!["saves", "restore", GAME, &id],
		vec!["--json", "saves", "restore", GAME, &id],
		vec!["--quiet", "saves", "restore", GAME, &id],
	] {
		let run = rig.binary(&args);
		assert_eq!(run.code, 2, "{args:?}");
		let text = format!("{}{}", run.stdout, run.stderr);
		assert!(
			text.contains("RF-CFG-004") && text.contains("--yes"),
			"{text}"
		);
	}
	assert_eq!(card_on_disk(&rig), card_bytes(7));
	assert_eq!(
		fs::read_dir(saves_dir(&rig).join("backups"))
			.expect("backups")
			.count(),
		1
	);
}

#[test]
fn export_then_import_is_byte_identical_and_backs_up_the_replaced_card() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	let destination = rig.dir.path().join("exported-card.ps2");
	let destination = destination.to_str().expect("utf-8 path").to_owned();

	let export = rig.binary(&["--json", "saves", "export", GAME, "card.ps2", &destination]);
	assert_eq!(export.code, 0, "{}", export.stderr);
	assert_eq!(export.last()["data"]["destination"], destination.as_str());
	assert_eq!(fs::read(&destination).expect("exported"), card_bytes(1));
	let again = rig.binary(&["saves", "export", GAME, "card.ps2", &destination]);
	assert_eq!(again.code, 1);
	assert!(again.stderr.contains("RF-SAVE-002"), "{}", again.stderr);
	let overwrite = rig.binary(&[
		"saves",
		"export",
		GAME,
		"card.ps2",
		&destination,
		"--overwrite",
	]);
	assert_eq!(overwrite.code, 0, "{}", overwrite.stderr);

	write_card(&rig, 5);
	let import = rig.binary(&["--json", "saves", "import", GAME, &destination]);
	assert_eq!(import.code, 0, "{}", import.stderr);
	assert_eq!(card_on_disk(&rig), card_bytes(1));
	let previous = import.last()["data"]["previous_backup"]
		.as_str()
		.expect("backup")
		.to_owned();
	assert_eq!(
		fs::read(
			saves_dir(&rig)
				.join("backups")
				.join(previous)
				.join("card.ps2")
		)
		.expect("old card"),
		card_bytes(5)
	);
}

#[test]
fn delete_then_restore_brings_the_file_back() {
	let rig = rig_with_game();
	write_card(&rig, 3);
	let refused = rig.binary(&["saves", "delete", GAME, "card.ps2"]);
	assert_eq!(refused.code, 2);
	assert!(saves_dir(&rig).join("card.ps2").exists());

	let deleted = rig.binary(&["--json", "saves", "delete", GAME, "card.ps2", "--yes"]);
	assert_eq!(deleted.code, 0, "{}", deleted.stderr);
	let backup = deleted.last()["data"]["backup"]
		.as_str()
		.expect("pre-delete backup")
		.to_owned();
	assert!(!saves_dir(&rig).join("card.ps2").exists());

	let restored = rig.binary(&["saves", "restore", GAME, &backup, "--yes"]);
	assert_eq!(restored.code, 0, "{}", restored.stderr);
	assert_eq!(card_on_disk(&rig), card_bytes(3));

	let name = format!("backups/{backup}");
	let gone = rig.binary(&["saves", "delete", GAME, &name, "--yes"]);
	assert_eq!(gone.code, 0, "{}", gone.stderr);
	assert!(!saves_dir(&rig).join("backups").join(&backup).exists());
}

#[test]
fn the_modifying_saves_commands_are_refused_while_the_game_lock_is_held() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	assert_eq!(rig.binary(&["saves", "backup", GAME]).code, 0);
	let id = first_backup(&rig);
	let destination = rig.dir.path().join("held-out.ps2");
	let destination = destination.to_str().expect("utf-8 path").to_owned();
	let source = user_file(&rig, "held-in.bin", &card_bytes(2));
	let held = Held::new(&rig);
	let before = card_on_disk(&rig);
	for args in [
		vec!["saves", "backup", GAME],
		vec!["saves", "export", GAME, "card.ps2", &destination],
		vec!["saves", "import", GAME, &source],
		vec!["saves", "restore", GAME, &id, "--yes"],
		vec!["saves", "delete", GAME, "card.ps2", "--yes"],
	] {
		for json in [false, true] {
			let mut full = args.clone();
			if json {
				full.insert(0, "--json");
			}
			let run = rig.binary(&full);
			assert_eq!(run.code, 1, "{full:?}");
			let text = format!("{}{}", run.stdout, run.stderr);
			assert!(text.contains("RF-LIB-006"), "{text}");
		}
	}
	assert_eq!(card_on_disk(&rig), before);
	assert!(!std::path::Path::new(&destination).exists());
	// Listing is read-only and works while the game is in use.
	assert_eq!(rig.binary(&["saves", "list", GAME]).code, 0);
	drop(held);
	assert_eq!(rig.binary(&["saves", "backup", GAME]).code, 0);
}

#[test]
fn no_saves_output_holds_the_data_directory_or_a_foreign_hash() {
	let rig = rig_with_game();
	write_card(&rig, 1);
	let destination = rig.dir.path().join("private-out.ps2");
	let destination = destination.to_str().expect("utf-8 path").to_owned();
	let source = user_file(&rig, "private-in.bin", &card_bytes(4));
	let steps: Vec<Vec<&str>> = vec![
		vec!["saves", "list", GAME],
		vec!["saves", "backup", GAME],
		vec![
			"saves",
			"export",
			GAME,
			"card.ps2",
			&destination,
			"--overwrite",
		],
		vec!["saves", "import", GAME, &source],
		vec!["saves", "delete", GAME, "card.ps2", "--yes"],
		vec!["saves", "restore", GAME, "20200101T000000Z", "--yes"],
		vec!["saves", "list", GAME],
	];
	for json in [false, true] {
		for step in &steps {
			let mut args = step.clone();
			if json {
				args.insert(0, "--json");
			}
			let run = rig.binary(&args);
			// A save file's own hash is the one hash a saves result may carry.
			let allowed = if json && run.code == 0 {
				let mut found = Vec::new();
				sha256_values(&run.last(), &mut found);
				found
			} else {
				Vec::new()
			};
			let found = privacy::violation(
				rig.dir.path(),
				&[destination.as_str(), source.as_str()],
				&allowed,
				&run,
			);
			assert_eq!(found, None, "{args:?}");
			if !saves_dir(&rig).join("card.ps2").exists() {
				write_card(&rig, 1);
			}
		}
	}
}

#[test]
fn help_lists_the_saves_group_and_its_flags() {
	let rig = Rig::new(false);
	let help = rig.binary(&["--help"]);
	assert_eq!(help.code, 0);
	assert!(
		help.stdout
			.contains("saves list|backup|export|import|restore|delete")
	);
	assert!(help.stdout.contains("saves export --overwrite"));
	assert!(help.stdout.contains("library remove --everything"));
}
