//! `Core::report` and `Core::attest`: the report job and the attestation of levels C4 and up.
//!
//! A report reads the stored identity, analysis, build manifest, evidence and run records of
//! the game's latest build, writes `reports/<BuildId>.md` and then `reports/<BuildId>.json`
//! (a present JSON implies a complete pair), and moves the game state through the table of SDD-000 section 3.2.
//!
//! Ordering and crashes: the report files are written under the game lock, and the library
//! state and `compat_level` are updated after the lock is released (library calls rank below
//! it). A crash between the two leaves files that are ahead of the library entry; the next
//! report run recomputes both from the stored records and corrects the entry.

use std::path::Path;
use std::sync::Arc;

use reforgeon_disc::GameId;
use serde::Serialize;
use serde_json::{Value, json};

use crate::atomic::write_atomic;
use crate::build::BuildManifest;
use crate::build_id::BuildId;
use crate::compat::CompatLevel;
use crate::core::{Core, Services};
use crate::error::{CoreError, ErrorCode};
use crate::events::LogLevel;
use crate::layout::create_private_dir;
use crate::locks::LockName;
use crate::records::{IdentityRecord, RECORD_POLICY};
use crate::report::{
	AnalysisFacts, AnalysisSummary, Environment, EvidenceRead, EvidenceRecord, EvidenceStore,
	NewEvidence, ReportInput, ReportMeta, RunSummary, build_report, evaluate_levels, render_json,
	render_markdown,
};
use crate::report::{plain_word, plan_transition, read_word_count};
use crate::scheduler::{JobCtx, JobHandle};
use crate::schema::{MAX_STORED_READ, read_regular_capped, read_versioned};
use crate::state::JobKind;
use crate::time::utc_now;

/// Not measured: no probe exists yet.
const NOT_MEASURED: &str = "not measured";

/// Where a report was written, relative to the data directory, with `/` separators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportPaths {
	pub json: String,
	pub markdown: String,
}

/// The result of a report job; the full report is in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportSummary {
	/// The highest evidenced level.
	pub level: CompatLevel,
	/// The first level that is not evidenced, with the reason.
	pub first_failing: Option<(CompatLevel, String)>,
	pub paths: ReportPaths,
}

impl ReportSummary {
	/// The job result: `{ level, first_failing, paths }`.
	#[must_use]
	pub fn to_json(&self) -> Value {
		json!({
			"level": self.level.to_string(),
			"first_failing": self.first_failing.as_ref().map(|(level, reason)| {
				json!({"level": level.to_string(), "reason": reason})
			}),
			"paths": {"json": self.paths.json, "markdown": self.paths.markdown},
		})
	}
}

fn no_build() -> CoreError {
	CoreError::library(ErrorCode::LIB_NO_BUILD, "no successful build to report on")
}

/// A stored input, only when it is a regular file within the read limit.
fn read_capped(path: &Path) -> Option<Vec<u8>> {
	read_regular_capped(path, MAX_STORED_READ).ok()
}

fn analysis_facts(path: &Path) -> Option<AnalysisFacts> {
	let value: Value = serde_json::from_slice(&read_capped(path)?).ok()?;
	let count = |key: &str| {
		value
			.get(key)
			.and_then(Value::as_array)
			.map_or(0, |a| a.len() as u64)
	};
	let satisfied = value
		.get("evidence")
		.and_then(|e| e.get("satisfied"))
		.and_then(Value::as_bool)?;
	let (total_words, count_problem) = match read_word_count(&value, satisfied) {
		Ok(words) => (words, None),
		Err(problem) => (0, Some(problem)),
	};
	Some(AnalysisFacts {
		image_sha256: value.get("image_sha256")?.as_str()?.to_owned(),
		satisfied,
		analyzed_at: value.get("analyzed_at")?.as_str()?.to_owned(),
		summary: AnalysisSummary {
			total_words,
			iop_module_count: count("iop_modules"),
			warning_count: count("warnings"),
			criteria_satisfied: satisfied,
		},
		count_problem,
	})
}

/// The runs of `build` in `runs.jsonl`.
fn run_records(path: &Path, build: &str) -> Vec<RunSummary> {
	let Some(bytes) = read_capped(path) else {
		return Vec::new();
	};
	let mut runs = Vec::new();
	for line in bytes.split(|b| *b == b'\n') {
		let Ok(value) = serde_json::from_slice::<Value>(line) else {
			continue;
		};
		if value.get("build_id").and_then(Value::as_str) != Some(build) {
			continue;
		}
		let (Some(started_at), Some(duration_ms)) = (
			value.get("started_at").and_then(Value::as_str),
			value.get("duration_ms").and_then(Value::as_u64),
		) else {
			continue;
		};
		runs.push(RunSummary {
			started_at: started_at.to_owned(),
			duration_ms,
			exit_code: value
				.get("exit_code")
				.and_then(Value::as_i64)
				.and_then(|c| i32::try_from(c).ok()),
		});
	}
	runs
}

struct Gathered {
	input: ReportInput,
	skipped_evidence: usize,
	analysis_unreadable: bool,
}

fn manifest_of(svc: &Services, id: &GameId, build: &BuildId) -> Result<BuildManifest, CoreError> {
	let path = svc
		.layout
		.builds_dir(id)
		.join(build.as_str())
		.join("build-manifest.json");
	BuildManifest::read(&path).map_err(|_| no_build())
}

fn gather(svc: &Services, id: &GameId, build: &BuildId) -> Result<Gathered, CoreError> {
	let identity: IdentityRecord = read_versioned(&svc.layout.identity_path(id), &RECORD_POLICY)?;
	let analysis_path = svc.layout.analysis_path(id);
	let analysis = analysis_facts(&analysis_path);
	let manifest = manifest_of(svc, id, build)?;
	let EvidenceRead { records, skipped } =
		EvidenceStore::new(&svc.layout, id, svc.lock_timeout).read()?;
	let runs = run_records(
		&svc.layout.reports_dir(id).join("runs.jsonl"),
		build.as_str(),
	);
	Ok(Gathered {
		analysis_unreadable: analysis.is_none() && analysis_path.exists(),
		input: ReportInput {
			identity: Some(identity),
			analysis,
			build: Some(manifest),
			evidence: records,
			runs,
		},
		skipped_evidence: skipped,
	})
}

fn relative_path(id: &GameId, build: &BuildId, extension: &str) -> String {
	format!("games/{id}/reports/{}.{extension}", build.as_str())
}

fn run_report(
	svc: &Services,
	id: &GameId,
	build: &BuildId,
	ctx: &JobCtx<'_>,
) -> Result<Value, CoreError> {
	ctx.check_cancelled()?;
	let (summary, level, unsupported) = {
		let _game = svc.lock_manager().acquire(&LockName::Game(id.clone()))?;
		let gathered = gather(svc, id, build)?;
		if gathered.skipped_evidence > 0 {
			ctx.log(
				LogLevel::Warn,
				format!(
					"{} unusable lines of evidence.jsonl were skipped",
					gathered.skipped_evidence
				),
			);
		}
		if gathered.analysis_unreadable {
			ctx.log(
				LogLevel::Warn,
				"analysis.json could not be read; it does not count",
			);
		}
		let meta = ReportMeta {
			generated_at: utc_now(),
			tool_version: env!("CARGO_PKG_VERSION").to_owned(),
			environment: Environment {
				os: plain_word(std::env::consts::OS),
				arch: plain_word(std::env::consts::ARCH),
				gpu_class: NOT_MEASURED.to_owned(),
				backend: NOT_MEASURED.to_owned(),
			},
		};
		let report = build_report(&gathered.input, &meta)?;
		let evaluation = evaluate_levels(&gathered.input);
		let markdown = render_markdown(&report);
		let json_text = render_json(&report)?;
		ctx.check_cancelled()?;

		let dir = svc.layout.reports_dir(id);
		create_private_dir(&dir)
			.map_err(|e| CoreError::from_io(&e, "create the reports folder"))?;
		// The JSON goes last: when it exists, the pair is complete.
		write_atomic(
			&dir.join(format!("{}.md", build.as_str())),
			markdown.as_bytes(),
		)?;
		write_atomic(
			&dir.join(format!("{}.json", build.as_str())),
			json_text.as_bytes(),
		)?;
		let summary = ReportSummary {
			level: report.level,
			first_failing: report.first_failing.map(|f| (f.level, f.reason)),
			paths: ReportPaths {
				json: relative_path(id, build, "json"),
				markdown: relative_path(id, build, "md"),
			},
		};
		(summary, evaluation.highest, evaluation.unsupported)
	};

	// The library calls take locks of a lower rank than the game lock, so they run after it.
	let entry = svc.library.get(id)?;
	match plan_transition(entry.state, level, unsupported) {
		Ok(Some(event)) => {
			svc.library.set_state(id, event)?;
		}
		Ok(None) => {}
		Err(_) => ctx.log(
			LogLevel::Warn,
			format!(
				"the game state stays {}: the report implies a change SDD-000 section 3.2 does not list",
				entry.state
			),
		),
	}
	svc.library.update_entry(id, |e| e.compat_level = level)?;
	Ok(summary.to_json())
}

impl Core {
	/// Writes the compatibility report of the game's latest build. The job holds the game
	/// lock while it reads and writes, and its result is a [`ReportSummary`] as JSON.
	///
	/// # Errors
	/// `RF-LIB-001` for an unknown game; `RF-LIB-004` when the game has no successful build.
	/// The job fails with `RF-LIB-004` (the manifest is gone), `RF-LIB-003` (a stored file is
	/// corrupt or too new), `RF-LIB-006` (the game is busy) or `RF-IO-*`.
	pub fn report(&self, id: &GameId) -> Result<JobHandle, CoreError> {
		let svc = Arc::clone(&self.services);
		let entry = svc.library.get(id)?;
		let build = entry
			.latest_build_id
			.as_deref()
			.and_then(|b| BuildId::parse(b).ok())
			.ok_or_else(no_build)?;
		let args = json!({ "build_id": build.as_str() });
		let game = id.clone();
		self.scheduler()
			.submit_with_args(JobKind::Report, Some(id.clone()), args, move |ctx| {
				run_report(&svc, &game, &build, ctx)
			})
	}

	/// Records a level of C4 or above (or `unsupported`) that someone observed or measured
	/// for the game's build, after validating it.
	///
	/// # Errors
	/// `RF-LIB-001` for an unknown game; `RF-LIB-004` when the build is not a successful one
	/// of this game; `RF-CFG-002` when the record does not support its level; `RF-LIB-006`
	/// when the game lock stays held elsewhere; `RF-IO-*` when the file cannot be written.
	pub fn attest(&self, id: &GameId, record: NewEvidence) -> Result<(), CoreError> {
		let svc = &self.services;
		svc.library.get(id)?;
		let build = BuildId::parse(&record.build_id).map_err(|_| {
			CoreError::config(ErrorCode::CFG_INVALID_VALUE, "invalid evidence record")
				.with_detail("not a build id")
		})?;
		let manifest = manifest_of(svc, id, &build)?;
		if !manifest.succeeded() {
			return Err(no_build());
		}
		EvidenceStore::new(&svc.layout, id, svc.lock_timeout).append(&EvidenceRecord {
			game_id: id.as_str().to_owned(),
			build_id: build.as_str().to_owned(),
			engine_ref: manifest.engine,
			level: record.level,
			kind: record.kind,
			method: record.method,
			recorded_at: utc_now(),
			evidence: record.evidence,
			notes: record.notes,
		})
	}

	/// The usable records of the game's `evidence.jsonl`.
	///
	/// # Errors
	/// `RF-LIB-001` for an unknown game; `RF-IO-*` when the file cannot be read.
	pub fn evidence_records(&self, id: &GameId) -> Result<EvidenceRead, CoreError> {
		self.services.library.get(id)?;
		EvidenceStore::new(&self.services.layout, id, self.services.lock_timeout).read()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_stored_input_over_the_cap_is_refused_not_truncated() {
		let dir = tempfile::tempdir().expect("tempdir");
		let big = dir.path().join("runs.jsonl");
		let len = usize::try_from(MAX_STORED_READ).expect("fits");
		std::fs::write(&big, vec![b'x'; len + 1]).expect("write");
		assert!(read_capped(&big).is_none());
		let exact = dir.path().join("exact.jsonl");
		std::fs::write(&exact, vec![b'x'; len]).expect("write");
		assert_eq!(read_capped(&exact).map(|b| b.len()), Some(len));
		assert!(read_capped(dir.path()).is_none(), "a directory is no input");
	}
}
