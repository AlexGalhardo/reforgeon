//! The serialised report (SDD-000 section 11.6) and its parts.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::build::ManifestEngine;
use crate::compat::CompatLevel;

/// `schema_version` of `compat-report.json`.
pub const REPORT_SCHEMA_VERSION: u32 = 1;

/// How a level was established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
	/// Measured by the tool from stored artifacts or a scripted run.
	Automated,
	/// Observed and recorded by a person.
	Manual,
}

impl Method {
	/// The serialised name.
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Automated => "automated",
			Self::Manual => "manual",
		}
	}
}

/// Serde adapter writing a [`CompatLevel`] as `"C4"`.
pub(crate) mod level_text {
	use std::str::FromStr;

	use serde::de::Error as _;
	use serde::{Deserialize, Deserializer, Serializer};

	use crate::compat::CompatLevel;

	#[expect(
		clippy::trivially_copy_pass_by_ref,
		reason = "signature required by serde(with)"
	)]
	pub fn serialize<S: Serializer>(level: &CompatLevel, s: S) -> Result<S::Ok, S::Error> {
		s.collect_str(level)
	}

	pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<CompatLevel, D::Error> {
		let text = String::deserialize(d)?;
		CompatLevel::from_str(&text).map_err(|_| D::Error::custom("not a level C0 to C9"))
	}
}

fn canonical_json_value(value: &Value) -> Value {
	match value {
		Value::Object(map) => {
			let mut entries: Vec<(&str, &Value)> =
				map.iter().map(|(k, v)| (k.as_str(), v)).collect();
			entries.sort_by_key(|(k, _)| *k);
			let mut sorted = serde_json::Map::with_capacity(entries.len());
			for (k, v) in entries {
				sorted.insert(k.to_owned(), canonical_json_value(v));
			}
			Value::Object(sorted)
		}
		Value::Array(items) => Value::Array(items.iter().map(canonical_json_value).collect()),
		other => other.clone(),
	}
}

fn serialize_sorted_value<S: serde::Serializer>(value: &Value, s: S) -> Result<S::Ok, S::Error> {
	canonical_json_value(value).serialize(s)
}

/// One level the report confirms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelRecord {
	#[serde(with = "level_text")]
	pub level: CompatLevel,
	/// RFC 3339 UTC.
	pub confirmed_at: String,
	pub method: Method,
	/// Metadata only: counts, statistics, exit status, durations, reference names.
	#[serde(serialize_with = "serialize_sorted_value")]
	pub evidence: Value,
	pub notes: Option<String>,
}

/// What the report says about the disc; no image hash, so that reports stay shareable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscInfo {
	pub region: String,
	pub disc_version: Option<String>,
	pub media: String,
}

/// The machine class the evidence comes from; no host name or path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
	pub os: String,
	pub arch: String,
	pub gpu_class: String,
	pub backend: String,
}

/// Frame-time summary of a stability run; required from C7.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameTime {
	pub mean_ms: f64,
	pub p95_ms: f64,
	pub p99_ms: f64,
	pub samples: u64,
}

impl FrameTime {
	/// True when the figures are finite, not negative, ordered and based on samples.
	#[must_use]
	pub fn is_plausible(&self) -> bool {
		let finite = [self.mean_ms, self.p95_ms, self.p99_ms]
			.iter()
			.all(|v| v.is_finite() && *v >= 0.0);
		finite && self.p95_ms <= self.p99_ms && self.samples > 0
	}
}

/// A known problem of the title on this engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownIssue {
	pub id: String,
	pub summary: String,
	pub subsystem: String,
	pub severity: String,
}

/// The first level that is not evidenced, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstFailing {
	#[serde(with = "level_text")]
	pub level: CompatLevel,
	pub reason: String,
}

/// Counts taken from `analysis.json` (SDD-040 section 10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisSummary {
	pub total_words: u64,
	pub iop_module_count: u64,
	pub warning_count: u64,
	pub criteria_satisfied: bool,
}

/// Facts of the build that the report covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildSummary {
	pub outcome: String,
	pub stages_ok: u32,
	pub stages_total: u32,
	pub duration_ms: u64,
	pub finished_at: String,
}

/// One run of the build, from `runs.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSummary {
	pub started_at: String,
	pub duration_ms: u64,
	pub exit_code: Option<i32>,
}

/// `compat-report.json`: SDD-000 section 11.6, plus the optional keys of decision D-2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompatReport {
	pub schema_version: u32,
	pub game_id: String,
	/// RFC 3339 UTC.
	pub generated_at: String,
	pub tool_version: String,
	pub disc: DiscInfo,
	pub build_id: String,
	pub engine: ManifestEngine,
	/// The highest evidenced level.
	#[serde(with = "level_text")]
	pub level: CompatLevel,
	pub levels: Vec<LevelRecord>,
	/// Always null in v0.1.0: no counter exists, so the value is "not measured".
	pub fallback_fraction: Option<f64>,
	/// As in the build manifest.
	pub fallback_kind: String,
	pub environment: Environment,
	pub frame_time: Option<FrameTime>,
	pub known_issues: Vec<KnownIssue>,
	pub next_steps: Vec<String>,
	/// Optional keys; readers ignore them when unknown.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub first_failing: Option<FirstFailing>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub analysis_summary: Option<AnalysisSummary>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub build_summary: Option<BuildSummary>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub run_summaries: Vec<RunSummary>,
}

#[cfg(test)]
pub(crate) fn sample_report() -> CompatReport {
	CompatReport {
		schema_version: REPORT_SCHEMA_VERSION,
		game_id: "SLUS-21672".into(),
		generated_at: "2026-11-28T12:00:00Z".into(),
		tool_version: "0.0.0".into(),
		disc: DiscInfo {
			region: "NTSC-U".into(),
			disc_version: None,
			media: "dvd".into(),
		},
		build_id: "bld-20261128T120000Z-a1b2c3d4".into(),
		engine: ManifestEngine {
			kind: "native-recomp".into(),
			commit: "a".repeat(40),
			toolchain_manifest_sha256: "b".repeat(64),
		},
		level: CompatLevel::new(3).unwrap(),
		levels: vec![LevelRecord {
			level: CompatLevel::new(3).unwrap(),
			confirmed_at: "2026-11-28T12:00:07Z".into(),
			method: Method::Automated,
			evidence: serde_json::json!({"artifact": "build-manifest.json"}),
			notes: None,
		}],
		fallback_fraction: None,
		fallback_kind: "none".into(),
		environment: Environment {
			os: "test".into(),
			arch: "test".into(),
			gpu_class: "not measured".into(),
			backend: "not measured".into(),
		},
		frame_time: None,
		known_issues: Vec::new(),
		next_steps: Vec::new(),
		first_failing: None,
		analysis_summary: None,
		build_summary: None,
		run_summaries: Vec::new(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn keys(value: &Value) -> Vec<String> {
		let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
		keys.sort();
		keys
	}

	#[test]
	fn serialised_keys_equal_the_field_list_of_sdd_000_section_11_6() {
		let value = serde_json::to_value(sample_report()).unwrap();
		let mut expected = [
			"schema_version",
			"game_id",
			"generated_at",
			"tool_version",
			"disc",
			"build_id",
			"engine",
			"level",
			"levels",
			"fallback_fraction",
			"fallback_kind",
			"environment",
			"frame_time",
			"known_issues",
			"next_steps",
		]
		.map(String::from)
		.to_vec();
		expected.sort();
		assert_eq!(keys(&value), expected);
		assert_eq!(value["schema_version"], 1);
		assert_eq!(value["level"], "C3");
		assert_eq!(value["levels"][0]["level"], "C3");
		assert_eq!(
			keys(&value["levels"][0]),
			["confirmed_at", "evidence", "level", "method", "notes"]
		);
		assert_eq!(keys(&value["disc"]), ["disc_version", "media", "region"]);
		assert_eq!(
			keys(&value["environment"]),
			["arch", "backend", "gpu_class", "os"]
		);
		assert!(value["fallback_fraction"].is_null());
		assert!(value["frame_time"].is_null());
	}

	#[test]
	fn method_strings_are_automated_and_manual() {
		assert_eq!(Method::Automated.as_str(), "automated");
		assert_eq!(Method::Manual.as_str(), "manual");
		assert_eq!(serde_json::to_value(Method::Manual).unwrap(), "manual");
		assert_eq!(
			serde_json::to_value(Method::Automated).unwrap(),
			"automated"
		);
	}

	#[test]
	fn optional_keys_appear_only_when_filled_and_round_trip() {
		let mut report = sample_report();
		report.analysis_summary = Some(AnalysisSummary {
			total_words: 8,
			iop_module_count: 0,
			warning_count: 0,
			criteria_satisfied: true,
		});
		report.run_summaries = vec![RunSummary {
			started_at: "2026-11-28T12:01:00Z".into(),
			duration_ms: 5,
			exit_code: Some(0),
		}];
		report.first_failing = Some(FirstFailing {
			level: CompatLevel::new(4).unwrap(),
			reason: "no evidence".into(),
		});
		let value = serde_json::to_value(&report).unwrap();
		for key in ["analysis_summary", "run_summaries", "first_failing"] {
			assert!(value.get(key).is_some(), "{key}");
		}
		assert!(value.get("build_summary").is_none());
		let back: CompatReport = serde_json::from_value(value).unwrap();
		assert_eq!(back, report);
	}

	#[test]
	fn a_level_outside_c0_to_c9_is_rejected_on_read() {
		let mut value = serde_json::to_value(sample_report()).unwrap();
		value["level"] = Value::from("C10");
		assert!(serde_json::from_value::<CompatReport>(value).is_err());
	}

	#[test]
	fn frame_time_must_be_finite_ordered_and_sampled() {
		let ok = FrameTime {
			mean_ms: 16.6,
			p95_ms: 20.0,
			p99_ms: 25.0,
			samples: 100,
		};
		assert!(ok.is_plausible());
		let no_samples = FrameTime {
			samples: 0,
			..ok.clone()
		};
		assert!(!no_samples.is_plausible());
		let nan = FrameTime {
			mean_ms: f64::NAN,
			..ok.clone()
		};
		assert!(!nan.is_plausible());
		let unordered = FrameTime { p95_ms: 30.0, ..ok };
		assert!(!unordered.is_plausible());
	}
}
