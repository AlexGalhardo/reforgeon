//! [`Backend`] over `reforgeon_core::Core`: every command is a call to the core, and job events are
//! forwarded as they arrive. No application logic lives here (FR-CLI-007).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use reforgeon_core::{
	BackupId, BuildId, BuildOptions, CheckStatus as CoreCheck, Core, CoreError, CoreOptions,
	ErrorCode, GameId, GameRef, HasErrorCode, JobHandle, NewPatch, RemoveScope, Subscription,
};
use serde_json::{Value, json};

use crate::backend::{
	Backend, BackendError, CheckStatus, ConfigEntryView, DoctorCheck, DoctorView, ErrorKind,
	EventSink,
};

/// How long the forwarding loop waits for an event before it looks at the job again.
const POLL: Duration = Duration::from_millis(20);

fn hint_for(code: &str) -> Option<&'static str> {
	Some(match code {
		"RF-NET-001" => "Run without --offline.",
		"RF-ENGINE-010" => {
			"Keep reforgeon-player in the folder of reforgeon, as the release ships it, or pass --player <path> to 'build'."
		}
		"RF-DISC-002" => "Convert the dump to a plain ISO or to CHD.",
		"RF-LIB-001" => "Run 'reforgeon library list' to see the games in the library.",
		"RF-LIB-004" => "Run 'reforgeon build <GameId>' first.",
		"RF-LIB-006" => "A build or another patch change is running; retry when it ends.",
		"RF-SAVE-001" => "Run 'reforgeon saves list <GameId>' to see the save files and backups.",
		"RF-SAVE-002" => "Choose a destination that does not exist, or add --overwrite.",
		"RF-SAVE-003" => {
			"The backup was changed after it was made; restore a different backup, or delete this one with 'reforgeon saves delete <GameId> backups/<BackupId> --yes'."
		}
		"RF-IO-007" => {
			"A save or card file must be a regular, non-empty file within the size limit; a cloud placeholder or a link must be copied to a local folder first."
		}
		"RF-PATCH-001" => {
			"A patch is a plain-text file of at most 1048576 bytes, 20000 lines and 2048 bytes per line, without control or bidirectional characters, named like name.pnach (7 to 96 characters: letters, digits, dot, underscore, hyphen); the path must be on a local drive."
		}
		"RF-PATCH-002" => "Run 'reforgeon patch list <GameId>' to see the stored patches.",
		"RF-PATCH-003" => {
			"Rename the file, or run 'reforgeon patch remove <GameId> <name> --yes' first; a file in the patch directory that is not listed also blocks the name."
		}
		"RF-PATCH-004" => {
			"This build has no online patch provider; add patches with 'reforgeon patch add'."
		}
		"RF-PATCH-005" => {
			"Choose a destination that does not exist, in an existing folder on a local drive."
		}
		"RF-PATCH-006" => {
			"Run 'reforgeon patch list <GameId>' to see the status; a changed or missing file must be removed and added again."
		}
		_ => return None,
	})
}

/// Converts a core failure; the exit code comes from the core's table, never from here.
fn convert(error: &CoreError) -> BackendError {
	let code = error.code().map(str::to_owned);
	let message = match error.body() {
		Some(b) => match &b.detail {
			Some(detail) => format!("{} ({detail})", b.message),
			None => b.message.clone(),
		},
		None => "cancelled".to_owned(),
	};
	BackendError {
		hint: code.as_deref().and_then(hint_for).map(str::to_owned),
		code,
		message,
		exit_code: error.exit_code(),
		kind: if matches!(error, CoreError::Cancelled) {
			ErrorKind::Cancelled
		} else {
			ErrorKind::Failed
		},
	}
}

/// An image argument the core would only report as an I/O error: an empty path, or a directory.
/// Both are unreadable images (`RF-DISC-001`, exit 10); the core says "permission denied" for a
/// directory on Windows, which misleads.
fn check_image_arg(image: &str) -> Result<(), BackendError> {
	let message = if image.is_empty() {
		"the image path is empty"
	} else if std::fs::metadata(image).is_ok_and(|m| m.is_dir()) {
		"the image path is a directory, not an image file"
	} else {
		return Ok(());
	};
	Err(BackendError {
		code: Some("RF-DISC-001".to_owned()),
		message: message.to_owned(),
		hint: None,
		exit_code: reforgeon_core::exit_code_for("RF-DISC-001").unwrap_or(10),
		kind: ErrorKind::Failed,
	})
}

fn game_id(raw: &str) -> Result<GameId, BackendError> {
	raw.parse::<GameId>().map_err(|e| {
		BackendError::usage(format!("{e} (expected a GameId such as SLUS-21672)"), None)
	})
}

/// Forwards events and, right after `job.started`, adds one `job.log` warning (SDD-000 event
/// table) so that the stream still starts with `job.started` and the note carries its job id.
struct NoteSink<'a> {
	inner: &'a mut dyn EventSink,
	note: Option<String>,
}

impl EventSink for NoteSink<'_> {
	fn event(&mut self, event: &Value) {
		self.inner.event(event);
		if event["event"] == "job.started"
			&& let Some(message) = self.note.take()
		{
			let mut log = event.clone();
			log["event"] = Value::from("job.log");
			if let Some(map) = log.as_object_mut() {
				map.retain(|k, _| {
					matches!(
						k.as_str(),
						"event" | "schema_version" | "ts" | "job_id" | "game_id"
					)
				});
				map.insert("level".to_owned(), Value::from("warn"));
				map.insert("message".to_owned(), Value::from(message));
				map.insert("source".to_owned(), Value::from("reforge"));
			}
			self.inner.event(&log);
		}
	}
}

/// The application behind the command line.
pub struct CoreBackend {
	core: Core,
}

impl CoreBackend {
	/// Opens the data directory.
	///
	/// # Errors
	/// The core's error for an unusable data directory or an invalid `REFORGEON_OFFLINE`. `offline` is
	/// the `--offline` flag only; the core reads the environment variable itself.
	pub fn open(data_dir: PathBuf, offline: bool) -> Result<Self, BackendError> {
		Core::open(CoreOptions { data_dir, offline })
			.map(|core| Self { core })
			.map_err(|e| convert(&e))
	}

	/// Like [`CoreBackend::open`] for `doctor`, which must report a data directory that exists
	/// but cannot be written (SDD-050 section 6.9) instead of failing with `RF-IO-006`.
	///
	/// # Errors
	/// As [`CoreBackend::open`], except for an unwritable directory that exists.
	pub fn open_for_doctor(data_dir: PathBuf, offline: bool) -> Result<Self, BackendError> {
		Core::open_for_doctor(CoreOptions { data_dir, offline })
			.map(|core| Self { core })
			.map_err(|e| convert(&e))
	}

	/// The patch provider of this build: none. A real one needs a network client, which is
	/// blocked (EPIC-011 B-5).
	fn provider() -> Option<&'static dyn reforgeon_core::PatchProvider> {
		None
	}

	/// Wraps an already opened core; tests use it to inject collaborators through
	/// `Core::open_with`. The binary never calls it.
	#[must_use]
	pub fn with_core(core: Core) -> Self {
		Self { core }
	}

	/// Forwards the events of `handle` to `sink` until the job ends, then returns its outcome.
	/// A failed or cancelled job is already described by its terminal event, so it is `Ok`
	/// here; the error is returned only when the stream never carried the terminal event.
	fn stream(
		handle: JobHandle,
		events: &Subscription,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError> {
		let job = handle.id().as_str().to_owned();
		let (tx, rx) = mpsc::channel();
		let mut terminal = false;
		let mut forward = |event: &reforgeon_core::Event, sink: &mut dyn EventSink| {
			if event.job_id.as_deref() == Some(job.as_str()) {
				terminal |= event.body.is_terminal();
				sink.event(&event.to_json());
			}
		};
		let waited = thread::scope(|scope| {
			scope.spawn(move || {
				// The receiver outlives the thread; a failed send only means nobody waits.
				let _ = tx.send(handle.wait());
			});
			loop {
				if let Some(event) = events.recv_timeout(POLL) {
					forward(&event, sink);
				}
				if let Ok(outcome) = rx.try_recv() {
					// The terminal event is published before the outcome is sent.
					while let Some(event) = events.try_recv() {
						forward(&event, sink);
					}
					return outcome;
				}
			}
		});
		match waited {
			Ok(_) => Ok(()),
			Err(_) if terminal => Ok(()),
			Err(e) => Err(convert(&e)),
		}
	}

	fn run_job(
		&self,
		start: impl FnOnce(&Core) -> Result<JobHandle, CoreError>,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError> {
		// Subscribed before the job exists so `job.started` is not missed.
		let events = self.core.subscribe();
		let handle = start(&self.core).map_err(|e| convert(&e))?;
		Self::stream(handle, &events, sink)
	}

	/// SDD-050 section 4.3: an existing file is an image; otherwise a `GameId`-shaped argument is
	/// a game. The flag is true when both readings were possible and the file won.
	fn game_ref(arg: &str) -> (GameRef, bool) {
		match arg.parse::<GameId>() {
			Ok(_) if Path::new(arg).is_file() => (GameRef::Path(PathBuf::from(arg)), true),
			Ok(id) => (GameRef::Id(id), false),
			Err(_) => (GameRef::Path(PathBuf::from(arg)), false),
		}
	}

	/// Silently admits an image the user named to `analyze`, as SDD-050 section 6.2 asks.
	fn admit(&self, image: &Path) -> Result<(), BackendError> {
		let handle = self.core.library_add(image).map_err(|e| convert(&e))?;
		handle.wait().map(drop).map_err(|e| convert(&e))
	}

	fn region_of(&self, id: &GameId) -> Value {
		std::fs::read(self.core.layout().identity_path(id))
			.ok()
			.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
			.and_then(|v| v.get("region").cloned())
			.unwrap_or(Value::Null)
	}
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, BackendError> {
	serde_json::to_value(value).map_err(|_| BackendError {
		code: Some("RF-IO-001".to_owned()),
		message: "the result could not be serialised".to_owned(),
		hint: None,
		exit_code: 30,
		kind: ErrorKind::Failed,
	})
}

fn view(value: &reforgeon_core::ResolvedValue) -> ConfigEntryView {
	ConfigEntryView {
		key: value.key.clone(),
		value: value.value.clone(),
		source: value.source.as_str().to_owned(),
		not_applied: value.not_applied,
	}
}

impl Backend for CoreBackend {
	fn config_get(
		&self,
		key: &str,
		game: Option<&GameId>,
	) -> Result<ConfigEntryView, BackendError> {
		self.core
			.settings()
			.get(key, game)
			.map(|v| view(&v))
			.map_err(|e| convert(&e))
	}

	fn config_set(
		&self,
		key: &str,
		value: &str,
		game: Option<&GameId>,
	) -> Result<ConfigEntryView, BackendError> {
		self.core
			.settings()
			.set(key, value, game)
			.map(|v| view(&v))
			.map_err(|e| convert(&e))
	}

	fn config_unset(
		&self,
		key: &str,
		game: Option<&GameId>,
	) -> Result<ConfigEntryView, BackendError> {
		self.core
			.settings()
			.unset(key, game)
			.map(|v| view(&v))
			.map_err(|e| convert(&e))
	}

	fn config_list(&self, game: Option<&GameId>) -> Result<Vec<ConfigEntryView>, BackendError> {
		self.core
			.settings()
			.list(game)
			.map(|all| all.iter().map(view).collect())
			.map_err(|e| convert(&e))
	}

	fn doctor(&self) -> Result<DoctorView, BackendError> {
		let report = self.core.doctor().map_err(|e| convert(&e))?;
		Ok(DoctorView {
			checks: report
				.checks
				.into_iter()
				.map(|c| DoctorCheck {
					id: c.id,
					status: match c.status {
						CoreCheck::Ok => CheckStatus::Ok,
						CoreCheck::Warn => CheckStatus::Warn,
						CoreCheck::Fail => CheckStatus::Fail,
					},
					message: c.message,
				})
				.collect(),
			failures: report.failures,
			warnings: report.warnings,
		})
	}

	fn library_list(&self) -> Result<Value, BackendError> {
		let entries = self.core.library().list().map_err(|e| convert(&e))?;
		let games: Vec<Value> = entries
			.iter()
			.map(|e| {
				let region = e
					.game_id
					.parse::<GameId>()
					.map_or(Value::Null, |id| self.region_of(&id));
				json!({
					"game_id": e.game_id,
					"title": e.title,
					"state": e.state.to_string(),
					"level": e.compat_level.to_string(),
					"region": region,
				})
			})
			.collect();
		Ok(json!({ "games": games }))
	}

	fn library_show(&self, game: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let entry = self.core.library().get(&id).map_err(|e| convert(&e))?;
		let identity = std::fs::read(self.core.layout().identity_path(&id))
			.ok()
			.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
		Ok(json!({
			"game": entry,
			"identity": identity,
			"image_present": Path::new(&entry.image_path).is_file(),
		}))
	}

	fn library_remove(&self, game: &str, everything: bool) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let scope = if everything {
			RemoveScope::Everything
		} else {
			RemoveScope::Entry
		};
		self.core
			.library()
			.remove(&id, scope)
			.map_err(|e| convert(&e))?;
		Ok(json!({ "removed": id.as_str(), "everything": everything }))
	}

	fn saves_list(&self, game: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		to_value(&self.core.saves().list(&id).map_err(|e| convert(&e))?)
	}

	fn saves_backup(&self, game: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		to_value(&self.core.saves().backup(&id).map_err(|e| convert(&e))?)
	}

	fn saves_export(
		&self,
		game: &str,
		name: &str,
		destination: &str,
		overwrite: bool,
	) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let summary = self
			.core
			.saves()
			.export(&id, name, Path::new(destination), overwrite)
			.map_err(|e| convert(&e))?;
		// The destination is what the user typed, echoed once (SDD-050 privacy rule).
		Ok(json!({
			"name": summary.name,
			"destination": destination,
			"size": summary.size,
			"sha256": summary.sha256,
		}))
	}

	fn saves_import(&self, game: &str, source: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let summary = self
			.core
			.saves()
			.import(&id, Path::new(source))
			.map_err(|e| convert(&e))?;
		to_value(&summary)
	}

	fn saves_restore(&self, game: &str, backup: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let backup = BackupId::parse(backup).map_err(|e| convert(&e))?;
		to_value(
			&self
				.core
				.saves()
				.restore(&id, &backup)
				.map_err(|e| convert(&e))?,
		)
	}

	fn saves_delete(&self, game: &str, name: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		to_value(
			&self
				.core
				.saves()
				.delete(&id, name, name)
				.map_err(|e| convert(&e))?,
		)
	}

	fn patch_list(&self, game: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let listing = self.core.patches().list(&id).map_err(|e| convert(&e))?;
		to_value(&listing)
	}

	fn patch_show(&self, game: &str, name: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let view = self
			.core
			.patches()
			.show(&id, name)
			.map_err(|e| convert(&e))?;
		to_value(&view)
	}

	fn patch_add(
		&self,
		game: &str,
		file: &str,
		description: Option<&str>,
		author: Option<&str>,
	) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let meta = NewPatch {
			description: description.unwrap_or_default().to_owned(),
			author: author.unwrap_or_default().to_owned(),
		};
		let view = self
			.core
			.patches()
			.add(&id, Path::new(file), meta)
			.map_err(|e| convert(&e))?;
		to_value(&view)
	}

	fn patch_set_enabled(
		&self,
		game: &str,
		name: &str,
		enabled: bool,
	) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let view = self
			.core
			.patches()
			.set_enabled(&id, name, enabled)
			.map_err(|e| convert(&e))?;
		to_value(&view)
	}

	fn patch_remove(&self, game: &str, name: &str) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let patches = self.core.patches();
		let stored = patches.show(&id, name).map_err(|e| convert(&e))?;
		patches.remove(&id, name).map_err(|e| convert(&e))?;
		Ok(json!({ "game_id": id.as_str(), "removed": stored.name }))
	}

	fn patch_export(
		&self,
		game: &str,
		name: &str,
		destination: &str,
	) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let patches = self.core.patches();
		let stored = patches.show(&id, name).map_err(|e| convert(&e))?;
		let bytes = patches
			.export(&id, name, Path::new(destination))
			.map_err(|e| convert(&e))?;
		Ok(json!({ "game_id": id.as_str(), "name": stored.name, "bytes": bytes }))
	}

	fn patch_lookup(&self, game: &str, yes: bool) -> Result<Value, BackendError> {
		let id = game_id(game)?;
		let patches = self.core.patches();
		patches.lookup_gate(&id).map_err(|e| {
			let mut error = convert(&e);
			if e.code() == Some("RF-NET-001") {
				error.hint = Some(
					"Run without --offline, and enable network.allow_patch_lookup globally and for this game ('reforgeon config set network.allow_patch_lookup true', with and without --game)."
						.to_owned(),
				);
			}
			error
		})?;
		// No provider exists in this build, so the command stops before the confirmation and
		// before any network use. A provider, once one exists, is called after `--yes`.
		let Some(provider) = Self::provider() else {
			return Err(convert(&CoreError::library(
				ErrorCode::PATCH_NO_PROVIDER,
				"no patch provider is available in this build",
			)));
		};
		if !yes {
			return Err(BackendError::usage(
				"'patch lookup' needs --yes to confirm sending the game serial and executable CRC to the provider",
				None,
			));
		}
		let outcome = patches
			.lookup(&id, provider, "00000000")
			.map_err(|e| convert(&e))?;
		Ok(json!({
			"game_id": id.as_str(),
			"stored": outcome.stored,
			"rejected": outcome
				.rejected
				.iter()
				.map(|r| json!({ "name": r.name, "code": r.code }))
				.collect::<Vec<_>>(),
		}))
	}

	fn identify(&self, image: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		check_image_arg(image)?;
		self.run_job(|core| core.identify(Path::new(image)), sink)
	}

	fn analyze(&self, target: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		let (game, ambiguous) = Self::game_ref(target);
		if matches!(game, GameRef::Path(_)) {
			check_image_arg(target)?;
		}
		let mut sink = NoteSink {
			inner: sink,
			note: ambiguous.then(|| {
				format!(
					"'{target}' is both a GameId and an existing file; using the file as an image (rename or move the file to name the game)"
				)
			}),
		};
		let sink = &mut sink;
		if let GameRef::Path(path) = &game
			&& let Err(e) = self.core.resolve_game(&game)
		{
			let noted = |mut err: BackendError| {
				if ambiguous {
					let note = format!(
						"'{target}' was read as the existing file of that name; move the file to use the GameId"
					);
					err.hint = Some(match err.hint.take() {
						Some(h) => format!("{note}. {h}"),
						None => note,
					});
				}
				err
			};
			if e.code() != Some("RF-LIB-001") {
				return Err(noted(convert(&e)));
			}
			self.admit(path).map_err(noted)?;
		}
		self.run_job(|core| core.analyze(&game), sink)
	}

	fn library_add(&self, image: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		check_image_arg(image)?;
		self.run_job(|core| core.library_add(Path::new(image)), sink)
	}

	fn library_scan(&self, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.run_job(Core::scan_library, sink)
	}

	fn build(
		&self,
		game: &str,
		player: Option<&Path>,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError> {
		let game = GameRef::Id(game_id(game)?);
		let options = BuildOptions {
			player: player.map(Path::to_path_buf),
		};
		self.run_job(|core| core.build(&game, Some(options)), sink)
	}

	fn run(
		&self,
		game: &str,
		build: Option<&str>,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError> {
		let game = GameRef::Id(game_id(game)?);
		let build = build
			.map(|raw| {
				BuildId::parse(raw).map_err(|_| BackendError {
					code: Some("RF-LIB-004".to_owned()),
					message: format!("no such build: {raw}"),
					hint: hint_for("RF-LIB-004").map(str::to_owned),
					exit_code: reforgeon_core::exit_code_for("RF-LIB-004").unwrap_or(22),
					kind: ErrorKind::Failed,
				})
			})
			.transpose()?;
		self.run_job(|core| core.run(&game, build.as_ref()), sink)
	}

	fn report(&self, game: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		let id = game_id(game)?;
		self.run_job(|core| core.report(&id), sink)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_patch_code_maps_to_exit_1_with_a_hint_and_net_001_to_50() {
		for n in 1..=6 {
			let code = ErrorCode::parse(&format!("RF-PATCH-00{n}")).expect("registered");
			let e = convert(&CoreError::library(code, "m").with_detail("d"));
			assert_eq!(e.exit_code, 1, "{code}");
			assert_eq!(e.code.as_deref(), Some(code.as_str()));
			assert!(e.hint.is_some(), "{code} has a hint");
			assert_eq!(e.message, "m (d)");
		}
		let net = convert(&CoreError::library(ErrorCode::NET_DISABLED, "m"));
		assert_eq!(net.exit_code, 50);
		assert!(net.hint.is_some());
		let busy = convert(&CoreError::library(ErrorCode::LIB_CONFLICT, "m"));
		assert!(busy.hint.expect("hint").contains("retry"));
	}

	#[test]
	fn a_lookup_for_an_unknown_game_is_refused_before_the_gates() {
		let dir = tempfile::tempdir().expect("tempdir");
		let backend = CoreBackend::open(dir.path().join("data"), true).expect("open");
		let gate = backend
			.patch_lookup("SLUS-21672", true)
			.expect_err("offline or unknown game");
		assert!(matches!(gate.code.as_deref(), Some("RF-LIB-001")));
	}
}
