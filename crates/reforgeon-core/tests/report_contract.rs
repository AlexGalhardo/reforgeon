//! The public contract of the report module (EPIC-006 section 7), used from outside the crate.
//!
//! Only the items of that section are named here, besides the types a job needs to exist.

use std::fs;

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::{
	CompatLevel, CompatReport, Core, CoreDeps, CoreOptions, EvidenceKind, GameId, GameRef,
	LevelRecord, Method, NewEvidence, ReportPaths, ReportSummary,
};
use reforgeon_disc::test_support::IsoBuilder;
use serde_json::json;

#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;

#[path = "support/bounded.rs"]
mod bounded;
use bounded::WaitBounded;

#[test]
fn the_contract_items_work_together_end_to_end() {
	let dir = tempfile::tempdir().expect("temp dir");
	let image = dir.path().join("disc.iso");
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
	let id = GameId::new("SLUS-21672").expect("id");
	core.analyze(&GameRef::Id(id.clone()))
		.expect("submit")
		.wait_bounded()
		.expect("analysis");
	core.build(&GameRef::Id(id.clone()), player::options())
		.expect("submit")
		.wait_bounded()
		.expect("build");
	let build = core
		.library()
		.get(&id)
		.expect("entry")
		.latest_build_id
		.expect("build id");

	core.attest(
		&id,
		NewEvidence {
			build_id: build.clone(),
			level: CompatLevel::new(4).expect("level"),
			kind: EvidenceKind::FirstFrame,
			method: Method::Automated,
			evidence: json!({"frames_sampled": 60, "non_black_frames": 12, "aborted": false}),
			notes: None,
		},
	)
	.expect("attest");

	let value = core
		.report(&id)
		.expect("submit")
		.wait_bounded()
		.expect("report")
		.0;
	assert_eq!(value["level"], "C4");
	let paths = ReportPaths {
		json: value["paths"]["json"].as_str().expect("json path").into(),
		markdown: value["paths"]["markdown"]
			.as_str()
			.expect("markdown path")
			.into(),
	};
	assert!(!paths.json.contains('\\') && !paths.markdown.contains('\\'));

	let text = fs::read_to_string(dir.path().join("data").join(&paths.json)).expect("json file");
	let report: CompatReport = serde_json::from_str(&text).expect("report parses");
	assert_eq!(report.schema_version, 2);
	assert_eq!(report.level.number(), 4);
	let summary = ReportSummary {
		level: report.level,
		first_failing: report.first_failing.clone().map(|f| (f.level, f.reason)),
		paths: paths.clone(),
	};
	assert_eq!(summary.to_json()["level"], value["level"]);
	assert_eq!(summary.to_json()["first_failing"], value["first_failing"]);
	let last: &LevelRecord = report.levels.last().expect("levels");
	assert_eq!(last.method.as_str(), "automated");
	assert_eq!(Method::Manual.as_str(), "manual");

	// The privacy scan of the end-to-end output.
	let markdown =
		fs::read_to_string(dir.path().join("data").join(&paths.markdown)).expect("markdown file");
	let root = dir.path().to_string_lossy().into_owned();
	for output in [&text, &markdown] {
		assert!(!output.contains(&root));
		assert!(!output.contains(&root.replace('\\', "/")));
		assert!(!output.contains("disc.iso"));
		assert!(!output.contains('\\'));
		assert!(!output.contains('\r'));
	}
	let hash = core.library().get(&id).expect("entry").image_sha256;
	assert!(!text.contains(&hash) && !markdown.contains(&hash));
}
