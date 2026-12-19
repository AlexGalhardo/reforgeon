//! The Markdown rendering of a report: a fixed template, no template engine.
//!
//! The text depends only on the report value, so two renderings are byte-identical. Lines end
//! with `\n` on every platform.

use std::fmt::Write as _;

use serde_json::Value;

use super::types::{CompatReport, Method};

const NOT_MEASURED: &str = "not measured";

fn evidence_summary(evidence: &Value) -> String {
	let Some(map) = evidence.as_object() else {
		return NOT_MEASURED.to_owned();
	};
	if map.is_empty() {
		return "none".to_owned();
	}
	let mut entries: Vec<(&str, &Value)> = map.iter().map(|(k, v)| (k.as_str(), v)).collect();
	entries.sort_by_key(|(k, _)| *k);
	entries
		.into_iter()
		.map(|(key, value)| format!("{key} = {}", scalar(value)))
		.collect::<Vec<_>>()
		.join(", ")
}

fn scalar(value: &Value) -> String {
	match value {
		Value::Null => NOT_MEASURED.to_owned(),
		Value::String(text) => text.clone(),
		Value::Object(map) => {
			let mut entries: Vec<(&str, &Value)> =
				map.iter().map(|(k, v)| (k.as_str(), v)).collect();
			entries.sort_by_key(|(k, _)| *k);
			let inner: Vec<String> = entries
				.into_iter()
				.map(|(k, v)| format!("{k} = {}", scalar(v)))
				.collect();
			format!("({})", inner.join(", "))
		}
		other => other.to_string(),
	}
}

fn cell(text: &str) -> String {
	text.replace('|', "/")
}

/// Renders `report` with the fixed template.
#[must_use]
pub fn render_markdown(report: &CompatReport) -> String {
	let mut out = String::new();
	// Writing to a String cannot fail.
	let _ = write_report(&mut out, report);
	out
}

fn write_report(out: &mut String, r: &CompatReport) -> std::fmt::Result {
	writeln!(out, "# Compatibility report: {}", r.game_id)?;
	writeln!(out)?;
	writeln!(
		out,
		"Generated at {} by version {}.",
		r.generated_at, r.tool_version
	)?;
	writeln!(out)?;
	writeln!(out, "## Summary")?;
	writeln!(out)?;
	writeln!(out, "| Item | Value |")?;
	writeln!(out, "| --- | --- |")?;
	writeln!(out, "| Highest evidenced level | {} |", r.level)?;
	match &r.first_failing {
		Some(f) => writeln!(
			out,
			"| First failing level | {}: {} |",
			f.level,
			cell(&f.reason)
		)?,
		None => writeln!(out, "| First failing level | none |")?,
	}
	writeln!(out, "| Build | {} |", r.build_id)?;
	writeln!(
		out,
		"| Engine | {} {} (toolchain {}) |",
		r.engine.kind, r.engine.commit, r.engine.toolchain_manifest_sha256
	)?;
	writeln!(out, "| Region | {} |", r.disc.region)?;
	writeln!(
		out,
		"| Disc version | {} |",
		r.disc.disc_version.as_deref().unwrap_or("none")
	)?;
	writeln!(out, "| Media | {} |", r.disc.media)?;
	writeln!(out, "| Fallback kind | {} |", r.fallback_kind)?;
	match r.fallback_fraction {
		Some(f) => writeln!(out, "| Fallback fraction | {f} |")?,
		None => writeln!(out, "| Fallback fraction | {NOT_MEASURED} |")?,
	}
	writeln!(
		out,
		"| Environment | {} {}, GPU class {}, backend {} |",
		r.environment.os, r.environment.arch, r.environment.gpu_class, r.environment.backend
	)?;
	writeln!(out)?;
	writeln!(
		out,
		"A fallback to an emulator is not a successful static recompilation. Values shown as \"{NOT_MEASURED}\" were not measured."
	)?;
	writeln!(out)?;
	write_levels(out, r)?;
	write_details(out, r)?;
	write_blocks(out, r)
}

fn write_levels(out: &mut String, r: &CompatReport) -> std::fmt::Result {
	writeln!(out, "## Levels")?;
	for record in &r.levels {
		writeln!(out)?;
		writeln!(out, "### {}", record.level)?;
		writeln!(out)?;
		let how = match record.method {
			Method::Automated => "automated, measured from stored files or a scripted run",
			Method::Manual => "manual, recorded by a person, not measured",
		};
		writeln!(out, "- Method: {how}")?;
		writeln!(out, "- Confirmed at: {}", record.confirmed_at)?;
		writeln!(out, "- Evidence: {}", evidence_summary(&record.evidence))?;
		writeln!(
			out,
			"- Notes: {}",
			record.notes.as_deref().unwrap_or("none")
		)?;
	}
	Ok(())
}

fn write_details(out: &mut String, r: &CompatReport) -> std::fmt::Result {
	writeln!(out)?;
	writeln!(out, "## Frame time")?;
	writeln!(out)?;
	match &r.frame_time {
		Some(f) => writeln!(
			out,
			"Mean {} ms, 95th percentile {} ms, 99th percentile {} ms, {} samples.",
			f.mean_ms, f.p95_ms, f.p99_ms, f.samples
		)?,
		None => writeln!(out, "{NOT_MEASURED}")?,
	}
	writeln!(out)?;
	writeln!(out, "## Known issues")?;
	writeln!(out)?;
	if r.known_issues.is_empty() {
		writeln!(out, "None recorded.")?;
	}
	for issue in &r.known_issues {
		writeln!(
			out,
			"- {} ({}, {}): {}",
			issue.id, issue.subsystem, issue.severity, issue.summary
		)?;
	}
	writeln!(out)?;
	writeln!(out, "## Next steps")?;
	writeln!(out)?;
	if r.next_steps.is_empty() {
		writeln!(out, "None.")?;
	}
	for step in &r.next_steps {
		writeln!(out, "- {step}")?;
	}
	Ok(())
}

fn write_blocks(out: &mut String, r: &CompatReport) -> std::fmt::Result {
	if let Some(a) = &r.analysis_summary {
		writeln!(out)?;
		writeln!(out, "## Analysis")?;
		writeln!(out)?;
		writeln!(
			out,
			"{} instruction words, {} IOP modules, {} warnings, criteria satisfied: {}.",
			a.total_words, a.iop_module_count, a.warning_count, a.criteria_satisfied
		)?;
	}
	if let Some(b) = &r.build_summary {
		writeln!(out)?;
		writeln!(out, "## Build")?;
		writeln!(out)?;
		writeln!(
			out,
			"Outcome {}, {} of {} stages ok, {} ms, finished at {}.",
			b.outcome, b.stages_ok, b.stages_total, b.duration_ms, b.finished_at
		)?;
	}
	if !r.run_summaries.is_empty() {
		writeln!(out)?;
		writeln!(out, "## Runs")?;
		writeln!(out)?;
		for run in &r.run_summaries {
			let code = run
				.exit_code
				.map_or_else(|| NOT_MEASURED.to_owned(), |c| c.to_string());
			writeln!(
				out,
				"- Started at {}, {} ms, exit code {code}",
				run.started_at, run.duration_ms
			)?;
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::super::cumulative::level;
	use super::super::types::{LevelRecord, sample_report};
	use super::*;

	fn c3() -> CompatReport {
		let mut r = sample_report();
		r.levels = vec![LevelRecord {
			level: level(3),
			confirmed_at: "2026-11-28T12:00:07Z".into(),
			method: Method::Automated,
			evidence: json!({"artifact": "build-manifest.json", "stages_ok": 6}),
			notes: None,
		}];
		r
	}

	fn c4() -> CompatReport {
		let mut r = c3();
		r.level = level(4);
		r.levels.push(LevelRecord {
			level: level(4),
			confirmed_at: "2026-11-28T13:00:00Z".into(),
			method: Method::Manual,
			evidence: json!({"frames_sampled": 120, "non_black_frames": 90, "aborted": false}),
			notes: Some("menu appears".into()),
		});
		r
	}

	#[test]
	fn two_renderings_are_byte_identical() {
		assert_eq!(render_markdown(&c4()), render_markdown(&c4()));
	}

	#[test]
	fn a_null_fallback_fraction_and_frame_time_render_as_not_measured() {
		let text = render_markdown(&c3());
		assert!(text.contains("| Fallback fraction | not measured |"));
		assert!(text.contains("## Frame time\n\nnot measured\n"));
		assert!(
			text.contains("A fallback to an emulator is not a successful static recompilation.")
		);
	}

	#[test]
	fn attested_levels_say_recorded_by_a_person() {
		let text = render_markdown(&c4());
		assert!(text.contains("- Method: manual, recorded by a person, not measured"));
		assert!(text.contains("- Method: automated, measured"));
	}

	#[test]
	fn the_c3_report_matches_the_golden_text() {
		assert_eq!(render_markdown(&c3()), GOLDEN_C3);
	}

	#[test]
	fn the_attested_c4_report_matches_the_golden_text() {
		assert_eq!(render_markdown(&c4()), GOLDEN_C4);
	}

	#[test]
	fn text_uses_newlines_only() {
		assert!(!render_markdown(&c4()).contains('\r'));
	}

	const GOLDEN_C3: &str = r#"# Compatibility report: SLUS-21672

Generated at 2026-11-28T12:00:00Z by version 0.0.0.

## Summary

| Item | Value |
| --- | --- |
| Highest evidenced level | C3 |
| First failing level | none |
| Build | bld-20261128T120000Z-a1b2c3d4 |
| Engine | native-recomp aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa (toolchain bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) |
| Region | NTSC-U |
| Disc version | none |
| Media | dvd |
| Fallback kind | none |
| Fallback fraction | not measured |
| Environment | test test, GPU class not measured, backend not measured |

A fallback to an emulator is not a successful static recompilation. Values shown as "not measured" were not measured.

## Levels

### C3

- Method: automated, measured from stored files or a scripted run
- Confirmed at: 2026-11-28T12:00:07Z
- Evidence: artifact = build-manifest.json, stages_ok = 6
- Notes: none

## Frame time

not measured

## Known issues

None recorded.

## Next steps

None.
"#;
	const GOLDEN_C4: &str = r#"# Compatibility report: SLUS-21672

Generated at 2026-11-28T12:00:00Z by version 0.0.0.

## Summary

| Item | Value |
| --- | --- |
| Highest evidenced level | C4 |
| First failing level | none |
| Build | bld-20261128T120000Z-a1b2c3d4 |
| Engine | native-recomp aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa (toolchain bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) |
| Region | NTSC-U |
| Disc version | none |
| Media | dvd |
| Fallback kind | none |
| Fallback fraction | not measured |
| Environment | test test, GPU class not measured, backend not measured |

A fallback to an emulator is not a successful static recompilation. Values shown as "not measured" were not measured.

## Levels

### C3

- Method: automated, measured from stored files or a scripted run
- Confirmed at: 2026-11-28T12:00:07Z
- Evidence: artifact = build-manifest.json, stages_ok = 6
- Notes: none

### C4

- Method: manual, recorded by a person, not measured
- Confirmed at: 2026-11-28T13:00:00Z
- Evidence: aborted = false, frames_sampled = 120, non_black_frames = 90
- Notes: menu appears

## Frame time

not measured

## Known issues

None recorded.

## Next steps

None.
"#;
}
