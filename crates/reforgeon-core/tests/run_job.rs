//! The run job, the pid records and the start-up recovery of orphaned jobs, with the fake
//! player as the built game and a fake of the process calls.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::{
	BuildId, Core, CoreDeps, CoreError, CoreOptions, DataDirLayout, Event, EventBody, GameEvent,
	GameId, GameRef, GameState, HasErrorCode, JobId, JobKind, LockManager, LockName, ProcessOps,
	RemoveScope, Subscription,
};
use reforgeon_disc::test_support::IsoBuilder;
use serde_json::{Value, json};
use tempfile::TempDir;

#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;

#[path = "support/bounded.rs"]
mod bounded;
use bounded::WaitBounded;

const GAME: &str = "SLUS-21672";

/// Process calls of the tests: tokens by pid, one token for every other pid when set, and every
/// pid that was asked to end.
#[derive(Default)]
struct FakeProcesses {
	tokens: Mutex<HashMap<u32, String>>,
	any: Mutex<Option<String>>,
	terminated: Mutex<Vec<u32>>,
}

impl FakeProcesses {
	fn set(&self, pid: u32, token: &str) {
		self.tokens
			.lock()
			.expect("lock")
			.insert(pid, token.to_owned());
	}

	fn set_any(&self, token: &str) {
		*self.any.lock().expect("lock") = Some(token.to_owned());
	}

	fn terminated(&self) -> Vec<u32> {
		self.terminated.lock().expect("lock").clone()
	}
}

impl ProcessOps for FakeProcesses {
	fn start_token(&self, pid: u32) -> Option<String> {
		let known = self.tokens.lock().expect("lock").get(&pid).cloned();
		known.or_else(|| self.any.lock().expect("lock").clone())
	}

	fn terminate(&self, pid: u32) -> bool {
		self.terminated.lock().expect("lock").push(pid);
		true
	}
}

struct Env {
	dir: TempDir,
	core: Core,
	processes: Arc<FakeProcesses>,
	image: PathBuf,
	id: GameId,
}

fn options(dir: &Path) -> CoreOptions {
	CoreOptions {
		data_dir: dir.join("data"),
		offline: false,
	}
}

fn deps(processes: &Arc<FakeProcesses>) -> CoreDeps {
	CoreDeps::default()
		.with_processes(processes.clone())
		.with_lock_timeout(Duration::from_millis(300))
}

/// A data directory with the game admitted; `built` also builds it.
fn env(built: bool) -> Env {
	let dir = tempfile::tempdir().expect("temp dir");
	let user = dir.path().join("user files");
	fs::create_dir_all(&user).expect("user dir");
	let image = user.join("my game.iso");
	let iso = IsoBuilder::new()
		.boot_bytes(
			ElfBuilder::new()
				.exec_segment(0x0010_0000, &[0; 32])
				.build(),
		)
		.build();
	fs::write(&image, iso).expect("image");
	let processes = Arc::new(FakeProcesses::default());
	let core = Core::open_with(options(dir.path()), deps(&processes)).expect("open");
	core.library_add(&image)
		.expect("submit")
		.wait_bounded()
		.expect("added");
	let env = Env {
		dir,
		core,
		processes,
		image,
		id: GameId::new(GAME).expect("id"),
	};
	if built {
		build(&env);
	}
	env
}

/// Builds the game and returns the new build id.
fn build(env: &Env) -> String {
	env.core
		.build(&game(env), player::options())
		.expect("submit")
		.wait_bounded()
		.expect("built");
	env.core
		.library()
		.get(&env.id)
		.expect("entry")
		.latest_build_id
		.expect("a build exists")
}

fn game(env: &Env) -> GameRef {
	GameRef::Id(env.id.clone())
}

fn state(env: &Env) -> GameState {
	env.core.library().get(&env.id).expect("entry").state
}

fn latest_dir(env: &Env) -> PathBuf {
	let entry = env.core.library().get(&env.id).expect("entry");
	env.core
		.layout()
		.builds_dir(&env.id)
		.join(entry.latest_build_id.expect("a build exists"))
}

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

fn names(events: &[Value]) -> Vec<&str> {
	events
		.iter()
		.filter_map(|e| e["event"].as_str())
		.filter(|n| *n != "job.progress")
		.collect()
}

fn run_once(env: &Env) -> (Result<Value, CoreError>, Vec<Value>) {
	let sub = env.core.subscribe();
	let handle = env.core.run(&game(env), None).expect("submit");
	let id = handle.id().as_str().to_owned();
	let result = handle.wait_bounded().map(|r| r.0);
	(result, collect(&sub, &id))
}

fn refusal(env: &Env, build: Option<&BuildId>) -> CoreError {
	env.core.run(&game(env), build).err().expect("refused")
}

fn runs_lines(env: &Env) -> Vec<Value> {
	let path = env.core.layout().reports_dir(&env.id).join("runs.jsonl");
	fs::read_to_string(path)
		.unwrap_or_default()
		.lines()
		.map(|l| serde_json::from_str(l).expect("valid line"))
		.collect()
}

#[test]
fn a_normal_exit_emits_the_run_events_and_appends_a_record() {
	let env = env(true);
	let (result, events) = run_once(&env);
	let result = result.expect("run succeeds");
	assert_eq!(result["exit_code"], 0);

	assert_eq!(
		names(&events),
		["job.started", "run.started", "run.exited", "job.finished"]
	);
	let build_id = env
		.core
		.library()
		.get(&env.id)
		.expect("entry")
		.latest_build_id
		.expect("a build exists");
	let started = &events[1];
	assert!(started["pid"].as_u64().is_some_and(|pid| pid > 0));
	assert_eq!(started["build_id"], build_id.as_str());
	assert_eq!(started["command_id"], "scale1-windowed");
	assert_eq!(events[2]["exit_status"], 0);

	let lines = runs_lines(&env);
	assert_eq!(lines.len(), 1);
	assert_eq!(lines[0]["build_id"], build_id.as_str());
	assert_eq!(lines[0]["exit_code"], 0);
	assert_eq!(lines[0]["scale"], 1);
	assert!(lines[0]["started_at"].as_str().is_some());
	assert!(lines[0]["duration_ms"].is_u64());

	assert_eq!(state(&env), GameState::Built, "running is never stored");
	let entry = env.core.library().get(&env.id).expect("entry");
	assert!(entry.last_played_at.is_some());

	// A second run appends a second line.
	run_once(&env).0.expect("second run");
	assert_eq!(runs_lines(&env).len(), 2);
}

#[test]
fn the_game_gets_the_disc_and_the_run_settings_and_the_image_stays() {
	let env = env(true);
	let settings = env.core.settings();
	settings
		.set("run.scale", "3", Some(&env.id))
		.expect("scale");
	settings
		.set("run.fullscreen", "true", None)
		.expect("fullscreen");
	let before = fs::read(&env.image).expect("read");
	run_once(&env).0.expect("run succeeds");
	let image = env.image.to_str().expect("path");
	assert_eq!(
		player::starts(&env.image),
		[format!("3\t--disc\t{image}\t--fullscreen")]
	);
	assert_eq!(fs::read(&env.image).expect("read"), before);
}

#[test]
fn a_failing_exit_is_a_run_error_and_is_still_recorded() {
	let env = env(true);
	player::script(&env.image, "exit 7");
	let (result, events) = run_once(&env);
	let err = result.expect_err("run fails");
	assert_eq!(err.code(), Some("RF-ENGINE-006"));
	assert_eq!(err.exit_code(), 22);
	assert_eq!(err.detail(), Some("exit code 7"));
	let exited = events
		.iter()
		.find(|e| e["event"] == "run.exited")
		.expect("run.exited");
	assert_eq!(exited["exit_status"], 7);
	let last = events.last().expect("last");
	assert_eq!(last["event"], "job.failed");
	assert_eq!(last["code"], "RF-ENGINE-006");
	assert_eq!(runs_lines(&env)[0]["exit_code"], 7);
	assert_eq!(state(&env), GameState::Built);
}

#[test]
fn cancelling_a_run_stops_the_game_without_a_record() {
	let env = env(true);
	player::script(&env.image, "hang");
	let handle = env.core.run(&game(&env), None).expect("submit");
	player::wait_started(&env.image);
	handle.cancel().expect("cancel");
	// The script outlives the deadline of the wait unless the game is stopped.
	let err = handle.wait_bounded().expect_err("cancelled");
	assert_eq!(err.exit_code(), 40);
	assert_eq!(runs_lines(&env).len(), 0);
	assert_eq!(state(&env), GameState::Built);
}

#[test]
fn a_run_without_a_build_is_refused_with_rf_lib_004() {
	let bare = env(false);
	let err = refusal(&bare, None);
	assert_eq!(err.code(), Some("RF-LIB-004"));
	assert_eq!(err.exit_code(), 22);

	let built = env(true);
	let unknown = BuildId::parse("bld-20200101T000000Z-a1b2c3d4").expect("valid id");
	assert_eq!(refusal(&built, Some(&unknown)).code(), Some("RF-LIB-004"));
}

#[test]
fn a_build_of_the_removed_engine_has_to_be_built_again() {
	let env = env(true);
	let manifest = latest_dir(&env).join("build-manifest.json");
	let old = json!({
		"schema_version": 1,
		"build_id": "bld-20261128T140307Z-a1b2c3d4",
		"game_id": GAME,
		"engine": {"kind": "native-recomp"},
		"outcome": "succeeded",
	});
	fs::write(&manifest, old.to_string()).expect("old manifest");
	assert_eq!(refusal(&env, None).code(), Some("RF-LIB-004"));
	build(&env);
	run_once(&env).0.expect("runs after the new build");
}

#[test]
fn a_manifest_that_names_a_path_is_never_started() {
	let env = env(true);
	let manifest = latest_dir(&env).join("build-manifest.json");
	let mut value: Value =
		serde_json::from_slice(&fs::read(&manifest).expect("read")).expect("json");
	value["executable"] = json!("../../../elsewhere");
	fs::write(&manifest, value.to_string()).expect("edit");
	assert_eq!(refusal(&env, None).code(), Some("RF-LIB-004"));
}

#[test]
fn a_build_whose_executable_is_gone_cannot_be_started() {
	let env = env(true);
	for entry in fs::read_dir(latest_dir(&env))
		.expect("build folder")
		.flatten()
	{
		let path = entry.path();
		if path.extension().is_none_or(|e| e != "json") {
			fs::remove_file(path).expect("remove the executable");
		}
	}
	let err = run_once(&env).0.expect_err("nothing to start");
	assert_eq!(err.code(), Some("RF-ENGINE-006"));
	assert_eq!(runs_lines(&env), [] as [Value; 0]);
}

#[test]
fn a_changed_image_is_not_played() {
	let env = env(true);
	let mut bytes = fs::read(&env.image).expect("read");
	bytes.extend_from_slice(&[9; 2048]);
	fs::write(&env.image, bytes).expect("change");
	let err = run_once(&env).0.expect_err("refused");
	assert_eq!(err.code(), Some("RF-LIB-007"));
	assert_eq!(player::starts(&env.image), [] as [String; 0]);
}

#[test]
fn a_chosen_build_is_run_instead_of_the_latest() {
	let env = env(false);
	let first = build(&env);
	let second = build(&env);
	assert_ne!(first, second);
	let chosen = BuildId::parse(&first).expect("id");
	let result = env
		.core
		.run(&game(&env), Some(&chosen))
		.expect("submit")
		.wait_bounded()
		.expect("run")
		.0;
	assert_eq!(result["build_id"], first.as_str());
}

#[test]
fn a_run_holds_the_game_lock_and_records_the_game_process() {
	let env = env(true);
	env.processes.set_any("token-1");
	player::script(&env.image, "gate");
	let sub = env.core.subscribe();
	let handle = env.core.run(&game(&env), None).expect("submit");
	player::wait_started(&env.image);
	let job = handle.id().clone();

	// The game lock is held: removal is refused and no other job can take it.
	let err = env
		.core
		.library()
		.remove(&env.id, RemoveScope::Entry)
		.expect_err("a job is active");
	assert_eq!(err.code(), Some("RF-LIB-006"));
	let layout = DataDirLayout::new(env.core.data_dir());
	let short = LockManager::new(&layout).with_timeout(Duration::from_millis(100));
	assert!(short.acquire(&LockName::Game(env.id.clone())).is_err());

	// The pid record names the game process with its start token.
	let locks = layout.locks_dir();
	let record: Value = serde_json::from_str(
		&fs::read_to_string(locks.join(format!("{}.pid.json", job.as_str()))).expect("pid record"),
	)
	.expect("json");
	assert_eq!(record["kind"], "run");
	assert_eq!(record["game_id"], GAME);
	assert_eq!(record["child"]["start_token"], "token-1");
	assert!(locks.join(format!("{}.alive", job.as_str())).is_file());

	player::release(&env.image);
	handle.wait_bounded().expect("run succeeds");
	let events = collect(&sub, job.as_str());
	let started = events
		.iter()
		.find(|e| e["event"] == "run.started")
		.expect("run.started");
	assert_eq!(record["child"]["pid"], started["pid"]);
	assert!(
		!locks.join(format!("{}.pid.json", job.as_str())).exists(),
		"a finished job leaves no pid record"
	);
	assert!(!locks.join(format!("{}.alive", job.as_str())).exists());
}

// ---- start-up recovery -------------------------------------------------------------

struct Orphan {
	job: JobId,
	log: PathBuf,
	pid_record: PathBuf,
	alive: PathBuf,
	marker: PathBuf,
}

/// What a crashed process leaves: an unfinished log, a pid record, a lock file nobody holds
/// and a cancel marker.
fn plant_orphan(layout: &DataDirLayout, child: Option<(u32, &str)>) -> Orphan {
	plant_orphan_of(layout, JobKind::Run, child)
}

fn plant_orphan_of(layout: &DataDirLayout, kind: JobKind, child: Option<(u32, &str)>) -> Orphan {
	let job = JobId::new();
	fs::create_dir_all(layout.logs_dir()).expect("logs");
	fs::create_dir_all(layout.locks_dir()).expect("locks");
	let started = Event::new(
		Some(job.as_str().to_owned()),
		Some(GAME.to_owned()),
		EventBody::JobStarted {
			kind,
			args: json!({}),
		},
	)
	.to_json_line();
	let log = layout.logs_dir().join(format!("{}.jsonl", job.as_str()));
	fs::write(&log, format!("{started}\n")).expect("log");
	let pid_record = layout
		.locks_dir()
		.join(format!("{}.pid.json", job.as_str()));
	fs::write(
		&pid_record,
		json!({
			"schema_version": 1,
			"job_id": job.as_str(),
			"kind": kind.as_str(),
			"game_id": GAME,
			"host_pid": 999_999,
			"started_at": "2026-11-28T12:00:00Z",
			"child": child.map(|(pid, token)| json!({"pid": pid, "start_token": token})),
		})
		.to_string(),
	)
	.expect("pid record");
	let alive = layout.locks_dir().join(format!("{}.alive", job.as_str()));
	File::create(&alive).expect("alive");
	let marker = layout.locks_dir().join(format!("{}.cancel", job.as_str()));
	File::create(&marker).expect("marker");
	Orphan {
		job,
		log,
		pid_record,
		alive,
		marker,
	}
}

fn last_line(path: &Path) -> Value {
	let text = fs::read_to_string(path).expect("log");
	serde_json::from_str(text.lines().last().expect("a line")).expect("json")
}

fn reopen(env: &Env) -> Core {
	Core::open_with(options(env.dir.path()), deps(&env.processes)).expect("reopen")
}

#[test]
fn an_orphan_of_a_crash_is_terminated_marked_interrupted_and_cleaned() {
	let env = env(true);
	let layout = DataDirLayout::new(env.core.data_dir());
	env.processes.set(4242, "token-1");
	let orphan = plant_orphan(&layout, Some((4242, "token-1")));

	let core = reopen(&env);
	assert_eq!(env.processes.terminated(), [4242]);
	let report = core.open_report();
	assert_eq!(report.interrupted_jobs.len(), 1);
	assert_eq!(report.interrupted_jobs[0].job_id, orphan.job);
	assert!(report.interrupted_jobs[0].child_terminated);

	let last = last_line(&orphan.log);
	assert_eq!(last["event"], "job.failed");
	assert_eq!(last["code"], "RF-LIB-006");
	assert_eq!(last["detail"]["detail"], "interrupted");
	assert_eq!(last["job_id"], orphan.job.as_str());
	assert_eq!(last["game_id"], GAME);
	assert!(!orphan.pid_record.exists());
	assert!(!orphan.alive.exists());
	assert!(
		!orphan.marker.exists(),
		"the stale cancel marker is cleared"
	);

	// Idempotent: nothing is left to do on the next open.
	let again = reopen(&env);
	assert_eq!(again.open_report().interrupted_jobs.len(), 0);
	assert_eq!(env.processes.terminated(), [4242]);
}

#[test]
fn a_child_whose_start_token_changed_is_never_terminated() {
	let env = env(true);
	let layout = DataDirLayout::new(env.core.data_dir());
	// The pid now belongs to another process: same number, different start time.
	env.processes.set(4242, "token-2");
	let orphan = plant_orphan(&layout, Some((4242, "token-1")));
	let core = reopen(&env);
	assert_eq!(env.processes.terminated().len(), 0);
	let job = &core.open_report().interrupted_jobs[0];
	assert!(!job.child_terminated);
	assert_eq!(last_line(&orphan.log)["event"], "job.failed");

	// A pid that no longer exists is not terminated either.
	let gone = plant_orphan(&layout, Some((777, "token-9")));
	reopen(&env);
	assert_eq!(env.processes.terminated().len(), 0);
	assert_eq!(last_line(&gone.log)["event"], "job.failed");
}

#[test]
fn a_job_whose_process_still_runs_is_left_alone() {
	let env = env(true);
	let layout = DataDirLayout::new(env.core.data_dir());
	env.processes.set(4242, "token-1");
	let orphan = plant_orphan(&layout, Some((4242, "token-1")));
	// Another process holds the job's lock, as a running job does.
	let owner = File::options()
		.read(true)
		.write(true)
		.open(&orphan.alive)
		.expect("open");
	owner.try_lock().expect("take the job lock");

	let core = reopen(&env);
	assert_eq!(core.open_report().interrupted_jobs.len(), 0);
	assert_eq!(env.processes.terminated().len(), 0);
	assert!(orphan.pid_record.exists() && orphan.alive.exists() && orphan.marker.exists());
	assert_eq!(last_line(&orphan.log)["event"], "job.started");

	drop(owner);
	let core = reopen(&env);
	assert_eq!(
		core.open_report().interrupted_jobs.len(),
		1,
		"once the owner is gone"
	);
}

#[test]
fn stale_cancel_markers_are_cleared_and_their_unfinished_jobs_marked() {
	let env = env(true);
	let layout = DataDirLayout::new(env.core.data_dir());
	// A job that never wrote a pid record or lock file but has a marker and an open log.
	let orphan = plant_orphan(&layout, None);
	fs::remove_file(&orphan.pid_record).expect("rm");
	fs::remove_file(&orphan.alive).expect("rm");
	// A marker of a job that finished normally: cleared without a second terminal event.
	let finished = plant_orphan(&layout, None);
	let done = Event::new(
		Some(finished.job.as_str().to_owned()),
		Some(GAME.to_owned()),
		EventBody::JobFinished {
			state: reforgeon_core::FinishState::Succeeded,
			duration_ms: 1,
			result: None,
		},
	)
	.to_json_line();
	let mut text = fs::read_to_string(&finished.log).expect("log");
	text.push_str(&done);
	text.push('\n');
	fs::write(&finished.log, text).expect("log");

	let core = reopen(&env);
	let ids: Vec<_> = core
		.open_report()
		.interrupted_jobs
		.iter()
		.map(|j| j.job_id.clone())
		.collect();
	assert_eq!(ids, std::slice::from_ref(&orphan.job));
	assert_eq!(last_line(&orphan.log)["code"], "RF-LIB-006");
	assert!(!orphan.marker.exists());
	assert!(!finished.marker.exists());
	assert_eq!(last_line(&finished.log)["event"], "job.finished");
	assert_eq!(
		fs::read_to_string(&finished.log)
			.expect("log")
			.lines()
			.count(),
		2
	);
}

#[test]
fn doctor_reports_no_stale_locks_after_recovery() {
	let env = env(true);
	let layout = DataDirLayout::new(env.core.data_dir());
	plant_orphan(&layout, None);
	let core = reopen(&env);
	let report = core.doctor().expect("doctor");
	let locks = report
		.checks
		.iter()
		.find(|c| c.id == "stale-locks")
		.expect("check");
	assert_eq!(locks.status, reforgeon_core::CheckStatus::Ok);
}

#[test]
fn a_game_whose_analysis_died_returns_to_imported_with_the_interruption_kept() {
	let env = env(false);
	let layout = DataDirLayout::new(env.core.data_dir());
	env.core
		.library()
		.set_state(&env.id, GameEvent::AnalyzeQueued)
		.expect("queued");
	let stored = |core: &Core| core.library().get(&env.id).expect("entry");
	assert_eq!(stored(&env.core).state, GameState::AnalysisPending);
	// The process died while the analysis ran: unfinished log, pid record, lock nobody holds.
	let orphan = plant_orphan_of(&layout, JobKind::Analyze, None);

	let core = reopen(&env);
	assert_eq!(core.open_report().interrupted_jobs.len(), 1);
	let entry = stored(&core);
	assert_eq!(entry.state, GameState::Imported);
	assert_eq!(entry.last_error.as_deref(), Some("RF-LIB-006"));
	assert_eq!(last_line(&orphan.log)["detail"]["detail"], "interrupted");
	// The game can be built and analysed again.
	core.analyze(&GameRef::Id(env.id.clone()))
		.expect("queue")
		.wait_bounded()
		.expect("analysed");
	assert_eq!(stored(&core).state, GameState::Imported);
}

#[test]
fn a_game_that_is_not_pending_is_not_touched_by_the_recovery_of_its_analysis() {
	let env = env(true);
	let layout = DataDirLayout::new(env.core.data_dir());
	plant_orphan_of(&layout, JobKind::Analyze, None);
	let before = env.core.library().get(&env.id).expect("entry");
	let core = reopen(&env);
	assert_eq!(core.open_report().interrupted_jobs.len(), 1);
	assert_eq!(core.library().get(&env.id).expect("entry"), before);
}

#[test]
fn a_history_line_that_cannot_be_written_does_not_replace_the_outcome_of_the_run() {
	let env = env(true);
	// A folder where the history file belongs makes the append fail.
	let reports = env.core.layout().reports_dir(&env.id);
	fs::create_dir_all(reports.join("runs.jsonl")).expect("block the file");
	let (result, events) = run_once(&env);
	assert_eq!(result.expect("the run itself succeeded")["exit_code"], 0);
	let warning = events
		.iter()
		.find(|e| e["event"] == "job.log" && e["level"] == "warn")
		.expect("a warning");
	assert!(
		warning["message"]
			.as_str()
			.is_some_and(|m| m.contains("could not be recorded"))
	);
	assert_eq!(events.last().expect("last")["event"], "job.finished");
}
