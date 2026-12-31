//! The evidence store: `games/<GameId>/reports/evidence.jsonl` (decision D-3).
//!
//! One JSON object per line. A line is written with a single call while the game lock is
//! held, so lines never interleave. Reading is bounded and tolerates a truncated last line.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use reforgeon_disc::GameId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::attest::validate_content;
use super::types::{Method, level_text};
use crate::build::ManifestEngine;
use crate::build_id::BuildId;
use crate::compat::CompatLevel;
use crate::error::{CoreError, ErrorCode};
use crate::layout::{DataDirLayout, create_private_dir};
use crate::locks::{LockManager, LockName};

/// Most records read from one evidence file; further lines are counted as skipped.
pub const MAX_EVIDENCE_RECORDS: usize = 10_000;
/// Longest line read; a longer one is skipped.
pub const MAX_EVIDENCE_LINE: usize = 64 * 1024;
/// Most bytes read from the file.
const MAX_EVIDENCE_BYTES: u64 = 64 * 1024 * 1024;

/// What an evidence record attests; each kind belongs to one level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
	/// C4: the first non-black frame, no abort.
	FirstFrame,
	/// C5: menu navigation with changing frames.
	MenuNavigation,
	/// C6: interactive gameplay.
	Gameplay,
	/// C7: a long session without a crash, with frame times.
	StableGameplay,
	/// C8: the main storyline completed.
	CampaignComplete,
	/// C9: the documented per-game criteria are all met.
	FullCompatibility,
	/// The game cannot work on this engine.
	Unsupported,
}

impl EvidenceKind {
	/// The number of the level the kind attests; 0 for `Unsupported`.
	#[must_use]
	pub fn level_number(self) -> u8 {
		match self {
			Self::Unsupported => 0,
			Self::FirstFrame => 4,
			Self::MenuNavigation => 5,
			Self::Gameplay => 6,
			Self::StableGameplay => 7,
			Self::CampaignComplete => 8,
			Self::FullCompatibility => 9,
		}
	}

	/// The serialised name.
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::FirstFrame => "first_frame",
			Self::MenuNavigation => "menu_navigation",
			Self::Gameplay => "gameplay",
			Self::StableGameplay => "stable_gameplay",
			Self::CampaignComplete => "campaign_complete",
			Self::FullCompatibility => "full_compatibility",
			Self::Unsupported => "unsupported",
		}
	}
}

/// An evidence record as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceRecord {
	pub game_id: String,
	pub build_id: String,
	/// The engine of the build the evidence is for; evidence for another engine never counts.
	pub engine_ref: ManifestEngine,
	#[serde(with = "level_text")]
	pub level: CompatLevel,
	pub kind: EvidenceKind,
	pub method: Method,
	/// RFC 3339 UTC.
	pub recorded_at: String,
	/// Metadata only; its shape depends on the kind (see `attest`).
	pub evidence: Value,
	pub notes: Option<String>,
}

/// What a caller gives to `Core::attest`; the core adds the engine reference and the time.
#[derive(Debug, Clone, PartialEq)]
pub struct NewEvidence {
	pub build_id: String,
	pub level: CompatLevel,
	pub kind: EvidenceKind,
	pub method: Method,
	pub evidence: Value,
	pub notes: Option<String>,
}

/// What reading the file found.
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceRead {
	pub records: Vec<EvidenceRecord>,
	/// Lines that were not usable: truncated, malformed, too long, over the record cap or
	/// for another game.
	pub skipped: usize,
}

/// The evidence file of one game.
#[derive(Debug, Clone)]
pub struct EvidenceStore {
	game: GameId,
	path: PathBuf,
	dir: PathBuf,
	locks: LockManager,
}

fn invalid(detail: impl Into<String>) -> CoreError {
	CoreError::config(ErrorCode::CFG_INVALID_VALUE, "invalid evidence record").with_detail(detail)
}

/// Checks that the level is the kind's level and the content has the kind's shape.
pub(crate) fn validate_record(
	level: CompatLevel,
	kind: EvidenceKind,
	evidence: &Value,
	notes: Option<&str>,
) -> Result<(), CoreError> {
	if level.number() != kind.level_number() {
		return Err(invalid(format!(
			"kind {} belongs to C{}, not {level}",
			kind.as_str(),
			kind.level_number()
		)));
	}
	validate_content(kind, evidence, notes).map_err(invalid)
}

impl EvidenceStore {
	/// The store of `game`; appends wait at most `lock_timeout` for the game lock.
	#[must_use]
	pub fn new(layout: &DataDirLayout, game: &GameId, lock_timeout: Duration) -> Self {
		let dir = layout.reports_dir(game);
		Self {
			game: game.clone(),
			path: dir.join("evidence.jsonl"),
			dir,
			locks: LockManager::new(layout).with_timeout(lock_timeout),
		}
	}

	/// Validates `record` and appends it as one line under the game lock.
	///
	/// # Errors
	/// `RF-CFG-002` when the level, kind or content is not acceptable; `RF-LIB-006` when the
	/// game lock stays held elsewhere; `RF-IO-*` when the file cannot be written.
	pub fn append(&self, record: &EvidenceRecord) -> Result<(), CoreError> {
		if record.game_id != self.game.as_str() {
			return Err(invalid("the record is for another game"));
		}
		BuildId::parse(&record.build_id).map_err(|_| invalid("not a build id"))?;
		validate_record(
			record.level,
			record.kind,
			&record.evidence,
			record.notes.as_deref(),
		)?;
		let mut line = serde_json::to_string(record)
			.map_err(|_| invalid("the record cannot be serialised"))?;
		line.push('\n');
		let _game = self.locks.acquire(&LockName::Game(self.game.clone()))?;
		create_private_dir(&self.dir)
			.map_err(|e| CoreError::from_io(&e, "create the reports folder"))?;
		OpenOptions::new()
			.create(true)
			.append(true)
			.open(&self.path)
			.and_then(|mut file| file.write_all(line.as_bytes()))
			.map_err(|e| CoreError::from_io(&e, "append to evidence.jsonl"))
	}

	/// Reads the usable records. A missing file is an empty result.
	///
	/// # Errors
	/// `RF-IO-*` when the file exists and cannot be read.
	pub fn read(&self) -> Result<EvidenceRead, CoreError> {
		let file = match File::open(&self.path) {
			Ok(f) => f,
			Err(e) if e.kind() == ErrorKind::NotFound => {
				return Ok(EvidenceRead {
					records: Vec::new(),
					skipped: 0,
				});
			}
			Err(e) => return Err(CoreError::from_io(&e, "read evidence.jsonl")),
		};
		let mut bytes = Vec::new();
		file.take(MAX_EVIDENCE_BYTES)
			.read_to_end(&mut bytes)
			.map_err(|e| CoreError::from_io(&e, "read evidence.jsonl"))?;
		Ok(parse_lines(&bytes, &self.game))
	}
}

fn parse_lines(bytes: &[u8], game: &GameId) -> EvidenceRead {
	let mut records = Vec::new();
	let mut skipped = 0;
	for line in bytes.split(|b| *b == b'\n') {
		let line = line.strip_suffix(b"\r").unwrap_or(line);
		if line.iter().all(u8::is_ascii_whitespace) {
			continue;
		}
		if line.len() > MAX_EVIDENCE_LINE || records.len() >= MAX_EVIDENCE_RECORDS {
			skipped += 1;
			continue;
		}
		match serde_json::from_slice::<EvidenceRecord>(line) {
			Ok(record)
				if record.game_id == game.as_str()
					&& BuildId::parse(&record.build_id).is_ok()
					&& validate_record(
						record.level,
						record.kind,
						&record.evidence,
						record.notes.as_deref(),
					)
					.is_ok() =>
			{
				records.push(record);
			}
			_ => skipped += 1,
		}
	}
	EvidenceRead { records, skipped }
}
