//! The cumulative evaluation: the highest evidenced level and the first level that fails.
//!
//! Levels are walked in order, C1 to C9. A level counts only when every lower level counts
//! and its own evidence exists. Evidence counts only for the build and the engine reference
//! the report covers; results of other engines are never merged (SDD-000 section 2.3).

use super::attest::frame_time_of;
use super::evidence::{EvidenceKind, EvidenceRecord, validate_record};
use super::levels::{AnalysisFacts, measure_analysis, measure_build, measure_identity};
use super::types::{FirstFailing, FrameTime, LevelRecord, RunSummary};
use crate::build::BuildManifest;
use crate::compat::CompatLevel;
use crate::records::IdentityRecord;

/// Everything the evaluator reads; the job gathers it from the stored files.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportInput {
	pub identity: Option<IdentityRecord>,
	pub analysis: Option<AnalysisFacts>,
	/// The manifest of the build the report covers.
	pub build: Option<BuildManifest>,
	/// Every record of `evidence.jsonl`, in file order.
	pub evidence: Vec<EvidenceRecord>,
	/// Runs of that build from `runs.jsonl`.
	pub runs: Vec<RunSummary>,
}

/// The result of [`evaluate_levels`].
#[derive(Debug, Clone, PartialEq)]
pub struct LevelEvaluation {
	/// The highest evidenced level; C0 when not even C1 holds.
	pub highest: CompatLevel,
	/// The first level that is not evidenced, with the reason; `None` at C9.
	pub first_failing: Option<FirstFailing>,
	/// One record per level reached, in order.
	pub levels: Vec<LevelRecord>,
	/// An explicit `unsupported` record exists for this build and engine.
	pub unsupported: bool,
	/// Frame times of the C7 record, when C7 is reached.
	pub frame_time: Option<FrameTime>,
}

/// The level with number `n`, which callers pass as a constant 0 to 9.
#[expect(
	clippy::expect_used,
	reason = "callers pass constants from 0 to 9, which are always valid levels"
)]
pub(crate) fn level(n: u8) -> CompatLevel {
	CompatLevel::new(n.min(CompatLevel::MAX)).expect("a number up to 9 is a level")
}

fn what(n: u8) -> &'static str {
	match n {
		4 => "first non-black frame without an abort",
		5 => "menu navigation from a recording or tester record",
		6 => "interactive gameplay from a recording or tester record",
		7 => "a stable session of at least 1800 seconds with frame times",
		8 => "the main storyline completed",
		_ => "all documented per-game criteria met",
	}
}

fn counts_for(record: &EvidenceRecord, build: &BuildManifest) -> bool {
	record.build_id == build.build_id
		&& record.game_id == build.game_id
		&& record.engine_ref == build.engine
		&& validate_record(
			record.level,
			record.kind,
			&record.evidence,
			record.notes.as_deref(),
		)
		.is_ok()
}

/// Computes the highest evidenced level and the first failing one.
#[must_use]
pub fn evaluate_levels(input: &ReportInput) -> LevelEvaluation {
	let mut levels = Vec::new();
	let mut failing = None;
	let identity = input.identity.as_ref();
	let measured = [
		(1, measure_identity(identity)),
		(2, measure_analysis(identity, input.analysis.as_ref())),
		(3, measure_build(identity, input.build.as_ref())),
	];
	for (n, outcome) in measured {
		match outcome {
			Ok(record) => levels.push(record),
			Err(reason) => {
				failing = Some(FirstFailing {
					level: level(n),
					reason,
				});
				break;
			}
		}
	}

	let usable: Vec<&EvidenceRecord> = match (&failing, &input.build) {
		(None, Some(build)) => input
			.evidence
			.iter()
			.filter(|r| counts_for(r, build))
			.collect(),
		_ => Vec::new(),
	};
	let unsupported = usable.iter().any(|r| r.kind == EvidenceKind::Unsupported);
	let mut frame_time = None;
	if failing.is_none() {
		for n in 4..=9 {
			// The last record of a level in the file is the latest one.
			let found = usable
				.iter()
				.rev()
				.find(|r| r.kind.level_number() == n && r.kind != EvidenceKind::Unsupported);
			let Some(found) = found else {
				let higher = usable
					.iter()
					.any(|r| r.kind != EvidenceKind::Unsupported && r.kind.level_number() > n);
				let gap = if higher {
					"; a record for a higher level exists but cannot count without it"
				} else {
					""
				};
				failing = Some(FirstFailing {
					level: level(n),
					reason: format!("no valid evidence record for C{n} ({}){gap}", what(n)),
				});
				break;
			};
			if n == 7 {
				frame_time = frame_time_of(&found.evidence).ok();
			}
			levels.push(LevelRecord {
				level: level(n),
				confirmed_at: found.recorded_at.clone(),
				method: found.method,
				evidence: found.evidence.clone(),
				notes: found.notes.clone(),
			});
		}
	}
	let highest = levels.last().map_or_else(|| level(0), |l| l.level);
	LevelEvaluation {
		highest,
		first_failing: failing,
		levels,
		unsupported,
		frame_time,
	}
}

#[cfg(test)]
mod tests {
	use serde_json::{Value, json};

	use super::super::levels::fixtures::{BUILD, analysis, identity, manifest};
	use super::super::types::Method;
	use super::*;

	fn base() -> ReportInput {
		ReportInput {
			identity: Some(identity()),
			analysis: Some(analysis()),
			build: Some(manifest()),
			evidence: Vec::new(),
			runs: Vec::new(),
		}
	}

	fn record(kind: EvidenceKind, evidence: Value) -> EvidenceRecord {
		let m = manifest();
		EvidenceRecord {
			game_id: m.game_id,
			build_id: m.build_id,
			engine_ref: m.engine,
			level: level(kind.level_number()),
			kind,
			method: Method::Manual,
			recorded_at: "2026-11-28T13:00:00Z".into(),
			evidence,
			notes: Some("fine".into()),
		}
	}

	fn first_frame() -> EvidenceRecord {
		record(
			EvidenceKind::FirstFrame,
			json!({"frames_sampled": 10, "non_black_frames": 4, "aborted": false}),
		)
	}

	fn menu() -> EvidenceRecord {
		record(
			EvidenceKind::MenuNavigation,
			json!({"source": "input_recording", "reference": "rec-1", "frames_changed": true, "aborted": false}),
		)
	}

	fn play() -> EvidenceRecord {
		record(
			EvidenceKind::Gameplay,
			json!({"source": "tester_record", "reference": "form-1", "aborted": false}),
		)
	}

	mod cumulative {
		use super::*;

		#[test]
		fn a_stalled_run_reports_c3_and_names_c4_as_the_first_failing_level() {
			let eval = evaluate_levels(&base());
			assert_eq!(eval.highest, level(3));
			let failing = eval.first_failing.expect("failing");
			assert_eq!(failing.level, level(4));
			assert!(failing.reason.contains("first non-black frame"));
			assert_eq!(eval.levels.len(), 3);
			assert!(!eval.unsupported);
		}

		#[test]
		fn nothing_stored_is_c0_with_c1_failing() {
			let eval = evaluate_levels(&ReportInput {
				identity: None,
				analysis: None,
				build: None,
				evidence: Vec::new(),
				runs: Vec::new(),
			});
			assert_eq!(eval.highest, level(0));
			assert_eq!(eval.first_failing.expect("failing").level, level(1));
		}

		#[test]
		fn evidence_walks_up_to_c6_and_stops_at_c7() {
			let mut input = base();
			input.evidence = vec![first_frame(), menu(), play()];
			let eval = evaluate_levels(&input);
			assert_eq!(eval.highest, level(6));
			assert_eq!(eval.first_failing.expect("failing").level, level(7));
			assert_eq!(eval.levels.last().expect("last").method, Method::Manual);
		}

		#[test]
		fn every_level_to_c9_leaves_no_failing_level() {
			let mut input = base();
			input.evidence = vec![
				first_frame(),
				menu(),
				play(),
				record(
					EvidenceKind::StableGameplay,
					json!({"duration_seconds": 1800, "crashed": false,
						"frame_time": {"mean_ms": 16.0, "p95_ms": 18.0, "p99_ms": 20.0, "samples": 10}}),
				),
				record(
					EvidenceKind::CampaignComplete,
					json!({"storyline_completed": true}),
				),
				record(
					EvidenceKind::FullCompatibility,
					json!({"criteria_ref": "criteria-v1", "all_met": true}),
				),
			];
			let eval = evaluate_levels(&input);
			assert_eq!(eval.highest, level(9));
			assert!(eval.first_failing.is_none());
			assert_eq!(eval.levels.len(), 9);
			assert_eq!(eval.frame_time.expect("frame time").samples, 10);
		}

		#[test]
		fn evidence_for_another_engine_or_build_is_ignored() {
			let mut other_engine = first_frame();
			other_engine.engine_ref.player_sha256 = "c".repeat(64);
			let mut other_build = first_frame();
			other_build.build_id = "bld-20250101T000000Z-deadbeef".into();
			assert_ne!(other_build.build_id, BUILD);
			let mut input = base();
			input.evidence = vec![other_engine, other_build];
			let eval = evaluate_levels(&input);
			assert_eq!(eval.highest, level(3));
		}

		#[test]
		fn a_c6_record_without_c4_and_c5_yields_c3_and_names_the_gap() {
			let mut input = base();
			input.evidence = vec![play()];
			let eval = evaluate_levels(&input);
			assert_eq!(eval.highest, level(3));
			let failing = eval.first_failing.expect("failing");
			assert_eq!(failing.level, level(4));
			assert!(
				failing.reason.contains("higher level exists"),
				"{}",
				failing.reason
			);
		}

		#[test]
		fn the_latest_record_of_a_level_wins() {
			let mut late = first_frame();
			late.recorded_at = "2026-11-29T00:00:00Z".into();
			let mut input = base();
			input.evidence = vec![first_frame(), late];
			let eval = evaluate_levels(&input);
			assert_eq!(eval.levels[3].confirmed_at, "2026-11-29T00:00:00Z");
		}

		#[test]
		fn a_stored_record_that_no_longer_validates_does_not_count() {
			let mut black = first_frame();
			black.evidence = json!({"frames_sampled": 10, "non_black_frames": 0, "aborted": false});
			let mut input = base();
			input.evidence = vec![black];
			assert_eq!(evaluate_levels(&input).highest, level(3));
		}

		#[test]
		fn an_emulator_fallback_stops_at_c2_and_ignores_higher_evidence() {
			let mut input = base();
			input.build.as_mut().expect("build").fallback_kind = "emulator".into();
			input.evidence = vec![first_frame()];
			let eval = evaluate_levels(&input);
			assert_eq!(eval.highest, level(2));
			assert_eq!(eval.first_failing.expect("failing").level, level(3));
		}

		#[test]
		fn an_unsupported_record_is_flagged_without_changing_the_level() {
			let mut input = base();
			input.evidence = vec![record(
				EvidenceKind::Unsupported,
				json!({"reason": "cannot boot"}),
			)];
			let eval = evaluate_levels(&input);
			assert!(eval.unsupported);
			assert_eq!(eval.highest, level(3));
		}
	}
}
