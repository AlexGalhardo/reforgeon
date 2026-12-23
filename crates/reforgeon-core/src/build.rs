//! The build job: the prebuilt player becomes the game's executable (ADR-0022).
//!
//! No compiler is involved. `reforgeon_ps2::package_game` checks the disc, copies
//! `reforgeon-player` under the game's title into `builds/<GameId>/<BuildId>/` and writes the
//! manifest the player reads at start; core adds `build-manifest.json`. The user's image is only
//! read. A build holds the game lock (SDD-040 section 9.2).

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use reforgeon_disc::{DiscImage, DiscLimits, GameId};
use reforgeon_ps2::{PackageConfig, RecompError, package_game};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::adapters::from_disc;
use crate::analyze::{GameRef, recorded_image_path};
use crate::atomic::write_atomic;
use crate::build_id::BuildId;
use crate::compat::CompatLevel;
use crate::core::{Core, Services};
use crate::error::{CoreError, ErrorCode, HasErrorCode};
use crate::events::{EventBody, StageStatus};
use crate::identify::{forget_hash, image_sha256};
use crate::layout::create_private_dir;
use crate::locks::LockName;
use crate::patches::hex_lower;
use crate::records::LibraryEntry;
use crate::scheduler::{JobCtx, JobHandle};
use crate::schema::{Extra, SchemaPolicy, read_versioned};
use crate::state::{GameEvent, GameState, JobKind};
use crate::time::{utc_from_unix, utc_now};

/// The stages of a build, in order.
pub const BUILD_STAGES: [&str; 6] = ["disc", "executable", "check", "player", "manifest", "ready"];

/// Schema version of `build-manifest.json`. Version 1 described a build of the external engine,
/// which no longer exists: such a build has to be made again.
const MANIFEST_POLICY: SchemaPolicy = SchemaPolicy::new(2);
/// Most distinct build ids tried when several builds start within one second.
const BUILD_ID_TRIES: i64 = 3600;
/// The name of the player program, without the platform suffix.
const PLAYER_NAME: &str = "reforgeon-player";
const ENGINE_KIND: &str = "reforgeon-ps2";
/// The player interprets the guest program; no machine code is made for one game.
const FALLBACK_KIND: &str = "interpreter";

/// The engine a build holds: the player that was copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEngine {
	pub kind: String,
	pub version: String,
	pub player_sha256: String,
}

/// One stage entry of a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestStage {
	pub stage: u8,
	pub name: String,
	/// `ok`, `failed` or `skipped`.
	pub status: String,
	pub duration_ms: u64,
}

/// `build-manifest.json` (SDD-000 section 11.5). Unknown fields are kept in `extra` and survive
/// a round trip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildManifest {
	pub schema_version: u32,
	pub build_id: String,
	pub game_id: String,
	pub image_sha256: String,
	pub engine: ManifestEngine,
	pub started_at: String,
	pub finished_at: String,
	pub duration_ms: u64,
	pub stages: Vec<ManifestStage>,
	/// File name of the game executable, in the folder of the manifest.
	pub executable: String,
	pub fallback_kind: String,
	/// `succeeded` or `failed`.
	pub outcome: String,
	#[serde(flatten)]
	pub extra: Extra,
}

impl BuildManifest {
	/// Reads and checks a manifest.
	///
	/// # Errors
	/// `RF-ENGINE-005` when the file is missing, malformed or of another schema version.
	pub fn read(path: &Path) -> Result<Self, CoreError> {
		read_versioned(path, &MANIFEST_POLICY).map_err(|_| unreadable_manifest())
	}

	#[must_use]
	pub fn succeeded(&self) -> bool {
		self.outcome == "succeeded"
	}

	/// The executable next to the manifest in `dir`.
	///
	/// # Errors
	/// `RF-ENGINE-005` when the manifest names anything but a plain file name.
	pub(crate) fn executable_in(&self, dir: &Path) -> Result<PathBuf, CoreError> {
		let name = Path::new(&self.executable);
		if name.file_name() != Some(name.as_os_str()) {
			return Err(unreadable_manifest());
		}
		Ok(dir.join(name))
	}
}

/// What a build is made with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildOptions {
	/// The player to copy; `None` takes the one next to the running program.
	pub player: Option<PathBuf>,
}

/// The prebuilt game player that ships next to the launcher and the command line.
#[must_use]
pub fn find_player() -> Option<PathBuf> {
	let running = std::env::current_exe().ok()?;
	let player = running
		.parent()?
		.join(format!("{PLAYER_NAME}{}", std::env::consts::EXE_SUFFIX));
	player.is_file().then_some(player)
}

fn engine_error(code: &str, message: &str) -> CoreError {
	CoreError::lower(
		ErrorCode::parse(code).unwrap_or(ErrorCode::IO_GENERIC),
		message,
	)
}

fn unreadable_manifest() -> CoreError {
	engine_error(
		"RF-ENGINE-005",
		"build-manifest.json is missing or malformed",
	)
}

fn player_missing() -> CoreError {
	engine_error(
		"RF-ENGINE-010",
		"the game player (reforgeon-player) is missing",
	)
}

fn image_changed() -> CoreError {
	CoreError::library(
		ErrorCode::LIB_IMAGE_CHANGED,
		"the image differs from the one recorded for the game",
	)
}

/// The recorded image of the game, after checking that it still has the recorded hash, so that a
/// changed file is never built or played. The hash cache answers when size and time still match.
pub(crate) fn verified_image(
	svc: &Services,
	entry: &LibraryEntry,
	ctx: &JobCtx<'_>,
) -> Result<PathBuf, CoreError> {
	let path = recorded_image_path(entry)?;
	ctx.check_cancelled()?;
	let image = DiscImage::open(&path, &DiscLimits::default()).map_err(|e| from_disc(&e))?;
	if image_sha256(&svc.layout, &image, &path, ctx)? != entry.image_sha256 {
		forget_hash(&svc.layout, &path);
		return Err(image_changed());
	}
	Ok(path)
}

fn player_sha256(player: &Path) -> Result<String, CoreError> {
	let io = |e: std::io::Error| CoreError::from_io(&e, "read the game player");
	let mut file = File::open(player).map_err(io)?;
	let mut hasher = Sha256::new();
	let mut buffer = vec![0_u8; 64 * 1024];
	loop {
		let n = file.read(&mut buffer).map_err(io)?;
		if n == 0 {
			return Ok(hex_lower(&hasher.finalize()));
		}
		hasher.update(&buffer[..n]);
	}
}

fn new_build_id(svc: &Services, game: &GameId, player: &str) -> Result<BuildId, CoreError> {
	let now = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.ok()
		.and_then(|d| i64::try_from(d.as_secs()).ok())
		.unwrap_or(0);
	for offset in 0..BUILD_ID_TRIES {
		let stamp: String = utc_from_unix(now + offset)
			.chars()
			.filter(|c| !matches!(c, '-' | ':'))
			.collect();
		let Ok(id) = BuildId::from_parts(&stamp, player) else {
			break;
		};
		if !svc.layout.builds_dir(game).join(id.as_str()).exists() {
			return Ok(id);
		}
	}
	Err(CoreError::library(
		ErrorCode::LIB_CONFLICT,
		"no free build id",
	))
}

/// The name the player shows and the executable gets: the recorded title, else the name of the
/// image file, else the serial.
fn title_of(entry: &LibraryEntry, image: &Path) -> String {
	entry
		.title
		.clone()
		.or_else(|| {
			image
				.file_stem()
				.and_then(|s| s.to_str())
				.map(str::to_owned)
		})
		.unwrap_or_else(|| entry.game_id.clone())
}

impl Core {
	/// Starts a build of a library game: a heavy job that holds the game lock. The result is the
	/// `build-manifest.json` object.
	///
	/// # Errors
	/// `RF-LIB-001` for an unknown game; `RF-LIB-006` when the game's state does not allow
	/// a build; `RF-ENGINE-010` when the player is missing. The job fails with `RF-LIB-007`
	/// (the image changed), `RF-ENGINE-004`, `RF-DISC-*`, `RF-IO-*`, or `RF-LIB-006` when
	/// another process holds the game lock past the timeout.
	pub fn build(
		&self,
		game: &GameRef,
		options: Option<BuildOptions>,
	) -> Result<JobHandle, CoreError> {
		let svc = Arc::clone(&self.services);
		let entry = crate::analyze::resolve_entry(&svc, game)?;
		let id = GameId::new(&entry.game_id)
			.map_err(|_| CoreError::library(ErrorCode::LIB_NOT_FOUND, "game not found"))?;
		let player = options
			.unwrap_or_default()
			.player
			.or_else(find_player)
			.filter(|p| p.is_file())
			.ok_or_else(player_missing)?;
		// Validates the transition without storing it: `building` is never persisted.
		svc.library.set_state(&id, GameEvent::BuildStarted)?;
		let player_sha256 = player_sha256(&player)?;
		let build_id = new_build_id(&svc, &id, &player_sha256)?;
		let args = json!({ "build_id": build_id.as_str() });
		let job = BuildJob {
			svc,
			id: id.clone(),
			build_id,
			player,
			player_sha256,
			had_successful_build: entry.latest_build_id.is_some(),
			previous: entry.state,
		};
		self.scheduler()
			.submit_with_args(JobKind::Build, Some(id), args, move |ctx| job.run(ctx))
	}
}

struct BuildJob {
	svc: Arc<Services>,
	id: GameId,
	build_id: BuildId,
	player: PathBuf,
	player_sha256: String,
	had_successful_build: bool,
	/// The stored state when the build was queued, which a failed or cancelled build returns to.
	previous: GameState,
}

/// The stages of one build as they happen: each new one closes the one before it.
struct Stages<'a, 'b> {
	ctx: &'a JobCtx<'b>,
	done: Vec<ManifestStage>,
	current: Option<(u8, Instant)>,
}

impl Stages<'_, '_> {
	fn emit(&self, stage: u8, status: StageStatus, duration_ms: Option<u64>) {
		let name = BUILD_STAGES
			.get(usize::from(stage).saturating_sub(1))
			.copied()
			.unwrap_or("ready");
		let _ = self.ctx.emit(EventBody::BuildStage {
			stage,
			name: name.to_owned(),
			status,
			duration_ms,
		});
	}

	fn close(&mut self, status: StageStatus) {
		let Some((stage, began)) = self.current.take() else {
			return;
		};
		let duration_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
		self.emit(stage, status, Some(duration_ms));
		self.done.push(ManifestStage {
			stage,
			name: BUILD_STAGES
				.get(usize::from(stage).saturating_sub(1))
				.copied()
				.unwrap_or("ready")
				.to_owned(),
			status: status.as_str().to_owned(),
			duration_ms,
		});
	}

	fn start(&mut self, stage: u8) {
		self.close(StageStatus::Ok);
		self.emit(stage, StageStatus::Started, None);
		self.current = Some((stage, Instant::now()));
	}
}

impl BuildJob {
	fn run(&self, ctx: &JobCtx<'_>) -> Result<Value, CoreError> {
		let mut started = false;
		let result = self.build_locked(ctx, &mut started);
		// A failure before packaging started is a refused precondition, not a failed build.
		if !started {
			return result.map(|m| to_value(&m));
		}
		let svc = &self.svc;
		match result {
			Ok(manifest) => {
				svc.library.set_state(&self.id, GameEvent::BuildSucceeded)?;
				let c3 = CompatLevel::new(3)
					.map_err(|_| CoreError::library(ErrorCode::LIB_CONFLICT, "compat level"))?;
				svc.library.update_entry(&self.id, |e| {
					e.latest_build_id = Some(manifest.build_id.clone());
					e.last_error = None;
					if e.compat_level < c3 {
						e.compat_level = c3;
					}
				})?;
				Ok(to_value(&manifest))
			}
			Err(CoreError::Cancelled) => {
				svc.library.set_state(
					&self.id,
					GameEvent::BuildCancelled {
						had_successful_build: self.had_successful_build,
						previous: self.previous,
					},
				)?;
				Err(CoreError::Cancelled)
			}
			Err(err) => {
				svc.library.set_state(
					&self.id,
					GameEvent::BuildFailed {
						had_successful_build: self.had_successful_build,
						previous: self.previous,
					},
				)?;
				let code = err.code().map(str::to_owned);
				svc.library
					.update_entry(&self.id, |e| e.last_error = code)?;
				Err(err)
			}
		}
	}

	/// Everything that needs the game lock; it is released on return.
	fn build_locked(
		&self,
		ctx: &JobCtx<'_>,
		started: &mut bool,
	) -> Result<BuildManifest, CoreError> {
		let svc = &self.svc;
		let _game = svc
			.lock_manager()
			.acquire(&LockName::Game(self.id.clone()))?;
		let entry = svc.library.get(&self.id)?;
		let image = verified_image(svc, &entry, ctx)?;
		ctx.check_cancelled()?;

		let builds = svc.layout.builds_dir(&self.id);
		create_private_dir(&builds)
			.map_err(|e| CoreError::from_io(&e, "create the builds folder"))?;
		let dir = builds.join(self.build_id.as_str());
		fs::create_dir(&dir).map_err(|e| CoreError::from_io(&e, "create the build folder"))?;
		*started = true;
		let result = self.package(ctx, &entry, &image, &dir);
		if result.is_err() {
			// Best effort: a half-made build is not listed anywhere and `run` never reads it.
			let _ = fs::remove_dir_all(&dir);
		}
		result
	}

	fn package(
		&self,
		ctx: &JobCtx<'_>,
		entry: &LibraryEntry,
		image: &Path,
		dir: &Path,
	) -> Result<BuildManifest, CoreError> {
		let started_at = utc_now();
		let clock = Instant::now();
		let mut stages = Stages {
			ctx,
			done: Vec::new(),
			current: None,
		};
		let config = PackageConfig {
			iso_path: image.to_path_buf(),
			output_dir: dir.to_path_buf(),
			game_title: title_of(entry, image),
			player_exe: self.player.clone(),
		};
		let report = package_game(&config, |event| {
			let stage = u8::try_from(event.stage_index.saturating_add(1)).unwrap_or(u8::MAX);
			stages.start(stage);
		});
		let report = match report {
			Ok(report) => report,
			Err(err) => {
				let stage = stages.current.map_or(1, |(stage, _)| stage);
				stages.close(StageStatus::Failed);
				return Err(package_error(&err, stage));
			}
		};
		ctx.check_cancelled()?;
		let executable = report
			.executable_path
			.as_deref()
			.and_then(Path::file_name)
			.and_then(|name| name.to_str())
			.ok_or_else(unreadable_manifest)?
			.to_owned();
		stages.close(StageStatus::Ok);
		let manifest = BuildManifest {
			schema_version: MANIFEST_POLICY.current,
			build_id: self.build_id.as_str().to_owned(),
			game_id: self.id.as_str().to_owned(),
			image_sha256: entry.image_sha256.clone(),
			engine: ManifestEngine {
				kind: ENGINE_KIND.to_owned(),
				version: env!("CARGO_PKG_VERSION").to_owned(),
				player_sha256: self.player_sha256.clone(),
			},
			started_at,
			finished_at: utc_now(),
			duration_ms: u64::try_from(clock.elapsed().as_millis()).unwrap_or(u64::MAX),
			stages: stages.done,
			executable,
			fallback_kind: FALLBACK_KIND.to_owned(),
			outcome: "succeeded".to_owned(),
			extra: Extra::new(),
		};
		let text = serde_json::to_vec_pretty(&manifest).map_err(|_| unreadable_manifest())?;
		write_atomic(&dir.join("build-manifest.json"), &text)?;
		Ok(manifest)
	}
}

fn package_error(err: &RecompError, stage: u8) -> CoreError {
	match err {
		RecompError::Io { context, source } => CoreError::from_io(source, context),
		other => engine_error("RF-ENGINE-004", "the game build failed")
			.with_detail(format!("stage {stage}: {other}")),
	}
}

fn to_value(manifest: &BuildManifest) -> Value {
	serde_json::to_value(manifest).unwrap_or(Value::Null)
}
