//! Runtime error, crash, and performance issue capture for native recompiled games.
//!
//! Writes structured JSON Lines (`issues.jsonl`) and a triage summary (`LATEST_ISSUES.md`) to
//! `development/runtime-issues/` (local-only, git-ignored) or the directory named by
//! `REFORGEON_ISSUES_DIR`, so coding agents can inspect and fix real crashes and performance
//! regressions at session start and during development.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Category of a captured runtime problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueCategory {
	Crash,
	Panic,
	LoadError,
	PerfDrop,
	FrameSpike,
	ExitNonZero,
}

impl IssueCategory {
	/// Short display label used in triage reports.
	#[must_use]
	pub const fn label(self) -> &'static str {
		match self {
			Self::Crash => "CRASH",
			Self::Panic => "PANIC",
			Self::LoadError => "LOAD_ERROR",
			Self::PerfDrop => "PERF_DROP",
			Self::FrameSpike => "FRAME_SPIKE",
			Self::ExitNonZero => "EXIT_NONZERO",
		}
	}
}

/// Triage priority of a captured runtime issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum IssueSeverity {
	Critical,
	High,
	Medium,
}

impl IssueSeverity {
	/// Short severity token used in `LATEST_ISSUES.md`.
	#[must_use]
	pub const fn label(self) -> &'static str {
		match self {
			Self::Critical => "CRITICAL",
			Self::High => "HIGH",
			Self::Medium => "MEDIUM",
		}
	}
}

/// Structured runtime issue record appended to `issues.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeIssue {
	pub timestamp_unix_secs: u64,
	pub severity: IssueSeverity,
	pub category: IssueCategory,
	pub game_title: String,
	pub summary: String,
	pub details: String,
	pub fps: Option<f32>,
	pub frame_ms: Option<f32>,
	pub pc: Option<u32>,
	pub steps: Option<u64>,
	pub exit_code: Option<i32>,
	pub status: String,
	#[serde(default)]
	pub os: Option<String>,
	#[serde(default)]
	pub arch: Option<String>,
	#[serde(default)]
	pub fingerprint: Option<String>,
	#[serde(default)]
	pub github_issue_number: Option<u64>,
	#[serde(default)]
	pub github_issue_url: Option<String>,
}

impl RuntimeIssue {
	/// Creates a new open issue stamped with the current UTC epoch seconds.
	#[must_use]
	pub fn new(
		severity: IssueSeverity,
		category: IssueCategory,
		game_title: impl Into<String>,
		summary: impl Into<String>,
		details: impl Into<String>,
	) -> Self {
		let timestamp_unix_secs = SystemTime::now()
			.duration_since(UNIX_EPOCH)
			.map_or(0, |d| d.as_secs());
		Self {
			timestamp_unix_secs,
			severity,
			category,
			game_title: game_title.into(),
			summary: summary.into(),
			details: details.into(),
			fps: None,
			frame_ms: None,
			pc: None,
			steps: None,
			exit_code: None,
			status: "open".to_owned(),
			os: Some(std::env::consts::OS.to_owned()),
			arch: Some(std::env::consts::ARCH.to_owned()),
			fingerprint: None,
			github_issue_number: None,
			github_issue_url: None,
		}
	}
}

/// Resolves the local runtime issues directory (preferring `REFORGEON_ISSUES_DIR`, then the local
/// workspace `development/runtime-issues/`, then `<exe_dir>/runtime-issues/`).
#[must_use]
pub fn resolve_issues_dir(fallback_root: Option<&Path>) -> PathBuf {
	if let Ok(env_dir) = std::env::var("REFORGEON_ISSUES_DIR") {
		let trimmed = env_dir.trim();
		if !trimmed.is_empty() {
			return PathBuf::from(trimmed);
		}
	}
	if let Some(root) = fallback_root {
		return root.join("development").join("runtime-issues");
	}
	if let Ok(cwd) = std::env::current_dir()
		&& cwd.join("Cargo.toml").is_file()
	{
		return cwd.join("development").join("runtime-issues");
	}
	if let Ok(exe) = std::env::current_exe()
		&& let Some(parent) = exe.parent()
	{
		return parent.join("runtime-issues");
	}
	PathBuf::from("runtime-issues")
}

/// Append-only recorder for runtime errors, crashes, and performance regressions.
#[derive(Debug, Clone)]
pub struct IssueRecorder {
	dir: PathBuf,
}

impl IssueRecorder {
	/// Creates a recorder rooted at `dir`.
	#[must_use]
	pub fn new(dir: PathBuf) -> Self {
		Self { dir }
	}

	/// Returns the directory holding `issues.jsonl` and `LATEST_ISSUES.md`.
	#[must_use]
	pub fn dir(&self) -> &Path {
		&self.dir
	}

	/// Appends `issue` to `issues.jsonl` and refreshes `LATEST_ISSUES.md`.
	///
	/// # Errors
	/// Returns an I/O error if the directory or log files cannot be written.
	pub fn record(&self, issue: &RuntimeIssue) -> std::io::Result<()> {
		fs::create_dir_all(&self.dir)?;
		let jsonl_path = self.dir.join("issues.jsonl");
		let line = serde_json::to_string(issue).map_err(std::io::Error::other)?;
		let mut file = OpenOptions::new()
			.create(true)
			.append(true)
			.open(&jsonl_path)?;
		writeln!(file, "{line}")?;
		file.flush()?;
		self.rewrite_summary()
	}

	/// Reads all valid [`RuntimeIssue`] entries from `issues.jsonl`.
	#[must_use]
	pub fn load_all(&self) -> Vec<RuntimeIssue> {
		let jsonl_path = self.dir.join("issues.jsonl");
		let Ok(raw) = fs::read_to_string(&jsonl_path) else {
			return Vec::new();
		};
		raw.lines()
			.filter_map(|line| serde_json::from_str::<RuntimeIssue>(line).ok())
			.collect()
	}

	/// Rewrites `LATEST_ISSUES.md` with open issues sorted by severity (Critical first).
	///
	/// # Errors
	/// Returns an I/O error if `LATEST_ISSUES.md` cannot be written.
	pub fn rewrite_summary(&self) -> std::io::Result<()> {
		let all = self.load_all();
		let mut open: Vec<&RuntimeIssue> = all.iter().filter(|i| i.status == "open").collect();
		open.sort_by(|a, b| {
			a.severity
				.cmp(&b.severity)
				.then_with(|| b.timestamp_unix_secs.cmp(&a.timestamp_unix_secs))
		});

		let mut md = String::new();
		let _ = writeln!(md, "# Runtime Issues Triage (Local Only)\n");
		let _ = writeln!(
			md,
			"Open issues: **{}** (total recorded: {})\n",
			open.len(),
			all.len()
		);
		if open.is_empty() {
			let _ = writeln!(md, "No open runtime crashes or performance issues.");
		} else {
			let _ = writeln!(
				md,
				"| Severity | Category | Game | Summary | Metrics | Details |"
			);
			let _ = writeln!(md, "| --- | --- | --- | --- | --- | --- |");
			for item in open.iter().take(50) {
				let metrics = format_metrics(item);
				let _ = writeln!(
					md,
					"| {} | {} | {} | {} | {} | {} |",
					item.severity.label(),
					item.category.label(),
					sanitize_cell(&item.game_title),
					sanitize_cell(&item.summary),
					sanitize_cell(&metrics),
					sanitize_cell(&item.details),
				);
			}
		}
		fs::write(self.dir.join("LATEST_ISSUES.md"), md)
	}
}

/// Installs a global panic hook that records any Rust panic to `recorder` before terminating.
pub fn install_panic_hook(recorder: IssueRecorder, game_title: String) {
	let prev = std::panic::take_hook();
	std::panic::set_hook(Box::new(move |info| {
		let loc = info.location().map_or_else(
			|| "unknown location".to_owned(),
			|l| format!("{}:{}:{}", l.file(), l.line(), l.column()),
		);
		let payload = info
			.payload()
			.downcast_ref::<&str>()
			.copied()
			.or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
			.unwrap_or("non-string panic payload");
		let issue = RuntimeIssue::new(
			IssueSeverity::Critical,
			IssueCategory::Panic,
			&game_title,
			format!("Unhandled panic at {loc}"),
			payload,
		);
		let _ = recorder.record(&issue);
		prev(info);
	}));
}

/// Rate-limited frame-time and FPS monitor that emits [`IssueCategory::FrameSpike`] and
/// [`IssueCategory::PerfDrop`] records when gameplay drops below target performance.
#[derive(Debug)]
pub struct PerfMonitor {
	target_fps: u32,
	low_fps_streak: u32,
	spike_streak: u32,
	last_reported_at: Option<Instant>,
	cooldown: Duration,
}

impl PerfMonitor {
	/// Creates a monitor for `target_fps` with a default 10-second report cooldown.
	#[must_use]
	pub fn new(target_fps: u32) -> Self {
		Self {
			target_fps,
			low_fps_streak: 0,
			spike_streak: 0,
			last_reported_at: None,
			cooldown: Duration::from_secs(10),
		}
	}

	/// Resets any accumulated low-FPS or spike streak (called when the OS pauses or throttles an
	/// unfocused/minimized window so background DWM throttling never leaks into active telemetry).
	pub fn reset_streak(&mut self) {
		self.low_fps_streak = 0;
		self.spike_streak = 0;
	}

	/// Evaluates one frame sample and returns a [`RuntimeIssue`] if a spike or sustained drop
	/// crossed the threshold outside the cooldown window.
	#[must_use]
	pub fn observe_frame(
		&mut self,
		game_title: &str,
		measured_fps: f32,
		frame_ms: f32,
		pc: u32,
		steps: u64,
	) -> Option<RuntimeIssue> {
		// Multi-second gaps (> 2000 ms) indicate an OS suspend, minimized window, or modal
		// titlebar drag where DWM halted present callbacks rather than a real GPU hitch.
		const OS_PAUSE_THRESHOLD_MS: f32 = 2_000.0;
		if frame_ms > OS_PAUSE_THRESHOLD_MS {
			self.low_fps_streak = 0;
			self.spike_streak = 0;
			return None;
		}

		let now = Instant::now();
		if let Some(prev) = self.last_reported_at
			&& now.duration_since(prev) < self.cooldown
		{
			return None;
		}

		// Require either a severe single-frame stall (> 150 ms) or 2 consecutive hitches (> 60 ms)
		// so a single transient Windows DWM / texture-upload frame at healthy FPS is not noisy.
		if frame_ms > 60.0 {
			self.spike_streak = self.spike_streak.saturating_add(1);
			if frame_ms > 150.0 || self.spike_streak >= 2 {
				self.spike_streak = 0;
				self.last_reported_at = Some(now);
				let mut issue = RuntimeIssue::new(
					IssueSeverity::High,
					IssueCategory::FrameSpike,
					game_title,
					format!("Frame time spike ({frame_ms:.1} ms)"),
					format!("Frame exceeded budget at {measured_fps:.1} FPS"),
				);
				issue.fps = Some(measured_fps);
				issue.frame_ms = Some(frame_ms);
				issue.pc = Some(pc);
				issue.steps = Some(steps);
				return Some(issue);
			}
		} else {
			self.spike_streak = 0;
		}

		// Sustained FPS drop (< 80% of target for 15 consecutive frames)
		#[expect(
			clippy::cast_precision_loss,
			reason = "target FPS is a small display refresh value <= 240"
		)]
		let threshold = (self.target_fps as f32) * 0.80;
		if self.target_fps > 0 && measured_fps < threshold {
			self.low_fps_streak = self.low_fps_streak.saturating_add(1);
			if self.low_fps_streak >= 15 {
				self.low_fps_streak = 0;
				self.last_reported_at = Some(now);
				let mut issue = RuntimeIssue::new(
					IssueSeverity::High,
					IssueCategory::PerfDrop,
					game_title,
					format!(
						"Sustained FPS drop ({measured_fps:.1} FPS < {} FPS target)",
						self.target_fps
					),
					format!("15 consecutive frames stayed below {threshold:.0} FPS"),
				);
				issue.fps = Some(measured_fps);
				issue.frame_ms = Some(frame_ms);
				issue.pc = Some(pc);
				issue.steps = Some(steps);
				return Some(issue);
			}
		} else {
			self.low_fps_streak = 0;
		}
		None
	}
}

fn format_metrics(item: &RuntimeIssue) -> String {
	let mut parts = Vec::new();
	if let Some(fps) = item.fps {
		parts.push(format!("{fps:.1} FPS"));
	}
	if let Some(ms) = item.frame_ms {
		parts.push(format!("{ms:.1} ms"));
	}
	if let Some(pc) = item.pc {
		parts.push(format!("PC=0x{pc:08X}"));
	}
	if let Some(code) = item.exit_code {
		parts.push(format!("exit={code}"));
	}
	if parts.is_empty() {
		"-".to_owned()
	} else {
		parts.join(", ")
	}
}

fn sanitize_cell(text: &str) -> String {
	text.replace(['\r', '\n', '|'], " ")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn recorder_persists_jsonl_and_markdown_summary() {
		let dir =
			std::env::temp_dir().join(format!("reforgeon-telemetry-test-{}", std::process::id()));
		let _ = fs::remove_dir_all(&dir);
		let rec = IssueRecorder::new(dir.clone());
		let mut issue = RuntimeIssue::new(
			IssueSeverity::Critical,
			IssueCategory::Crash,
			"TestGame",
			"Process exited with error",
			"Simulated access violation",
		);
		issue.exit_code = Some(-1_073_741_819);
		assert!(rec.record(&issue).is_ok());

		let loaded = rec.load_all();
		assert_eq!(loaded.len(), 1);
		assert_eq!(loaded[0].category, IssueCategory::Crash);
		let md = fs::read_to_string(dir.join("LATEST_ISSUES.md")).unwrap_or_default();
		assert!(md.contains("CRITICAL"));
		assert!(md.contains("TestGame"));
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn perf_monitor_flags_frame_spike_and_respects_cooldown() {
		let mut mon = PerfMonitor::new(60);
		// Single transient 85 ms DWM hitch is ignored
		assert!(
			mon.observe_frame("TestGame", 65.0, 85.0, 0x0010_0008, 512)
				.is_none()
		);
		// Second consecutive > 60 ms hitch emits FrameSpike
		let spike = mon.observe_frame("TestGame", 25.0, 85.0, 0x0010_0008, 1024);
		assert!(spike.is_some());
		// Immediate follow-up is suppressed by cooldown
		let suppressed = mon.observe_frame("TestGame", 25.0, 200.0, 0x0010_0008, 2048);
		assert!(suppressed.is_none());
	}

	#[test]
	fn perf_monitor_ignores_os_suspend_resume_delta_and_resets_streak() {
		let mut mon = PerfMonitor::new(60);
		// Build a partial low-FPS streak (14 frames < 15 threshold)
		for _ in 0..14 {
			assert!(
				mon.observe_frame("TestGame", 31.0, 32.0, 0x0010_0008, 100)
					.is_none()
			);
		}
		// Multi-second OS pause/minimize resume must not emit a false FrameSpike and clears streak
		assert!(
			mon.observe_frame("TestGame", 63.9, 199_805.7, 0x0039_F750, 6_141_440)
				.is_none()
		);
		// One low frame right after resume should not immediately trip the 15-frame counter
		assert!(
			mon.observe_frame("TestGame", 31.0, 32.0, 0x0010_0008, 200)
				.is_none()
		);
		mon.reset_streak();
		for _ in 0..14 {
			assert!(
				mon.observe_frame("TestGame", 31.0, 32.0, 0x0010_0008, 300)
					.is_none()
			);
		}
		// 15th consecutive focused low-FPS frame triggers a genuine PerfDrop
		let drop = mon.observe_frame("TestGame", 31.0, 32.0, 0x0010_0008, 400);
		assert!(matches!(
			drop.map(|i| i.category),
			Some(IssueCategory::PerfDrop)
		));
	}
}
