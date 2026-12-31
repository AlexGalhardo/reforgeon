//! Privacy of the report outputs and the golden files for C1, C2, C3 and attested C4.
//!
//! The inputs hold poison values (a host path, a volume name, the boot entry, the image hash)
//! that a careless serialisation would copy; the scan proves none of them is in any output.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;

use reforgeon_core::{
	AnalysisFacts, AnalysisSummary, BootExecutable, BuildManifest, CompatLevel, DataDirLayout,
	Environment, EvidenceKind, EvidenceRecord, EvidenceStore, Extra, GameId, HasErrorCode,
	IdentityRecord, ImageInfo, ManifestEngine, ManifestStage, Method, ReportInput, ReportMeta,
	RunSummary, build_report, render_json, render_markdown,
};
use serde_json::json;

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const BUILD: &str = "bld-20261128T120000Z-a1b2c3d4";
const STAGES: [&str; 6] = [
	"inventory",
	"lift",
	"translate",
	"link",
	"package",
	"verify",
];

struct Fixture {
	host_dir: String,
}

fn engine() -> ManifestEngine {
	ManifestEngine {
		kind: "reforgeon-ps2".into(),
		version: "0.0.0".into(),
		player_sha256: "b".repeat(64),
	}
}

impl Fixture {
	fn identity(&self) -> IdentityRecord {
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
			serial_raw: Some(format!("cdrom0:\\SLUS_216.72;1 {}", self.host_dir)),
			volume_id: Some("POISON_VOLUME".into()),
			extra: Extra::new(),
		}
	}

	fn manifest(&self, fallback: &str) -> BuildManifest {
		let stages = STAGES
			.iter()
			.enumerate()
			.map(|(i, name)| ManifestStage {
				stage: u8::try_from(i + 1).expect("stage"),
				name: (*name).into(),
				status: "ok".into(),
				duration_ms: 7,
			})
			.collect();
		let mut extra = Extra::new();
		extra.insert("log".into(), json!(format!("{}/build.log", self.host_dir)));
		BuildManifest {
			schema_version: 2,
			build_id: BUILD.into(),
			game_id: "SLUS-21672".into(),
			image_sha256: HASH.into(),
			engine: engine(),
			started_at: "2026-11-28T12:00:00Z".into(),
			finished_at: "2026-11-28T12:00:07Z".into(),
			duration_ms: 7000,
			stages,
			fallback_kind: fallback.into(),
			executable: format!("{}/Game.exe", self.host_dir),
			outcome: "succeeded".into(),
			extra,
		}
	}
}

fn analysis() -> AnalysisFacts {
	AnalysisFacts {
		image_sha256: HASH.into(),
		satisfied: true,
		analyzed_at: "2026-11-28T11:30:00Z".into(),
		summary: AnalysisSummary {
			total_words: 8,
			iop_module_count: 1,
			warning_count: 0,
			criteria_satisfied: true,
		},
		count_problem: None,
	}
}

fn run() -> RunSummary {
	RunSummary {
		started_at: "2026-11-28T12:30:00Z".into(),
		duration_ms: 1500,
		exit_code: Some(0),
	}
}

fn first_frame() -> EvidenceRecord {
	EvidenceRecord {
		game_id: "SLUS-21672".into(),
		build_id: BUILD.into(),
		engine_ref: engine(),
		level: CompatLevel::new(4).expect("level"),
		kind: EvidenceKind::FirstFrame,
		method: Method::Manual,
		recorded_at: "2026-11-28T13:00:00Z".into(),
		evidence: json!({"frames_sampled": 120, "non_black_frames": 90, "aborted": false}),
		notes: Some("menu appears".into()),
	}
}

fn meta() -> ReportMeta {
	ReportMeta {
		generated_at: "2026-11-28T14:00:00Z".into(),
		tool_version: "0.0.0-golden".into(),
		environment: Environment {
			os: "os-fixture".into(),
			arch: "arch-fixture".into(),
			gpu_class: "not measured".into(),
			backend: "not measured".into(),
		},
	}
}

fn scenarios(fx: &Fixture) -> Vec<(&'static str, ReportInput)> {
	let c1 = ReportInput {
		identity: Some(fx.identity()),
		analysis: None,
		build: Some(fx.manifest("none")),
		evidence: Vec::new(),
		runs: Vec::new(),
	};
	let c2 = ReportInput {
		analysis: Some(analysis()),
		build: Some(fx.manifest("emulator")),
		..c1.clone()
	};
	let c3 = ReportInput {
		build: Some(fx.manifest("none")),
		runs: vec![run()],
		..c2.clone()
	};
	let c4 = ReportInput {
		evidence: vec![first_frame()],
		..c3.clone()
	};
	vec![
		("report_c1", c1),
		("report_c2", c2),
		("report_c3", c3),
		("report_c4", c4),
	]
}

fn golden_path(name: &str) -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("tests/golden")
		.join(format!("{name}.json"))
}

fn fixture() -> (tempfile::TempDir, Fixture) {
	let dir = tempfile::tempdir().expect("temp dir");
	let host_dir = dir.path().to_string_lossy().into_owned();
	(dir, Fixture { host_dir })
}

fn poison(fx: &Fixture) -> Vec<String> {
	let mut items = vec![
		fx.host_dir.clone(),
		fx.host_dir.replace('\\', "/"),
		std::env::temp_dir().to_string_lossy().into_owned(),
		HASH.to_owned(),
		HASH[..16].to_owned(),
		"POISON_VOLUME".to_owned(),
		"SLUS_216".to_owned(),
		"cdrom0".to_owned(),
		"Game.exe".to_owned(),
		"build.log".to_owned(),
		".irx".to_owned(),
		".IRX".to_owned(),
		"\\".to_owned(),
	];
	for var in ["USERNAME", "USER", "LOGNAME", "COMPUTERNAME", "HOSTNAME"] {
		if let Ok(value) = std::env::var(var)
			&& value.len() >= 4
		{
			items.push(value);
		}
	}
	items
}

fn assert_private(text: &str, items: &[String], what: &str) {
	for item in items {
		assert!(!text.contains(item.as_str()), "{what} leaks {item:?}");
	}
	let drive = text
		.as_bytes()
		.windows(3)
		.any(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && matches!(w[2], b'\\' | b'/'));
	assert!(!drive, "{what} holds a drive path");
	assert!(!text.contains('\r'), "{what} holds a carriage return");
}

#[test]
fn outputs_match_the_golden_files_byte_for_byte() {
	let (_dir, fx) = fixture();
	let mut blessed = false;
	for (name, input) in scenarios(&fx) {
		let report = build_report(&input, &meta()).expect("report");
		let json = render_json(&report).expect("json");
		let path = golden_path(name);
		if std::env::var_os("REFORGEON_BLESS_GOLDEN").is_some() {
			assert!(
				std::env::var_os("CI").is_none(),
				"REFORGEON_BLESS_GOLDEN is set while CI is set; refusing to bless"
			);
			fs::write(&path, &json).expect("bless");
			blessed = true;
			continue;
		}
		let golden = fs::read_to_string(&path).expect("golden file");
		assert_eq!(json, golden.replace("\r\n", "\n"), "{name}");
	}
	assert!(
		!blessed,
		"goldens were rewritten; unset REFORGEON_BLESS_GOLDEN and rerun to verify them"
	);
}

#[test]
fn no_output_holds_a_host_path_hash_or_disc_name() {
	let (_dir, fx) = fixture();
	let items = poison(&fx);
	for (name, input) in scenarios(&fx) {
		let report = build_report(&input, &meta()).expect("report");
		assert_private(&render_json(&report).expect("json"), &items, name);
		assert_private(&render_markdown(&report), &items, name);
	}
}

#[test]
fn the_scan_is_able_to_fail() {
	// The poison values really are in the inputs, so a leak would be seen.
	let (_dir, fx) = fixture();
	let text = format!("{:?}", scenarios(&fx));
	assert!(text.contains("POISON_VOLUME"));
	assert!(text.contains(HASH));
	assert!(text.contains("Game.exe"));
	assert!(text.contains("build.log"));
	let leaky = format!("{text} leaked");
	let caught =
		std::panic::catch_unwind(|| assert_private(&leaky, &["POISON_VOLUME".into()], "x"));
	assert!(caught.is_err());
}

#[test]
fn a_path_in_a_note_is_rejected_by_attest_and_ignored_by_the_report() {
	let (dir, fx) = fixture();
	let layout = DataDirLayout::new(dir.path().join("data"));
	let id = GameId::new("SLUS-21672").expect("id");
	let store = EvidenceStore::new(&layout, &id, std::time::Duration::from_secs(5));
	let mut leaky = first_frame();
	leaky.notes = Some(format!("seen at {}", fx.host_dir));
	// Rejected when appended.
	let err = store.append(&leaky).expect_err("rejected");
	assert_eq!(err.code(), Some("RF-CFG-002"));
	// A hand-edited file does not smuggle it in: the record does not count.
	fs::create_dir_all(layout.reports_dir(&id)).expect("dir");
	let line = serde_json::to_string(&leaky).expect("json");
	fs::write(
		layout.reports_dir(&id).join("evidence.jsonl"),
		format!("{line}\n"),
	)
	.expect("file");
	let read = store.read().expect("read");
	assert_eq!(read.records.len(), 0);
	assert_eq!(read.skipped, 1);
	let mut input = scenarios(&fx).remove(2).1;
	input.evidence = vec![leaky];
	let report = build_report(&input, &meta()).expect("report");
	assert_eq!(report.level, CompatLevel::new(3).expect("level"));
	assert_private(&render_json(&report).expect("json"), &poison(&fx), "report");
}

#[test]
fn a_report_cannot_be_built_without_a_build() {
	let (_dir, fx) = fixture();
	let mut input = scenarios(&fx).remove(0).1;
	input.build = None;
	let err = build_report(&input, &meta()).expect_err("no build");
	assert_eq!(err.code(), Some("RF-LIB-004"));
}
