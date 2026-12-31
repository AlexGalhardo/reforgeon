use std::time::Duration;

use reforgeon_core::GameId;
use serde_json::json;

use super::*;
use crate::args::{Action, parse};
use crate::backend::{CheckStatus, ConfigEntryView, DoctorCheck, DoctorView};

struct Fixed;
impl Clock for Fixed {
	fn elapsed(&self) -> Duration {
		Duration::ZERO
	}
}

struct Fake {
	events: Vec<Value>,
	job: Result<(), BackendError>,
	doc: Result<Value, BackendError>,
	config: Result<Vec<ConfigEntryView>, BackendError>,
	doctor: Result<DoctorView, BackendError>,
	/// The saves calls the dispatcher made, as `method(arguments)`.
	calls: std::cell::RefCell<Vec<String>>,
}

impl Fake {
	fn new() -> Self {
		Self {
			events: Vec::new(),
			job: Ok(()),
			doc: Ok(json!({})),
			config: Ok(Vec::new()),
			doctor: Err(failed(None, 1)),
			calls: std::cell::RefCell::new(Vec::new()),
		}
	}

	fn record(&self, call: String) -> Result<Value, BackendError> {
		self.calls.borrow_mut().push(call);
		self.doc.clone()
	}

	fn emit(&self, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		for e in &self.events {
			sink.event(e);
		}
		self.job.clone()
	}
}

impl Backend for Fake {
	fn config_get(&self, _: &str, _: Option<&GameId>) -> Result<ConfigEntryView, BackendError> {
		self.config
			.clone()
			.and_then(|v| v.into_iter().next().ok_or_else(|| failed(None, 1)))
	}
	fn config_set(
		&self,
		_: &str,
		_: &str,
		_: Option<&GameId>,
	) -> Result<ConfigEntryView, BackendError> {
		self.config
			.clone()
			.and_then(|v| v.into_iter().next().ok_or_else(|| failed(None, 1)))
	}
	fn config_unset(&self, _: &str, _: Option<&GameId>) -> Result<ConfigEntryView, BackendError> {
		self.config
			.clone()
			.and_then(|v| v.into_iter().next().ok_or_else(|| failed(None, 1)))
	}
	fn config_list(&self, _: Option<&GameId>) -> Result<Vec<ConfigEntryView>, BackendError> {
		self.config.clone()
	}
	fn doctor(&self) -> Result<DoctorView, BackendError> {
		self.doctor.clone()
	}
	fn library_list(&self) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn library_remove(&self, game: &str, everything: bool) -> Result<Value, BackendError> {
		self.calls
			.borrow_mut()
			.push(format!("library_remove({game},{everything})"));
		Ok(json!({ "removed": game, "everything": everything }))
	}
	fn identify(&self, _: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.emit(sink)
	}
	fn build(
		&self,
		game: &str,
		player: Option<&std::path::Path>,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError> {
		if let Some(player) = player {
			self.calls
				.borrow_mut()
				.push(format!("build({game},{})", player.display()));
		}
		self.emit(sink)
	}
	fn library_show(&self, _: &str) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_list(&self, _: &str) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_show(&self, _: &str, _: &str) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_add(
		&self,
		_: &str,
		_: &str,
		_: Option<&str>,
		_: Option<&str>,
	) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_set_enabled(&self, _: &str, _: &str, _: bool) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_remove(&self, _: &str, _: &str) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_export(&self, _: &str, _: &str, _: &str) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn patch_lookup(&self, _: &str, _: bool) -> Result<Value, BackendError> {
		self.doc.clone()
	}
	fn saves_list(&self, game: &str) -> Result<Value, BackendError> {
		self.record(format!("list({game})"))
	}
	fn saves_backup(&self, game: &str) -> Result<Value, BackendError> {
		self.record(format!("backup({game})"))
	}
	fn saves_export(
		&self,
		game: &str,
		name: &str,
		destination: &str,
		overwrite: bool,
	) -> Result<Value, BackendError> {
		self.record(format!("export({game},{name},{destination},{overwrite})"))
	}
	fn saves_import(&self, game: &str, source: &str) -> Result<Value, BackendError> {
		self.record(format!("import({game},{source})"))
	}
	fn saves_restore(&self, game: &str, backup: &str) -> Result<Value, BackendError> {
		self.record(format!("restore({game},{backup})"))
	}
	fn saves_delete(&self, game: &str, name: &str) -> Result<Value, BackendError> {
		self.record(format!("delete({game},{name})"))
	}
	fn analyze(&self, _: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.emit(sink)
	}
	fn library_add(&self, _: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.emit(sink)
	}
	fn run(&self, _: &str, _: Option<&str>, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.emit(sink)
	}
	fn library_scan(&self, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.emit(sink)
	}
	fn report(&self, _: &str, sink: &mut dyn EventSink) -> Result<(), BackendError> {
		self.emit(sink)
	}
}

fn ev(name: &str) -> Value {
	json!({ "event": name, "schema_version": 1, "ts": "2026-11-28T12:00:00Z",
		"job_id": "job-1", "game_id": null })
}

fn with(name: &str, extra: &Value) -> Value {
	let mut e = ev(name);
	if let (Some(base), Some(more)) = (e.as_object_mut(), extra.as_object()) {
		base.extend(more.clone());
	}
	e
}

fn failed(code: Option<&str>, exit_code: i32) -> BackendError {
	BackendError {
		code: code.map(str::to_owned),
		message: "m".to_owned(),
		hint: None,
		exit_code,
		kind: ErrorKind::Failed,
	}
}

struct Ran {
	status: ExitStatus,
	out: String,
	err: String,
}

fn exec(words: &[&str], backend: &dyn Backend) -> Ran {
	let argv: Vec<String> = words.iter().map(|s| (*s).to_owned()).collect();
	let (mut out, mut err) = (Vec::new(), Vec::new());
	let clock = Fixed;
	let mut streams = Streams {
		out: &mut out,
		err: &mut err,
		out_color: false,
		err_color: false,
		terminal: false,
		clock: &clock,
	};
	let status = match parse(&argv) {
		Ok(Action::Command(inv)) => run(&inv, backend, &mut streams),
		Ok(Action::Help { json }) => help(json, &mut streams),
		Ok(Action::Version { json }) => version(json, &mut streams),
		Err(e) => usage_failure(&argv, &e, &mut streams),
	};
	Ran {
		status,
		out: String::from_utf8(out).unwrap(),
		err: String::from_utf8(err).unwrap(),
	}
}

fn lines(text: &str) -> Vec<Value> {
	text.lines()
		.map(|l| serde_json::from_str(l).unwrap())
		.collect()
}

#[test]
fn a_json_job_stream_is_written_and_ends_with_the_result() {
	let mut fake = Fake::new();
	fake.events = vec![
		ev("job.started"),
		ev("job.progress"),
		with(
			"job.finished",
			&json!({ "state": "succeeded", "result": { "serial": "X" } }),
		),
	];
	let r = exec(&["--json", "identify", "d.iso"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(r.err, "");
	let got = lines(&r.out);
	assert_eq!(got.len(), 3);
	assert_eq!(got[2]["result"]["serial"], "X");
}

#[test]
fn quiet_json_drops_only_progress_and_log() {
	let mut fake = Fake::new();
	fake.events = vec![
		ev("job.started"),
		ev("job.progress"),
		ev("job.log"),
		ev("build.stage"),
		with(
			"job.finished",
			&json!({ "state": "succeeded", "result": null }),
		),
	];
	let r = exec(&["--json", "--quiet", "build", "SLUS-21672"], &fake);
	let names: Vec<String> = lines(&r.out)
		.iter()
		.map(|e| e["event"].as_str().unwrap().to_owned())
		.collect();
	assert_eq!(names, ["job.started", "build.stage", "job.finished"]);
}

#[test]
fn a_human_job_prints_the_result_block_on_stdout() {
	let mut fake = Fake::new();
	fake.events = vec![
		ev("job.started"),
		with("job.log", &json!({ "level": "info", "message": "hidden" })),
		with("job.log", &json!({ "level": "warn", "message": "careful" })),
		with(
			"job.finished",
			&json!({ "state": "succeeded", "result": { "serial": "X" } }),
		),
	];
	let r = exec(&["build", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(r.out, "serial  X\n");
	assert_eq!(r.err, "warn: careful\n");
	let r = exec(&["--verbose", "build", "SLUS-21672"], &fake);
	assert_eq!(r.err, "info: hidden\nwarn: careful\n");
	let r = exec(&["--quiet", "build", "SLUS-21672"], &fake);
	assert_eq!(r.err, "");
	assert_eq!(r.out, "serial  X\n");
}

#[test]
fn human_progress_is_throttled_and_hostile_text_is_escaped() {
	let mut fake = Fake::new();
	let progress = with(
		"job.progress",
		&json!({ "percent": 50.0, "message": "half\u{1b}[2J" }),
	);
	fake.events = vec![
		ev("job.started"),
		progress.clone(),
		progress,
		with(
			"job.finished",
			&json!({ "state": "succeeded", "result": null }),
		),
	];
	let r = exec(&["identify", "d.iso"], &fake);
	// The fixed clock never advances, so only the first update shows.
	assert_eq!(r.err, "half\\u{1b}[2J (50%)\n");
	assert_eq!(r.out, "");
}

#[test]
fn a_failed_job_renders_once_in_each_mode() {
	let mut fake = Fake::new();
	fake.events = vec![
		ev("job.started"),
		with(
			"job.failed",
			&json!({ "code": "RF-DISC-003", "message": "not a PS2 disc", "exit_code": 12 }),
		),
	];
	fake.job = Err(BackendError {
		message: "not a PS2 disc".to_owned(),
		..failed(Some("RF-DISC-003"), 12)
	});
	let r = exec(&["--json", "identify", "d.iso"], &fake);
	assert_eq!(r.status, ExitStatus::NotPs2Disc);
	assert_eq!(lines(&r.out).len(), 2);
	assert_eq!(r.err, "");
	let r = exec(&["identify", "d.iso"], &fake);
	assert_eq!(r.status, ExitStatus::NotPs2Disc);
	assert_eq!(r.err, "error: not a PS2 disc [RF-DISC-003]\n");
	assert_eq!(r.out, "");
}

#[test]
fn a_job_error_without_a_failed_event_becomes_a_document_or_text() {
	let mut fake = Fake::new();
	fake.job = Err(BackendError {
		message: "player missing".to_owned(),
		hint: Some("pass --player".to_owned()),
		..failed(Some("RF-ENGINE-010"), 20)
	});
	let r = exec(&["--json", "build", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::PlayerMissing);
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["ok"], false);
	assert_eq!(doc["error"]["code"], "RF-ENGINE-010");
	assert_eq!(doc["error"]["exit_code"], 20);
	assert_eq!(doc["error"]["hint"], "pass --player");
	assert_eq!(r.err, "");
	let r = exec(&["build", "SLUS-21672"], &fake);
	assert_eq!(
		r.err,
		"error: player missing [RF-ENGINE-010]\nhint: pass --player\n"
	);
	assert_eq!(r.out, "");
}

#[test]
fn the_player_flag_reaches_the_backend() {
	let fake = Fake::new();
	exec(&["build", "SLUS-21672", "--player", "p.exe"], &fake);
	assert_eq!(*fake.calls.borrow(), ["build(SLUS-21672,p.exe)"]);
}

#[test]
fn every_table_exit_code_converts_and_unknown_codes_fall_back_to_failure() {
	for status in ExitStatus::ALL.into_iter().skip(1) {
		let mut fake = Fake::new();
		fake.job = Err(failed(None, i32::from(status.code())));
		assert_eq!(exec(&["build", "SLUS-21672"], &fake).status, status);
	}
	for code in [0, 3, -1, 99, 256] {
		let mut fake = Fake::new();
		fake.job = Err(failed(None, code));
		let r = exec(&["--json", "build", "SLUS-21672"], &fake);
		assert_eq!(r.status, ExitStatus::Failure, "{code}");
		assert_eq!(lines(&r.out)[0]["error"]["exit_code"], 1);
	}
}

#[test]
fn a_cancelled_job_exits_40() {
	let mut fake = Fake::new();
	fake.events = vec![
		ev("job.started"),
		with(
			"job.finished",
			&json!({ "state": "cancelled", "result": null }),
		),
	];
	let r = exec(&["--json", "build", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::Cancelled);
	assert_eq!(lines(&r.out).len(), 2);
	assert_eq!(r.err, "");
	let r = exec(&["build", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::Cancelled);
	assert_eq!(r.err, "cancelled\n");
}

#[test]
fn a_stream_without_a_terminal_event_is_an_error() {
	let mut fake = Fake::new();
	fake.events = vec![ev("job.started")];
	let r = exec(&["--json", "build", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::Failure);
	assert!(r.err.contains("without a terminal event"));
}

#[test]
fn an_invalid_event_is_reported_not_swallowed() {
	let mut fake = Fake::new();
	fake.events = vec![json!({ "event": "job.started" })];
	let r = exec(&["--json", "build", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::Failure);
	assert_eq!(r.out, "");
	assert!(r.err.contains("invalid event"), "{}", r.err);
}

#[test]
fn one_document_commands_in_both_modes() {
	let mut fake = Fake::new();
	fake.doc = Ok(
		json!({ "games": [{ "game_id": "SLUS-21672", "title": null, "state": "built", "level": "C3", "region": "NTSC-U" }] }),
	);
	let r = exec(&["--json", "library", "list"], &fake);
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["schema_version"], 1);
	assert_eq!(doc["ok"], true);
	assert_eq!(doc["data"]["games"][0]["game_id"], "SLUS-21672");
	let r = exec(&["library", "list"], &fake);
	assert_eq!(
		r.out,
		"GAME ID     TITLE       STATE  LEVEL  REGION\nSLUS-21672  SLUS-21672  built  C3     NTSC-U\n"
	);
}

#[test]
fn a_one_document_failure_is_a_json_document_or_stderr_text() {
	let mut fake = Fake::new();
	fake.doc = Err(failed(Some("RF-IO-001"), 30));
	let r = exec(&["--json", "library", "list"], &fake);
	assert_eq!(r.status, ExitStatus::Io);
	assert_eq!(lines(&r.out)[0]["error"]["code"], "RF-IO-001");
	let r = exec(&["library", "list"], &fake);
	assert_eq!(r.status, ExitStatus::Io);
	assert_eq!(r.out, "");
	assert!(r.err.starts_with("error: m [RF-IO-001]"));
}

#[test]
fn library_remove_never_prompts_and_needs_yes() {
	let fake = Fake::new();
	for args in [
		&["library", "remove", "SLUS-21672"][..],
		&["--json", "library", "remove", "SLUS-21672"],
		&["--quiet", "library", "remove", "SLUS-21672"],
	] {
		let r = exec(args, &fake);
		assert_eq!(r.status, ExitStatus::Usage, "{args:?}");
		assert!(r.err.contains("RF-CFG-004") || r.out.contains("RF-CFG-004"));
	}
	let r = exec(
		&["--json", "library", "remove", "SLUS-21672", "--yes"],
		&fake,
	);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(lines(&r.out)[0]["data"]["removed"], "SLUS-21672");
}

#[test]
fn usage_failures_by_mode() {
	let r = exec(&["frobnicate"], &Fake::new());
	assert_eq!(r.status, ExitStatus::Usage);
	assert_eq!(r.out, "");
	assert_eq!(
		r.err,
		"error: unknown command: frobnicate [RF-CFG-004]\nhint: Try 'reforgeon --help' for usage.\n"
	);
	let r = exec(&["--json", "frobnicate"], &Fake::new());
	assert_eq!(r.status, ExitStatus::Usage);
	assert_eq!(r.err, "");
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["ok"], false);
	assert_eq!(doc["error"]["code"], "RF-CFG-004");
	assert_eq!(doc["error"]["exit_code"], 2);
	let r = exec(&["--verbose", "--quiet", "doctor"], &Fake::new());
	assert_eq!(r.status, ExitStatus::Usage);
}

#[test]
fn environment_failures_use_the_registry_code_and_exit_2() {
	let error = crate::env::EnvError {
		code: "RF-CFG-002",
		message: "REFORGEON_OFFLINE must be 1, true, 0 or false, got 'x'".to_owned(),
	};
	let (mut out, mut err) = (Vec::new(), Vec::new());
	let clock = Fixed;
	let mut streams = Streams {
		out: &mut out,
		err: &mut err,
		out_color: false,
		err_color: false,
		terminal: false,
		clock: &clock,
	};
	assert_eq!(env_failure(&error, true, &mut streams), ExitStatus::Usage);
	let doc: Value = serde_json::from_slice(&out).unwrap();
	assert_eq!(doc["error"]["code"], "RF-CFG-002");
	assert_eq!(err.len(), 0);
}

#[test]
fn help_and_version() {
	let r = exec(&["--help"], &Fake::new());
	assert_eq!(r.out, commands::render_help());
	let r = exec(&["--version"], &Fake::new());
	assert_eq!(r.out, format!("reforgeon {}\n", env!("CARGO_PKG_VERSION")));
	let r = exec(&["--version", "--json"], &Fake::new());
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["data"]["version"], env!("CARGO_PKG_VERSION"));
	assert_eq!(doc["data"]["schemas"]["event"], 1);
}

#[test]
fn a_broken_output_stream_gives_exit_30() {
	struct Broken;
	impl Write for Broken {
		fn write(&mut self, _: &[u8]) -> io::Result<usize> {
			Err(io::Error::other("closed"))
		}
		fn flush(&mut self) -> io::Result<()> {
			Ok(())
		}
	}
	let (mut out, mut err) = (Broken, Vec::new());
	let clock = Fixed;
	let mut streams = Streams {
		out: &mut out,
		err: &mut err,
		out_color: false,
		err_color: false,
		terminal: false,
		clock: &clock,
	};
	assert_eq!(version(false, &mut streams), ExitStatus::Io);
}

fn scale_entry() -> ConfigEntryView {
	ConfigEntryView {
		key: "run.scale".to_owned(),
		value: json!(1),
		source: "default".to_owned(),
		not_applied: false,
	}
}

#[test]
fn config_commands_render_in_both_modes() {
	let mut fake = Fake::new();
	fake.config = Ok(vec![scale_entry()]);
	let r = exec(&["config", "get", "run.scale"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(r.out, "run.scale = 1  (default)\n");
	assert_eq!(r.err, "");
	let r = exec(&["--json", "config", "get", "run.scale"], &fake);
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["ok"], true);
	assert_eq!(doc["data"]["key"], "run.scale");
	assert_eq!(doc["data"]["source"], "default");
	let r = exec(
		&["config", "set", "run.scale", "2", "--game", "SLUS-21672"],
		&fake,
	);
	assert_eq!(r.status, ExitStatus::Success);
	let r = exec(&["--json", "config", "list"], &fake);
	assert_eq!(lines(&r.out)[0]["data"][0]["key"], "run.scale");
	let r = exec(&["config", "list"], &fake);
	assert_eq!(
		r.out,
		"KEY        VALUE  SOURCE   NOTE\nrun.scale  1      default\n"
	);
}

#[test]
fn config_unset_renders_in_both_modes() {
	let mut fake = Fake::new();
	fake.config = Ok(vec![scale_entry()]);
	let r = exec(&["config", "unset", "run.scale"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(
		r.out,
		"run.scale = 1  (default)
"
	);
	let r = exec(
		&[
			"--json",
			"config",
			"unset",
			"run.scale",
			"--game",
			"SLUS-21672",
		],
		&fake,
	);
	assert_eq!(r.status, ExitStatus::Success);
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["data"]["key"], "run.scale");
	assert_eq!(doc["data"]["not_applied"], false);
	let r = exec(&["config", "unset"], &fake);
	assert_eq!(r.status, ExitStatus::Usage);
}

#[test]
fn an_unknown_config_key_exits_2_with_rf_cfg_001() {
	let mut fake = Fake::new();
	fake.config = Err(BackendError {
		message: "unknown configuration key 'nope'".to_owned(),
		..failed(Some("RF-CFG-001"), 2)
	});
	let r = exec(&["config", "get", "nope"], &fake);
	assert_eq!(r.status, ExitStatus::Usage);
	assert_eq!(r.out, "");
	assert_eq!(
		r.err,
		"error: unknown configuration key 'nope' [RF-CFG-001]\n"
	);
	let r = exec(&["--json", "config", "set", "nope", "1"], &fake);
	assert_eq!(r.status, ExitStatus::Usage);
	assert_eq!(lines(&r.out)[0]["error"]["code"], "RF-CFG-001");
	assert_eq!(lines(&r.out)[0]["error"]["exit_code"], 2);
}

fn doctor_view(status: CheckStatus) -> DoctorView {
	DoctorView {
		checks: vec![DoctorCheck {
			id: "data-dir".to_owned(),
			status,
			message: Some("data directory".to_owned()),
		}],
		failures: u32::from(status == CheckStatus::Fail),
		warnings: u32::from(status == CheckStatus::Warn),
	}
}

#[test]
fn doctor_exit_status_follows_the_checks_in_both_modes() {
	let mut fake = Fake::new();
	fake.doctor = Ok(doctor_view(CheckStatus::Warn));
	let r = exec(&["doctor"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(r.out, "warn  data directory\n1 warning, 0 failures\n");
	fake.doctor = Ok(doctor_view(CheckStatus::Fail));
	let r = exec(&["doctor"], &fake);
	assert_eq!(r.status, ExitStatus::Failure);
	assert_eq!(r.err, "");
	let r = exec(&["--json", "doctor"], &fake);
	assert_eq!(r.status, ExitStatus::Failure);
	let doc = &lines(&r.out)[0];
	assert_eq!(doc["ok"], true);
	assert_eq!(doc["data"]["failures"], 1);
	assert_eq!(doc["data"]["checks"][0]["status"], "fail");
}

#[test]
fn each_saves_command_reaches_the_right_method_with_the_right_arguments() {
	let cases: [(&[&str], &str); 6] = [
		(&["saves", "list", "SLUS-21672"], "list(SLUS-21672)"),
		(&["saves", "backup", "SLUS-21672"], "backup(SLUS-21672)"),
		(
			&["saves", "export", "SLUS-21672", "card.ps2", "out.ps2"],
			"export(SLUS-21672,card.ps2,out.ps2,false)",
		),
		(
			&[
				"saves",
				"export",
				"SLUS-21672",
				"card.ps2",
				"out.ps2",
				"--overwrite",
			],
			"export(SLUS-21672,card.ps2,out.ps2,true)",
		),
		(
			&["saves", "import", "SLUS-21672", "in.bin"],
			"import(SLUS-21672,in.bin)",
		),
		(
			&[
				"saves",
				"restore",
				"SLUS-21672",
				"20261128T120000Z",
				"--yes",
			],
			"restore(SLUS-21672,20261128T120000Z)",
		),
	];
	for (args, call) in cases {
		let fake = Fake::new();
		let r = exec(args, &fake);
		assert_eq!(r.status, ExitStatus::Success, "{args:?}: {}", r.err);
		assert_eq!(*fake.calls.borrow(), [call], "{args:?}");
	}
	let fake = Fake::new();
	let r = exec(
		&[
			"saves",
			"delete",
			"SLUS-21672",
			"backups/20261128T120000Z",
			"--yes",
		],
		&fake,
	);
	assert_eq!(r.status, ExitStatus::Success);
	assert_eq!(
		*fake.calls.borrow(),
		["delete(SLUS-21672,backups/20261128T120000Z)"]
	);
}

#[test]
fn a_refused_restore_or_delete_never_reaches_the_backend() {
	let fake = Fake::new();
	for args in [
		&["saves", "restore", "SLUS-21672", "20261128T120000Z"][..],
		&["saves", "delete", "SLUS-21672", "card.ps2"],
		&["--json", "saves", "delete", "SLUS-21672", "card.ps2"],
	] {
		let r = exec(args, &fake);
		assert_eq!(r.status, ExitStatus::Usage, "{args:?}");
	}
	assert!(fake.calls.borrow().is_empty());
}

#[test]
fn saves_failures_render_their_code_and_the_exit_code_of_the_core() {
	for (code, exit, status) in [
		("RF-LIB-006", 1, ExitStatus::Failure),
		("RF-IO-007", 30, ExitStatus::Io),
		("RF-SAVE-001", 1, ExitStatus::Failure),
	] {
		let mut fake = Fake::new();
		fake.doc = Err(failed(Some(code), exit));
		let human = exec(&["saves", "list", "SLUS-21672"], &fake);
		assert_eq!(human.status, status, "{code}");
		assert!(human.err.contains(code), "{}", human.err);
		let json = exec(&["--json", "saves", "backup", "SLUS-21672"], &fake);
		assert_eq!(json.status, status, "{code}");
		assert_eq!(lines(&json.out)[0]["error"]["code"], code);
	}
}

#[test]
fn saves_json_output_is_one_document() {
	let mut fake = Fake::new();
	fake.doc = Ok(json!({
		"game_id": "SLUS-21672", "quick_saves": "unavailable",
		"entries": [], "skipped": 0, "truncated": false,
	}));
	let r = exec(&["--json", "saves", "list", "SLUS-21672"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	let got = lines(&r.out);
	assert_eq!(got.len(), 1);
	assert_eq!(got[0]["data"]["quick_saves"], "unavailable");
	assert_eq!(r.err, "");
}

#[test]
fn library_remove_passes_everything_to_the_backend_and_the_text_follows() {
	let fake = Fake::new();
	let r = exec(&["library", "remove", "SLUS-21672", "--yes"], &fake);
	assert_eq!(r.status, ExitStatus::Success);
	assert!(r.out.contains("saves, patches, mods and settings kept"));
	let r = exec(
		&["library", "remove", "SLUS-21672", "--everything", "--yes"],
		&fake,
	);
	assert_eq!(r.status, ExitStatus::Success);
	assert!(r.out.contains("everything stored for it"));
	let r = exec(
		&[
			"--json",
			"library",
			"remove",
			"SLUS-21672",
			"--everything",
			"--yes",
		],
		&fake,
	);
	assert_eq!(lines(&r.out)[0]["data"]["everything"], true);
	assert_eq!(
		*fake.calls.borrow(),
		[
			"library_remove(SLUS-21672,false)",
			"library_remove(SLUS-21672,true)",
			"library_remove(SLUS-21672,true)",
		]
	);
}
