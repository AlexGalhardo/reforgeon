//! JSON Lines event writer (SDD-000 section 7, SDD-050 section 5.2).
//!
//! The writer validates the envelope and the stream rules but never reshapes a payload: the
//! payload fields come from `reforgeon-core` and pass through unchanged.

use std::fmt;
use std::io::{self, Write};

use serde_json::Value;

/// Names of the two events `--quiet` drops (EPIC-005 decision D-7).
const QUIET_DROPS: [&str; 2] = ["job.progress", "job.log"];

/// Names of the events that end a job; exactly one ends every stream.
const TERMINAL: [&str; 2] = ["job.finished", "job.failed"];

/// Why an event was not written.
#[derive(Debug)]
pub enum EventError {
	/// The envelope is not valid; the text names the field.
	Invalid(String),
	/// A terminal event was already written; nothing may follow it.
	AfterTerminal,
	Io(io::Error),
}

impl fmt::Display for EventError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Invalid(why) => write!(f, "invalid event: {why}"),
			Self::AfterTerminal => f.write_str("event after the terminal event of the job"),
			Self::Io(e) => write!(f, "cannot write event: {e}"),
		}
	}
}

impl std::error::Error for EventError {}

impl From<io::Error> for EventError {
	fn from(e: io::Error) -> Self {
		Self::Io(e)
	}
}

/// Writes events as JSON Lines to an injected stream, one flush per line.
pub struct EventWriter<W: Write> {
	out: W,
	quiet: bool,
	finished: bool,
}

impl<W: Write> EventWriter<W> {
	/// `quiet` drops `job.progress` and `job.log`; every other event is still written.
	pub fn new(out: W, quiet: bool) -> Self {
		Self {
			out,
			quiet,
			finished: false,
		}
	}

	/// True once a terminal event was written.
	pub fn is_finished(&self) -> bool {
		self.finished
	}

	/// Validates and writes one event.
	///
	/// A rejected event writes nothing and leaves the stream state unchanged. An event dropped by
	/// `--quiet` is validated first and then silently skipped.
	///
	/// # Errors
	/// An [`EventError`] when the event does not match the event schema or the write fails.
	pub fn write(&mut self, event: &Value) -> Result<(), EventError> {
		let name = validate_envelope(event)?;
		if self.finished {
			return Err(EventError::AfterTerminal);
		}
		if self.quiet && QUIET_DROPS.contains(&name) {
			return Ok(());
		}
		let canonical = super::json::canonical_value(event);
		let mut line = serde_json::to_vec(&canonical).map_err(|e| EventError::Io(e.into()))?;
		line.push(b'\n');
		self.out.write_all(&line)?;
		self.out.flush()?;
		if TERMINAL.contains(&name) {
			self.finished = true;
		}
		Ok(())
	}
}

fn invalid<T>(why: impl Into<String>) -> Result<T, EventError> {
	Err(EventError::Invalid(why.into()))
}

/// Checks the five envelope fields of SDD-000 section 7.1 and returns the event name.
fn validate_envelope(event: &Value) -> Result<&str, EventError> {
	let Some(object) = event.as_object() else {
		return invalid("an event is a JSON object");
	};
	let name = match object.get("event") {
		Some(Value::String(s)) if !s.is_empty() => s.as_str(),
		Some(_) => return invalid("'event' must be a non-empty string"),
		None => return invalid("missing 'event'"),
	};
	match object.get("schema_version") {
		Some(v) if v.as_u64().is_some_and(|n| n >= 1) => {}
		Some(_) => return invalid("'schema_version' must be an integer of 1 or more"),
		None => return invalid("missing 'schema_version'"),
	}
	match object.get("ts") {
		Some(Value::String(s)) if is_utc_timestamp(s) => {}
		Some(_) => return invalid("'ts' must be an RFC 3339 UTC timestamp"),
		None => return invalid("missing 'ts'"),
	}
	for key in ["job_id", "game_id"] {
		match object.get(key) {
			Some(Value::String(_) | Value::Null) => {}
			Some(_) => return invalid(format!("'{key}' must be a string or null")),
			None => return invalid(format!("missing '{key}'")),
		}
	}
	Ok(name)
}

/// `YYYY-MM-DDTHH:MM:SS`, an optional `.fraction`, then `Z`.
fn is_utc_timestamp(s: &str) -> bool {
	let b = s.as_bytes();
	let shape = b"dddd-dd-ddTdd:dd:dd";
	if b.len() < shape.len() + 1 || b.last() != Some(&b'Z') {
		return false;
	}
	let head_ok = shape.iter().zip(b).all(|(want, got)| match want {
		b'd' => got.is_ascii_digit(),
		other => got == other,
	});
	if !head_ok {
		return false;
	}
	let tail = &b[shape.len()..b.len() - 1];
	match tail.split_first() {
		None => true,
		Some((b'.', digits)) => !digits.is_empty() && digits.iter().all(u8::is_ascii_digit),
		Some(_) => false,
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::*;

	fn ev(name: &str) -> Value {
		json!({
			"event": name,
			"schema_version": 1,
			"ts": "2026-11-28T12:00:00.000Z",
			"job_id": "job-1",
			"game_id": null,
		})
	}

	fn text(w: &EventWriter<Vec<u8>>) -> &str {
		std::str::from_utf8(&w.out).unwrap()
	}

	#[test]
	fn a_valid_stream_is_written_as_json_lines() {
		let mut w = EventWriter::new(Vec::new(), false);
		for name in [
			"job.started",
			"job.progress",
			"build.stage",
			"job.log",
			"job.finished",
		] {
			w.write(&ev(name)).unwrap();
		}
		assert!(w.is_finished());
		let lines: Vec<&str> = text(&w).lines().collect();
		assert_eq!(lines.len(), 5);
		for (line, name) in lines.iter().zip([
			"job.started",
			"job.progress",
			"build.stage",
			"job.log",
			"job.finished",
		]) {
			let v: Value = serde_json::from_str(line).unwrap();
			assert_eq!(v["event"], name);
		}
	}

	#[test]
	fn payload_fields_pass_through_untouched() {
		let mut w = EventWriter::new(Vec::new(), false);
		let mut e = ev("build.stage");
		e["stage"] = json!(3);
		e["extra_unknown"] = json!({ "a": [1, 2] });
		w.write(&e).unwrap();
		let back: Value = serde_json::from_str(text(&w).trim_end()).unwrap();
		assert_eq!(back, e);
	}

	#[test]
	fn each_missing_envelope_field_is_rejected() {
		for field in ["event", "schema_version", "ts", "job_id", "game_id"] {
			let mut e = ev("job.started");
			e.as_object_mut().unwrap().remove(field);
			let mut w = EventWriter::new(Vec::new(), false);
			let err = w.write(&e).unwrap_err();
			assert!(
				matches!(err, EventError::Invalid(ref m) if m.contains(field)),
				"{field}"
			);
			assert!(w.out.is_empty(), "nothing written for {field}");
		}
	}

	#[test]
	fn badly_typed_envelope_fields_are_rejected() {
		for (field, value) in [
			("event", json!(3)),
			("event", json!("")),
			("schema_version", json!("1")),
			("schema_version", json!(0)),
			("schema_version", json!(1.5)),
			("ts", json!(12)),
			("ts", json!("yesterday")),
			("ts", json!("2026-11-28 12:00:00Z")),
			("ts", json!("2026-11-28T12:00:00+01:00")),
			("ts", json!("2026-11-28T12:00:00.Z")),
			("job_id", json!(7)),
			("game_id", json!([])),
		] {
			let mut e = ev("job.started");
			e[field] = value.clone();
			let mut w = EventWriter::new(Vec::new(), false);
			assert!(w.write(&e).is_err(), "{field}={value}");
		}
		let mut w = EventWriter::new(Vec::new(), false);
		assert!(w.write(&json!([1, 2])).is_err());
		assert!(w.write(&json!("job.started")).is_err());
	}

	#[test]
	fn timestamps_with_and_without_fraction_are_accepted() {
		for ts in ["2026-11-28T12:00:00Z", "2026-11-28T12:00:00.123Z"] {
			let mut e = ev("job.started");
			e["ts"] = json!(ts);
			assert!(
				EventWriter::new(Vec::new(), false).write(&e).is_ok(),
				"{ts}"
			);
		}
	}

	#[test]
	fn a_second_terminal_event_is_rejected() {
		for (first, second) in [
			("job.finished", "job.finished"),
			("job.finished", "job.failed"),
			("job.failed", "job.finished"),
			("job.failed", "job.failed"),
		] {
			let mut w = EventWriter::new(Vec::new(), false);
			w.write(&ev(first)).unwrap();
			let before = w.out.len();
			assert!(matches!(
				w.write(&ev(second)),
				Err(EventError::AfterTerminal)
			));
			assert_eq!(w.out.len(), before);
		}
	}

	#[test]
	fn any_event_after_the_terminal_one_is_rejected() {
		let mut w = EventWriter::new(Vec::new(), false);
		w.write(&ev("job.started")).unwrap();
		w.write(&ev("job.failed")).unwrap();
		for name in ["job.progress", "build.stage", "run.exited", "something.new"] {
			assert!(matches!(w.write(&ev(name)), Err(EventError::AfterTerminal)));
		}
		assert_eq!(text(&w).lines().count(), 2);
	}

	#[test]
	fn a_rejected_event_does_not_end_the_stream() {
		let mut w = EventWriter::new(Vec::new(), false);
		let mut bad = ev("job.finished");
		bad.as_object_mut().unwrap().remove("ts");
		assert!(w.write(&bad).is_err());
		assert!(!w.is_finished());
		w.write(&ev("job.finished")).unwrap();
	}

	#[test]
	fn quiet_drops_only_progress_and_log() {
		let mut w = EventWriter::new(Vec::new(), true);
		let names = [
			"job.started",
			"job.progress",
			"job.log",
			"engine.download.progress",
			"engine.verify.result",
			"build.stage",
			"run.started",
			"run.exited",
			"unknown.future.event",
			"job.finished",
		];
		for name in names {
			w.write(&ev(name)).unwrap();
		}
		let written: Vec<String> = text(&w)
			.lines()
			.map(|l| {
				serde_json::from_str::<Value>(l).unwrap()["event"]
					.as_str()
					.unwrap()
					.to_owned()
			})
			.collect();
		let expected: Vec<&str> = names
			.iter()
			.copied()
			.filter(|n| !["job.progress", "job.log"].contains(n))
			.collect();
		assert_eq!(written, expected);
	}

	#[test]
	fn quiet_still_validates_dropped_events() {
		let mut w = EventWriter::new(Vec::new(), true);
		let mut e = ev("job.progress");
		e.as_object_mut().unwrap().remove("job_id");
		assert!(w.write(&e).is_err());
	}

	#[test]
	fn unknown_event_names_pass_through() {
		let mut w = EventWriter::new(Vec::new(), false);
		w.write(&ev("future.event")).unwrap();
		assert_eq!(text(&w).lines().count(), 1);
	}

	#[test]
	fn embedded_newlines_never_split_a_line() {
		let mut w = EventWriter::new(Vec::new(), false);
		let mut e = ev("job.log");
		e["message"] = json!("a\nb\r\nc\u{2028}d");
		w.write(&e).unwrap();
		assert_eq!(text(&w).lines().count(), 1);
		assert!(text(&w).ends_with('\n'));
	}

	struct CountFlush {
		bytes: Vec<u8>,
		flushes: u32,
	}

	impl Write for CountFlush {
		fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
			self.bytes.extend_from_slice(buf);
			Ok(buf.len())
		}
		fn flush(&mut self) -> io::Result<()> {
			self.flushes += 1;
			Ok(())
		}
	}

	#[test]
	fn one_flush_per_written_line_and_none_for_dropped_ones() {
		let mut w = EventWriter::new(
			CountFlush {
				bytes: Vec::new(),
				flushes: 0,
			},
			true,
		);
		w.write(&ev("job.started")).unwrap();
		w.write(&ev("job.progress")).unwrap();
		w.write(&ev("job.finished")).unwrap();
		assert_eq!(w.out.flushes, 2);
	}

	#[test]
	fn io_errors_are_reported() {
		struct Broken;
		impl Write for Broken {
			fn write(&mut self, _: &[u8]) -> io::Result<usize> {
				Err(io::Error::other("closed"))
			}
			fn flush(&mut self) -> io::Result<()> {
				Ok(())
			}
		}
		let mut w = EventWriter::new(Broken, false);
		assert!(matches!(
			w.write(&ev("job.started")),
			Err(EventError::Io(_))
		));
		assert!(!w.is_finished());
	}
}
