//! BUG-021: the report shows the word count of the stored analysis, and never shows a count
//! that is missing or invalid as zero. The analysis is the real result of `reforgeon-analysis`
//! for a synthetic program, written by `Core::analyze` and read back by `Core::report`, so a
//! difference between the name the analysis writes and the name the report reads shows here.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::{Core, CoreDeps, CoreOptions, GameId, GameRef, WordCountProblem};
use reforgeon_disc::test_support::IsoBuilder;
use serde_json::{Value, json};
use tempfile::TempDir;

#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;

#[path = "support/bounded.rs"]
mod bounded;
use bounded::WaitBounded;

const GAME: &str = "SLUS-21672";
/// The words of the synthetic program: one executable segment, so the sweep counts all of them.
const WORDS: usize = 12;

struct Env {
	_dir: TempDir,
	core: Core,
	id: GameId,
}

fn env() -> Env {
	let dir = tempfile::tempdir().expect("temp dir");
	let user = dir.path().join("user files");
	fs::create_dir_all(&user).expect("user dir");
	let image = user.join("my game.iso");
	let iso = IsoBuilder::new()
		.boot_bytes(
			ElfBuilder::new()
				.exec_segment(0x0010_0000, &[0_u32; WORDS])
				.build(),
		)
		.build();
	fs::write(&image, iso).expect("image");
	let core = Core::open_with(
		CoreOptions {
			data_dir: dir.path().join("data"),
			offline: false,
		},
		CoreDeps::default(),
	)
	.expect("open");
	core.library_add(&image)
		.expect("submit")
		.wait_bounded()
		.expect("added");
	Env {
		_dir: dir,
		core,
		id: GameId::new(GAME).expect("id"),
	}
}

fn analyzed_and_built(env: &Env) -> String {
	env.core
		.analyze(&GameRef::Id(env.id.clone()))
		.expect("submit")
		.wait_bounded()
		.expect("analysis");
	env.core
		.build(&GameRef::Id(env.id.clone()), player::options())
		.expect("submit")
		.wait_bounded()
		.expect("build");
	env.core
		.library()
		.get(&env.id)
		.expect("entry")
		.latest_build_id
		.expect("latest build")
}

fn analysis_path(env: &Env) -> PathBuf {
	env.core.layout().analysis_path(&env.id)
}

fn stored_analysis(env: &Env) -> Value {
	serde_json::from_slice(&fs::read(analysis_path(env)).expect("analysis.json")).expect("json")
}

fn store_analysis(env: &Env, doc: &Value) {
	fs::write(
		analysis_path(env),
		serde_json::to_vec(doc).expect("serialise"),
	)
	.expect("write analysis.json");
}

/// The job result, the report JSON and the report Markdown of the latest build.
fn report(env: &Env, build: &str) -> (Value, Value, String) {
	let result = env
		.core
		.report(&env.id)
		.expect("submit")
		.wait_bounded()
		.expect("report job")
		.0;
	let dir = env.core.layout().reports_dir(&env.id);
	let json = serde_json::from_slice(&fs::read(dir.join(format!("{build}.json"))).expect("json"))
		.expect("report json");
	let markdown = fs::read_to_string(dir.join(format!("{build}.md"))).expect("markdown");
	(result, json, markdown)
}

/// The report of an analysis whose stored file was changed by `edit`.
fn report_after(edit: impl FnOnce(&mut Value)) -> (Value, Value, String) {
	let env = env();
	let build = analyzed_and_built(&env);
	let mut doc = stored_analysis(&env);
	edit(&mut doc);
	store_analysis(&env, &doc);
	report(&env, &build)
}

#[test]
fn the_report_shows_the_exact_word_count_of_a_real_analysis() {
	let env = env();
	let build = analyzed_and_built(&env);
	// What the analysis really wrote: the precondition of the test.
	assert_eq!(
		stored_analysis(&env)["instruction_stats"]["words_swept"],
		WORDS
	);
	let (result, json, markdown) = report(&env, &build);
	assert_eq!(result["level"], "C3");
	assert_eq!(json["analysis_summary"]["total_words"], WORDS);
	assert_eq!(json["analysis_summary"]["criteria_satisfied"], true);
	assert!(
		markdown.contains(&format!("{WORDS} instruction words")),
		"{markdown}"
	);
	assert!(!markdown.contains("0 instruction words"), "{markdown}");
}

/// A count that must not be taken for a number of words: what the stored file holds and why.
fn bad_counts() -> Vec<(&'static str, Option<Value>, WordCountProblem)> {
	use WordCountProblem::{Missing, NotACount};
	vec![
		("missing", None, Missing),
		("null", Some(Value::Null), NotACount),
		("negative", Some(json!(-12)), NotACount),
		("text", Some(json!("12")), NotACount),
		("fraction", Some(json!(12.5)), NotACount),
		("object", Some(json!({"n": 12})), NotACount),
		(
			"above the largest u64",
			Some(json!(18_446_744_073_709_551_616.0)),
			NotACount,
		),
	]
}

fn set_count(doc: &mut Value, count: Option<&Value>) {
	let stats = doc
		.get_mut("instruction_stats")
		.and_then(Value::as_object_mut)
		.expect("instruction_stats");
	match count {
		Some(value) => stats.insert("words_swept".to_owned(), value.clone()),
		None => stats.remove("words_swept"),
	};
}

fn assert_no_count_shown(
	case: &str,
	problem: WordCountProblem,
	result: &Value,
	json: &Value,
	markdown: &str,
) {
	assert_eq!(result["level"], "C1", "{case}: no C2 without a count");
	assert_eq!(result["first_failing"]["level"], "C2", "{case}");
	let reason = result["first_failing"]["reason"].as_str().expect("reason");
	assert!(
		!reason.contains("is missing"),
		"{case}: the reason must not say the file is missing: {reason}"
	);
	assert_eq!(reason, problem.reason(), "{case}");
	assert!(
		json.get("analysis_summary").is_none_or(Value::is_null),
		"{case}: a bad count is not shown: {json}"
	);
	assert!(
		!markdown.contains("instruction words"),
		"{case}: {markdown}"
	);
	assert!(!markdown.contains("## Analysis"), "{case}: {markdown}");
}

#[test]
fn a_missing_or_invalid_count_is_not_shown_as_zero_and_gives_no_c2() {
	for (case, count, problem) in bad_counts() {
		let (result, json, markdown) = report_after(|doc| set_count(doc, count.as_ref()));
		assert_no_count_shown(case, problem, &result, &json, &markdown);
	}
}

#[test]
fn a_missing_instruction_stats_block_is_not_shown_as_zero_and_gives_no_c2() {
	let (result, json, markdown) = report_after(|doc| {
		doc.as_object_mut()
			.expect("object")
			.remove("instruction_stats");
	});
	assert_no_count_shown(
		"no block",
		WordCountProblem::Missing,
		&result,
		&json,
		&markdown,
	);
}

#[test]
fn the_old_name_total_words_is_not_read() {
	let (result, json, markdown) = report_after(|doc| {
		set_count(doc, None);
		doc["instruction_stats"]["total_words"] = json!(WORDS);
	});
	assert_no_count_shown(
		"old name",
		WordCountProblem::Missing,
		&result,
		&json,
		&markdown,
	);
}

#[test]
fn a_zero_count_with_satisfied_criteria_gives_no_c2() {
	let (result, json, markdown) = report_after(|doc| set_count(doc, Some(&json!(0))));
	assert_no_count_shown(
		"zero and satisfied",
		WordCountProblem::ZeroButSatisfied,
		&result,
		&json,
		&markdown,
	);
}

#[test]
fn a_zero_count_with_unsatisfied_criteria_is_a_correct_result_and_is_shown() {
	let (result, json, markdown) = report_after(|doc| {
		set_count(doc, Some(&json!(0)));
		doc["evidence"]["satisfied"] = json!(false);
	});
	assert_eq!(result["level"], "C1");
	assert_eq!(
		result["first_failing"]["reason"],
		"the analysis criteria are not satisfied"
	);
	assert_eq!(json["analysis_summary"]["total_words"], 0);
	assert_eq!(json["analysis_summary"]["criteria_satisfied"], false);
	assert!(markdown.contains("0 instruction words"), "{markdown}");
}

#[test]
fn hostile_text_in_the_stored_analysis_gives_no_c2_and_is_not_repeated() {
	let env = env();
	let build = analyzed_and_built(&env);
	let good = fs::read_to_string(analysis_path(&env)).expect("analysis.json");
	let open = good.trim_end().strip_suffix('}').expect("object");
	let mark = "PRIVATE-MARK";
	let bad = [
		format!(r#"{open},"instruction_stats":{{"words_swept":"{mark}"}}}}"#),
		format!(r#"{open},"instruction_stats":{{"{mark}":12}}}}"#),
		format!(r#"{open},"instruction_stats":{{"words_swept":12,"words_swept":0}}}}"#),
		format!(r#"{open},"instruction_stats":{{"words_swept":12.0}}}}"#),
		format!(r#"{open},"evidence":{{"satisfied":false}}}}"#),
		format!(r#"{open},"evidence":{{"satisfied":"{mark}"}}}}"#),
		format!("{open},\"x\":{}{}}}", "[".repeat(5000), "]".repeat(5000)),
		format!("{good}{}", " ".repeat(8 * 1024 * 1024)),
	];
	for text in bad {
		fs::write(analysis_path(&env), &text).expect("write analysis.json");
		let (result, json, markdown) = report(&env, &build);
		let shown: String = text.chars().rev().take(100).collect();
		assert_eq!(result["level"], "C1", "{shown}");
		let entry = env.core.library().get(&env.id).expect("entry");
		assert_eq!(entry.compat_level.number(), 1, "{shown}");
		for out in [&result.to_string(), &json.to_string(), &markdown] {
			assert!(!out.contains(mark), "{out}");
		}
	}
	fs::write(analysis_path(&env), &good).expect("restore");
	assert_eq!(report(&env, &build).0["level"], "C3");
}

#[test]
fn a_stale_image_hash_still_says_stale_and_a_missing_file_still_says_missing() {
	let (result, _, _) = report_after(|doc| {
		doc["image_sha256"] = json!("f".repeat(64));
		set_count(doc, None);
	});
	assert_eq!(
		result["first_failing"]["reason"],
		"analysis.json is stale: it was made for a different image"
	);
	let env = env();
	let _ = analyzed_and_built(&env);
	fs::remove_file(analysis_path(&env)).expect("remove");
	let result = env
		.core
		.report(&env.id)
		.expect("submit")
		.wait_bounded()
		.expect("report job")
		.0;
	assert_eq!(
		result["first_failing"]["reason"],
		"analysis.json is missing"
	);
}

/// The core's `analyze` job sets C2 itself, from the result in memory. The analysis sets
/// `satisfied` only when the sweep read words, so the count and the level cannot disagree there.
fn env_with_program(words: &[u32]) -> Env {
	let dir = tempfile::tempdir().expect("temp dir");
	let user = dir.path().join("user files");
	fs::create_dir_all(&user).expect("user dir");
	let image = user.join("my game.iso");
	let iso = IsoBuilder::new()
		.boot_bytes(ElfBuilder::new().exec_segment(0x0010_0000, words).build())
		.build();
	fs::write(&image, iso).expect("image");
	let core = Core::open_with(
		CoreOptions {
			data_dir: dir.path().join("data"),
			offline: false,
		},
		CoreDeps::default(),
	)
	.expect("open");
	core.library_add(&image)
		.expect("submit")
		.wait_bounded()
		.expect("added");
	Env {
		_dir: dir,
		core,
		id: GameId::new(GAME).expect("id"),
	}
}

fn level_after_analyze(env: &Env) -> (u8, Value) {
	env.core
		.analyze(&GameRef::Id(env.id.clone()))
		.expect("submit")
		.wait_bounded()
		.expect("analysis");
	let level = env.core.library().get(&env.id).expect("entry").compat_level;
	(level.number(), stored_analysis(env))
}

#[test]
fn the_analyze_job_gives_c2_only_for_a_program_with_words() {
	let (level, doc) = level_after_analyze(&env_with_program(&[0_u32; WORDS]));
	assert_eq!(doc["instruction_stats"]["words_swept"], WORDS);
	assert_eq!(doc["evidence"]["satisfied"], true);
	assert_eq!(level, 2);

	let (level, doc) = level_after_analyze(&env_with_program(&[]));
	assert_eq!(doc["instruction_stats"]["words_swept"], 0);
	assert_eq!(doc["evidence"]["satisfied"], false);
	assert_eq!(level, 1, "no C2 from a count of zero");
}
