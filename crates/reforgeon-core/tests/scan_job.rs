//! The `scan` job: the library folders are read, images are added, nothing is written there.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reforgeon_core::{HasErrorCode as _, LockManager, LockName, ScanLimits, Subscription};
use reforgeon_disc::test_support::IsoBuilder;
use serde_json::{Value, json};

#[path = "support/bounded.rs"]
mod bounded;

#[path = "support/links.rs"]
#[allow(dead_code, reason = "shared with the other link tests")]
mod links;

#[path = "support/games.rs"]
#[allow(dead_code, reason = "shared with the settings tests")]
mod games;
#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;

use bounded::WaitBounded;
use games::{Games, iso_bytes};

const A: &str = "SLUS_216.72";
const B: &str = "SLUS_200.01";
const C: &str = "SLES_500.01";

fn folder(g: &Games, name: &str) -> PathBuf {
	let dir = g.dir.path().join(name);
	fs::create_dir_all(&dir).expect("folder");
	dir
}

fn put(dir: &Path, name: &str, bytes: &[u8]) {
	fs::write(dir.join(name), bytes).expect("file");
}

fn set_dirs(g: &Games, dirs: &[&Path]) {
	let list: Vec<String> = dirs
		.iter()
		.map(|d| d.to_str().expect("utf-8").to_owned())
		.collect();
	g.core
		.settings()
		.set(
			"paths.library_dirs",
			&serde_json::to_string(&list).expect("json"),
			None,
		)
		.expect("set the directories");
}

fn scan_with(g: &Games, limits: ScanLimits) -> Value {
	let result = g
		.core
		.scan_library_with(limits)
		.expect("submit")
		.wait_bounded()
		.expect("scan job");
	let doc = result.0;
	assert_invariants(&doc);
	doc
}

fn scan(g: &Games) -> Value {
	scan_with(g, ScanLimits::default())
}

fn assert_invariants(doc: &Value) {
	let c = &doc["counts"];
	assert_eq!(
		c["examined"].as_u64(),
		Some(c["added"].as_u64().expect("added") + c["skipped"].as_u64().expect("skipped")),
		"examined = added + skipped: {doc}"
	);
}

fn skips(doc: &Value) -> Vec<(String, String, Value)> {
	doc["skipped"]
		.as_array()
		.expect("skipped")
		.iter()
		.map(|s| {
			(
				s["file"].as_str().expect("file").to_owned(),
				s["reason"].as_str().expect("reason").to_owned(),
				s["code"].clone(),
			)
		})
		.collect()
}

fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
	fs::read_dir(dir)
		.expect("read")
		.map(|e| {
			let e = e.expect("entry");
			(
				e.file_name().to_string_lossy().into_owned(),
				fs::read(e.path()).unwrap_or_default(),
			)
		})
		.collect()
}

fn image_path(g: &Games, id: &str) -> String {
	let id = reforgeon_core::GameId::new(id).expect("id");
	g.core.library().get(&id).expect("entry").image_path
}

fn small_limits() -> ScanLimits {
	ScanLimits::default()
}

#[test]
fn three_images_and_two_other_files_then_a_second_scan() {
	let g = Games::new();
	let dir = folder(&g, "my games");
	put(&dir, "a.iso", &iso_bytes(A));
	put(&dir, "b.ISO", &iso_bytes(B));
	put(&dir, "c.iso", &iso_bytes(C));
	put(&dir, "notes.txt", b"hello");
	put(&dir, "cover.png", b"png");
	set_dirs(&g, &[&dir]);
	let before = snapshot(&dir);

	let doc = scan(&g);
	assert_eq!(doc["added"].as_array().expect("added").len(), 3);
	let mut ids: Vec<&str> = doc["added"]
		.as_array()
		.expect("added")
		.iter()
		.map(|a| a["game_id"].as_str().expect("id"))
		.collect();
	ids.sort_unstable();
	assert_eq!(ids, ["SLES-50001", "SLUS-20001", "SLUS-21672"]);
	assert_eq!(
		skips(&doc),
		[
			("cover.png".into(), "extension".into(), Value::Null),
			("notes.txt".into(), "extension".into(), Value::Null),
		]
	);
	assert_eq!(
		doc["counts"],
		json!({ "directories": 1, "examined": 5, "added": 3, "skipped": 2, "not_examined": 0 })
	);
	assert_eq!(doc["truncated"], false);
	assert_eq!(doc["missing_directories"], json!([]));
	assert_eq!(g.core.library().list().expect("list").len(), 3);

	let again = scan(&g);
	assert_eq!(again["added"], json!([]));
	let known: Vec<_> = skips(&again)
		.into_iter()
		.filter(|s| s.1 == "already-in-library")
		.collect();
	assert_eq!(known.len(), 3);
	assert!(known.iter().all(|s| s.2 == json!("RF-LIB-002")));

	assert_eq!(snapshot(&dir), before, "the scanned folder is untouched");
	// No copy of an image appears in the data directory.
	let mut stack = vec![g.data().to_path_buf()];
	while let Some(d) = stack.pop() {
		for e in fs::read_dir(&d).expect("read") {
			let e = e.expect("entry");
			let p = e.path();
			if p.is_dir() {
				stack.push(p);
			} else {
				let ext = p
					.extension()
					.map_or_default(|x| x.to_string_lossy().to_lowercase());
				assert!(ext != "iso" && ext != "chd", "{p:?}");
			}
		}
	}
}

#[test]
fn the_same_image_in_two_folders_is_added_once_and_never_relocated() {
	let g = Games::new();
	let one = folder(&g, "one");
	let two = folder(&g, "two");
	put(&one, "x.iso", &iso_bytes(A));
	put(&two, "y.iso", &iso_bytes(A));

	set_dirs(&g, &[&one, &two]);
	let doc = scan(&g);
	assert_eq!(doc["added"].as_array().expect("added").len(), 1);
	assert_eq!(skips(&doc)[0].1, "already-in-library");
	let stored = image_path(&g, "SLUS-21672");
	assert!(stored.ends_with("x.iso"), "{stored}");

	scan(&g);
	set_dirs(&g, &[&two, &one]);
	scan(&g);
	scan(&g);
	assert_eq!(image_path(&g, "SLUS-21672"), stored);
}

#[test]
fn the_same_serial_with_another_image_is_rejected_and_the_entry_is_kept() {
	let g = Games::new();
	let one = folder(&g, "one");
	let two = folder(&g, "two");
	put(&one, "x.iso", &iso_bytes(A));
	let other = IsoBuilder::new().serial(A).volume_id("OTHER IMAGE").build();
	put(&two, "y.iso", &other);
	set_dirs(&g, &[&one]);
	scan(&g);
	let id = reforgeon_core::GameId::new("SLUS-21672").expect("id");
	let before = g.core.library().get(&id).expect("entry");

	set_dirs(&g, &[&two]);
	let doc = scan(&g);
	assert_eq!(
		skips(&doc),
		[("y.iso".into(), "rejected".into(), json!("RF-LIB-006"))]
	);
	assert_eq!(g.core.library().get(&id).expect("entry"), before);
}

#[test]
fn files_that_are_not_images_are_reported_as_such() {
	let g = Games::new();
	let dir = folder(&g, "bad");
	put(&dir, "text.iso", b"this is only text");
	put(
		&dir,
		"noserial.iso",
		&IsoBuilder::new().serial("NOT A SERIAL").build(),
	);
	set_dirs(&g, &[&dir]);
	let doc = scan(&g);
	assert_eq!(doc["added"], json!([]));
	let got = skips(&doc);
	assert_eq!(got.len(), 2);
	for (file, reason, code) in &got {
		assert_eq!(reason, "not-an-image", "{file}: {code}");
	}
	let no_serial = got.iter().find(|s| s.0 == "noserial.iso").expect("file");
	assert_eq!(no_serial.2, json!("RF-DISC-006"));
	assert_eq!(g.core.library().list().expect("list").len(), 0);
}

#[test]
fn missing_and_empty_settings() {
	let g = Games::new();
	// No directories at all.
	let doc = scan(&g);
	assert_eq!(doc["added"], json!([]));
	assert_eq!(doc["counts"]["directories"], 0);
	assert_eq!(doc["truncated"], false);

	let gone = g.dir.path().join("not there");
	let file = g.dir.path().join("a file");
	fs::write(&file, b"x").expect("file");
	set_dirs(&g, &[&gone, &file]);
	let doc = scan(&g);
	assert_eq!(
		doc["missing_directories"],
		json!([gone.to_str().expect("utf-8"), file.to_str().expect("utf-8")])
	);
	assert_eq!(doc["counts"]["directories"], 2);
}

#[test]
fn a_library_directory_that_is_a_link_is_not_read() {
	let g = Games::new();
	let real = folder(&g, "real");
	put(&real, "a.iso", &iso_bytes(A));
	let link = g.dir.path().join("linked");
	let made = links::try_dir_link(&real, &link);
	if !links::link_made_or_skip(made) {
		return;
	}
	set_dirs(&g, &[&link]);
	let doc = scan(&g);
	assert_eq!(
		doc["link_directories"],
		json!([link.to_str().expect("utf-8")])
	);
	assert_eq!(doc["added"], json!([]));
	assert_eq!(g.core.library().list().expect("list").len(), 0);
}

#[test]
fn the_identify_cap_counts_the_rest_as_not_examined() {
	let g = Games::new();
	let dir = folder(&g, "many");
	put(&dir, "a.iso", &iso_bytes(A));
	put(&dir, "b.iso", &iso_bytes(B));
	put(&dir, "c.iso", &iso_bytes(C));
	put(&dir, "d.txt", b"x");
	set_dirs(&g, &[&dir]);
	let doc = scan_with(
		&g,
		ScanLimits {
			identified: 2,
			..small_limits()
		},
	);
	assert_eq!(
		doc["counts"],
		json!({ "directories": 1, "examined": 3, "added": 2, "skipped": 1, "not_examined": 1 })
	);
	assert_eq!(doc["truncated"], true);
}

#[test]
fn the_directory_cap_leaves_the_rest_unread() {
	let g = Games::new();
	let one = folder(&g, "one");
	let two = folder(&g, "two");
	let three = folder(&g, "three");
	put(&one, "a.iso", &iso_bytes(A));
	put(&two, "b.iso", &iso_bytes(B));
	put(&three, "c.iso", &iso_bytes(C));
	set_dirs(&g, &[&one, &two, &three]);
	let doc = scan_with(
		&g,
		ScanLimits {
			directories: 2,
			..small_limits()
		},
	);
	assert_eq!(doc["counts"]["directories"], 2);
	assert_eq!(doc["counts"]["added"], 2);
	assert_eq!(doc["truncated"], true);
	assert_eq!(g.core.library().list().expect("list").len(), 2);
}

#[test]
fn the_reported_skip_cap_cuts_the_list_but_not_the_count() {
	let g = Games::new();
	let dir = folder(&g, "junk");
	for n in ["1.txt", "2.txt", "3.txt", "4.txt", "5.txt"] {
		put(&dir, n, b"x");
	}
	set_dirs(&g, &[&dir]);
	let doc = scan_with(
		&g,
		ScanLimits {
			reported_skips: 2,
			..small_limits()
		},
	);
	assert_eq!(doc["skipped"].as_array().expect("skipped").len(), 2);
	assert_eq!(doc["counts"]["skipped"], 5);
	assert_eq!(doc["counts"]["examined"], 5);
}

#[test]
fn the_entry_cap_leaves_cut_names_in_no_counter() {
	let g = Games::new();
	let dir = folder(&g, "big");
	for n in ["1.txt", "2.txt", "3.txt", "4.txt"] {
		put(&dir, n, b"x");
	}
	set_dirs(&g, &[&dir]);
	let doc = scan_with(
		&g,
		ScanLimits {
			entries: 3,
			..small_limits()
		},
	);
	assert_eq!(doc["counts"]["examined"], 3);
	assert_eq!(doc["counts"]["skipped"], 3);
	assert_eq!(doc["truncated"], true);
}

#[test]
fn a_subdirectory_changes_no_count() {
	let g = Games::new();
	let plain = folder(&g, "plain");
	let with_sub = folder(&g, "with sub");
	for dir in [&plain, &with_sub] {
		put(dir, "a.txt", b"x");
	}
	put(&plain, "g.iso", &iso_bytes(A));
	put(&with_sub, "g.iso", &iso_bytes(A));
	fs::create_dir(with_sub.join("inner")).expect("subdirectory");
	put(&with_sub.join("inner"), "deep.iso", &iso_bytes(B));

	set_dirs(&g, &[&plain]);
	let first = scan(&g);
	let g2 = Games::new();
	let with_sub2 = folder(&g2, "with sub");
	put(&with_sub2, "a.txt", b"x");
	put(&with_sub2, "g.iso", &iso_bytes(A));
	fs::create_dir(with_sub2.join("inner")).expect("subdirectory");
	put(&with_sub2.join("inner"), "deep.iso", &iso_bytes(B));
	set_dirs(&g2, &[&with_sub2]);
	let second = scan(&g2);
	assert_eq!(first["counts"], second["counts"]);
	assert_eq!(g2.core.library().list().expect("list").len(), 1);
}

fn terminal_events(sub: &Subscription, job: &str) -> Vec<String> {
	let mut out = Vec::new();
	while let Some(event) = sub.recv_timeout(Duration::from_millis(300)) {
		let json = event.to_json();
		if json["job_id"] != job {
			continue;
		}
		if let Some(name) = json["event"].as_str()
			&& matches!(name, "job.finished" | "job.failed" | "job.cancelled")
		{
			out.push(name.to_owned());
		}
	}
	out
}

#[test]
fn cancelling_leaves_a_cancelled_job_and_no_half_written_game() {
	let g = Games::new();
	let dir = folder(&g, "cancel");
	put(&dir, "a.iso", &iso_bytes(A));
	put(&dir, "b.iso", &iso_bytes(B));
	set_dirs(&g, &[&dir]);
	let before = snapshot(&dir);

	// Hold the library lock so the job cannot get past its first add before the cancel.
	let locks = LockManager::new(g.core.layout()).with_timeout(Duration::from_secs(5));
	let guard = locks.acquire(&LockName::Library).expect("lock");
	let sub = g.core.subscribe();
	let handle = g.core.scan_library().expect("submit");
	let job = handle.id().as_str().to_owned();
	handle.cancel().expect("cancel");
	drop(guard);
	let err = handle.wait_bounded().expect_err("cancelled");
	assert_eq!(err.exit_code(), 40);

	for entry in g.core.library().list().expect("list") {
		let id = reforgeon_core::GameId::new(&entry.game_id).expect("id");
		assert!(g.core.layout().identity_path(&id).is_file());
	}
	assert_eq!(snapshot(&dir), before);
	assert_eq!(terminal_events(&sub, &job).len(), 1);
}
