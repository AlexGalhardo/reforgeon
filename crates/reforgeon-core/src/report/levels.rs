//! The measured levels C1 to C3: pure functions over the stored artifacts.
//!
//! Each function either grants the level with its record or gives the reason it is not
//! granted. Nothing here reads a file; the job gathers the inputs.

use serde_json::{Value, json};

use super::types::{AnalysisSummary, LevelRecord, Method};
use crate::build::{BUILD_STAGES, BuildManifest};
use crate::compat::CompatLevel;
use crate::records::IdentityRecord;
use reforgeon_disc::GameId;

const REGIONS: [&str; 5] = ["NTSC-U", "PAL", "NTSC-J", "NTSC-K", "unknown"];

/// What the report needs from `analysis.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisFacts {
	/// The image the analysis was made for.
	pub image_sha256: String,
	/// `evidence.satisfied` of the analysis.
	pub satisfied: bool,
	pub analyzed_at: String,
	pub summary: AnalysisSummary,
	/// Why the word count of the analysis cannot be trusted; `None` for a usable count. With a
	/// problem, `summary.total_words` is not a measured value: the report does not show it and
	/// C2 is not granted.
	pub count_problem: Option<WordCountProblem>,
}

/// Why the instruction word count of `analysis.json` is not usable (BUG-021).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordCountProblem {
	/// `instruction_stats.words_swept` is not there.
	Missing,
	/// It is there but is not a whole number of at least zero that fits in 64 bits.
	NotACount,
	/// It is zero while the criteria say satisfied: the file contradicts itself.
	ZeroButSatisfied,
}

impl WordCountProblem {
	/// The reason shown for C2. It never says that the file is missing and quotes no value.
	#[must_use]
	pub fn reason(self) -> &'static str {
		match self {
			Self::Missing => "analysis.json has no instruction word count",
			Self::NotACount => {
				"the instruction word count of analysis.json is not a whole number of zero or more"
			}
			Self::ZeroButSatisfied => {
				"the instruction word count of analysis.json is zero although its criteria are satisfied"
			}
		}
	}
}

/// The count of words the sweep read, from `instruction_stats.words_swept` of a stored analysis
/// (SDD-020 section 5.6; plan 003, D-5). `satisfied` is `evidence.satisfied` of the same file.
pub(crate) fn read_word_count(doc: &Value, satisfied: bool) -> Result<u64, WordCountProblem> {
	let raw = doc
		.get("instruction_stats")
		.and_then(|s| s.get("words_swept"))
		.ok_or(WordCountProblem::Missing)?;
	let count = raw.as_u64().ok_or(WordCountProblem::NotACount)?;
	if count == 0 && satisfied {
		return Err(WordCountProblem::ZeroButSatisfied);
	}
	Ok(count)
}

fn level(n: u8) -> Option<CompatLevel> {
	CompatLevel::new(n).ok()
}

fn record(n: u8, at: &str, evidence: serde_json::Value) -> Result<LevelRecord, String> {
	let level = level(n).ok_or_else(|| "internal level error".to_owned())?;
	Ok(LevelRecord {
		level,
		confirmed_at: at.to_owned(),
		method: Method::Automated,
		evidence,
		notes: None,
	})
}

/// A short name from a closed alphabet, or `unknown`: engines write these as plain words.
pub(crate) fn plain_word(text: &str) -> String {
	let ok = !text.is_empty()
		&& text.len() <= 32
		&& text
			.bytes()
			.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'));
	if ok {
		text.to_owned()
	} else {
		"unknown".to_owned()
	}
}

fn is_sha256(text: &str) -> bool {
	text.len() == 64
		&& text
			.bytes()
			.all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// C1: a valid serial, a known region, a boot executable name and an image hash.
pub(crate) fn measure_identity(identity: Option<&IdentityRecord>) -> Result<LevelRecord, String> {
	let identity = identity.ok_or("identity.json is missing")?;
	if GameId::new(&identity.game_id).is_err() {
		return Err("the serial in identity.json is not valid".into());
	}
	if !REGIONS.contains(&identity.region.as_str()) {
		return Err("the region in identity.json is not recognised".into());
	}
	if identity.boot_executable.name.is_empty() {
		return Err("identity.json names no boot executable".into());
	}
	if !is_sha256(&identity.image.sha256) {
		return Err("identity.json holds no valid image hash".into());
	}
	record(
		1,
		&identity.identified_at,
		json!({
			"artifact": "identity.json",
			"serial_valid": true,
			"region": identity.region,
			"boot_executable_named": true,
			"image_hash_recorded": true,
		}),
	)
}

/// C2: the analysis is for this image and its criteria are satisfied.
pub(crate) fn measure_analysis(
	identity: Option<&IdentityRecord>,
	analysis: Option<&AnalysisFacts>,
) -> Result<LevelRecord, String> {
	let analysis = analysis.ok_or("analysis.json is missing")?;
	let identity = identity.ok_or("identity.json is missing")?;
	if analysis.image_sha256 != identity.image.sha256 {
		return Err("analysis.json is stale: it was made for a different image".into());
	}
	if !analysis.satisfied {
		return Err("the analysis criteria are not satisfied".into());
	}
	if let Some(problem) = analysis.count_problem {
		return Err(problem.reason().into());
	}
	record(
		2,
		&analysis.analyzed_at,
		json!({
			"artifact": "analysis.json",
			"criteria_satisfied": true,
			"matches_identity": true,
		}),
	)
}

/// C3: a succeeded build, every stage `ok`, an executable recorded and no emulator fallback.
pub(crate) fn measure_build(
	identity: Option<&IdentityRecord>,
	build: Option<&BuildManifest>,
) -> Result<LevelRecord, String> {
	let build = build.ok_or("no build manifest")?;
	if build.outcome != "succeeded" {
		return Err("the build did not succeed".into());
	}
	if build.fallback_kind == "emulator" {
		return Err(
			"the build fell back to an emulator; that is not a successful static recompilation"
				.into(),
		);
	}
	let stages_ok = build.stages.iter().filter(|s| s.status == "ok").count();
	if build.stages.len() != BUILD_STAGES.len() || stages_ok != BUILD_STAGES.len() {
		return Err(format!(
			"only {stages_ok} of {} build stages are ok",
			BUILD_STAGES.len()
		));
	}
	if build.executable.is_empty() {
		return Err("the build manifest records no executable".into());
	}
	if identity.is_some_and(|i| i.image.sha256 != build.image_sha256) {
		return Err("the build was made from a different image".into());
	}
	record(
		3,
		&build.finished_at,
		json!({
			"artifact": "build-manifest.json",
			"outcome": "succeeded",
			"stages_ok": stages_ok,
			"executable_recorded": true,
			"fallback_kind": plain_word(&build.fallback_kind),
		}),
	)
}

#[cfg(test)]
pub(crate) mod fixtures {
	use super::*;
	use crate::build::{ManifestEngine, ManifestStage};
	use crate::records::{BootExecutable, ImageInfo};
	use crate::schema::Extra;

	pub const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
	pub const BUILD: &str = "bld-20261128T120000Z-a1b2c3d4";

	pub fn identity() -> IdentityRecord {
		IdentityRecord {
			schema_version: 1,
			game_id: "SLUS-21672".into(),
			region: "NTSC-U".into(),
			disc_version: Some("1.00".into()),
			media: "dvd".into(),
			boot_executable: BootExecutable {
				name: "SLUS_216.72".into(),
				size_bytes: 32,
			},
			video_mode: None,
			image: ImageInfo {
				format: "iso".into(),
				size_bytes: 1,
				sha256: HASH.into(),
			},
			identified_at: "2026-11-28T11:00:00Z".into(),
			tool_version: "0.0.0".into(),
			serial_raw: None,
			volume_id: None,
			extra: Extra::new(),
		}
	}

	pub fn analysis() -> AnalysisFacts {
		AnalysisFacts {
			image_sha256: HASH.into(),
			satisfied: true,
			analyzed_at: "2026-11-28T11:30:00Z".into(),
			summary: AnalysisSummary {
				total_words: 8,
				iop_module_count: 0,
				warning_count: 0,
				criteria_satisfied: true,
			},
			count_problem: None,
		}
	}

	pub fn manifest() -> BuildManifest {
		let stages = (1_u8..)
			.zip(BUILD_STAGES)
			.map(|(number, name)| ManifestStage {
				stage: number,
				name: name.into(),
				status: "ok".into(),
				duration_ms: 7,
			})
			.collect();
		BuildManifest {
			schema_version: 2,
			build_id: BUILD.into(),
			game_id: "SLUS-21672".into(),
			image_sha256: HASH.into(),
			engine: ManifestEngine {
				kind: "reforgeon-ps2".into(),
				version: "0.0.0".into(),
				player_sha256: "b".repeat(64),
			},
			started_at: "2026-11-28T12:00:00Z".into(),
			finished_at: "2026-11-28T12:00:07Z".into(),
			duration_ms: 7000,
			stages,
			fallback_kind: "none".into(),
			executable: "Game.exe".into(),
			outcome: "succeeded".into(),
			extra: Extra::new(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::fixtures::*;
	use super::*;

	#[test]
	fn c1_needs_a_complete_identity() {
		assert!(measure_identity(Some(&identity())).is_ok());
		assert!(measure_identity(None).is_err());
		let mut bad = identity();
		bad.game_id = "nope".into();
		assert!(measure_identity(Some(&bad)).is_err());
		let mut bad = identity();
		bad.region = "MARS".into();
		assert!(measure_identity(Some(&bad)).is_err());
		let mut bad = identity();
		bad.boot_executable.name.clear();
		assert!(measure_identity(Some(&bad)).is_err());
		let mut bad = identity();
		bad.image.sha256 = "ABC".into();
		assert!(measure_identity(Some(&bad)).is_err());
	}

	#[test]
	fn c2_is_granted_only_for_a_matching_satisfied_analysis() {
		let id = identity();
		assert!(measure_analysis(Some(&id), Some(&analysis())).is_ok());
		assert!(measure_analysis(Some(&id), None).is_err());
		let mut stale = analysis();
		stale.image_sha256 = "f".repeat(64);
		let reason = measure_analysis(Some(&id), Some(&stale)).unwrap_err();
		assert!(reason.contains("stale"), "{reason}");
		let mut unsatisfied = analysis();
		unsatisfied.satisfied = false;
		assert!(measure_analysis(Some(&id), Some(&unsatisfied)).is_err());
	}

	#[test]
	fn c2_is_refused_with_its_own_reason_for_every_unusable_count() {
		let id = identity();
		for problem in [
			WordCountProblem::Missing,
			WordCountProblem::NotACount,
			WordCountProblem::ZeroButSatisfied,
		] {
			let mut facts = analysis();
			facts.count_problem = Some(problem);
			let reason = measure_analysis(Some(&id), Some(&facts)).unwrap_err();
			assert_eq!(reason, problem.reason());
			assert!(!reason.contains("missing"), "{reason}");
			assert!(reason.contains("instruction word count"), "{reason}");
		}
		// A stale image and an unsatisfied verdict keep their own reasons.
		let mut stale = analysis();
		stale.count_problem = Some(WordCountProblem::Missing);
		stale.image_sha256 = "f".repeat(64);
		assert!(
			measure_analysis(Some(&id), Some(&stale))
				.unwrap_err()
				.contains("stale")
		);
		let mut unsatisfied = analysis();
		unsatisfied.count_problem = Some(WordCountProblem::Missing);
		unsatisfied.satisfied = false;
		assert_eq!(
			measure_analysis(Some(&id), Some(&unsatisfied)).unwrap_err(),
			"the analysis criteria are not satisfied"
		);
	}

	#[test]
	fn the_word_count_is_words_swept_and_nothing_else_counts() {
		let doc = |stats: Value| json!({ "instruction_stats": stats });
		assert_eq!(
			read_word_count(&doc(json!({"words_swept": 12})), true),
			Ok(12)
		);
		assert_eq!(
			read_word_count(&doc(json!({"words_swept": 0})), false),
			Ok(0)
		);
		assert_eq!(
			read_word_count(&doc(json!({"words_swept": u64::MAX})), true),
			Ok(u64::MAX)
		);
		assert_eq!(
			read_word_count(&doc(json!({"words_swept": 0})), true),
			Err(WordCountProblem::ZeroButSatisfied)
		);
		for missing in [json!({}), json!({"total_words": 12}), Value::Null] {
			assert_eq!(
				read_word_count(&doc(missing), true),
				Err(WordCountProblem::Missing)
			);
		}
		assert_eq!(
			read_word_count(&json!({}), false),
			Err(WordCountProblem::Missing)
		);
		for bad in [
			json!(-1),
			json!("12"),
			json!(1.5),
			json!(1e30),
			json!(null),
			json!([12]),
			json!(true),
		] {
			assert_eq!(
				read_word_count(&doc(json!({ "words_swept": bad })), false),
				Err(WordCountProblem::NotACount),
				"{bad}"
			);
		}
	}

	#[test]
	fn the_count_is_read_from_the_text_of_the_file_like_the_rest_of_the_project_reads_it() {
		let read = |text: &str, satisfied: bool| {
			read_word_count(&serde_json::from_str::<Value>(text).unwrap(), satisfied)
		};
		let stats = |n: &str| format!(r#"{{"instruction_stats":{{"words_swept":{n}}}}}"#);
		assert_eq!(read(&stats("8"), true), Ok(8));
		// The largest u64 is a whole number; one more is read as a float and is not a count.
		assert_eq!(read(&stats("18446744073709551615"), true), Ok(u64::MAX));
		for bad in ["18446744073709551616", "8e0", "8.0", "1E2", "-0", "-1"] {
			assert_eq!(
				read(&stats(bad), false),
				Err(WordCountProblem::NotACount),
				"{bad}"
			);
		}
		// A key that is given twice: the last one counts, as everywhere else the file is read.
		let twice = r#"{"instruction_stats":{"words_swept":0,"words_swept":12}}"#;
		assert_eq!(read(twice, true), Ok(12));
		let twice = r#"{"instruction_stats":{"words_swept":12,"words_swept":0}}"#;
		assert_eq!(read(twice, true), Err(WordCountProblem::ZeroButSatisfied));
		// Nesting beyond what the reader accepts never reaches this function.
		let deep = format!("{}1{}", "[".repeat(300), "]".repeat(300));
		assert!(serde_json::from_str::<Value>(&deep).is_err());
	}

	#[test]
	fn c3_requires_success_six_ok_stages_an_executable_and_no_emulator() {
		let id = identity();
		assert!(measure_build(Some(&id), Some(&manifest())).is_ok());
		assert!(measure_build(Some(&id), None).is_err());

		let mut failed = manifest();
		failed.outcome = "failed".into();
		assert!(measure_build(Some(&id), Some(&failed)).is_err());

		let mut skipped = manifest();
		skipped.stages[5].status = "skipped".into();
		let reason = measure_build(Some(&id), Some(&skipped)).unwrap_err();
		assert!(reason.contains("5 of 6"), "{reason}");

		let mut short = manifest();
		short.stages.pop();
		assert!(measure_build(Some(&id), Some(&short)).is_err());

		let mut no_exe = manifest();
		no_exe.executable.clear();
		assert!(measure_build(Some(&id), Some(&no_exe)).is_err());

		let mut other_image = manifest();
		other_image.image_sha256 = "e".repeat(64);
		assert!(measure_build(Some(&id), Some(&other_image)).is_err());
	}

	#[test]
	fn an_emulator_fallback_grants_no_c3() {
		let mut emulator = manifest();
		emulator.fallback_kind = "emulator".into();
		let reason = measure_build(Some(&identity()), Some(&emulator)).unwrap_err();
		assert!(reason.contains("not a successful static recompilation"));
	}
}
