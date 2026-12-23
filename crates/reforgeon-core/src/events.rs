//! Events of SDD-000 section 7: the envelope, the event bodies and the JSON Lines form.

use serde_json::{Map, Value, json};

use crate::state::JobKind;
use crate::time::utc_now_millis;

/// Event schema version (section 10.2).
pub const EVENT_SCHEMA_VERSION: u32 = 1;

/// Level of a `job.log` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
	Error,
	Warn,
	Info,
	Debug,
}

impl LogLevel {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Error => "error",
			Self::Warn => "warn",
			Self::Info => "info",
			Self::Debug => "debug",
		}
	}
}

/// Origin of a `job.log` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
	Reforgeon,
}

impl LogSource {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Reforgeon => "reforge",
		}
	}
}

/// How a job that did not fail ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinishState {
	Succeeded,
	Cancelled,
}

impl FinishState {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Succeeded => "succeeded",
			Self::Cancelled => "cancelled",
		}
	}
}

/// Status of one build stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
	Started,
	Ok,
	Failed,
}

impl StageStatus {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Started => "started",
			Self::Ok => "ok",
			Self::Failed => "failed",
		}
	}
}

/// The event-specific fields.
#[derive(Debug, Clone, PartialEq)]
pub enum EventBody {
	JobStarted {
		kind: JobKind,
		args: Value,
	},
	JobProgress {
		percent: Option<f64>,
		message: String,
		current: Option<u64>,
		total: Option<u64>,
	},
	JobLog {
		level: LogLevel,
		message: String,
		source: LogSource,
	},
	JobFinished {
		state: FinishState,
		duration_ms: u64,
		result: Option<Value>,
	},
	JobFailed {
		code: String,
		message: String,
		exit_code: i32,
		duration_ms: u64,
		detail: Option<Value>,
	},
	BuildStage {
		stage: u8,
		name: String,
		status: StageStatus,
		duration_ms: Option<u64>,
	},
	RunStarted {
		build_id: String,
		pid: u32,
		command_id: String,
	},
	RunExited {
		build_id: String,
		exit_status: Option<i32>,
		signal: Option<String>,
		duration_ms: u64,
	},
}

impl EventBody {
	/// The `event` name of section 7.2.
	#[must_use]
	pub fn name(&self) -> &'static str {
		match self {
			Self::JobStarted { .. } => "job.started",
			Self::JobProgress { .. } => "job.progress",
			Self::JobLog { .. } => "job.log",
			Self::JobFinished { .. } => "job.finished",
			Self::JobFailed { .. } => "job.failed",
			Self::BuildStage { .. } => "build.stage",
			Self::RunStarted { .. } => "run.started",
			Self::RunExited { .. } => "run.exited",
		}
	}

	/// True for the events that end a job.
	#[must_use]
	pub fn is_terminal(&self) -> bool {
		matches!(self, Self::JobFinished { .. } | Self::JobFailed { .. })
	}

	fn add_fields(&self, out: &mut Map<String, Value>) {
		let mut put = |key: &str, value: Value| {
			out.insert(key.to_owned(), value);
		};
		match self {
			Self::JobStarted { kind, args } => {
				put("kind", json!(kind.as_str()));
				put("args", args.clone());
			}
			Self::JobProgress {
				percent,
				message,
				current,
				total,
			} => {
				put("percent", json!(percent));
				put("message", json!(message));
				put("current", json!(current));
				put("total", json!(total));
			}
			Self::JobLog {
				level,
				message,
				source,
			} => {
				put("level", json!(level.as_str()));
				put("message", json!(message));
				put("source", json!(source.as_str()));
			}
			Self::JobFinished {
				state,
				duration_ms,
				result,
			} => {
				put("state", json!(state.as_str()));
				put("duration_ms", json!(duration_ms));
				put("result", json!(result));
			}
			Self::JobFailed {
				code,
				message,
				exit_code,
				duration_ms,
				detail,
			} => {
				put("code", json!(code));
				put("message", json!(message));
				put("exit_code", json!(exit_code));
				put("duration_ms", json!(duration_ms));
				put("detail", json!(detail));
			}
			Self::BuildStage {
				stage,
				name,
				status,
				duration_ms,
			} => {
				put("stage", json!(stage));
				put("name", json!(name));
				put("status", json!(status.as_str()));
				put("duration_ms", json!(duration_ms));
			}
			Self::RunStarted {
				build_id,
				pid,
				command_id,
			} => {
				put("build_id", json!(build_id));
				put("pid", json!(pid));
				put("command_id", json!(command_id));
			}
			Self::RunExited {
				build_id,
				exit_status,
				signal,
				duration_ms,
			} => {
				put("build_id", json!(build_id));
				put("exit_status", json!(exit_status));
				put("signal", json!(signal));
				put("duration_ms", json!(duration_ms));
			}
		}
	}
}

/// An event with its envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
	/// RFC 3339 UTC with milliseconds.
	pub ts: String,
	pub job_id: Option<String>,
	pub game_id: Option<String>,
	pub body: EventBody,
}

impl Event {
	/// An event stamped with the current time.
	#[must_use]
	pub fn new(job_id: Option<String>, game_id: Option<String>, body: EventBody) -> Self {
		Self {
			ts: utc_now_millis(),
			job_id,
			game_id,
			body,
		}
	}

	/// The envelope and body as one JSON object.
	#[must_use]
	pub fn to_json(&self) -> Value {
		let mut map = Map::new();
		map.insert("event".to_owned(), json!(self.body.name()));
		map.insert("schema_version".to_owned(), json!(EVENT_SCHEMA_VERSION));
		map.insert("ts".to_owned(), json!(self.ts));
		map.insert("job_id".to_owned(), json!(self.job_id));
		map.insert("game_id".to_owned(), json!(self.game_id));
		self.body.add_fields(&mut map);
		Value::Object(map)
	}

	/// One compact JSON line without the trailing newline. It never contains a newline:
	/// the serialiser escapes control characters inside strings.
	#[must_use]
	pub fn to_json_line(&self) -> String {
		self.to_json().to_string()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const TS: &str = "2026-11-28T12:00:00.123Z";

	fn event(body: EventBody) -> Event {
		Event {
			ts: TS.to_owned(),
			job_id: Some("job-01ARZ3NDEKTSV4RRFFQ69G5FAV".to_owned()),
			game_id: Some("SLUS-21672".to_owned()),
			body,
		}
	}

	fn envelope(name: &str) -> Value {
		json!({
			"event": name, "schema_version": 1, "ts": TS,
			"job_id": "job-01ARZ3NDEKTSV4RRFFQ69G5FAV", "game_id": "SLUS-21672"
		})
	}

	fn expect(name: &str, extra: Value) -> Value {
		let mut v = envelope(name);
		if let (Some(base), Value::Object(add)) = (v.as_object_mut(), extra) {
			base.extend(add);
		}
		v
	}

	#[test]
	#[expect(
		clippy::too_many_lines,
		reason = "one case per event of SDD-000 section 7.2"
	)]
	fn each_event_has_exactly_the_documented_fields() {
		let cases = [
			(
				EventBody::JobStarted {
					kind: JobKind::Build,
					args: json!({"game": "SLUS-21672"}),
				},
				expect(
					"job.started",
					json!({"kind": "build", "args": {"game": "SLUS-21672"}}),
				),
			),
			(
				EventBody::JobProgress {
					percent: Some(42.5),
					message: "x".into(),
					current: Some(3),
					total: None,
				},
				expect(
					"job.progress",
					json!({"percent": 42.5, "message": "x", "current": 3, "total": null}),
				),
			),
			(
				EventBody::JobProgress {
					percent: None,
					message: "y".into(),
					current: None,
					total: Some(9),
				},
				expect(
					"job.progress",
					json!({"percent": null, "message": "y", "current": null, "total": 9}),
				),
			),
			(
				EventBody::JobLog {
					level: LogLevel::Warn,
					message: "m".into(),
					source: LogSource::Reforgeon,
				},
				expect(
					"job.log",
					json!({"level": "warn", "message": "m", "source": "reforge"}),
				),
			),
			(
				EventBody::JobFinished {
					state: FinishState::Cancelled,
					duration_ms: 7,
					result: Some(json!({"a": 1})),
				},
				expect(
					"job.finished",
					json!({"state": "cancelled", "duration_ms": 7, "result": {"a": 1}}),
				),
			),
			(
				EventBody::JobFinished {
					state: FinishState::Succeeded,
					duration_ms: 0,
					result: None,
				},
				expect(
					"job.finished",
					json!({"state": "succeeded", "duration_ms": 0, "result": null}),
				),
			),
			(
				EventBody::JobFailed {
					code: "RF-ENGINE-004".into(),
					message: "boom".into(),
					exit_code: 21,
					duration_ms: 9,
					detail: None,
				},
				expect(
					"job.failed",
					json!({
						"code": "RF-ENGINE-004", "message": "boom", "exit_code": 21, "duration_ms": 9, "detail": null
					}),
				),
			),
			(
				EventBody::BuildStage {
					stage: 3,
					name: "check".into(),
					status: StageStatus::Ok,
					duration_ms: Some(12),
				},
				expect(
					"build.stage",
					json!({
						"stage": 3, "name": "check", "status": "ok", "duration_ms": 12
					}),
				),
			),
			(
				EventBody::RunStarted {
					build_id: "bld-1".into(),
					pid: 77,
					command_id: "c1".into(),
				},
				expect(
					"run.started",
					json!({"build_id": "bld-1", "pid": 77, "command_id": "c1"}),
				),
			),
			(
				EventBody::RunExited {
					build_id: "bld-1".into(),
					exit_status: None,
					signal: Some("SIGKILL".into()),
					duration_ms: 4,
				},
				expect(
					"run.exited",
					json!({"build_id": "bld-1", "exit_status": null, "signal": "SIGKILL", "duration_ms": 4}),
				),
			),
		];
		for (body, expected) in cases {
			let ev = event(body);
			assert_eq!(ev.to_json(), expected);
			let line = ev.to_json_line();
			assert_eq!(
				serde_json::from_str::<Value>(&line).expect("json"),
				expected
			);
		}
	}

	#[test]
	fn the_envelope_is_always_present_even_without_a_job() {
		let ev = Event {
			ts: TS.to_owned(),
			job_id: None,
			game_id: None,
			body: EventBody::JobLog {
				level: LogLevel::Info,
				message: String::new(),
				source: LogSource::Reforgeon,
			},
		};
		let v = ev.to_json();
		for key in ["event", "schema_version", "ts", "job_id", "game_id"] {
			assert!(v.get(key).is_some(), "{key}");
		}
		assert!(v["job_id"].is_null() && v["game_id"].is_null());
	}

	#[test]
	fn lines_never_contain_raw_control_characters() {
		let nasty = "a\nb\r\tc\u{0}d\u{1b}[31m\u{2028}";
		let ev = event(EventBody::JobLog {
			level: LogLevel::Error,
			message: nasty.to_owned(),
			source: LogSource::Reforgeon,
		});
		let line = ev.to_json_line();
		assert!(!line.chars().any(char::is_control), "{line:?}");
		let back: Value = serde_json::from_str(&line).expect("json");
		assert_eq!(back["message"], nasty);
	}

	#[test]
	fn only_finished_and_failed_are_terminal() {
		assert!(
			EventBody::JobFinished {
				state: FinishState::Succeeded,
				duration_ms: 0,
				result: None
			}
			.is_terminal()
		);
		assert!(
			EventBody::JobFailed {
				code: String::new(),
				message: String::new(),
				exit_code: 1,
				duration_ms: 0,
				detail: None
			}
			.is_terminal()
		);
		assert!(
			!EventBody::JobLog {
				level: LogLevel::Info,
				message: String::new(),
				source: LogSource::Reforgeon
			}
			.is_terminal()
		);
	}

	#[test]
	fn new_events_carry_a_millisecond_timestamp() {
		let ev = Event::new(
			None,
			None,
			EventBody::JobLog {
				level: LogLevel::Info,
				message: String::new(),
				source: LogSource::Reforgeon,
			},
		);
		assert_eq!(ev.ts.len(), 24);
	}
}
