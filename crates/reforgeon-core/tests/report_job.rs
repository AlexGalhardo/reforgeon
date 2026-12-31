//! `Core::report` and `Core::attest` on builds made with the fake player.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::{
	CompatLevel, Core, CoreDeps, CoreOptions, EvidenceKind, GameId, GameRef, GameState,
	HasErrorCode, JobHandle, Method, NewEvidence,
};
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

struct Env {
	dir: TempDir,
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
				.exec_segment(0x0010_0000, &[0_u32; 8])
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
		dir,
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

fn state(env: &Env) -> GameState {
	env.core.library().get(&env.id).expect("entry").state
}

fn level(n: u8) -> CompatLevel {
	CompatLevel::new(n).expect("level")
}

fn reports_dir(env: &Env) -> PathBuf {
	env.core.layout().reports_dir(&env.id)
}

fn report(env: &Env) -> Result<Value, reforgeon_core::CoreError> {
	env.core
		.report(&env.id)
		.expect("submit")
		.wait_bounded()
		.map(|r| r.0)
}

fn first_frame(build: &str) -> NewEvidence {
	NewEvidence {
		build_id: build.to_owned(),
		level: level(4),
		kind: EvidenceKind::FirstFrame,
		method: Method::Manual,
		evidence: json!({"frames_sampled": 120, "non_black_frames": 90, "aborted": false}),
		notes: Some("menu appears".into()),
	}
}

fn collect(sub: &reforgeon_core::Subscription, job: &JobHandle) -> Vec<Value> {
	let id = job.id().as_str().to_owned();
	let deadline = Instant::now() + Duration::from_secs(30);
	let mut out = Vec::new();
	while Instant::now() < deadline {
		let Some(event) = sub.recv_timeout(Duration::from_millis(100)) else {
			continue;
		};
		let json = event.to_json();
		if json["job_id"] != id.as_str() {
			continue;
		}
		let end = matches!(json["event"].as_str(), Some("job.finished" | "job.failed"));
		out.push(json);
		if end {
			return out;
		}
	}
	let terminal = out
		.last()
		.is_some_and(|e| matches!(e["event"].as_str(), Some("job.finished" | "job.failed")));
	assert!(
		terminal,
		"no terminal event within 30 s; collected: {out:?}"
	);
	out
}

#[test]
fn a_built_game_reports_c3_and_stays_built() {
	let env = env();
	let build = analyzed_and_built(&env);
	let result = report(&env).expect("report");
	assert_eq!(result["level"], "C3");
	assert_eq!(result["first_failing"]["level"], "C4");
	assert_eq!(
		result["paths"]["json"],
		format!("games/{GAME}/reports/{build}.json")
	);
	assert_eq!(
		result["paths"]["markdown"],
		format!("games/{GAME}/reports/{build}.md")
	);
	let json: Value = serde_json::from_slice(
		&fs::read(reports_dir(&env).join(format!("{build}.json"))).expect("json file"),
	)
	.expect("json");
	assert_eq!(json["level"], "C3");
	assert_eq!(json["schema_version"], 2);
	assert_eq!(json["fallback_fraction"], Value::Null);
	let markdown = fs::read_to_string(reports_dir(&env).join(format!("{build}.md"))).expect("md");
	assert!(markdown.contains("not measured"));
	assert_eq!(state(&env), GameState::Built);
	assert_eq!(
		env.core.library().get(&env.id).expect("entry").compat_level,
		level(3)
	);
}

#[test]
fn an_attested_c4_record_raises_the_report_and_the_state() {
	let env = env();
	let build = analyzed_and_built(&env);
	report(&env).expect("first report");
	env.core
		.attest(&env.id, first_frame(&build))
		.expect("attest");
	let result = report(&env).expect("second report");
	assert_eq!(result["level"], "C4");
	assert_eq!(state(&env), GameState::Experimental);
	let json: Value = serde_json::from_slice(
		&fs::read(reports_dir(&env).join(format!("{build}.json"))).expect("json file"),
	)
	.expect("json");
	assert_eq!(json["levels"][3]["method"], "manual");
	assert_eq!(json["level"], "C4");
	// The previous generation of the JSON is kept as a backup.
	assert!(
		reports_dir(&env)
			.join(format!("{build}.json.bak"))
			.is_file()
	);
	assert_eq!(
		env.core
			.evidence_records(&env.id)
			.expect("read")
			.records
			.len(),
		1
	);
	assert_eq!(
		env.core.library().get(&env.id).expect("entry").compat_level,
		level(4)
	);
}

#[test]
fn a_c6_record_without_c4_and_c5_does_not_move_the_game() {
	let env = env();
	let build = analyzed_and_built(&env);
	env.core
		.attest(
			&env.id,
			NewEvidence {
				build_id: build,
				level: level(6),
				kind: EvidenceKind::Gameplay,
				method: Method::Manual,
				evidence: json!({"source": "tester_record", "reference": "form-1", "aborted": false}),
				notes: None,
			},
		)
		.expect("attest");
	let result = report(&env).expect("report");
	assert_eq!(result["level"], "C3");
	assert!(
		result["first_failing"]["reason"]
			.as_str()
			.expect("reason")
			.contains("higher level exists")
	);
	assert_eq!(state(&env), GameState::Built);
}

#[test]
fn an_unsupported_record_moves_a_built_game_to_unsupported_only_on_report() {
	let env = env();
	let build = analyzed_and_built(&env);
	env.core
		.attest(
			&env.id,
			NewEvidence {
				build_id: build,
				level: level(0),
				kind: EvidenceKind::Unsupported,
				method: Method::Manual,
				evidence: json!({"reason": "boot loops"}),
				notes: None,
			},
		)
		.expect("attest");
	assert_eq!(state(&env), GameState::Built);
	report(&env).expect("report");
	assert_eq!(state(&env), GameState::Unsupported);
}

#[test]
fn an_emulator_fallback_is_never_reported_as_c3() {
	let env = env();
	let build = analyzed_and_built(&env);
	// No build of this release falls back to an emulator, so the manifest is edited.
	let manifest = env
		.core
		.layout()
		.builds_dir(&env.id)
		.join(&build)
		.join("build-manifest.json");
	let text = fs::read_to_string(&manifest).expect("manifest");
	let edited = text.replace("\"interpreter\"", "\"emulator\"");
	assert_ne!(edited, text, "the manifest records its fallback kind");
	fs::write(&manifest, edited).expect("edit");
	let result = report(&env).expect("report");
	assert_eq!(result["level"], "C2");
	assert_eq!(result["first_failing"]["level"], "C3");
	let json: Value = serde_json::from_slice(
		&fs::read(reports_dir(&env).join(format!("{build}.json"))).expect("json file"),
	)
	.expect("json");
	assert_eq!(json["fallback_kind"], "emulator");
	assert_eq!(json["known_issues"][0]["id"], "fallback-emulator");
	let markdown = fs::read_to_string(reports_dir(&env).join(format!("{build}.md"))).expect("md");
	assert!(markdown.contains("not a successful static recompilation"));
}

#[test]
fn a_game_without_a_build_cannot_be_reported() {
	let env = env();
	let err = env.core.report(&env.id).err().expect("refused");
	assert_eq!(err.code(), Some("RF-LIB-004"));
	let unknown = GameId::new("SLES-12345").expect("id");
	let err = env.core.report(&unknown).err().expect("refused");
	assert_eq!(err.code(), Some("RF-LIB-001"));
	let written = fs::read_dir(reports_dir(&env)).map_or(0, |d| d.flatten().count());
	assert_eq!(written, 0);
}

#[test]
fn the_json_is_written_only_after_the_markdown() {
	let env = env();
	let build = analyzed_and_built(&env);
	// A folder where the Markdown file must go makes that write fail.
	fs::create_dir_all(reports_dir(&env).join(format!("{build}.md"))).expect("blocker");
	let err = report(&env).expect_err("the job fails");
	assert_eq!(err.code(), Some("RF-IO-005"));
	assert!(!reports_dir(&env).join(format!("{build}.json")).exists());
	assert_eq!(state(&env), GameState::Built);
}

#[test]
fn the_job_emits_started_and_exactly_one_terminal_event() {
	let env = env();
	analyzed_and_built(&env);
	let sub = env.core.subscribe();
	let handle = env.core.report(&env.id).expect("submit");
	let events = collect(&sub, &handle);
	handle.wait_bounded().expect("report");
	let names: Vec<&str> = events
		.iter()
		.filter_map(|e| e["event"].as_str())
		.filter(|n| *n != "job.progress" && *n != "job.log")
		.collect();
	assert_eq!(names, ["job.started", "job.finished"]);
	assert_eq!(events[0]["kind"], "report");
	let finished = events.last().expect("terminal");
	assert_eq!(finished["state"], "succeeded");
	assert_eq!(finished["result"]["level"], "C3");
}

#[test]
fn attest_refuses_what_cannot_support_a_level() {
	let env = env();
	let build = analyzed_and_built(&env);
	// All frames black.
	let mut black = first_frame(&build);
	black.evidence = json!({"frames_sampled": 5, "non_black_frames": 0, "aborted": false});
	assert_eq!(
		env.core.attest(&env.id, black).expect_err("black").code(),
		Some("RF-CFG-002")
	);
	// A build that does not exist.
	let missing = first_frame("bld-20200101T000000Z-deadbeef");
	assert_eq!(
		env.core
			.attest(&env.id, missing)
			.expect_err("missing")
			.code(),
		Some("RF-LIB-004")
	);
	// A game that is not in the library.
	let unknown = GameId::new("SLES-12345").expect("id");
	assert_eq!(
		env.core
			.attest(&unknown, first_frame(&build))
			.expect_err("unknown")
			.code(),
		Some("RF-LIB-001")
	);
	assert_eq!(
		env.core
			.evidence_records(&env.id)
			.expect("read")
			.records
			.len(),
		0
	);
}

#[test]
fn the_end_to_end_output_holds_no_host_path_or_image_hash() {
	let env = env();
	let build = analyzed_and_built(&env);
	env.core
		.attest(&env.id, first_frame(&build))
		.expect("attest");
	report(&env).expect("report");
	let hash = env.core.library().get(&env.id).expect("entry").image_sha256;
	let root = env.dir.path().to_string_lossy().into_owned();
	for name in [format!("{build}.json"), format!("{build}.md")] {
		let text = fs::read_to_string(reports_dir(&env).join(&name)).expect("file");
		for poison in [
			root.as_str(),
			&root.replace('\\', "/"),
			hash.as_str(),
			"my game",
			"user files",
			"SLUS_216",
			"\\",
		] {
			assert!(!text.contains(poison), "{name} leaks {poison:?}");
		}
		assert!(!text.contains('\r'));
	}
}

fn attest_kind(env: &Env, build: &str, n: u8, kind: EvidenceKind, evidence: Value) {
	env.core
		.attest(
			&env.id,
			NewEvidence {
				build_id: build.to_owned(),
				level: level(n),
				kind,
				method: Method::Manual,
				evidence,
				notes: None,
			},
		)
		.expect("attest");
}

/// Pins the current outcome, not a decision. SDD-000 section 3.2 lists no transition from
/// `experimental` to `playable`, so a C6 report for an experimental game keeps the state
/// and logs a WARN while `compat_level` reads C6. Open question for the maintainers: should
/// the table gain that transition? If it does, this test must change deliberately.
#[test]
fn an_experimental_game_reaching_c6_keeps_its_state_with_a_warning() {
	let env = env();
	let build = analyzed_and_built(&env);
	attest_kind(
		&env,
		&build,
		4,
		EvidenceKind::FirstFrame,
		json!({"frames_sampled": 120, "non_black_frames": 90, "aborted": false}),
	);
	report(&env).expect("c4 report");
	assert_eq!(state(&env), GameState::Experimental);
	attest_kind(
		&env,
		&build,
		5,
		EvidenceKind::MenuNavigation,
		json!({"source": "input_recording", "reference": "rec-1", "frames_changed": true, "aborted": false}),
	);
	attest_kind(
		&env,
		&build,
		6,
		EvidenceKind::Gameplay,
		json!({"source": "tester_record", "reference": "form-1", "aborted": false}),
	);

	let sub = env.core.subscribe();
	let handle = env.core.report(&env.id).expect("submit");
	let events = collect(&sub, &handle);
	let result = handle.wait_bounded().expect("report").0;

	assert_eq!(result["level"], "C6");
	assert_eq!(state(&env), GameState::Experimental);
	assert_eq!(
		env.core.library().get(&env.id).expect("entry").compat_level,
		level(6)
	);
	let warned = events.iter().any(|e| {
		e["event"] == "job.log"
			&& e["level"] == "warn"
			&& e["message"]
				.as_str()
				.is_some_and(|m| m.contains("the game state stays experimental"))
	});
	assert!(warned, "no state-stays warning in {events:?}");
}
