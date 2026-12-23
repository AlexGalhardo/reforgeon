//! The run job: start a built game and wait for it to exit.
//!
//! A run holds the game lock for its whole length, so removal, build and a second run of the
//! same game are refused while it lasts. The game reads the user's image and never writes to it.
//! Its pid is recorded for crash recovery.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use reforgeon_disc::GameId;
use serde_json::{Value, json};

use crate::analyze::GameRef;
use crate::build::{BuildManifest, verified_image};
use crate::build_id::BuildId;
use crate::core::{Core, Services};
use crate::error::{CoreError, ErrorCode, HasErrorCode};
use crate::events::{EventBody, LogLevel};
use crate::layout::create_private_dir;
use crate::locks::{LockGuard, LockName};
use crate::scheduler::{JobCtx, JobHandle};
use crate::state::{GameEvent, JobKind};
use crate::time::utc_now;

/// How often the running game is checked for its end and the job for a cancellation.
const POLL: Duration = Duration::from_millis(50);

/// How a built game is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunOptions {
	/// Resolution scale, exported as `PS2_SCALE`; the player stops at 4.
	pub scale: u32,
	pub fullscreen: bool,
}

impl Default for RunOptions {
	fn default() -> Self {
		Self {
			scale: 1,
			fullscreen: false,
		}
	}
}

/// The pre-launch card check (FR-SAVE-007): an invalid card stops the run before the game can
/// touch it, and the error names the newest backup to restore from.
fn refuse_a_bad_card(svc: &Services, game: &GameId) -> Result<(), CoreError> {
	let card = crate::saves::card::check_card(svc, game)?;
	if !card.present || card.valid {
		return Ok(());
	}
	let reason = card
		.reason
		.unwrap_or_else(|| "the card failed validation".to_owned());
	let hint = crate::saves::ops::newest_valid_backup(svc, game).map_or_else(
		|| "no backup is available".to_owned(),
		|id| format!("restore available: {id}"),
	);
	Err(CoreError::storage(
		ErrorCode::IO_VALIDATION,
		"the memory card failed validation; the game was not started",
	)
	.with_detail(format!("{reason}; {hint}")))
}

fn no_build() -> CoreError {
	CoreError::library(ErrorCode::LIB_NO_BUILD, "no successful build to run")
}

fn run_failed(detail: impl Into<String>) -> CoreError {
	CoreError::lower(
		ErrorCode::parse("RF-ENGINE-006").unwrap_or(ErrorCode::IO_GENERIC),
		"the built game exited abnormally or could not be started",
	)
	.with_detail(detail)
}

impl Core {
	/// The run options the settings give for `game`.
	///
	/// # Errors
	/// `RF-LIB-001` when the game directory is gone; `RF-CFG-003` when a settings file is bad.
	pub fn run_options(&self, game: &GameId) -> Result<RunOptions, CoreError> {
		let settings = &self.services.settings;
		let get = |key: &str| settings.get(key, Some(game)).map(|v| v.value);
		Ok(RunOptions {
			scale: get("run.scale")?
				.as_u64()
				.and_then(|n| u32::try_from(n).ok())
				.unwrap_or(1),
			fullscreen: get("run.fullscreen")?.as_bool().unwrap_or(false),
		})
	}

	/// Runs a built game: the latest successful build, or `build` when given. An interactive
	/// job holding the game lock. The result holds `build_id`, `exit_code` and `duration_ms`.
	///
	/// # Errors
	/// `RF-LIB-001` for an unknown game; `RF-LIB-004` when there is no successful build to
	/// run; `RF-LIB-006` when the game's state does not allow a run. The job fails with
	/// `RF-ENGINE-006` (the game exited abnormally or did not start), `RF-LIB-007` (the image
	/// changed) or `RF-LIB-006` (the game is busy in another process).
	pub fn run(&self, game: &GameRef, build: Option<&BuildId>) -> Result<JobHandle, CoreError> {
		let svc = Arc::clone(&self.services);
		let entry = crate::analyze::resolve_entry(&svc, game)?;
		let id = GameId::new(&entry.game_id)
			.map_err(|_| CoreError::library(ErrorCode::LIB_NOT_FOUND, "game not found"))?;

		let build_id = match build {
			Some(b) => b.clone(),
			None => entry
				.latest_build_id
				.as_deref()
				.and_then(|b| BuildId::parse(b).ok())
				.ok_or_else(no_build)?,
		};
		let dir = svc.layout.builds_dir(&id).join(build_id.as_str());
		let manifest =
			BuildManifest::read(&dir.join("build-manifest.json")).map_err(|_| no_build())?;
		if !manifest.succeeded() {
			return Err(no_build());
		}
		let executable = manifest.executable_in(&dir).map_err(|_| no_build())?;

		// Validates the transition without storing it: `running` is never persisted.
		svc.library.set_state(&id, GameEvent::RunStarted)?;
		let options = self.run_options(&id)?;
		let job = RunJob {
			svc,
			id: id.clone(),
			build_id,
			executable,
			options,
		};
		let args = json!({ "build_id": job.build_id.as_str() });
		self.scheduler()
			.submit_with_args(JobKind::Run, Some(id), args, move |ctx| job.run(ctx))
	}
}

struct RunJob {
	svc: Arc<Services>,
	id: GameId,
	build_id: BuildId,
	executable: PathBuf,
	options: RunOptions,
}

impl RunJob {
	fn run(&self, ctx: &JobCtx<'_>) -> Result<Value, CoreError> {
		let mut started = false;
		let result = self.run_locked(ctx, &mut started);
		if started {
			// The stored state never changed (`running` is derived), so only the record of
			// the last play moves.
			let now = utc_now();
			// Best effort: a failed bookkeeping write must not hide how the run ended.
			let _ = self
				.svc
				.library
				.update_entry(&self.id, |e| e.last_played_at = Some(now));
		}
		result
	}

	fn run_locked(&self, ctx: &JobCtx<'_>, started: &mut bool) -> Result<Value, CoreError> {
		let svc = &self.svc;
		let game_lock = svc
			.lock_manager()
			.acquire(&LockName::Game(self.id.clone()))?;
		let entry = svc.library.get(&self.id)?;
		refuse_a_bad_card(svc, &self.id)?;
		self.auto_backup(ctx, &game_lock);
		let image = verified_image(svc, &entry, ctx)?;
		ctx.check_cancelled()?;

		let began = utc_now();
		let clock = Instant::now();
		let mut child = self
			.spawn(&image)
			.map_err(|e| run_failed(format!("could not be started: {}", e.kind())))?;
		*started = true;
		ctx.record_child(child.id());
		let _ = ctx.emit(EventBody::RunStarted {
			build_id: self.build_id.as_str().to_owned(),
			pid: child.id(),
			command_id: format!(
				"scale{}-{}",
				self.options.scale,
				if self.options.fullscreen {
					"fullscreen"
				} else {
					"windowed"
				}
			),
		});
		let status = wait(ctx, &mut child)?;
		let duration_ms = u64::try_from(clock.elapsed().as_millis()).unwrap_or(u64::MAX);
		let exit_code = status.code();
		let _ = ctx.emit(EventBody::RunExited {
			build_id: self.build_id.as_str().to_owned(),
			exit_status: exit_code,
			signal: None,
			duration_ms,
		});

		// The line is written while the game lock is held, in one call (SDD-040 section 10).
		if let Err(e) = self.append_run_record(&began, duration_ms, exit_code) {
			// How the run ended is what the caller needs; a lost history line is not.
			ctx.log(
				LogLevel::Warn,
				format!(
					"the run could not be recorded: {}",
					e.code().unwrap_or("RF-IO-001")
				),
			);
		}
		if !status.success() {
			return Err(run_failed(exit_code.map_or_else(
				|| "stopped by a signal".to_owned(),
				|code| format!("exit code {code}"),
			)));
		}
		Ok(json!({
			"build_id": self.build_id.as_str(),
			"exit_code": exit_code,
			"duration_ms": duration_ms,
		}))
	}

	fn spawn(&self, image: &Path) -> std::io::Result<Child> {
		let mut command = Command::new(&self.executable);
		command
			.arg("--disc")
			.arg(image)
			.env("PS2_SCALE", self.options.scale.to_string())
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null());
		if let Some(dir) = self.executable.parent() {
			command.current_dir(dir);
		}
		if self.options.fullscreen {
			command.arg("--fullscreen");
		}
		#[cfg(windows)]
		{
			use std::os::windows::process::CommandExt;
			const CREATE_NO_WINDOW: u32 = 0x0800_0000;
			command.creation_flags(CREATE_NO_WINDOW);
		}
		command.spawn()
	}

	/// The automatic backup before the first launch of a build (D-11). A failure only warns:
	/// refusing to play is worse than a missing convenience copy.
	fn auto_backup(&self, ctx: &JobCtx<'_>, lock: &LockGuard) {
		use crate::saves::ops::{backup_locked, has_pre_run_backup, prune};

		let svc = &self.svc;
		let enabled = svc
			.settings
			.get("saves.auto_backup", Some(&self.id))
			.ok()
			.and_then(|v| v.value.as_bool())
			.unwrap_or(true);
		let card_exists =
			std::fs::symlink_metadata(svc.layout.saves_dir(&self.id).join(crate::saves::CARD_FILE))
				.is_ok_and(|m| m.is_file());
		let build = self.build_id.as_str();
		if !enabled || !card_exists || has_pre_run_backup(svc, &self.id, build) {
			return;
		}
		let warn = |what: &str, e: &CoreError| {
			ctx.log(
				LogLevel::Warn,
				format!("{what}: {}", e.code().unwrap_or("RF-IO-001")),
			);
		};
		match backup_locked(
			svc,
			&self.id,
			lock,
			crate::saves::BackupReason::PreRun,
			Some(build),
			None,
		) {
			Ok(summary) => {
				let report = prune(svc, &self.id, lock, &[summary.backup_id]);
				for (_, e) in &report.failed {
					warn("an old backup could not be removed", e);
				}
			}
			Err(e) => warn("the automatic backup before the run was not made", &e),
		}
	}

	fn append_run_record(
		&self,
		started_at: &str,
		duration_ms: u64,
		exit_code: Option<i32>,
	) -> Result<(), CoreError> {
		let reports = self.svc.layout.reports_dir(&self.id);
		create_private_dir(&reports)
			.map_err(|e| CoreError::from_io(&e, "create the reports folder"))?;
		let mut line = json!({
			"build_id": self.build_id.as_str(),
			"started_at": started_at,
			"duration_ms": duration_ms,
			"exit_code": exit_code,
			"scale": self.options.scale,
		})
		.to_string();
		line.push('\n');
		OpenOptions::new()
			.create(true)
			.append(true)
			.open(reports.join("runs.jsonl"))
			.and_then(|mut file| file.write_all(line.as_bytes()))
			.map_err(|e| CoreError::from_io(&e, "append to runs.jsonl"))
	}
}

/// Waits for the game to end. A cancelled job stops the game first.
fn wait(ctx: &JobCtx<'_>, child: &mut Child) -> Result<ExitStatus, CoreError> {
	loop {
		let ended = child
			.try_wait()
			.map_err(|e| CoreError::from_io(&e, "wait for the game"))?;
		if let Some(status) = ended {
			return Ok(status);
		}
		if let Err(cancelled) = ctx.check_cancelled() {
			// A game that ended on its own between the two calls refuses the kill; either way
			// the wait reaps it.
			let _ = child.kill();
			let _ = child.wait();
			return Err(cancelled);
		}
		thread::sleep(POLL);
	}
}
