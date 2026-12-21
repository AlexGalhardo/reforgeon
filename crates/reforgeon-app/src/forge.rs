//! Background 100% Native Rust PS2 static recompilation service (`reforgeon_core::ps2`),
//! persistent launcher settings, and native Windows 11 game runner.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use reforgeon_core::ps2::{
	IssueCategory, IssueRecorder, IssueSeverity, NativeRecompConfig, RecompStageEvent,
	RuntimeIssue, recompile_iso_native, resolve_issues_dir,
};
use reforgeon_core::{Core, GameId, IdentityRecord};
use serde::{Deserialize, Serialize};

use crate::theme::{AspectRatioPreset, ThemeMode};

fn default_auto_update() -> bool {
	true
}

/// Persistent launcher UI & runtime defaults stored in `<data_dir>/launcher_settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherConfig {
	pub theme: ThemeMode,
	pub aspect: AspectRatioPreset,
	pub fps_target: u32,
	pub scale: u32,
	pub backend: String,
	pub fullscreen: bool,
	pub show_fps: bool,
	#[serde(default = "default_auto_update")]
	pub auto_update: bool,
	pub last_output_dir: Option<PathBuf>,
}

impl Default for LauncherConfig {
	fn default() -> Self {
		Self {
			theme: ThemeMode::Dark,
			aspect: AspectRatioPreset::R16x9,
			fps_target: 60,
			scale: 1,
			backend: "vulkan".to_owned(),
			fullscreen: false,
			show_fps: true,
			auto_update: true,
			last_output_dir: None,
		}
	}
}

/// One forged native Windows executable registered in the launcher library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgedGame {
	pub game_id: String,
	pub title: String,
	pub region: String,
	pub boot_file: String,
	pub iso_path: PathBuf,
	pub output_dir: PathBuf,
	pub exe_path: PathBuf,
	pub memcard_path: PathBuf,
	pub size_bytes: u64,
	#[serde(default)]
	pub cover_path: Option<PathBuf>,
}

impl ForgedGame {
	/// Dedicated per-game saves directory (`<output_dir>/saves`, or the parent directory of
	/// `memcard_path` if it already stores saves in a custom subdirectory).
	#[must_use]
	pub fn saves_dir(&self) -> PathBuf {
		let dedicated = self.output_dir.join("saves");
		if dedicated.is_dir() {
			return dedicated;
		}
		if self.memcard_path.is_file()
			&& let Some(parent) = self.memcard_path.parent()
			&& parent != self.output_dir.as_path()
		{
			return parent.to_path_buf();
		}
		dedicated
	}

	/// Counts save files and total bytes stored for this game.
	#[must_use]
	pub fn save_stats(&self) -> (usize, u64) {
		let mut count = 0usize;
		let mut bytes = 0u64;
		let dir = self.saves_dir();
		if let Ok(entries) = fs::read_dir(&dir) {
			for entry in entries.flatten() {
				if let Ok(meta) = entry.metadata()
					&& meta.is_file()
				{
					count += 1;
					bytes = bytes.saturating_add(meta.len());
				}
			}
		}
		if self.memcard_path.is_file()
			&& self.memcard_path.parent() != Some(dir.as_path())
			&& let Ok(meta) = fs::metadata(&self.memcard_path)
		{
			count += 1;
			bytes = bytes.saturating_add(meta.len());
		}
		(count, bytes)
	}
}

/// Verified metadata extracted from a user-selected PS2 disc image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifiedDisc {
	pub path: PathBuf,
	pub game_id: GameId,
	pub title: String,
	pub region: String,
	pub video_mode: String,
	pub boot_file: String,
	pub boot_size_bytes: u64,
	pub image_size_bytes: u64,
	pub format: String,
}

impl IdentifiedDisc {
	#[must_use]
	pub fn from_record(path: PathBuf, game_id: GameId, rec: &IdentityRecord) -> Self {
		let stem = path
			.file_stem()
			.and_then(|s| s.to_str())
			.unwrap_or(game_id.as_str())
			.to_owned();
		Self {
			path,
			title: humanize_title(&stem, game_id.as_str()),
			game_id,
			region: rec.region.clone(),
			video_mode: rec.video_mode.clone().unwrap_or_else(|| "NTSC".to_owned()),
			boot_file: rec.boot_executable.name.clone(),
			boot_size_bytes: rec.boot_executable.size_bytes,
			image_size_bytes: rec.image.size_bytes,
			format: rec.image.format.clone(),
		}
	}
}

/// Status of each of the 6 pipeline stages shown in the Jobs view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageProgress {
	Pending,
	Running,
	Done,
	Failed,
}

/// Live state of an active or recently finished background forge job.
#[derive(Debug, Clone)]
pub struct ForgeJobSnapshot {
	pub title: String,
	pub game_id: String,
	pub iso_path: PathBuf,
	pub output_dir: PathBuf,
	pub exe_path: Option<PathBuf>,
	pub current_stage: usize,
	pub stages: [StageProgress; 6],
	pub stage_durations: [Option<Duration>; 6],
	pub stage_detail: String,
	pub logs: Vec<String>,
	pub started_at: Instant,
	pub finished_elapsed: Option<Duration>,
	pub state: ForgeJobState,
	pub error: Option<String>,
}

/// Lifecycle state of a background forge job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeJobState {
	Running,
	Succeeded,
	Failed,
	Cancelled,
}

/// Names of the 6 displayed pipeline stages (matching the `FigCraft` design).
pub const STAGE_LABELS: [&str; 6] = [
	"1. Extract & verify disc (reforgeon-disc)",
	"2. Decode MIPS R5900 ELF (reforgeon-ps2)",
	"3. Lift functions to native Rust units",
	"4. Generate standalone Windows 11 harness",
	"5. Compile native x64 binary (Rust)",
	"6. Package Windows .exe to output folder",
];

/// Handle to a running background native Rust forge job, polled cleanly by the UI thread.
#[derive(Clone)]
pub struct ActiveForgeJob {
	pub snapshot: Arc<Mutex<ForgeJobSnapshot>>,
	cancel_flag: Arc<AtomicBool>,
}

impl ActiveForgeJob {
	/// Requests cancellation of the background forge job.
	pub fn cancel(&self) {
		self.cancel_flag.store(true, Ordering::SeqCst);
	}

	/// Clones the current job snapshot without blocking the worker long.
	#[must_use]
	pub fn read(&self) -> Option<ForgeJobSnapshot> {
		self.snapshot.lock().ok().map(|g| g.clone())
	}
}

/// Locates the local workspace `crates/` root containing `reforgeon-ps2` and `reforgeon-input`.
#[must_use]
pub fn find_workspace_crates_root() -> Option<PathBuf> {
	let mut candidates = Vec::new();
	if let Ok(cwd) = std::env::current_dir() {
		candidates.push(cwd.join("crates"));
		if let Some(parent) = cwd.parent() {
			candidates.push(parent.join("crates"));
		}
	}
	if let Ok(exe) = std::env::current_exe() {
		for ancestor in exe.ancestors().take(5) {
			candidates.push(ancestor.join("crates"));
		}
	}
	candidates.into_iter().find(|dir| {
		dir.join("reforgeon-ps2").join("Cargo.toml").is_file()
			&& dir.join("reforgeon-input").join("Cargo.toml").is_file()
	})
}

/// Loads launcher UI config from `<data_dir>/launcher_settings.json`.
#[must_use]
pub fn load_config(data_dir: &Path) -> LauncherConfig {
	let path = data_dir.join("launcher_settings.json");
	fs::read_to_string(path)
		.ok()
		.and_then(|txt| serde_json::from_str(&txt).ok())
		.unwrap_or_default()
}

/// Persists launcher UI config to `<data_dir>/launcher_settings.json`.
pub fn save_config(data_dir: &Path, config: &LauncherConfig) {
	let _ = fs::create_dir_all(data_dir);
	let path = data_dir.join("launcher_settings.json");
	if let Ok(json) = serde_json::to_string_pretty(config) {
		let _ = fs::write(path, json);
	}
}

/// Loads the forged native game library from `<data_dir>/native_library.json`.
#[must_use]
pub fn load_forged_library(data_dir: &Path) -> Vec<ForgedGame> {
	let path = data_dir.join("native_library.json");
	fs::read_to_string(path)
		.ok()
		.and_then(|txt| serde_json::from_str(&txt).ok())
		.unwrap_or_default()
}

/// Saves the forged native game library to `<data_dir>/native_library.json`.
pub fn save_forged_library(data_dir: &Path, games: &[ForgedGame]) {
	let _ = fs::create_dir_all(data_dir);
	let path = data_dir.join("native_library.json");
	if let Ok(json) = serde_json::to_string_pretty(games) {
		let _ = fs::write(path, json);
	}
}

/// Inserts or updates a forged game entry and persists the library.
pub fn upsert_forged_game(data_dir: &Path, games: &mut Vec<ForgedGame>, entry: ForgedGame) {
	if let Some(existing) = games.iter_mut().find(|g| g.game_id == entry.game_id) {
		*existing = entry;
	} else {
		games.push(entry);
	}
	save_forged_library(data_dir, games);
}

/// Identifies a PS2 disc image through `reforgeon_core::Core` synchronously on a background thread.
///
/// # Errors
/// Returns an error message when the disc is not a valid `PlayStation` 2 image or cannot be read.
pub fn identify_disc_sync(core: &Core, iso_path: &Path) -> Result<IdentifiedDisc, String> {
	let handle = core
		.identify(iso_path)
		.map_err(|e| format!("Could not start disc identification: {e}"))?;
	handle
		.wait()
		.map_err(|e| format!("Disc identification failed: {e}"))?;
	let add_handle = core
		.library_add(iso_path)
		.map_err(|e| format!("Could not register disc in library: {e}"))?;
	add_handle
		.wait()
		.map_err(|e| format!("Could not read disc metadata: {e}"))?;
	let entries = core
		.library()
		.list()
		.map_err(|e| format!("Library list failed: {e}"))?;
	let canonical = fs::canonicalize(iso_path).unwrap_or_else(|_| iso_path.to_path_buf());
	for entry in entries {
		let Ok(gid) = GameId::new(&entry.game_id) else {
			continue;
		};
		let rec_path = PathBuf::from(&entry.image_path);
		let rec_canon = fs::canonicalize(&rec_path).unwrap_or(rec_path);
		if rec_canon == canonical {
			let bytes = fs::read(core.layout().identity_path(&gid))
				.map_err(|e| format!("Could not read identity record: {e}"))?;
			let identity: IdentityRecord = serde_json::from_slice(&bytes)
				.map_err(|e| format!("Could not parse identity record: {e}"))?;
			return Ok(IdentifiedDisc::from_record(
				iso_path.to_path_buf(),
				gid,
				&identity,
			));
		}
	}
	Err("Disc was added but its identity record could not be loaded".to_owned())
}

/// Runs the 100% Native Rust PS2 Static Recompiler (`reforgeon-ps2`) in a background thread and
/// writes the standalone Windows 11 executable directly into `output_dir`.
#[must_use]
pub fn start_background_forge(
	disc: IdentifiedDisc,
	output_dir: PathBuf,
	crates_root: PathBuf,
	data_dir: PathBuf,
) -> ActiveForgeJob {
	let initial = ForgeJobSnapshot {
		title: disc.title.clone(),
		game_id: disc.game_id.as_str().to_owned(),
		iso_path: disc.path.clone(),
		output_dir: output_dir.clone(),
		exe_path: None,
		current_stage: 0,
		stages: [
			StageProgress::Running,
			StageProgress::Pending,
			StageProgress::Pending,
			StageProgress::Pending,
			StageProgress::Pending,
			StageProgress::Pending,
		],
		stage_durations: [None; 6],
		stage_detail: "Mounting ISO 9660 read-only via reforgeon-disc...".to_owned(),
		logs: vec![format!(
			"[reforgeon-ps2] starting 100% Native Rust PS2 recompilation for {} ({})",
			disc.title, disc.game_id
		)],
		started_at: Instant::now(),
		finished_elapsed: None,
		state: ForgeJobState::Running,
		error: None,
	};

	let snapshot = Arc::new(Mutex::new(initial));
	let cancel_flag = Arc::new(AtomicBool::new(false));
	let handle = ActiveForgeJob {
		snapshot: Arc::clone(&snapshot),
		cancel_flag: Arc::clone(&cancel_flag),
	};

	thread::spawn(move || {
		run_background_forge_worker(
			&disc,
			&output_dir,
			&crates_root,
			&data_dir,
			&snapshot,
			&cancel_flag,
		);
	});

	handle
}

fn run_background_forge_worker(
	disc: &IdentifiedDisc,
	output_dir: &Path,
	crates_root: &Path,
	data_dir: &Path,
	snapshot: &Arc<Mutex<ForgeJobSnapshot>>,
	cancel_flag: &Arc<AtomicBool>,
) {
	let cfg = NativeRecompConfig {
		iso_path: disc.path.clone(),
		output_dir: output_dir.to_path_buf(),
		game_title: disc.title.clone(),
		runtime_crate_dir: crates_root.join("reforgeon-ps2"),
		input_crate_dir: crates_root.join("reforgeon-input"),
		compile_binary: true,
	};

	let stage_started = Arc::new(Mutex::new(Instant::now()));
	let snap_cb = Arc::clone(snapshot);
	let started_cb = Arc::clone(&stage_started);

	let res = recompile_iso_native(&cfg, |ev: RecompStageEvent| {
		advance_stage(&snap_cb, &started_cb, ev.stage_index, &ev.message);
		push_log(&snap_cb, ev.message);
	});

	if cancel_flag.load(Ordering::SeqCst) {
		if let Ok(mut g) = snapshot.lock() {
			g.state = ForgeJobState::Cancelled;
			g.finished_elapsed = Some(g.started_at.elapsed());
			"Recompilation cancelled by user.".clone_into(&mut g.stage_detail);
		}
		return;
	}

	match res {
		Ok(report) => {
			let slug = sanitize_slug(&disc.title);
			let exe_path = report.executable_path.clone().unwrap_or_else(|| {
				output_dir.join(format!("{}.exe", sanitize_exe_name(&disc.title)))
			});
			let saves_dir = output_dir.join("saves");
			let _ = fs::create_dir_all(&saves_dir);
			let cover_path = crate::covers::resolve_cover_path(data_dir, &report.game_id, None);
			let forged = ForgedGame {
				game_id: report.game_id.clone(),
				title: disc.title.clone(),
				region: disc.region.clone(),
				boot_file: report.boot_file.clone(),
				iso_path: disc.path.clone(),
				output_dir: output_dir.to_path_buf(),
				exe_path: exe_path.clone(),
				memcard_path: saves_dir.join(format!("{slug}.ps2")),
				size_bytes: disc.image_size_bytes,
				cover_path,
			};
			let mut lib = load_forged_library(data_dir);
			upsert_forged_game(data_dir, &mut lib, forged);

			if let Ok(mut g) = snapshot.lock() {
				if let Ok(st) = stage_started.lock() {
					g.stage_durations[5] = Some(st.elapsed());
				}
				g.stages = [StageProgress::Done; 6];
				g.current_stage = 5;
				g.exe_path = Some(exe_path.clone());
				g.state = ForgeJobState::Succeeded;
				g.finished_elapsed = Some(g.started_at.elapsed());
				g.stage_detail = format!(
					"Complete: {} functions lifted ({} units) -> {}",
					report.discovered_functions,
					report.emitted_rust_units,
					exe_path.display()
				);
				g.logs.push(format!(
					"[done] Decoded {}/{} R5900 instructions, lifted {} functions into {} Rust units.",
					report.decoded_instructions,
					report.total_instructions,
					report.discovered_functions,
					report.emitted_rust_units
				));
			}
		}
		Err(err) => {
			mark_failed(snapshot, &err.to_string());
		}
	}
}

/// Launches a forged native Windows 11 game executable with the configured 60 FPS / aspect / HUD flags.
///
/// # Errors
/// Returns an error message when the executable is missing or process spawn fails.
pub fn launch_forged_game(game: &ForgedGame, config: &LauncherConfig) -> Result<(), String> {
	if !game.exe_path.is_file() {
		return Err(format!("Executable not found: {}", game.exe_path.display()));
	}
	let mut cmd = Command::new(&game.exe_path);
	cmd.current_dir(&game.output_dir)
		.arg("--disc")
		.arg(&game.iso_path)
		.arg("--game-dir")
		.arg(&game.output_dir)
		.arg("--memcard")
		.arg(&game.memcard_path)
		.arg("--window")
		.arg("--aspect")
		.arg(config.aspect.cli_word())
		.arg("--fps")
		.arg(config.fps_target.to_string())
		.env("PS2_SCALE", config.scale.to_string())
		.env("PS2_GPU_BACKEND", &config.backend)
		.env("PS2_WINDOW_TITLE", &game.title);

	let issues_dir = resolve_issues_dir(None);
	cmd.env("REFORGEON_ISSUES_DIR", &issues_dir);
	if config.fullscreen {
		cmd.arg("--fullscreen");
	}
	if config.show_fps {
		cmd.arg("--show-fps");
	}
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		cmd.creation_flags(CREATE_NO_WINDOW);
	}

	let mut child = cmd
		.spawn()
		.map_err(|e| format!("Could not launch {}: {e}", game.exe_path.display()))?;

	// Monitor the spawned native game process in the background so native crashes or non-zero
	// exit codes are automatically persisted to `development/runtime-issues/` for triage.
	let game_title = game.title.clone();
	thread::spawn(move || {
		if let Ok(status) = child.wait()
			&& !status.success()
		{
			let code = status.code();
			let detail = code.map_or_else(
				|| "Game process terminated by signal or OS fault".to_owned(),
				|c| format!("Game exited abnormally with code {c} (0x{c:08X})"),
			);
			let mut issue = RuntimeIssue::new(
				IssueSeverity::Critical,
				IssueCategory::ExitNonZero,
				game_title,
				"Native game process crashed or exited with error",
				detail,
			);
			issue.exit_code = code;
			let _ = IssueRecorder::new(issues_dir.clone()).record(&issue);
		}
		// If gameplay left any open runtime issues (crashes or perf drops) and the user is online,
		// upload deduplicated metadata-only GitHub Issues for agent triage.
		sync_github_issues_background(&issues_dir);
	});
	Ok(())
}

/// Runs `tools/telemetry/sync_github_issues.py --sync` silently (no console window) when open
/// local runtime issues exist, so online sessions automatically file deduplicated GitHub Issues.
fn sync_github_issues_background(issues_dir: &Path) {
	let issues_file = issues_dir.join("issues.jsonl");
	if !issues_file.is_file() {
		return;
	}
	let Some(script) = find_workspace_crates_root()
		.and_then(|crates| crates.parent().map(Path::to_path_buf))
		.map(|root| {
			root.join("tools")
				.join("telemetry")
				.join("sync_github_issues.py")
		})
		.filter(|p| p.is_file())
	else {
		return;
	};
	let mut cmd = Command::new("python");
	cmd.arg("-I")
		.arg(script)
		.arg("--sync")
		.arg("--issues-file")
		.arg(issues_file);
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		cmd.creation_flags(CREATE_NO_WINDOW);
	}
	// Best-effort offline-safe telemetry sync; local issues remain queued if offline.
	let _ = cmd.output();
}

/// Opens a directory in the OS file manager (Windows Explorer).
pub fn open_folder_in_explorer(dir: &Path) {
	let program = if cfg!(windows) {
		"explorer.exe"
	} else if cfg!(target_os = "macos") {
		"open"
	} else {
		"xdg-open"
	};
	let mut cmd = Command::new(program);
	cmd.arg(dir);
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		cmd.creation_flags(CREATE_NO_WINDOW);
	}
	// Best-effort desktop shell launch; failure is non-fatal.
	let _ = cmd.spawn();
}

/// Ensures the per-game saves folder exists and opens it directly in the OS file manager so the
/// player can copy, cut, back up, or inspect save files.
#[must_use]
pub fn open_saves_folder(game: &ForgedGame) -> PathBuf {
	let saves_dir = game.saves_dir();
	let _ = fs::create_dir_all(&saves_dir);
	open_folder_in_explorer(&saves_dir);
	saves_dir
}

fn advance_stage(
	snapshot: &Arc<Mutex<ForgeJobSnapshot>>,
	stage_started: &Arc<Mutex<Instant>>,
	next_stage: usize,
	detail: &str,
) {
	if let Ok(mut g) = snapshot.lock() {
		let prev = g.current_stage;
		if next_stage > prev && prev < 6 {
			if let Ok(mut st) = stage_started.lock() {
				g.stage_durations[prev] = Some(st.elapsed());
				*st = Instant::now();
			}
			for stage in g.stages.iter_mut().take(next_stage.min(6)) {
				*stage = StageProgress::Done;
			}
		}
		if next_stage < 6 {
			g.current_stage = next_stage;
			g.stages[next_stage] = StageProgress::Running;
		}
		detail.clone_into(&mut g.stage_detail);
	}
}

fn push_log(snapshot: &Arc<Mutex<ForgeJobSnapshot>>, line: String) {
	if let Ok(mut g) = snapshot.lock() {
		if g.logs.len() >= 120 {
			g.logs.remove(0);
		}
		g.logs.push(line);
	}
}

fn mark_failed(snapshot: &Arc<Mutex<ForgeJobSnapshot>>, msg: &str) {
	if let Ok(mut g) = snapshot.lock() {
		let cur = g.current_stage.min(5);
		g.stages[cur] = StageProgress::Failed;
		g.state = ForgeJobState::Failed;
		g.finished_elapsed = Some(g.started_at.elapsed());
		g.error = Some(msg.to_owned());
		msg.clone_into(&mut g.stage_detail);
		g.logs.push(format!("[error] {msg}"));
	}
}

/// Turns a filename stem into a safe lowercase slug.
#[must_use]
pub fn sanitize_slug(name: &str) -> String {
	let mut out = String::new();
	for c in name.chars() {
		if c.is_ascii_alphanumeric() {
			out.push(c.to_ascii_lowercase());
		} else if (c == '-' || c == '_' || c == ' ') && !out.ends_with('-') && !out.is_empty() {
			out.push('-');
		}
	}
	let trimmed = out.trim_matches('-').to_owned();
	if trimmed.is_empty() {
		"ps2-game".to_owned()
	} else {
		trimmed
	}
}

/// Turns a game title into a clean `PascalCase` Windows executable basename.
#[must_use]
pub fn sanitize_exe_name(title: &str) -> String {
	let mut out = String::new();
	let mut upper_next = true;
	for c in title.chars() {
		if c.is_ascii_alphanumeric() {
			if upper_next {
				out.push(c.to_ascii_uppercase());
				upper_next = false;
			} else {
				out.push(c);
			}
		} else {
			upper_next = true;
		}
	}
	if out.is_empty() {
		"ReforgeonGame".to_owned()
	} else {
		out
	}
}

fn humanize_title(stem: &str, game_id: &str) -> String {
	let cleaned = stem.replace(['_', '-'], " ").trim().to_owned();
	if cleaned.is_empty() {
		game_id.to_owned()
	} else {
		cleaned
	}
}

/// Formats byte counts cleanly as MiB or GiB.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
	const MIB: f64 = 1_048_576.0;
	const GIB: f64 = 1_073_741_824.0;
	#[allow(clippy::cast_precision_loss, reason = "display-only file size")]
	let b = bytes as f64;
	if b >= GIB {
		format!("{:.2} GB", b / GIB)
	} else {
		format!("{:.1} MB", b / MIB)
	}
}

/// Formats a duration as `MM:SS`.
#[must_use]
pub fn format_elapsed(d: Duration) -> String {
	let secs = d.as_secs();
	format!("{:02}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn slug_and_exe_names_are_sanitized() {
		assert_eq!(sanitize_slug("Game Title 01"), "game-title-01");
		assert_eq!(sanitize_exe_name("Game Title 01"), "GameTitle01");
	}

	#[test]
	fn forged_game_saves_dir_and_stats_count_files() {
		let root =
			std::env::temp_dir().join(format!("reforgeon_saves_test_{}", std::process::id()));
		let _ = fs::remove_dir_all(&root);
		let saves = root.join("saves");
		assert!(fs::create_dir_all(&saves).is_ok());
		let memcard = saves.join("test-game.ps2");
		assert!(fs::write(&memcard, [0u8; 4096]).is_ok());
		assert!(fs::write(saves.join("slot2.ps2"), [1u8; 1024]).is_ok());

		let game = ForgedGame {
			game_id: "SLUS-00001".to_owned(),
			title: "Test Game".to_owned(),
			region: "NTSC-U".to_owned(),
			boot_file: "SLUS_000.01".to_owned(),
			iso_path: root.join("test.iso"),
			output_dir: root.clone(),
			exe_path: root.join("TestGame.exe"),
			memcard_path: memcard,
			size_bytes: 1_000_000,
			cover_path: None,
		};

		assert_eq!(game.saves_dir(), saves);
		assert_eq!(game.save_stats(), (2, 5120));
		let _ = fs::remove_dir_all(&root);
	}
}
