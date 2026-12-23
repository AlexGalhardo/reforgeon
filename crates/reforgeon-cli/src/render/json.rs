//! One-document JSON output (SDD-050 section 5.1): a success envelope, an error envelope and the
//! `--version` document.

use std::io::{self, Write};

use serde_json::{Value, json};

use super::{ErrorReport, SCHEMA_VERSION};

/// Recursively sorts JSON object keys so serialized output stays canonical even when
/// another workspace crate enables `serde_json/preserve_order`.
#[must_use]
pub(crate) fn canonical_value(value: &Value) -> Value {
	match value {
		Value::Object(map) => {
			let mut entries: Vec<(&str, &Value)> =
				map.iter().map(|(k, v)| (k.as_str(), v)).collect();
			entries.sort_by_key(|(k, _)| *k);
			let mut sorted = serde_json::Map::with_capacity(entries.len());
			for (k, v) in entries {
				sorted.insert(k.to_owned(), canonical_value(v));
			}
			Value::Object(sorted)
		}
		Value::Array(items) => Value::Array(items.iter().map(canonical_value).collect()),
		other => other.clone(),
	}
}

/// Writes one document as a single line and flushes once.
///
/// `serde_json` escapes quotes, backslashes and every control character, so a hostile message
/// cannot add a line break or break out of its string.
fn write_document(out: &mut (impl Write + ?Sized), document: &Value) -> io::Result<()> {
	let canonical = canonical_value(document);
	serde_json::to_writer(&mut *out, &canonical).map_err(io::Error::from)?;
	out.write_all(b"\n")?;
	out.flush()
}

/// `{ "schema_version": 1, "ok": true, "data": ... }`.
///
/// # Errors
/// The write error of `out`.
pub fn write_success(out: &mut (impl Write + ?Sized), data: &Value) -> io::Result<()> {
	write_document(
		out,
		&json!({ "schema_version": SCHEMA_VERSION, "ok": true, "data": data }),
	)
}

/// `{ "schema_version": 1, "ok": false, "error": { code, message, hint, exit_code } }`.
///
/// # Errors
/// The write error of `out`.
pub fn write_error(out: &mut (impl Write + ?Sized), error: &ErrorReport) -> io::Result<()> {
	write_document(
		out,
		&json!({
			"schema_version": SCHEMA_VERSION,
			"ok": false,
			"error": {
				"code": error.code,
				"message": error.message,
				"hint": error.hint,
				"exit_code": error.exit_code,
			},
		}),
	)
}

/// Schema versions this binary reads and writes (SDD-000 section 10.2).
fn schemas() -> Value {
	json!({
		"library": 1,
		"identity": 1,
		"analysis": 1,
		"build_manifest": 2,
		"compat_report": 2,
		"event": 1,
	})
}

/// The `--version --json` document (EPIC-005 decision D-12).
///
/// # Errors
/// The write error of `out`.
pub fn write_version(out: &mut (impl Write + ?Sized), version: &str) -> io::Result<()> {
	write_success(out, &json!({ "version": version, "schemas": schemas() }))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn parse_line(bytes: &[u8]) -> Value {
		let text = String::from_utf8(bytes.to_vec()).unwrap();
		assert!(text.ends_with('\n'));
		assert_eq!(text.matches('\n').count(), 1, "{text:?}");
		serde_json::from_str(&text).unwrap()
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
	fn success_envelope_parses_back() {
		let mut out = Vec::new();
		write_success(&mut out, &json!({ "removed": "SLUS-21672" })).unwrap();
		let doc = parse_line(&out);
		assert_eq!(doc["schema_version"], 1);
		assert_eq!(doc["ok"], true);
		assert_eq!(doc["data"]["removed"], "SLUS-21672");
		assert!(doc.get("error").is_none());
	}

	#[test]
	fn error_envelope_carries_code_message_hint_and_exit_code() {
		let mut out = Vec::new();
		let error = ErrorReport {
			code: Some("RF-DISC-003".to_owned()),
			message: "not a PS2 disc".to_owned(),
			hint: Some("check the image".to_owned()),
			exit_code: 12,
		};
		write_error(&mut out, &error).unwrap();
		let doc = parse_line(&out);
		assert_eq!(doc["schema_version"], 1);
		assert_eq!(doc["ok"], false);
		assert_eq!(doc["error"]["code"], "RF-DISC-003");
		assert_eq!(doc["error"]["message"], "not a PS2 disc");
		assert_eq!(doc["error"]["hint"], "check the image");
		assert_eq!(doc["error"]["exit_code"], 12);
		assert!(doc.get("data").is_none());
	}

	#[test]
	fn absent_code_and_hint_are_null() {
		let mut out = Vec::new();
		let error = ErrorReport {
			code: None,
			message: "m".to_owned(),
			hint: None,
			exit_code: 1,
		};
		write_error(&mut out, &error).unwrap();
		let doc = parse_line(&out);
		assert!(doc["error"]["code"].is_null());
		assert!(doc["error"]["hint"].is_null());
	}

	#[test]
	fn hostile_message_stays_one_valid_line() {
		let message = "line1\nline2\r\"quoted\" \\ back \u{0}\u{1b}[31m \u{7f} tab\t \u{2028} end";
		let mut out = Vec::new();
		let error = ErrorReport {
			code: Some("RF-IO-001".to_owned()),
			message: message.to_owned(),
			hint: Some("a\nb".to_owned()),
			exit_code: 30,
		};
		write_error(&mut out, &error).unwrap();
		let text = String::from_utf8(out.clone()).unwrap();
		assert_eq!(text.lines().count(), 1);
		assert_eq!(
			text.bytes().filter(|b| *b < 0x20).count(),
			1,
			"only the final newline is a control byte"
		);
		let doc = parse_line(&out);
		assert_eq!(doc["error"]["message"], message);
		assert_eq!(doc["error"]["hint"], "a\nb");
	}

	#[test]
	fn one_flush_per_document() {
		let mut out = CountFlush {
			bytes: Vec::new(),
			flushes: 0,
		};
		write_success(&mut out, &json!({})).unwrap();
		assert_eq!(out.flushes, 1);
		write_version(&mut out, "0.1.0").unwrap();
		assert_eq!(out.flushes, 2);
	}

	#[test]
	fn version_document_matches_decision_d_12() {
		let mut out = Vec::new();
		write_version(&mut out, "0.1.0").unwrap();
		let doc = parse_line(&out);
		assert_eq!(
			doc,
			json!({
				"schema_version": 1,
				"ok": true,
				"data": {
					"version": "0.1.0",
					"schemas": {
						"library": 1,
						"identity": 1,
						"analysis": 1,
						"build_manifest": 2,
						"compat_report": 2,
						"event": 1,
					},
				},
			})
		);
	}

	#[test]
	fn write_failures_are_reported_not_swallowed() {
		struct Broken;
		impl Write for Broken {
			fn write(&mut self, _: &[u8]) -> io::Result<usize> {
				Err(io::Error::other("closed"))
			}
			fn flush(&mut self) -> io::Result<()> {
				Ok(())
			}
		}
		assert!(write_success(&mut Broken, &json!(null)).is_err());
	}
}
