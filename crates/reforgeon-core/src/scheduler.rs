//! The job scheduler (SDD-040 section 6).
//!
//! Three classes share one FIFO queue that is scanned in order:
//!
//! - heavy (`build`): one at a time in this process;
//! - light (`identify`, `analyze`, `report`): up to two at a time;
//! - interactive (`run`): no class limit.
//!
//! On top of the class limits, at most one job runs per game, and a job never overtakes an
//! earlier queued job of the same game. Cross-process exclusion is the job's own business: it
//! takes the game lock from [`crate::LockManager`].
//!
//! Every job emits `job.started` first and exactly one of `job.finished` or `job.failed`
//! last, and writes the same lines to `logs/<JobId>.jsonl`. A job cancelled while queued
//! never starts, so its stream is the single `job.finished` event with state `cancelled`.
//! Cancelling a running job sets a flag that the work polls through [`JobCtx`]; another
//! process cancels by creating `cache/locks/<JobId>.cancel`, which a watcher notices.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use reforgeon_disc::GameId;
use serde_json::{Value, json};

use crate::bus::{EventBus, PROGRESS_INTERVAL};
use crate::error::{CoreError, ErrorCode, HasErrorCode};
use crate::events::{Event, EventBody, FinishState, LogLevel, LogSource};
use crate::ids::JobId;
use crate::layout::{DataDirLayout, create_private_dir};
use crate::process::{JobPresence, ProcessOps, SystemProcessOps};
use crate::state::{JobKind, JobState, job_transition};

/// Heavy jobs running at once.
const HEAVY_LIMIT: usize = 1;
/// Light jobs running at once.
const LIGHT_LIMIT: usize = 2;
/// How often the watcher looks for a cancel marker.
const MARKER_POLL: Duration = Duration::from_millis(25);

/// The value a job returns; it is also the `result` of `job.finished`.
#[derive(Debug, Clone, PartialEq)]
pub struct JobResult(pub Value);

type Work = Box<dyn FnOnce(&JobCtx<'_>) -> Result<Value, CoreError> + Send + 'static>;
type Outcome = Result<JobResult, CoreError>;
/// Runs when a job ends without its work having settled the job's own bookkeeping: it was
/// cancelled or failed to start, or its work panicked. It must tolerate bookkeeping that is
/// already settled.
pub(crate) type Settle = Arc<dyn Fn(&CoreError) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
	Heavy,
	Light,
	Interactive,
}

fn class_of(kind: JobKind) -> Class {
	match kind {
		JobKind::Build => Class::Heavy,
		JobKind::Identify | JobKind::Analyze | JobKind::Report | JobKind::Scan => Class::Light,
		JobKind::Run => Class::Interactive,
	}
}

struct Queued {
	id: JobId,
	kind: JobKind,
	game: Option<GameId>,
	args: Value,
	work: Work,
	settle: Option<Settle>,
	cancel: Arc<AtomicBool>,
	tx: Sender<Outcome>,
}

struct Info {
	state: JobState,
	class: Class,
	game: Option<GameId>,
	cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
	queue: VecDeque<Queued>,
	jobs: HashMap<JobId, Info>,
}

impl State {
	fn running(&self, class: Class) -> usize {
		self.jobs
			.values()
			.filter(|i| i.state == JobState::Running && i.class == class)
			.count()
	}

	fn game_busy(&self, game: &GameId) -> bool {
		self.jobs
			.values()
			.any(|i| i.state == JobState::Running && i.game.as_ref() == Some(game))
	}

	/// Index of the first queued job that may start now.
	fn next_startable(&self) -> Option<usize> {
		let mut passed_over: HashSet<&GameId> = HashSet::new();
		for (index, job) in self.queue.iter().enumerate() {
			let class = class_of(job.kind);
			let room = match class {
				Class::Heavy => self.running(class) < HEAVY_LIMIT,
				Class::Light => self.running(class) < LIGHT_LIMIT,
				Class::Interactive => true,
			};
			let game_free = job
				.game
				.as_ref()
				.is_none_or(|g| !self.game_busy(g) && !passed_over.contains(g));
			if room && game_free {
				return Some(index);
			}
			if let Some(g) = &job.game {
				passed_over.insert(g);
			}
		}
		None
	}
}

struct Shared {
	state: Mutex<State>,
	bus: EventBus,
	layout: DataDirLayout,
	processes: Arc<dyn ProcessOps>,
}

impl Shared {
	fn lock(&self) -> MutexGuard<'_, State> {
		// Work runs outside the lock and panics are caught, so a poisoned lock still
		// guards consistent data.
		self.state.lock().unwrap_or_else(PoisonError::into_inner)
	}

	fn marker_path(&self, id: &JobId) -> PathBuf {
		self.layout
			.locks_dir()
			.join(format!("{}.cancel", id.as_str()))
	}
}

/// Writes events to the bus and to the job's JSON Lines log.
struct Emitter {
	bus: EventBus,
	log: Mutex<Option<File>>,
	job_id: String,
	game_id: Option<String>,
	last_progress: Mutex<Option<Instant>>,
}

impl Emitter {
	fn new(shared: &Shared, id: &JobId, game: Option<&GameId>) -> Self {
		let dir = shared.layout.logs_dir();
		let file = create_private_dir(&dir).ok().and_then(|()| {
			OpenOptions::new()
				.create(true)
				.append(true)
				.open(dir.join(format!("{}.jsonl", id.as_str())))
				.ok()
		});
		Self {
			bus: shared.bus.clone(),
			log: Mutex::new(file),
			job_id: id.as_str().to_owned(),
			game_id: game.map(ToString::to_string),
			last_progress: Mutex::new(None),
		}
	}

	fn emit(&self, body: EventBody) {
		let event = Event::new(Some(self.job_id.clone()), self.game_id.clone(), body);
		let mut line = event.to_json_line();
		line.push('\n');
		let mut log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
		if let Some(file) = log.as_mut() {
			// The log is best effort: losing a line must not fail the job. The bus still
			// carries the event. On the first failure the log is dropped.
			if file.write_all(line.as_bytes()).is_err() {
				*log = None;
			}
		}
		drop(log);
		self.bus.publish(&event);
	}
}

/// What a job's work sees: its identity, the cancellation flag and event emission.
pub struct JobCtx<'a> {
	id: &'a JobId,
	cancel: &'a AtomicBool,
	emitter: &'a Emitter,
	presence: Option<&'a JobPresence>,
}

impl JobCtx<'_> {
	#[must_use]
	pub fn job_id(&self) -> &JobId {
		self.id
	}

	/// True once the job was asked to stop, here or by another process.
	#[must_use]
	pub fn is_cancelled(&self) -> bool {
		self.cancel.load(Ordering::Relaxed)
	}

	/// The cancellation flag, to pass to code that polls it.
	#[must_use]
	pub fn cancel_flag(&self) -> &AtomicBool {
		self.cancel
	}

	/// Records a child process of this job (for example the game) so that a later start can
	/// end it if this process dies; see [`crate::ProcessOps`].
	pub fn record_child(&self, pid: u32) {
		if let Some(presence) = self.presence {
			presence.record_child(pid);
		}
	}

	/// `Err(CoreError::Cancelled)` when the job was asked to stop.
	///
	/// # Errors
	/// [`CoreError::Cancelled`] after a cancellation request.
	pub fn check_cancelled(&self) -> Result<(), CoreError> {
		if self.is_cancelled() {
			Err(CoreError::Cancelled)
		} else {
			Ok(())
		}
	}

	/// Emits `job.progress`, at most ten times per second; extra calls are dropped.
	pub fn progress(&self, percent: Option<f64>, message: impl Into<String>) {
		self.progress_counts(percent, message, None, None);
	}

	/// Like [`JobCtx::progress`] with item counts.
	pub fn progress_counts(
		&self,
		percent: Option<f64>,
		message: impl Into<String>,
		current: Option<u64>,
		total: Option<u64>,
	) {
		{
			let mut last = self
				.emitter
				.last_progress
				.lock()
				.unwrap_or_else(PoisonError::into_inner);
			let now = Instant::now();
			if last.is_some_and(|t| now.duration_since(t) < PROGRESS_INTERVAL) {
				return;
			}
			*last = Some(now);
		}
		self.emitter.emit(EventBody::JobProgress {
			percent,
			message: message.into(),
			current,
			total,
		});
	}

	/// Emits `job.log` with source `reforgeon`.
	pub fn log(&self, level: LogLevel, message: impl Into<String>) {
		self.emitter.emit(EventBody::JobLog {
			level,
			message: message.into(),
			source: LogSource::Reforgeon,
		});
	}

	/// Emits a stage or engine event. The job lifecycle events (`job.started`,
	/// `job.finished`, `job.failed`) belong to the scheduler and are refused: returns false.
	#[must_use]
	pub fn emit(&self, body: EventBody) -> bool {
		if matches!(body, EventBody::JobStarted { .. }) || body.is_terminal() {
			return false;
		}
		self.emitter.emit(body);
		true
	}
}

/// A submitted job.
pub struct JobHandle {
	id: JobId,
	shared: Arc<Shared>,
	rx: Receiver<Outcome>,
}

impl JobHandle {
	#[must_use]
	pub fn id(&self) -> &JobId {
		&self.id
	}

	/// Asks the job to stop; see [`Scheduler::cancel`].
	///
	/// # Errors
	/// `RF-LIB-005` when the job is not known.
	pub fn cancel(&self) -> Result<(), CoreError> {
		cancel(&self.shared, &self.id)
	}

	/// Waits for the job to end.
	///
	/// # Errors
	/// The job's own error, [`CoreError::Cancelled`] after a cancellation, or `RF-LIB-006`
	/// when the job panicked or its worker vanished.
	pub fn wait(self) -> Result<JobResult, CoreError> {
		self.rx.recv().unwrap_or_else(|_| {
			Err(CoreError::scheduler(
				ErrorCode::LIB_CONFLICT,
				"job ended without a result",
			))
		})
	}
}

/// Queues and runs jobs.
#[derive(Clone)]
pub struct Scheduler {
	shared: Arc<Shared>,
}

impl Scheduler {
	#[must_use]
	pub fn new(layout: &DataDirLayout, bus: &EventBus) -> Self {
		Self::with_processes(layout, bus, Arc::new(SystemProcessOps))
	}

	/// A scheduler whose jobs record their child processes through `processes`.
	#[must_use]
	pub fn with_processes(
		layout: &DataDirLayout,
		bus: &EventBus,
		processes: Arc<dyn ProcessOps>,
	) -> Self {
		Self {
			shared: Arc::new(Shared {
				state: Mutex::new(State::default()),
				bus: bus.clone(),
				layout: layout.clone(),
				processes,
			}),
		}
	}

	/// Queues `work` with empty `args`.
	///
	/// # Errors
	/// Never fails today; the result leaves room for request validation.
	pub fn submit<F>(
		&self,
		kind: JobKind,
		game: Option<GameId>,
		work: F,
	) -> Result<JobHandle, CoreError>
	where
		F: FnOnce(&JobCtx<'_>) -> Result<Value, CoreError> + Send + 'static,
	{
		self.submit_with_args(kind, game, json!({}), work)
	}

	/// Queues `work`; `args` becomes the `args` of `job.started` and must not hold game content.
	///
	/// # Errors
	/// Never fails today; the result leaves room for request validation.
	pub fn submit_with_args<F>(
		&self,
		kind: JobKind,
		game: Option<GameId>,
		args: Value,
		work: F,
	) -> Result<JobHandle, CoreError>
	where
		F: FnOnce(&JobCtx<'_>) -> Result<Value, CoreError> + Send + 'static,
	{
		self.submit_settled(kind, game, args, work, None)
	}

	/// Like [`Scheduler::submit_with_args`]; `settle` runs when the job ends without its
	/// work having reported, so that state a caller stored when it queued the job is not
	/// left behind.
	pub(crate) fn submit_settled<F>(
		&self,
		kind: JobKind,
		game: Option<GameId>,
		args: Value,
		work: F,
		settle: Option<Settle>,
	) -> Result<JobHandle, CoreError>
	where
		F: FnOnce(&JobCtx<'_>) -> Result<Value, CoreError> + Send + 'static,
	{
		let id = JobId::new();
		let cancel = Arc::new(AtomicBool::new(false));
		let (tx, rx) = channel();
		{
			let mut state = self.shared.lock();
			let queued_state = job_transition(None, JobState::Queued)?;
			state.jobs.insert(
				id.clone(),
				Info {
					state: queued_state,
					class: class_of(kind),
					game: game.clone(),
					cancel: Arc::clone(&cancel),
				},
			);
			state.queue.push_back(Queued {
				id: id.clone(),
				kind,
				game,
				args,
				work: Box::new(work),
				settle,
				cancel,
				tx,
			});
		}
		dispatch(&self.shared);
		Ok(JobHandle {
			id,
			shared: Arc::clone(&self.shared),
			rx,
		})
	}

	/// Cancels a job.
	///
	/// A queued job ends at once as `cancelled`. A running job gets its flag set and ends
	/// when its work returns. A job of another process, recognised by its unfinished log,
	/// gets the marker file that its own process watches.
	///
	/// # Errors
	/// `RF-LIB-005` when no unfinished job has this identifier.
	pub fn cancel(&self, id: &JobId) -> Result<(), CoreError> {
		cancel(&self.shared, id)
	}
}

fn not_found() -> CoreError {
	CoreError::library(ErrorCode::LIB_JOB_NOT_FOUND, "job not found")
}

fn cancel(shared: &Arc<Shared>, id: &JobId) -> Result<(), CoreError> {
	let removed = {
		let mut state = shared.lock();
		match state.jobs.get(id).map(|i| i.state) {
			Some(JobState::Queued) => {
				let pos = state.queue.iter().position(|q| &q.id == id);
				let queued = pos.and_then(|p| state.queue.remove(p));
				state.jobs.remove(id);
				queued
			}
			Some(JobState::Running) => {
				if let Some(info) = state.jobs.get(id) {
					info.cancel.store(true, Ordering::Relaxed);
				}
				return Ok(());
			}
			_ => None,
		}
	};
	if let Some(queued) = removed {
		if let Some(settle) = &queued.settle {
			settle(&CoreError::Cancelled);
		}
		let emitter = Emitter::new(shared, &queued.id, queued.game.as_ref());
		emitter.emit(EventBody::JobFinished {
			state: FinishState::Cancelled,
			duration_ms: 0,
			result: None,
		});
		// The handle may be gone; nobody is waiting then.
		let _ = queued.tx.send(Err(CoreError::Cancelled));
		dispatch(shared);
		return Ok(());
	}
	if log_is_unfinished(&shared.layout, id) {
		create_private_dir(&shared.layout.locks_dir())
			.and_then(|()| File::create(shared.marker_path(id)).map(drop))
			.map_err(|e| CoreError::from_io(&e, "write cancel marker"))?;
		return Ok(());
	}
	Err(not_found())
}

/// Most bytes of a log's end that are looked at: the terminal event is the last line.
const LOG_TAIL: u64 = 64 * 1024;

/// The last [`LOG_TAIL`] bytes of `path` as text, from the start of a whole line, and whether
/// the file holds anything at all.
fn read_log_tail(path: &std::path::Path) -> std::io::Result<(String, bool)> {
	let mut file = File::open(path)?;
	let len = file.metadata()?.len();
	let start = len.saturating_sub(LOG_TAIL);
	file.seek(SeekFrom::Start(start))?;
	let mut bytes = Vec::new();
	file.take(LOG_TAIL).read_to_end(&mut bytes)?;
	let mut text = String::from_utf8_lossy(&bytes).into_owned();
	if start > 0 {
		// The first line is probably cut; drop it.
		text = text
			.split_once('\n')
			.map_or_else(String::new, |(_, rest)| rest.to_owned());
	}
	Ok((text, len > 0))
}

/// True when the job's log exists and holds no terminal event, or cannot be read: it is then
/// not shown to have ended.
pub(crate) fn log_is_unfinished(layout: &DataDirLayout, id: &JobId) -> bool {
	let path = layout.logs_dir().join(format!("{}.jsonl", id.as_str()));
	let (text, non_empty) = match read_log_tail(&path) {
		Ok(tail) => tail,
		Err(e) => return e.kind() != std::io::ErrorKind::NotFound,
	};
	let mut any = non_empty;
	for line in text.lines() {
		any = true;
		let ended = serde_json::from_str::<Value>(line).is_ok_and(|v| {
			matches!(
				v.get("event").and_then(Value::as_str),
				Some("job.finished" | "job.failed")
			)
		});
		if ended {
			return false;
		}
	}
	any
}

/// Starts every queued job that may run now.
fn dispatch(shared: &Arc<Shared>) {
	loop {
		let next = {
			let mut state = shared.lock();
			let Some(index) = state.next_startable() else {
				return;
			};
			let Some(job) = state.queue.remove(index) else {
				return;
			};
			if let Some(info) = state.jobs.get_mut(&job.id)
				&& let Ok(next) = job_transition(Some(info.state), JobState::Running)
			{
				info.state = next;
			}
			job
		};
		spawn_worker(shared, next);
	}
}

fn spawn_worker(shared: &Arc<Shared>, job: Queued) {
	start_worker(shared, job, |name, run| {
		thread::Builder::new().name(name).spawn(run).map(drop)
	});
}

/// Starts `job` through `spawn`; a failed start ends the job as failed, with its real kind.
fn start_worker<S>(shared: &Arc<Shared>, job: Queued, spawn: S)
where
	S: FnOnce(String, Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
{
	// Kept outside the closure: a failed spawn drops the closure and the job's work with it.
	let id = job.id.clone();
	let game = job.game.clone();
	let kind = job.kind;
	let args = job.args.clone();
	let settle = job.settle.clone();
	let tx = job.tx.clone();
	let worker_shared = Arc::clone(shared);
	let name = format!("reforgeon-{}", id.as_str());
	if spawn(name, Box::new(move || run_job(&worker_shared, job))).is_err() {
		let err = CoreError::scheduler(ErrorCode::IO_GENERIC, "could not start a worker thread");
		if let Some(settle) = &settle {
			settle(&err);
		}
		let emitter = Emitter::new(shared, &id, game.as_ref());
		emitter.emit(EventBody::JobStarted { kind, args });
		finish_failed(&emitter, &err, 0);
		shared.lock().jobs.remove(&id);
		let _ = tx.send(Err(err));
	}
}

fn finish_failed(emitter: &Emitter, err: &CoreError, duration_ms: u64) {
	let message = err.body().map_or_else(String::new, |b| b.message.clone());
	emitter.emit(EventBody::JobFailed {
		code: err
			.code()
			.unwrap_or(ErrorCode::LIB_CONFLICT.as_str())
			.to_owned(),
		message,
		exit_code: err.exit_code(),
		duration_ms,
		detail: err.detail().map(|d| json!({ "detail": d })),
	});
}

fn millis_since(start: Instant) -> u64 {
	u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn run_job(shared: &Arc<Shared>, job: Queued) {
	let Queued {
		id,
		kind,
		game,
		args,
		work,
		settle,
		cancel,
		tx,
	} = job;
	let start = Instant::now();
	let emitter = Emitter::new(shared, &id, game.as_ref());
	// Announced before `job.started`, so every logged job has a lock that proves it alive.
	// A job that cannot announce does not run: without its record a crash would leave a
	// game process that no later start can find or end, and no other process could cancel it.
	let presence = match JobPresence::announce(
		&shared.layout,
		&id,
		kind,
		game.as_ref().map(GameId::as_str),
		Arc::clone(&shared.processes),
	) {
		Ok(presence) => Some(presence),
		Err(err) => {
			if let Some(settle) = &settle {
				settle(&err);
			}
			emitter.emit(EventBody::JobStarted { kind, args });
			finish_failed(&emitter, &err, millis_since(start));
			shared.lock().jobs.remove(&id);
			dispatch(shared);
			let _ = tx.send(Err(err));
			return;
		}
	};
	emitter.emit(EventBody::JobStarted { kind, args });

	let marker = shared.marker_path(&id);
	if marker.exists() {
		cancel.store(true, Ordering::Relaxed);
	}
	let outcome = if cancel.load(Ordering::Relaxed) {
		if let Some(settle) = &settle {
			settle(&CoreError::Cancelled);
		}
		Ok(Err(CoreError::Cancelled))
	} else {
		run_work(&id, &emitter, &cancel, &marker, presence.as_ref(), work)
	};

	let duration_ms = millis_since(start);
	let result: Outcome = match outcome {
		Ok(Ok(value)) => {
			emitter.emit(EventBody::JobFinished {
				state: FinishState::Succeeded,
				duration_ms,
				result: Some(value.clone()),
			});
			Ok(JobResult(value))
		}
		Ok(Err(CoreError::Cancelled)) => {
			emitter.emit(EventBody::JobFinished {
				state: FinishState::Cancelled,
				duration_ms,
				result: None,
			});
			Err(CoreError::Cancelled)
		}
		Ok(Err(err)) => {
			finish_failed(&emitter, &err, duration_ms);
			Err(err)
		}
		Err(_) => {
			let err = CoreError::scheduler(ErrorCode::LIB_CONFLICT, "job panicked")
				.with_detail("job panicked");
			if let Some(settle) = &settle {
				settle(&err);
			}
			finish_failed(&emitter, &err, duration_ms);
			Err(err)
		}
	};

	// Removed after the terminal event: a subscriber that reacts to it queues behind nothing.
	let _ = fs::remove_file(&marker);
	drop(presence);
	shared.lock().jobs.remove(&id);
	dispatch(shared);
	let _ = tx.send(result);
}

type Caught = Result<Result<Value, CoreError>, Box<dyn std::any::Any + Send>>;

fn run_work(
	id: &JobId,
	emitter: &Emitter,
	cancel: &Arc<AtomicBool>,
	marker: &std::path::Path,
	presence: Option<&JobPresence>,
	work: Work,
) -> Caught {
	let done = AtomicBool::new(false);
	thread::scope(|scope| {
		let watcher = thread::Builder::new().spawn_scoped(scope, || {
			while !done.load(Ordering::Relaxed) {
				if marker.exists() {
					cancel.store(true, Ordering::Relaxed);
				}
				thread::park_timeout(MARKER_POLL);
			}
		});
		let ctx = JobCtx {
			id,
			cancel,
			emitter,
			presence,
		};
		let caught = catch_unwind(AssertUnwindSafe(|| work(&ctx)));
		done.store(true, Ordering::Relaxed);
		if let Ok(handle) = watcher {
			handle.thread().unpark();
		}
		caught
	})
}

#[cfg(test)]
mod tests {
	use std::sync::atomic::AtomicUsize;
	use std::sync::mpsc::{Receiver, Sender, channel};
	use std::sync::{Arc, Mutex};
	use std::time::Duration;

	use super::*;
	use crate::events::EventBody;

	const SHORT: Duration = Duration::from_millis(150);
	const LONG: Duration = Duration::from_secs(30);

	struct Rig {
		_dir: tempfile::TempDir,
		layout: DataDirLayout,
		bus: EventBus,
		scheduler: Scheduler,
	}

	fn rig() -> Rig {
		let dir = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(dir.path());
		layout.ensure_dirs().expect("layout");
		let bus = EventBus::new();
		let scheduler = Scheduler::new(&layout, &bus);
		Rig {
			_dir: dir,
			layout,
			bus,
			scheduler,
		}
	}

	impl JobHandle {
		/// `wait` with a deadline: a job that never ends fails the test instead of stalling it.
		fn wait_for(self) -> Result<JobResult, CoreError> {
			let id = self.id.as_str().to_owned();
			self.rx
				.recv_timeout(LONG)
				.unwrap_or_else(|e| panic!("job {id} gave no outcome within {LONG:?}: {e}"))
		}
	}

	fn game(n: u32) -> GameId {
		GameId::new(&format!("SLUS-{:05}", 20000 + n)).expect("valid id")
	}

	/// A job that reports its start and waits for a release.
	fn gated(
		started: &Sender<u32>,
		tag: u32,
	) -> (
		Sender<()>,
		impl FnOnce(&JobCtx<'_>) -> Result<Value, CoreError> + Send + 'static,
	) {
		let (release_tx, release_rx) = channel::<()>();
		let started = started.clone();
		let work = move |_: &JobCtx<'_>| {
			started.send(tag).expect("send start");
			release_rx.recv_timeout(LONG).expect("release");
			Ok(json!({ "tag": tag }))
		};
		(release_tx, work)
	}

	fn no_start(rx: &Receiver<u32>) {
		assert!(rx.recv_timeout(SHORT).is_err(), "a job started too early");
	}

	#[test]
	fn heavy_jobs_run_one_at_a_time() {
		let rig = rig();
		let (started, rx) = channel();
		let (r1, w1) = gated(&started, 1);
		let (r2, w2) = gated(&started, 2);
		let h1 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), w1)
			.expect("submit");
		assert_eq!(rx.recv_timeout(LONG).expect("first"), 1);
		let h2 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(2)), w2)
			.expect("submit");
		no_start(&rx);
		r1.send(()).expect("release");
		assert_eq!(rx.recv_timeout(LONG).expect("second"), 2);
		r2.send(()).expect("release");
		assert!(h1.wait_for().is_ok());
		assert!(h2.wait_for().is_ok());
	}

	#[test]
	fn two_light_jobs_run_together_and_a_third_waits() {
		let rig = rig();
		let (started, rx) = channel();
		let (r1, w1) = gated(&started, 1);
		let (r2, w2) = gated(&started, 2);
		let (r3, w3) = gated(&started, 3);
		let h1 = rig
			.scheduler
			.submit(JobKind::Analyze, Some(game(1)), w1)
			.expect("submit");
		let h2 = rig
			.scheduler
			.submit(JobKind::Identify, Some(game(2)), w2)
			.expect("submit");
		let h3 = rig
			.scheduler
			.submit(JobKind::Report, Some(game(3)), w3)
			.expect("submit");
		let mut first = [
			rx.recv_timeout(LONG).expect("a"),
			rx.recv_timeout(LONG).expect("b"),
		];
		first.sort_unstable();
		assert_eq!(first, [1, 2]);
		no_start(&rx);
		r1.send(()).expect("release");
		assert_eq!(rx.recv_timeout(LONG).expect("third"), 3);
		r2.send(()).expect("release");
		r3.send(()).expect("release");
		for h in [h1, h2, h3] {
			assert!(h.wait_for().is_ok());
		}
	}

	#[test]
	fn scan_is_a_light_job() {
		assert_eq!(class_of(JobKind::Scan), Class::Light);
	}

	#[test]
	fn light_jobs_overlap_a_heavy_job() {
		let rig = rig();
		let (started, rx) = channel();
		let (r1, w1) = gated(&started, 1);
		let (r2, w2) = gated(&started, 2);
		let h1 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), w1)
			.expect("submit");
		assert_eq!(rx.recv_timeout(LONG).expect("heavy"), 1);
		let h2 = rig
			.scheduler
			.submit(JobKind::Analyze, Some(game(2)), w2)
			.expect("submit");
		assert_eq!(rx.recv_timeout(LONG).expect("light"), 2);
		r1.send(()).expect("release");
		r2.send(()).expect("release");
		assert!(h1.wait_for().is_ok());
		assert!(h2.wait_for().is_ok());
	}

	#[test]
	fn one_job_per_game_and_no_overtaking_within_a_game() {
		let rig = rig();
		let (started, rx) = channel();
		let (r1, w1) = gated(&started, 1);
		let (r2, w2) = gated(&started, 2);
		let (r3, w3) = gated(&started, 3);
		let (r4, w4) = gated(&started, 4);
		let h1 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), w1)
			.expect("submit");
		assert_eq!(rx.recv_timeout(LONG).expect("build"), 1);
		// Same game, light class: must wait for the build.
		let h2 = rig
			.scheduler
			.submit(JobKind::Analyze, Some(game(1)), w2)
			.expect("submit");
		no_start(&rx);
		// Another heavy job of game 2 queues behind the running heavy job; the later light
		// job of game 2 must not overtake it.
		let h3 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(2)), w3)
			.expect("submit");
		let h4 = rig
			.scheduler
			.submit(JobKind::Analyze, Some(game(2)), w4)
			.expect("submit");
		no_start(&rx);
		r1.send(()).expect("release");
		let mut next = [
			rx.recv_timeout(LONG).expect("x"),
			rx.recv_timeout(LONG).expect("y"),
		];
		next.sort_unstable();
		assert_eq!(next, [2, 3], "light job of game 1 and heavy job of game 2");
		no_start(&rx);
		r3.send(()).expect("release");
		assert_eq!(rx.recv_timeout(LONG).expect("last"), 4);
		r2.send(()).expect("release");
		r4.send(()).expect("release");
		for h in [h1, h2, h3, h4] {
			assert!(h.wait_for().is_ok());
		}
	}

	#[test]
	fn runs_of_different_games_overlap_a_heavy_job() {
		let rig = rig();
		let (started, rx) = channel();
		let (r1, w1) = gated(&started, 1);
		let (r2, w2) = gated(&started, 2);
		let (r3, w3) = gated(&started, 3);
		let h1 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), w1)
			.expect("submit");
		let h2 = rig
			.scheduler
			.submit(JobKind::Run, Some(game(2)), w2)
			.expect("submit");
		let h3 = rig
			.scheduler
			.submit(JobKind::Run, Some(game(3)), w3)
			.expect("submit");
		let mut all = [
			rx.recv_timeout(LONG).expect("a"),
			rx.recv_timeout(LONG).expect("b"),
			rx.recv_timeout(LONG).expect("c"),
		];
		all.sort_unstable();
		assert_eq!(all, [1, 2, 3]);
		for r in [r1, r2, r3] {
			r.send(()).expect("release");
		}
		for h in [h1, h2, h3] {
			assert!(h.wait_for().is_ok());
		}
	}

	#[test]
	fn queued_jobs_start_in_submission_order() {
		let rig = rig();
		let order = Arc::new(Mutex::new(Vec::new()));
		let (started, rx) = channel();
		let (r0, w0) = gated(&started, 0);
		let first = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), w0)
			.expect("submit");
		assert_eq!(rx.recv_timeout(LONG).expect("first"), 0);
		let mut handles = Vec::new();
		for n in 1..=4u32 {
			let order = Arc::clone(&order);
			handles.push(
				rig.scheduler
					.submit(JobKind::Build, Some(game(n + 1)), move |_| {
						order.lock().expect("lock").push(n);
						Ok(json!(null))
					})
					.expect("submit"),
			);
		}
		r0.send(()).expect("release");
		assert!(first.wait_for().is_ok());
		for h in handles {
			assert!(h.wait_for().is_ok());
		}
		assert_eq!(*order.lock().expect("lock"), vec![1, 2, 3, 4]);
	}

	fn drain_until_terminal(sub: &crate::bus::Subscription, id: &JobId) -> Vec<Event> {
		let mut out = Vec::new();
		while let Some(e) = sub.recv_timeout(LONG) {
			if e.job_id.as_deref() != Some(id.as_str()) {
				continue;
			}
			let end = e.body.is_terminal();
			out.push(e);
			if end {
				break;
			}
		}
		out
	}

	#[test]
	fn cancelling_a_queued_job_is_immediate_and_the_work_never_runs() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let (started, rx) = channel();
		let (r1, w1) = gated(&started, 1);
		let h1 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), w1)
			.expect("submit");
		assert_eq!(rx.recv_timeout(LONG).expect("running"), 1);
		let ran = Arc::new(AtomicBool::new(false));
		let flag = Arc::clone(&ran);
		let h2 = rig
			.scheduler
			.submit(JobKind::Build, Some(game(2)), move |_| {
				flag.store(true, Ordering::Relaxed);
				Ok(json!(null))
			})
			.expect("submit");
		let id2 = h2.id().clone();
		h2.cancel().expect("cancel queued");
		assert_eq!(h2.wait_for(), Err(CoreError::Cancelled));
		let events = drain_until_terminal(&sub, &id2);
		assert_eq!(events.len(), 1);
		assert!(matches!(
			events[0].body,
			EventBody::JobFinished {
				state: FinishState::Cancelled,
				..
			}
		));
		r1.send(()).expect("release");
		assert!(h1.wait_for().is_ok());
		assert!(!ran.load(Ordering::Relaxed));
	}

	#[test]
	fn cancelling_a_running_job_sets_the_flag_and_ends_cancelled() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let (up_tx, up_rx) = channel::<()>();
		let handle = rig
			.scheduler
			.submit(JobKind::Analyze, Some(game(1)), move |ctx| {
				up_tx.send(()).expect("up");
				let begin = Instant::now();
				while begin.elapsed() < LONG {
					ctx.check_cancelled()?;
					thread::sleep(Duration::from_millis(2));
				}
				Ok(json!(null))
			})
			.expect("submit");
		up_rx.recv_timeout(LONG).expect("running");
		let id = handle.id().clone();
		handle.cancel().expect("cancel");
		assert_eq!(handle.wait_for(), Err(CoreError::Cancelled));
		let events = drain_until_terminal(&sub, &id);
		assert_eq!(events.first().map(|e| e.body.name()), Some("job.started"));
		assert!(matches!(
			events.last().map(|e| &e.body),
			Some(EventBody::JobFinished {
				state: FinishState::Cancelled,
				..
			})
		));
	}

	#[test]
	fn a_marker_file_cancels_a_running_job() {
		let rig = rig();
		let (up_tx, up_rx) = channel::<()>();
		let handle = rig
			.scheduler
			.submit(JobKind::Analyze, Some(game(1)), move |ctx| {
				up_tx.send(()).expect("up");
				let begin = Instant::now();
				while begin.elapsed() < LONG {
					ctx.check_cancelled()?;
					thread::sleep(Duration::from_millis(2));
				}
				Ok(json!(null))
			})
			.expect("submit");
		up_rx.recv_timeout(LONG).expect("running");
		let marker = rig
			.layout
			.locks_dir()
			.join(format!("{}.cancel", handle.id().as_str()));
		fs::create_dir_all(rig.layout.locks_dir()).expect("locks dir");
		fs::write(&marker, b"").expect("marker");
		assert_eq!(handle.wait_for(), Err(CoreError::Cancelled));
		assert!(!marker.exists(), "the marker is removed at the end");
	}

	#[test]
	fn cancelling_a_job_of_another_process_writes_the_marker() {
		let rig = rig();
		let id = JobId::new();
		let log = rig.layout.logs_dir().join(format!("{}.jsonl", id.as_str()));
		let started = Event::new(
			Some(id.as_str().to_owned()),
			None,
			EventBody::JobStarted {
				kind: JobKind::Build,
				args: json!({}),
			},
		);
		fs::write(&log, format!("{}\n", started.to_json_line())).expect("log");
		rig.scheduler.cancel(&id).expect("marker written");
		assert!(
			rig.layout
				.locks_dir()
				.join(format!("{}.cancel", id.as_str()))
				.exists()
		);
	}

	#[test]
	fn cancelling_an_unknown_job_is_not_found() {
		let rig = rig();
		let err = rig.scheduler.cancel(&JobId::new()).expect_err("unknown");
		assert_eq!(err.code(), Some("RF-LIB-005"));
	}

	#[test]
	fn a_worker_that_fails_to_start_reports_the_real_kind_and_args() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let shared = &rig.scheduler.shared;
		let id = JobId::new();
		let (tx, rx) = channel();
		let settled = Arc::new(AtomicUsize::new(0));
		let counter = Arc::clone(&settled);
		let job = Queued {
			id: id.clone(),
			kind: JobKind::Analyze,
			game: Some(game(1)),
			args: json!({ "mode": "test" }),
			work: Box::new(|_| Ok(json!({}))),
			settle: Some(Arc::new(move |_: &CoreError| {
				counter.fetch_add(1, Ordering::SeqCst);
			})),
			cancel: Arc::new(AtomicBool::new(false)),
			tx,
		};
		start_worker(shared, job, |_, _| Err(std::io::Error::other("no threads")));

		assert!(rx.recv_timeout(LONG).expect("outcome").is_err());
		assert_eq!(settled.load(Ordering::SeqCst), 1, "settled exactly once");
		let events = drain_until_terminal(&sub, &id);
		let names: Vec<_> = events.iter().map(|e| e.body.name()).collect();
		assert_eq!(names, ["job.started", "job.failed"]);
		match &events[0].body {
			EventBody::JobStarted { kind, args } => {
				assert_eq!(*kind, JobKind::Analyze);
				assert_eq!(args, &json!({ "mode": "test" }));
			}
			other => panic!("unexpected {other:?}"),
		}
	}

	#[test]
	fn events_start_with_started_and_end_with_one_terminal_event() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let handle = rig
			.scheduler
			.submit_with_args(
				JobKind::Analyze,
				Some(game(1)),
				json!({ "mode": "test" }),
				|ctx| {
					ctx.progress(Some(10.0), "ten");
					ctx.log(LogLevel::Info, "hello");
					assert!(!ctx.emit(EventBody::JobFinished {
						state: FinishState::Succeeded,
						duration_ms: 0,
						result: None,
					}));
					Ok(json!({ "ok": true }))
				},
			)
			.expect("submit");
		let id = handle.id().clone();
		assert_eq!(handle.wait_for(), Ok(JobResult(json!({ "ok": true }))));
		let events = drain_until_terminal(&sub, &id);
		let names: Vec<_> = events.iter().map(|e| e.body.name()).collect();
		assert_eq!(
			names,
			["job.started", "job.progress", "job.log", "job.finished"]
		);
		assert!(
			events
				.iter()
				.all(|e| e.game_id.as_deref() == Some("SLUS-20001"))
		);
		assert_eq!(events.iter().filter(|e| e.body.is_terminal()).count(), 1);
		match &events[0].body {
			EventBody::JobStarted { kind, args } => {
				assert_eq!(*kind, JobKind::Analyze);
				assert_eq!(args, &json!({ "mode": "test" }));
			}
			other => panic!("unexpected {other:?}"),
		}
		match &events[3].body {
			EventBody::JobFinished { state, result, .. } => {
				assert_eq!(*state, FinishState::Succeeded);
				assert_eq!(result, &Some(json!({ "ok": true })));
			}
			other => panic!("unexpected {other:?}"),
		}
	}

	#[test]
	fn the_event_log_holds_the_same_lines_as_the_bus() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let handle = rig
			.scheduler
			.submit(JobKind::Report, None, |ctx| {
				ctx.log(LogLevel::Warn, "line one\nline two");
				Ok(json!(1))
			})
			.expect("submit");
		let id = handle.id().clone();
		handle.wait_for().expect("ok");
		let events = drain_until_terminal(&sub, &id);
		let text = fs::read_to_string(rig.layout.logs_dir().join(format!("{}.jsonl", id.as_str())))
			.expect("log");
		let lines: Vec<&str> = text.lines().collect();
		assert_eq!(lines.len(), events.len());
		for (line, event) in lines.iter().zip(&events) {
			assert_eq!(*line, event.to_json_line());
		}
	}

	#[test]
	fn a_failing_job_emits_one_failed_event_with_its_code() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let handle = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), |_| {
				Err(CoreError::storage(ErrorCode::IO_GENERIC, "disk trouble"))
			})
			.expect("submit");
		let id = handle.id().clone();
		let err = handle.wait_for().expect_err("failed");
		assert_eq!(err.code(), Some("RF-IO-001"));
		let events = drain_until_terminal(&sub, &id);
		assert_eq!(events.iter().filter(|e| e.body.is_terminal()).count(), 1);
		match &events.last().expect("events").body {
			EventBody::JobFailed {
				code, exit_code, ..
			} => {
				assert_eq!(code, "RF-IO-001");
				assert_eq!(*exit_code, 30);
			}
			other => panic!("unexpected {other:?}"),
		}
	}

	#[test]
	fn a_panicking_job_fails_without_poisoning_the_scheduler() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let bad = rig
			.scheduler
			.submit(
				JobKind::Build,
				Some(game(1)),
				|_| -> Result<Value, CoreError> {
					std::panic::resume_unwind(Box::new("boom"));
				},
			)
			.expect("submit");
		let id = bad.id().clone();
		let err = bad.wait_for().expect_err("panicked");
		assert_eq!(err.code(), Some("RF-LIB-006"));
		let events = drain_until_terminal(&sub, &id);
		assert!(matches!(
			events.last().map(|e| &e.body),
			Some(EventBody::JobFailed { .. })
		));
		let good = rig
			.scheduler
			.submit(JobKind::Build, Some(game(1)), |_| Ok(json!("fine")))
			.expect("submit");
		assert_eq!(good.wait_for(), Ok(JobResult(json!("fine"))));
	}

	#[test]
	fn settle_runs_for_a_panic_and_for_a_cancel_before_the_start_but_not_after_success() {
		let rig = rig();
		let seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
		let settle = |seen: &Arc<Mutex<Vec<bool>>>| -> Option<Settle> {
			let seen = Arc::clone(seen);
			Some(Arc::new(move |err: &CoreError| {
				seen.lock()
					.expect("seen")
					.push(matches!(err, CoreError::Cancelled));
			}))
		};
		let ok = rig
			.scheduler
			.submit_settled(
				JobKind::Report,
				None,
				json!({}),
				|_| Ok(json!(1)),
				settle(&seen),
			)
			.expect("submit");
		ok.wait_for().expect("ok");
		assert!(seen.lock().expect("seen").is_empty());

		let boom = rig
			.scheduler
			.submit_settled(
				JobKind::Report,
				None,
				json!({}),
				|_| -> Result<Value, CoreError> { std::panic::resume_unwind(Box::new("boom")) },
				settle(&seen),
			)
			.expect("submit");
		boom.wait_for().expect_err("panicked");
		assert_eq!(*seen.lock().expect("seen"), [false]);
	}

	#[test]
	fn a_job_that_cannot_announce_fails_without_running() {
		let rig = rig();
		let sub = rig.bus.subscribe();
		let ran = Arc::new(AtomicBool::new(false));
		let flag = Arc::clone(&ran);
		// Another process is announcing for longer than this one is willing to wait.
		let busy = crate::process::lock_registry(&rig.layout, Duration::from_millis(50))
			.expect("registry");
		let settled = Arc::new(AtomicUsize::new(0));
		let counter = Arc::clone(&settled);
		let handle = rig
			.scheduler
			.submit_settled(
				JobKind::Run,
				Some(game(1)),
				json!({}),
				move |_| {
					flag.store(true, Ordering::SeqCst);
					Ok(json!(1))
				},
				Some(Arc::new(move |_: &CoreError| {
					counter.fetch_add(1, Ordering::SeqCst);
				})),
			)
			.expect("submit");
		let id = handle.id().clone();
		let err = handle.wait_for().expect_err("not announced");
		drop(busy);
		assert_eq!(settled.load(Ordering::SeqCst), 1, "settled exactly once");
		assert_eq!(err.code(), Some("RF-LIB-006"));
		assert!(!ran.load(Ordering::SeqCst), "the work must not run");
		let events = drain_until_terminal(&sub, &id);
		let names: Vec<_> = events.iter().map(|e| e.body.name()).collect();
		assert_eq!(names, ["job.started", "job.failed"]);
		assert!(
			!rig.layout
				.locks_dir()
				.join(format!("{}.alive", id.as_str()))
				.exists()
		);
	}

	#[test]
	fn only_the_end_of_a_long_log_is_read_to_find_its_terminal_event() {
		let rig = rig();
		let id = JobId::new();
		let path = rig.layout.logs_dir().join(format!("{}.jsonl", id.as_str()));
		fs::create_dir_all(rig.layout.logs_dir()).expect("logs");
		let filler = format!(
			"{{\"event\":\"job.progress\",\"pad\":\"{}\"}}
",
			"x".repeat(200)
		);
		let mut text = String::from(
			"{\"event\":\"job.started\"}
",
		);
		for _ in 0..2000 {
			text.push_str(&filler);
		}
		assert!(text.len() > 300_000);
		fs::write(&path, &text).expect("log");
		assert!(log_is_unfinished(&rig.layout, &id));
		text.push_str(
			"{\"event\":\"job.finished\"}
",
		);
		fs::write(&path, &text).expect("log");
		assert!(!log_is_unfinished(&rig.layout, &id));
	}
}
