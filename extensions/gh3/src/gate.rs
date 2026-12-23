//! The gate of `FR-GH-002` and `FR-GH-003` (EPIC-020 D-4).
//!
//! The extension is offered only for a supported game whose latest build has a report that
//! records level C6 or higher. The level is read from the report of the library's latest
//! build, never from "the newest file in the folder". There is no override.

use std::fs::{self, File};
use std::io::Read;

use reforgeon_core::{BuildId, CompatLevel, DataDirLayout, GameId, HasErrorCode, LibraryStore};
use serde::Deserialize;

use crate::error::{GhCode, GhError};

/// The games this extension supports.
pub const SUPPORTED_GAMES: &[&str] = &["SLUS-21672"];

/// Lowest level number at which the extension is offered.
pub const REQUIRED_LEVEL: u8 = 6;

/// Largest report the gate reads.
pub const MAX_REPORT_BYTES: u64 = 1024 * 1024;

/// The result of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
	/// The game is not on the supported list (`RF-GH-001`).
	Unsupported,
	/// The level is below the required one, or unknown (`RF-GH-002`).
	Blocked { level: Option<CompatLevel> },
	/// The extension is offered.
	Offered,
}

/// Pure gate decision for a game and a known level.
#[must_use]
pub fn gate(game: &GameId, level: Option<CompatLevel>) -> Gate {
	if !SUPPORTED_GAMES.contains(&game.as_str()) {
		return Gate::Unsupported;
	}
	match level {
		Some(l) if l.number() >= REQUIRED_LEVEL => Gate::Offered,
		other => Gate::Blocked { level: other },
	}
}

/// Why the level of the latest build could not be read. Each variant is its own fixed reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelUnavailable {
	LibraryUnreadable,
	NoLibraryEntry,
	NoLatestBuild,
	BadBuildId,
	UnsafeReportPath,
	NoReport,
	ReportIsLink,
	ReportNotRegular,
	ReportTooLarge,
	ReportUnreadable,
	ReportMalformed,
	ReportMismatch,
}

impl LevelUnavailable {
	/// Fixed reason text.
	#[must_use]
	pub fn reason(self) -> &'static str {
		match self {
			Self::LibraryUnreadable => "the game library could not be read",
			Self::NoLibraryEntry => "the game is not in the library",
			Self::NoLatestBuild => "the game has no successful build",
			Self::BadBuildId => "the latest build id is not valid",
			Self::UnsafeReportPath => "the report path is not inside the data directory",
			Self::NoReport => "the latest build has no report",
			Self::ReportIsLink => "the report is a link",
			Self::ReportNotRegular => "the report is not a regular file",
			Self::ReportTooLarge => "the report is larger than the allowed size",
			Self::ReportUnreadable => "the report could not be read",
			Self::ReportMalformed => "the report is malformed",
			Self::ReportMismatch => "the report does not belong to the latest build",
		}
	}
}

/// The subset of a report the gate needs; unknown keys are ignored.
#[derive(Deserialize)]
struct ReportHead {
	game_id: String,
	build_id: String,
	level: String,
}

fn is_reparse_point(meta: &fs::Metadata) -> bool {
	#[cfg(windows)]
	{
		use std::os::windows::fs::MetadataExt;
		const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
		meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
	}
	#[cfg(not(windows))]
	{
		let _ = meta;
		false
	}
}

/// The level recorded by the report of the game's latest build.
///
/// # Errors
/// A [`LevelUnavailable`] naming the first thing that could not be read.
pub fn latest_level(
	layout: &DataDirLayout,
	game: &GameId,
) -> Result<CompatLevel, LevelUnavailable> {
	let store = LibraryStore::open(layout).map_err(|_| LevelUnavailable::LibraryUnreadable)?;
	let entry = store.get(game).map_err(|e| {
		if e.code() == Some("RF-LIB-001") {
			LevelUnavailable::NoLibraryEntry
		} else {
			LevelUnavailable::LibraryUnreadable
		}
	})?;
	let raw_id = entry
		.latest_build_id
		.ok_or(LevelUnavailable::NoLatestBuild)?;
	let build = BuildId::parse(&raw_id).map_err(|_| LevelUnavailable::BadBuildId)?;

	// The directory is confined, and the file name comes from a parsed `BuildId`, so it is one
	// plain component. `confine` also refuses a link in the last component, which would hide the
	// more precise `ReportIsLink` below; the file is never opened before that check.
	let path = layout
		.confine(&layout.reports_dir(game))
		.map_err(|_| LevelUnavailable::UnsafeReportPath)?
		.join(format!("{}.json", build.as_str()));
	let meta = match fs::symlink_metadata(&path) {
		Ok(m) => m,
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
			return Err(LevelUnavailable::NoReport);
		}
		Err(_) => return Err(LevelUnavailable::ReportUnreadable),
	};
	if meta.file_type().is_symlink() || is_reparse_point(&meta) {
		return Err(LevelUnavailable::ReportIsLink);
	}
	if !meta.is_file() {
		return Err(LevelUnavailable::ReportNotRegular);
	}
	if meta.len() > MAX_REPORT_BYTES {
		return Err(LevelUnavailable::ReportTooLarge);
	}

	let file = File::open(&path).map_err(|_| LevelUnavailable::ReportUnreadable)?;
	let opened = file
		.metadata()
		.map_err(|_| LevelUnavailable::ReportUnreadable)?;
	if !opened.is_file() {
		return Err(LevelUnavailable::ReportNotRegular);
	}
	let mut bytes = Vec::new();
	file.take(MAX_REPORT_BYTES + 1)
		.read_to_end(&mut bytes)
		.map_err(|_| LevelUnavailable::ReportUnreadable)?;
	if bytes.len() as u64 > MAX_REPORT_BYTES {
		return Err(LevelUnavailable::ReportTooLarge);
	}
	let head: ReportHead =
		serde_json::from_slice(&bytes).map_err(|_| LevelUnavailable::ReportMalformed)?;
	if head.game_id != game.as_str() || head.build_id != build.as_str() {
		return Err(LevelUnavailable::ReportMismatch);
	}
	head.level
		.parse::<CompatLevel>()
		.map_err(|_| LevelUnavailable::ReportMalformed)
}

/// The gate with the reason it gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateReport {
	pub gate: Gate,
	/// Set when the level could not be read.
	pub unavailable: Option<LevelUnavailable>,
}

/// Evaluates the gate for a game against the data directory.
///
/// An unsupported game is decided without reading the library or any report.
#[must_use]
pub fn check(layout: &DataDirLayout, game: &GameId) -> GateReport {
	if !SUPPORTED_GAMES.contains(&game.as_str()) {
		return GateReport {
			gate: Gate::Unsupported,
			unavailable: None,
		};
	}
	match latest_level(layout, game) {
		Ok(level) => GateReport {
			gate: gate(game, Some(level)),
			unavailable: None,
		},
		Err(why) => GateReport {
			gate: gate(game, None),
			unavailable: Some(why),
		},
	}
}

impl GateReport {
	/// One line saying what the gate decided and why.
	#[must_use]
	pub fn describe(&self) -> String {
		match (self.gate, self.unavailable) {
			(Gate::Unsupported, _) => "game is not supported by this extension".to_owned(),
			(Gate::Offered, _) => "offered".to_owned(),
			(Gate::Blocked { level: Some(l) }, _) => {
				format!("blocked: level {l} is below the required C{REQUIRED_LEVEL}")
			}
			(Gate::Blocked { level: None }, Some(why)) => {
				format!("blocked: level unknown, {}", why.reason())
			}
			(Gate::Blocked { level: None }, None) => "blocked: level unknown".to_owned(),
		}
	}

	/// Ok only when the extension is offered; the commands that change the library or the
	/// mod set call this first.
	///
	/// # Errors
	/// `RF-GH-001` for an unsupported game, `RF-GH-002` when blocked.
	pub fn require_offered(&self) -> Result<(), GhError> {
		match self.gate {
			Gate::Offered => Ok(()),
			Gate::Unsupported => Err(GhError::new(GhCode::UnsupportedGame, self.describe())),
			Gate::Blocked { .. } => Err(GhError::new(GhCode::Blocked, self.describe())),
		}
	}
}
