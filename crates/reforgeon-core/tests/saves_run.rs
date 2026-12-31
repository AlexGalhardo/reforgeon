//! The run job and the saves: the pre-launch card check and the automatic backup.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use reforgeon_core::{
	BackupReason, BuildId, CardPolicy, CoreError, GameRef, HasErrorCode, SaveKind, Subscription,
};
use serde_json::Value;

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
use saves_rig::{Rig, TestFaults, pattern};

fn collect(sub: &Subscription, job: &str) -> Vec<Value> {
	let mut out = Vec::new();
	while let Some(event) = sub.recv_timeout(Duration::from_millis(500)) {
		let json = event.to_json();
		if json["job_id"] != job {
			continue;
		}
		let end = matches!(json["event"].as_str(), Some("job.finished" | "job.failed"));
		out.push(json);
		if end {
			break;
		}
	}
	out
}

fn run_build(rig: &Rig, build: Option<&BuildId>) -> (Result<Value, CoreError>, Vec<Value>) {
	let sub = rig.core().subscribe();
	let handle = rig
		.core()
		.run(&GameRef::Id(rig.id.clone()), build)
		.expect("submit");
	let id = handle.id().as_str().to_owned();
	let result = handle.wait_bounded().map(|r| r.0);
	(result, collect(&sub, &id))
}

fn latest_build(rig: &Rig) -> BuildId {
	let text = rig
		.core()
		.library()
		.get(&rig.id)
		.expect("entry")
		.latest_build_id
		.expect("a build exists");
	BuildId::parse(&text).expect("build id")
}

fn rig_with(policy: CardPolicy) -> (Rig, Arc<TestFaults>) {
	let faults = Arc::new(TestFaults::default());
	let f = faults.clone();
	let rig = Rig::with_deps(move |deps| deps.with_saves_faults(f).with_card_policy(policy));
	rig.games.build(&rig.id);
	(rig, faults)
}

fn ticking() -> (Rig, Arc<TestFaults>) {
	let (rig, faults) = rig_with(CardPolicy::default());
	faults.ticking.store(true, Ordering::SeqCst);
	(rig, faults)
}

fn pre_run_backups(rig: &Rig) -> Vec<(String, Option<String>)> {
	rig.core()
		.saves()
		.list(&rig.id)
		.expect("list")
		.entries
		.iter()
		.filter(|e| e.kind == SaveKind::Backup)
		.filter_map(|e| e.backup.as_ref())
		.filter(|b| b.reason == Some(BackupReason::PreRun))
		.map(|b| (b.id.to_string(), b.build_id.clone()))
		.collect()
}

#[test]
fn the_card_check_stops_a_run_on_a_card_the_policy_refuses_and_names_a_backup() {
	let (rig, faults) = rig_with(CardPolicy {
		max_bytes: 64 * 1024 * 1024,
		accepted_sizes: Some(vec![16]),
	});
	let backup = "20261128T120000Z";
	rig.make_backup(backup, "manual", &[("card.ps2", &pattern(16, 1))]);
	let card = pattern(15, 2);
	rig.write("card.ps2", &card);
	let (result, events) = run_build(&rig, None);
	let err = result.expect_err("the run is refused");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(err.exit_code(), 30);
	assert!(
		err.detail()
			.is_some_and(|d| d.contains(&format!("restore available: {backup}"))),
		"{:?}",
		err.detail()
	);
	assert_eq!(rig.read("card.ps2"), card, "the card is byte-identical");
	assert_eq!(player::starts(&rig.games.image(&rig.id)), [] as [String; 0]);
	assert_eq!(events.last().expect("last")["event"], "job.failed");
	assert_eq!(faults.opens.load(Ordering::SeqCst), 0);
}

#[test]
fn with_the_default_policy_the_same_card_runs() {
	let (rig, _faults) = rig_with(CardPolicy::default());
	rig.write("card.ps2", &pattern(15, 2));
	let (result, _events) = run_build(&rig, None);
	assert_eq!(result.expect("run")["exit_code"], 0);
	assert_eq!(rig.read("card.ps2"), pattern(15, 2));
}

#[test]
fn a_refused_card_without_any_backup_says_so() {
	let (rig, _faults) = rig_with(CardPolicy {
		max_bytes: 10,
		accepted_sizes: None,
	});
	rig.write("card.ps2", &pattern(15, 2));
	let err = run_build(&rig, None).0.expect_err("over the cap");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert!(
		err.detail()
			.is_some_and(|d| d.contains("no backup is available"))
	);
}

#[test]
fn a_directory_named_card_ps2_fails_the_run() {
	let (rig, _faults) = rig_with(CardPolicy::default());
	fs::create_dir_all(rig.saves().join("card.ps2")).expect("directory");
	let err = run_build(&rig, None).0.expect_err("not a file");
	assert_eq!(err.code(), Some("RF-IO-007"));
	assert_eq!(player::starts(&rig.games.image(&rig.id)), [] as [String; 0]);
}

#[test]
fn no_card_is_not_an_error_and_the_game_runs() {
	let (rig, _faults) = rig_with(CardPolicy::default());
	let check = rig.core().saves().check_card(&rig.id).expect("check");
	assert!(!check.present && check.valid && check.size.is_none());
	let (result, _events) = run_build(&rig, None);
	result.expect("a game with no card runs");
	assert_eq!(player::starts(&rig.games.image(&rig.id)).len(), 1);
	assert!(
		rig.core()
			.layout()
			.saves_dir(&rig.id)
			.starts_with(rig.core().data_dir())
	);
}

#[test]
fn check_card_reports_the_size_and_the_reason() {
	let (rig, _faults) = rig_with(CardPolicy {
		max_bytes: 100,
		accepted_sizes: Some(vec![16]),
	});
	rig.write("card.ps2", &pattern(16, 1));
	let ok = rig.core().saves().check_card(&rig.id).expect("check");
	assert!(ok.present && ok.valid);
	assert_eq!(ok.size, Some(16));
	rig.write("card.ps2", &pattern(17, 1));
	let bad = rig.core().saves().check_card(&rig.id).expect("check");
	assert!(bad.present && !bad.valid);
	assert_eq!(bad.size, Some(17));
	assert!(bad.reason.is_some_and(|r| r.contains("policy")));
	rig.write("card.ps2", &pattern(101, 1));
	let over = rig.core().saves().check_card(&rig.id).expect("check");
	assert!(!over.valid);
	let unknown = reforgeon_core::GameId::new("SLES-00001").expect("id");
	assert_eq!(
		rig.core()
			.saves()
			.check_card(&unknown)
			.expect_err("unknown")
			.code(),
		Some("RF-LIB-001")
	);
}

#[test]
fn a_card_that_is_a_link_is_refused_by_the_check() {
	let (rig, _faults) = rig_with(CardPolicy::default());
	let real = rig.games.dir.path().join("real-card.bin");
	fs::write(&real, b"real").expect("real");
	if !links::link_made_or_skip(links::try_file_symlink(
		&real,
		&rig.saves().join("card.ps2"),
	)) {
		return;
	}
	let check = rig.core().saves().check_card(&rig.id).expect("check");
	assert!(check.present && !check.valid);
	assert_eq!(check.size, None);
	assert_eq!(
		run_build(&rig, None).0.expect_err("link").code(),
		Some("RF-IO-007")
	);
}

#[test]
fn auto_backup_makes_one_pre_run_backup_per_build_id() {
	let (rig, _faults) = ticking();
	rig.write("card.ps2", &pattern(100, 1));
	let first = latest_build(&rig);
	run_build(&rig, Some(&first)).0.expect("first run");
	let after_first = pre_run_backups(&rig);
	assert_eq!(after_first.len(), 1);
	assert_eq!(after_first[0].1.as_deref(), Some(first.as_str()));

	run_build(&rig, Some(&first))
		.0
		.expect("second run of the same build");
	assert_eq!(
		pre_run_backups(&rig).len(),
		1,
		"the same build makes no further backup"
	);

	rig.games.build(&rig.id);
	let second = latest_build(&rig);
	assert_ne!(second.as_str(), first.as_str());
	run_build(&rig, Some(&second))
		.0
		.expect("run of another build");
	let both = pre_run_backups(&rig);
	assert_eq!(both.len(), 2);
	assert!(
		both.iter()
			.any(|(_, b)| b.as_deref() == Some(second.as_str()))
	);

	run_build(&rig, Some(&first))
		.0
		.expect("third run of the first build");
	assert_eq!(
		pre_run_backups(&rig).len(),
		2,
		"D-11: no backup for a build already backed up"
	);

	// A manually deleted pre-run backup makes the next launch create one again.
	let name = format!("backups/{}", after_first[0].0);
	rig.core()
		.saves()
		.delete(&rig.id, &name, &name)
		.expect("delete the backup");
	run_build(&rig, Some(&first))
		.0
		.expect("run after the delete");
	assert_eq!(pre_run_backups(&rig).len(), 2);
	assert_eq!(
		rig.read("card.ps2"),
		pattern(100, 1),
		"the card is never touched"
	);
}

#[test]
fn auto_backup_off_makes_none_and_without_a_card_makes_none() {
	let (rig, _faults) = ticking();
	rig.core()
		.settings()
		.set("saves.auto_backup", "false", Some(&rig.id))
		.expect("off");
	rig.write("card.ps2", &pattern(100, 1));
	run_build(&rig, None).0.expect("run");
	assert_eq!(pre_run_backups(&rig).len(), 0);

	let (rig, _faults) = ticking();
	run_build(&rig, None).0.expect("run without a card");
	assert_eq!(pre_run_backups(&rig).len(), 0);
}

#[test]
fn auto_backup_failure_warns_and_the_run_still_succeeds() {
	let (rig, faults) = ticking();
	rig.write("card.ps2", &pattern(100, 1));
	faults.fail_open_at.store(1, Ordering::SeqCst);
	let (result, events) = run_build(&rig, None);
	assert_eq!(result.expect("the run succeeds")["exit_code"], 0);
	let warning = events
		.iter()
		.find(|e| e["event"] == "job.log" && e["level"] == "warn")
		.expect("a warning");
	let message = warning["message"].as_str().expect("message");
	assert!(message.contains("automatic backup"), "{message}");
	assert!(!message.contains("card.ps2"), "no file name in the log");
	assert_eq!(pre_run_backups(&rig).len(), 0);
	assert_eq!(rig.read("card.ps2"), pattern(100, 1));
}

#[test]
fn auto_backup_applies_retention() {
	let (rig, _faults) = ticking();
	rig.core()
		.settings()
		.set("saves.backup_retention", "2", Some(&rig.id))
		.expect("retention");
	rig.write("card.ps2", &pattern(100, 1));
	for _ in 0..4 {
		rig.games.build(&rig.id);
		let build = latest_build(&rig);
		run_build(&rig, Some(&build)).0.expect("run");
	}
	assert_eq!(pre_run_backups(&rig).len(), 2);
}
