//! The report builder: copies allow-listed fields only.
//!
//! Nothing is taken by serialising a stored record whole. Every value that enters the report
//! is a number, a fixed phrase of this crate, an enumerated name, a timestamp, an engine
//! reference, or text that a validator accepted. There is no field for an image hash, a path,
//! a user or machine name, a log line, a module name or a file name from the disc.

use super::cumulative::{LevelEvaluation, ReportInput, evaluate_levels};
use super::levels::plain_word;
use super::types::{
	AnalysisSummary, BuildSummary, CompatReport, DiscInfo, Environment, KnownIssue,
	REPORT_SCHEMA_VERSION, RunSummary,
};
use crate::build::{BuildManifest, ManifestEngine};
use crate::build_id::BuildId;
use crate::error::{CoreError, ErrorCode};
use reforgeon_disc::GameId;

/// Most run summaries copied into a report (the latest ones).
pub const MAX_RUN_SUMMARIES: usize = 20;

/// What the caller supplies besides the stored inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportMeta {
	/// RFC 3339 UTC.
	pub generated_at: String,
	pub tool_version: String,
	pub environment: Environment,
}

/// An RFC 3339 UTC time as the tool writes it; anything else is not copied.
fn stamp(text: &str) -> String {
	let ok = text.len() <= 32
		&& text.len() >= 20
		&& text
			.bytes()
			.all(|b| b.is_ascii_digit() || matches!(b, b'-' | b':' | b'T' | b'Z' | b'.'));
	if ok {
		text.to_owned()
	} else {
		"unknown".to_owned()
	}
}

fn lower_hex(text: &str, len: usize) -> String {
	let ok = text.len() == len
		&& text
			.bytes()
			.all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
	if ok {
		text.to_owned()
	} else {
		"unknown".to_owned()
	}
}

fn closed(text: &str, allowed: &[&str]) -> String {
	if allowed.contains(&text) {
		text.to_owned()
	} else {
		"unknown".to_owned()
	}
}

/// A program version such as `0.8.0`.
fn short_version(text: &str) -> String {
	disc_version(text).unwrap_or_else(|| "unknown".to_owned())
}

/// A disc version such as `1.00`: short, letters, digits, dot, dash.
fn disc_version(text: &str) -> Option<String> {
	let ok = !text.is_empty()
		&& text.len() <= 16
		&& text
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
	ok.then(|| text.to_owned())
}

fn next_step(level: u8) -> &'static str {
	match level {
		1 => "Import the disc again so that identity.json is written.",
		2 => "Run analyze for the current image.",
		3 => "Build the game; an emulator fallback does not count.",
		4 => "Run the game and record frame statistics that show a non-black frame.",
		5 => "Record menu navigation from an input recording or a tester record.",
		6 => "Record interactive gameplay from an input recording or a tester record.",
		7 => "Record a session of at least 1800 seconds with frame times.",
		8 => "Record the completion of the main storyline.",
		_ => "Record that every documented per-game criterion is met.",
	}
}

fn known_issues(build: &BuildManifest) -> Vec<KnownIssue> {
	if build.fallback_kind == "emulator" {
		return vec![KnownIssue {
			id: "fallback-emulator".into(),
			summary: "The build fell back to an emulator, which is not a successful static recompilation."
				.into(),
			subsystem: "engine".into(),
			severity: "major".into(),
		}];
	}
	Vec::new()
}

fn build_summary(build: &BuildManifest) -> BuildSummary {
	let total = u32::try_from(build.stages.len()).unwrap_or(u32::MAX);
	let ok = build.stages.iter().filter(|s| s.status == "ok").count();
	BuildSummary {
		outcome: plain_word(&build.outcome),
		stages_ok: u32::try_from(ok).unwrap_or(u32::MAX),
		stages_total: total,
		duration_ms: build.duration_ms,
		finished_at: stamp(&build.finished_at),
	}
}

/// Builds the report of `input`.
///
/// # Errors
/// `RF-LIB-004` when `input` has no build; `RF-LIB-003` when it has no identity.
pub fn build_report(input: &ReportInput, meta: &ReportMeta) -> Result<CompatReport, CoreError> {
	let build = input
		.build
		.as_ref()
		.ok_or_else(|| CoreError::library(ErrorCode::LIB_NO_BUILD, "no build to report on"))?;
	let identity = input.identity.as_ref().ok_or_else(|| {
		CoreError::library(ErrorCode::LIB_STORED_FILE, "identity.json is missing")
	})?;
	let game = GameId::new(&identity.game_id).map_err(|_| {
		CoreError::library(
			ErrorCode::LIB_STORED_FILE,
			"identity.json holds no valid serial",
		)
	})?;
	let build_id = BuildId::parse(&build.build_id).map_err(|_| {
		CoreError::library(
			ErrorCode::LIB_STORED_FILE,
			"the build manifest holds no valid build id",
		)
	})?;
	let LevelEvaluation {
		highest,
		first_failing,
		mut levels,
		frame_time,
		..
	} = evaluate_levels(input);
	for record in &mut levels {
		record.confirmed_at = stamp(&record.confirmed_at);
	}

	let next_steps = first_failing
		.as_ref()
		.map_or_default(|f| vec![next_step(f.level.number()).to_owned()]);
	let skip = input.runs.len().saturating_sub(MAX_RUN_SUMMARIES);
	let run_summaries: Vec<RunSummary> = input
		.runs
		.iter()
		.skip(skip)
		.map(|r| RunSummary {
			started_at: stamp(&r.started_at),
			..r.clone()
		})
		.collect();
	// A count that cannot be trusted is not shown, not even as zero (BUG-021).
	let analysis_summary: Option<AnalysisSummary> = input
		.analysis
		.as_ref()
		.filter(|a| a.count_problem.is_none())
		.map(|a| a.summary.clone());

	Ok(CompatReport {
		schema_version: REPORT_SCHEMA_VERSION,
		game_id: game.as_str().to_owned(),
		generated_at: stamp(&meta.generated_at),
		tool_version: meta.tool_version.clone(),
		disc: DiscInfo {
			region: closed(
				&identity.region,
				&["NTSC-U", "PAL", "NTSC-J", "NTSC-K", "unknown"],
			),
			disc_version: identity.disc_version.as_deref().and_then(disc_version),
			media: closed(&identity.media, &["cd", "dvd"]),
		},
		build_id: build_id.as_str().to_owned(),
		engine: ManifestEngine {
			kind: plain_word(&build.engine.kind),
			version: short_version(&build.engine.version),
			player_sha256: lower_hex(&build.engine.player_sha256, 64),
		},
		level: highest,
		levels,
		fallback_fraction: None,
		fallback_kind: plain_word(&build.fallback_kind),
		environment: meta.environment.clone(),
		frame_time,
		known_issues: known_issues(build),
		next_steps,
		first_failing,
		analysis_summary,
		build_summary: Some(build_summary(build)),
		run_summaries,
	})
}

/// The report as indented JSON with a trailing newline.
///
/// # Errors
/// `RF-IO-005` when the report cannot be serialised (it cannot, for these types).
pub fn render_json(report: &CompatReport) -> Result<String, CoreError> {
	let mut text = serde_json::to_string_pretty(report).map_err(|_| {
		CoreError::storage(ErrorCode::IO_ATOMIC_WRITE, "report could not be serialised")
	})?;
	text.push('\n');
	Ok(text)
}
