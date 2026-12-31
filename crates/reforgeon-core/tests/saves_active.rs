//! Every modifying saves operation is refused while a job or a process holds the game lock:
//! once with a separate process (the `lock_holder` helper) and once with a run job blocked
//! inside the fake player.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

use reforgeon_core::{BackupId, CoreError, GameRef, HasErrorCode};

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

use bounded::WaitBounded;
use saves_rig::{GAME, Rig, pattern, sha256_hex};

struct ProcessHolder {
	child: Child,
}

impl ProcessHolder {
	fn spawn(rig: &Rig) -> Self {
		let mut child = Command::new(env!("CARGO_BIN_EXE_lock_holder"))
			.arg(rig.core().data_dir())
			.arg(format!("game-{GAME}"))
			.arg("5000")
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.spawn()
			.expect("spawn helper");
		let stdout: ChildStdout = child.stdout.take().expect("stdout");
		let mut line = String::new();
		BufReader::new(stdout).read_line(&mut line).expect("read");
		assert_eq!(line.trim(), "locked", "the helper holds the game lock");
		Self { child }
	}

	fn release(mut self) {
		drop(self.child.stdin.take());
		assert_eq!(self.child.wait().expect("wait").code(), Some(0));
	}
}

/// Names, sizes and hashes of everything under `saves/`.
fn snapshot(rig: &Rig) -> Vec<(String, u64, String)> {
	fn walk(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<(String, u64, String)>) {
		for entry in fs::read_dir(dir).expect("dir") {
			let path = entry.expect("entry").path();
			let rel = path
				.strip_prefix(base)
				.expect("inside")
				.to_string_lossy()
				.replace('\u{5c}', "/");
			if path.is_dir() {
				out.push((rel, 0, String::new()));
				walk(&path, base, out);
			} else {
				let bytes = fs::read(&path).expect("file");
				out.push((rel, bytes.len() as u64, sha256_hex(&bytes)));
			}
		}
	}
	let mut out = Vec::new();
	walk(&rig.saves(), &rig.saves(), &mut out);
	out.sort();
	out
}

type Operation<'a> = Box<dyn Fn() -> Result<(), CoreError> + 'a>;

struct Fixture {
	rig: Rig,
	out: PathBuf,
	source: PathBuf,
	backup: BackupId,
}

fn fixture() -> Fixture {
	let rig = Rig::new();
	rig.write("card.ps2", &pattern(300, 1));
	rig.write("other.bin", &pattern(40, 2));
	let backup = "20261128T120000Z";
	rig.make_backup(backup, "manual", &[("card.ps2", &pattern(300, 7))]);
	let out = rig.games.dir.path().join("out");
	fs::create_dir_all(&out).expect("out");
	let source = rig.games.dir.path().join("source.bin");
	fs::write(&source, pattern(64, 3)).expect("source");
	Fixture {
		rig,
		out,
		source,
		backup: BackupId::parse(backup).expect("id"),
	}
}

fn operations(f: &Fixture) -> Vec<(&'static str, Operation<'_>)> {
	let id = &f.rig.id;
	vec![
		(
			"backup",
			Box::new(move || f.rig.core().saves().backup(id).map(|_| ())),
		),
		(
			"export",
			Box::new(move || {
				f.rig
					.core()
					.saves()
					.export(id, "card.ps2", &f.out.join("copy.ps2"), false)
					.map(|_| ())
			}),
		),
		(
			"import",
			Box::new(move || f.rig.core().saves().import(id, &f.source).map(|_| ())),
		),
		(
			"restore",
			Box::new(move || f.rig.core().saves().restore(id, &f.backup).map(|_| ())),
		),
		(
			"delete",
			Box::new(move || {
				f.rig
					.core()
					.saves()
					.delete(id, "other.bin", "other.bin")
					.map(|_| ())
			}),
		),
	]
}

fn assert_all_refused_and_nothing_changed(f: &Fixture) {
	let before = snapshot(&f.rig);
	for (name, op) in operations(f) {
		let err = op().expect_err(name);
		assert_eq!(err.code(), Some("RF-LIB-006"), "{name}");
		assert_eq!(err.detail(), Some("job active"), "{name}");
		assert_eq!(snapshot(&f.rig), before, "{name} changed saves/");
	}
	assert_eq!(
		fs::read_dir(&f.out).expect("out").count(),
		0,
		"export wrote nothing"
	);
	// The read-only calls work while the game is in use.
	let listing = f.rig.core().saves().list(&f.rig.id).expect("list");
	assert_eq!(listing.entries.len(), 3);
	let card = f.rig.core().saves().check_card(&f.rig.id).expect("check");
	assert!(card.present && card.valid);
}

fn assert_all_succeed(f: &Fixture) {
	for (name, op) in operations(f) {
		op().expect(name);
	}
}

#[test]
fn five_operations_are_refused_while_another_process_holds_the_game_lock() {
	let f = fixture();
	let holder = ProcessHolder::spawn(&f.rig);
	assert_all_refused_and_nothing_changed(&f);
	holder.release();
	assert_all_succeed(&f);
}

#[test]
fn five_operations_are_refused_while_a_run_job_holds_the_game_lock() {
	let f = fixture();
	f.rig.games.build(&f.rig.id);
	let disc = f.rig.games.image(&f.rig.id);
	player::script(&disc, "gate");
	let handle = f
		.rig
		.core()
		.run(&GameRef::Id(f.rig.id.clone()), None)
		.expect("submit the run");
	player::wait_started(&disc);
	// The run job's own automatic backup is part of the starting state.
	assert_all_refused_and_nothing_changed_with_backup(&f);
	player::release(&disc);
	handle.wait_bounded().expect("the run ends");
	assert_all_succeed(&f);
}

/// The run made its pre-run backup before the game started, so the listing has one more.
fn assert_all_refused_and_nothing_changed_with_backup(f: &Fixture) {
	let before = snapshot(&f.rig);
	for (name, op) in operations(f) {
		let err = op().expect_err(name);
		assert_eq!(err.code(), Some("RF-LIB-006"), "{name}");
		assert_eq!(err.detail(), Some("job active"), "{name}");
		assert_eq!(snapshot(&f.rig), before, "{name} changed saves/");
	}
	let listing = f.rig.core().saves().list(&f.rig.id).expect("list");
	assert_eq!(
		listing.entries.len(),
		4,
		"card, other, the manual and the pre-run backup"
	);
	assert!(
		f.rig
			.core()
			.saves()
			.check_card(&f.rig.id)
			.expect("check")
			.valid
	);
}
