//! Human output (SDD-050 section 5.3): aligned blocks and tables, sizes, durations, errors,
//! colour and the progress throttle. Everything returns strings or takes injected inputs.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::ErrorReport;

/// Colour is on only when `NO_COLOR` is unset (or empty) and the stream is a terminal.
#[must_use]
pub fn use_color(no_color: Option<&str>, is_terminal: bool) -> bool {
	is_terminal && no_color.is_none_or(str::is_empty)
}

/// Meaning of a coloured word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
	Ok,
	Warn,
	Fail,
}

/// Applies colour codes, or nothing when colour is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
	color: bool,
}

impl Style {
	#[must_use]
	pub fn new(color: bool) -> Self {
		Self { color }
	}

	#[must_use]
	pub fn paint(self, tone: Tone, text: &str) -> String {
		if !self.color {
			return text.to_owned();
		}
		let code = match tone {
			Tone::Ok => "32",
			Tone::Warn => "33",
			Tone::Fail => "31",
		};
		format!("\x1b[{code}m{text}\x1b[0m")
	}
}

/// Characters that are not `char::is_control` but still change how text is laid out or read
/// without being visible: they could reorder or hide parts of a title or path and so spoof a
/// row. Escaped: the format (Cf) characters that matter for display (soft hyphen, Arabic and
/// Syriac number marks, Mongolian vowel separator, zero-width and bidi marks U+200B..U+200F,
/// U+2028..U+202E, the U+2060..U+206F invisible operators, BOM, interlinear annotation, Kaithi
/// and Shorthand format controls, musical format controls, Egyptian hieroglyph format controls
/// U+13430..U+1343F, the tag block U+E0000..U+E00FF and U+E01F0..U+E0FFF), the Hangul fillers
/// (U+115F, U+1160, U+3164, U+FFA0), the Khmer inherent vowels U+17B4..U+17B5, the unassigned default-ignorable U+FFF0..U+FFF8, and the
/// line and paragraph separators. Kept as ordinary text: variation selectors U+FE00..U+FE0F and
/// U+E0100..U+E01EF, the Mongolian variation selectors U+180B..U+180D and U+180F, and the combining grapheme joiner U+034F, which belong to legitimate text.
/// ZWNJ and ZWJ (U+200C, U+200D) are escaped like the other zero-width characters.
fn is_invisible_format(c: char) -> bool {
	matches!(
		c,
		'\u{00AD}'
			| '\u{0600}'..='\u{0605}'
			| '\u{061C}'
			| '\u{06DD}'
			| '\u{070F}'
			| '\u{0890}'..='\u{0891}'
			| '\u{08E2}'
			| '\u{115F}'..='\u{1160}'
			| '\u{17B4}'..='\u{17B5}'
			| '\u{180E}'
			| '\u{200B}'..='\u{200F}'
			| '\u{2028}'..='\u{202E}'
			| '\u{2060}'..='\u{206F}'
			| '\u{3164}'
			| '\u{FEFF}'
			| '\u{FFA0}'
			| '\u{FFF0}'..='\u{FFFB}'
			| '\u{110BD}'
			| '\u{110CD}'
			| '\u{13430}'..='\u{1343F}'
			| '\u{1BCA0}'..='\u{1BCA3}'
			| '\u{1D173}'..='\u{1D17A}'
			| '\u{E0000}'..='\u{E00FF}'
			| '\u{E01F0}'..='\u{E0FFF}'
	)
}

fn needs_escape(c: char) -> bool {
	c.is_control() || is_invisible_format(c)
}

/// Makes text safe for a terminal: control characters (escape sequences, line feeds, carriage
/// returns, NUL), bidirectional controls, zero-width and other invisible format characters (see
/// [`is_invisible_format`] for the exact set) are each written as `\u{<lowercase hex>}` (a line
/// feed is `\u{a}`), so hostile text cannot move the cursor, recolour output or spoof a row.
///
/// `\u{...}` is the only escape form. To keep the output reversible, a run of literal backslashes
/// is written with every backslash doubled when the run is followed by `u{` (typed text) or by a
/// character that is itself escaped; any other run (Windows paths such as `Z:\temp\new` or
/// `\\server\share`) is left unchanged. Decoding: before a `u{`, an even run of backslashes is
/// typed text (halve it) and an odd run means its last backslash opens an escape. A typed
/// `\u{202e}` therefore shows as `\\u{202e}`, unlike a real U+202E (`\u{202e}`).
///
/// The result is plain visible text, but `chars().count()` is only an approximation of its
/// displayed width: East Asian wide characters take two columns and combining marks none.
#[must_use]
pub fn sanitize(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut chars = text.chars().peekable();
	while let Some(c) = chars.next() {
		if needs_escape(c) {
			let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
		} else if c == '\\' {
			let mut run = 1usize;
			while chars.next_if_eq(&'\\').is_some() {
				run += 1;
			}
			let mut ahead = chars.clone();
			let doubled = match ahead.next() {
				Some(next) if needs_escape(next) => true,
				Some('u') => ahead.next() == Some('{'),
				_ => false,
			};
			let count = if doubled { run * 2 } else { run };
			out.extend(std::iter::repeat_n('\\', count));
		} else {
			out.push(c);
		}
	}
	out
}

/// Aligned `key  value` lines; keys are padded to the longest key.
#[must_use]
pub fn key_value_block(pairs: &[(&str, String)]) -> String {
	let keys: Vec<String> = pairs.iter().map(|(k, _)| sanitize(k)).collect();
	let width = keys.iter().map(|k| k.chars().count()).max().unwrap_or(0);
	let mut out = String::new();
	for (key, (_, value)) in keys.iter().zip(pairs) {
		let _ = writeln!(out, "{key:<width$}  {}", sanitize(value));
	}
	out
}

/// A table with a header row; columns are padded to their widest cell and trailing spaces are
/// trimmed.
#[must_use]
pub fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
	let cells: Vec<Vec<String>> = std::iter::once(headers.iter().map(|h| sanitize(h)).collect())
		.chain(rows.iter().map(|r| r.iter().map(|c| sanitize(c)).collect()))
		.collect();
	let columns = headers.len();
	let widths: Vec<usize> = (0..columns)
		.map(|i| {
			cells
				.iter()
				.map(|r| r.get(i).map_or(0, |c| c.chars().count()))
				.max()
				.unwrap_or(0)
		})
		.collect();
	let mut out = String::new();
	for row in &cells {
		let mut line = String::new();
		for (i, width) in widths.iter().enumerate() {
			let cell = row.get(i).map_or("", String::as_str);
			let _ = write!(line, "{cell:<width$}  ");
		}
		out.push_str(line.trim_end());
		out.push('\n');
	}
	out
}

/// A JSON value as text for people: an object becomes a key-value block, an array of objects a
/// table (columns are the sorted union of keys), an array of scalars one line per item.
/// Nested values are shown as compact JSON.
#[must_use]
pub fn value_text(value: &Value) -> String {
	match value {
		Value::Object(map) => {
			let mut pairs: Vec<(&str, String)> = map
				.iter()
				.map(|(k, v)| (k.as_str(), scalar_text(v)))
				.collect();
			// Sort keys explicitly so output stays deterministic even when another
			// workspace crate enables `serde_json/preserve_order`.
			pairs.sort_by_key(|(k, _)| *k);
			key_value_block(&pairs)
		}
		Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_object) => {
			let keys: BTreeSet<&str> = items
				.iter()
				.filter_map(Value::as_object)
				.flat_map(|o| o.keys().map(String::as_str))
				.collect();
			let headers: Vec<String> = keys.iter().map(|k| k.to_uppercase()).collect();
			let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
			let rows: Vec<Vec<String>> = items
				.iter()
				.map(|item| {
					keys.iter()
						.map(|k| item.get(*k).map_or_else(String::new, scalar_text))
						.collect()
				})
				.collect();
			table(&header_refs, &rows)
		}
		Value::Array(items) => items
			.iter()
			.map(|v| sanitize(&scalar_text(v)) + "\n")
			.collect(),
		other => sanitize(&scalar_text(other)) + "\n",
	}
}

/// The result of `library scan` for people: one row per file added or skipped, then the
/// folders that were not read and the totals. File names are untrusted and go through
/// [`sanitize`]; so do the folder strings.
#[must_use]
pub fn scan_text(result: &Value) -> String {
	let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
	let list = |key: &str| result[key].as_array().cloned().unwrap_or_default();
	let count = |key: &str| result["counts"][key].as_u64().unwrap_or(0);
	if count("directories") == 0 {
		return "No library folders are set (paths.library_dirs); nothing to scan.\n".to_owned();
	}
	let mut rows: Vec<Vec<String>> = Vec::new();
	for added in list("added") {
		rows.push(vec![
			"Added".to_owned(),
			text(&added["file"]),
			text(&added["game_id"]),
		]);
	}
	for skipped in list("skipped") {
		let detail = match skipped["code"].as_str() {
			Some(code) => format!("{} ({code})", text(&skipped["reason"])),
			None => text(&skipped["reason"]),
		};
		rows.push(vec!["Skipped".to_owned(), text(&skipped["file"]), detail]);
	}
	let mut out = String::new();
	if !rows.is_empty() {
		out.push_str(&table(&["RESULT", "FILE", "DETAIL"], &rows));
	}
	for dir in list("missing_directories") {
		let _ = writeln!(out, "Not a folder, not read: {}", sanitize(&text(&dir)));
	}
	for dir in list("link_directories") {
		let _ = writeln!(out, "Link, not read: {}", sanitize(&text(&dir)));
	}
	if count("not_examined") > 0 {
		let _ = writeln!(
			out,
			"{} image(s) not examined: the limit per scan was reached",
			count("not_examined")
		);
	}
	if result["truncated"] == true {
		out.push_str("The scan was cut short by its limits; run it again to continue.\n");
	}
	let _ = writeln!(
		out,
		"{} added, {} skipped, {} examined in {} folder(s)",
		count("added"),
		count("skipped"),
		count("examined"),
		count("directories")
	);
	out
}

fn text_of(value: &Value) -> String {
	value.as_str().map_or_else(|| "-".to_owned(), str::to_owned)
}

fn size_of(value: &Value) -> Option<String> {
	value.as_u64().map(format_size)
}

/// The result of `identify` for people (SDD-050 section 6.1): one row per fact. `image` is the
/// path the user typed; every value is sanitised by [`key_value_block`].
#[must_use]
pub fn identify_text(image: &str, result: &Value) -> String {
	let format = text_of(&result["image"]["format"]);
	let image_cell = match size_of(&result["image"]["size_bytes"]) {
		Some(size) => format!("{image}  ({format}, {size})"),
		None => format!("{image}  ({format})"),
	};
	let boot = &result["boot_executable"];
	let boot_cell = match size_of(&boot["size_bytes"]) {
		Some(size) => format!("{}  ({size})", text_of(&boot["name"])),
		None => text_of(&boot["name"]),
	};
	key_value_block(&[
		("Image", image_cell),
		("SHA-256", text_of(&result["image"]["sha256"])),
		("Game ID", text_of(&result["game_id"])),
		("Region", text_of(&result["region"])),
		("Version", text_of(&result["disc_version"])),
		("Video", text_of(&result["video_mode"])),
		("Boot file", boot_cell),
		("Media", text_of(&result["media"]).to_uppercase()),
	])
}

/// The `title` of a library entry, or its `GameId` while the title is not known.
fn title_or_id(entry: &Value) -> String {
	match entry["title"].as_str() {
		Some(title) if !title.is_empty() => title.to_owned(),
		_ => text_of(&entry["game_id"]),
	}
}

/// The result of `library add` for people (SDD-050 section 6.3): one row for the image and the
/// totals line. A moved image (`relocated`) counts as updated.
#[must_use]
pub fn library_add_text(result: &Value) -> String {
	let entry = &result["entry"];
	let (label, added, updated) = match result["outcome"].as_str() {
		Some("relocated") => ("Updated", 0, 1),
		_ => ("Added", 1, 0),
	};
	let row = format!(
		"{label:<9}  {}  {}  ({})",
		text_of(&entry["game_id"]),
		title_or_id(entry),
		text_of(&entry["image_format"])
	);
	format!(
		"{}\n{added} added, {updated} updated, 0 skipped\n",
		sanitize(&row)
	)
}

/// `library list` for people (SDD-050 section 6.3): one table row per game.
#[must_use]
pub fn library_list_text(data: &Value) -> String {
	let games = data["games"].as_array().map_or(&[][..], Vec::as_slice);
	if games.is_empty() {
		return "The library is empty.\n".to_owned();
	}
	let rows: Vec<Vec<String>> = games
		.iter()
		.map(|g| {
			vec![
				text_of(&g["game_id"]),
				title_or_id(g),
				text_of(&g["state"]),
				text_of(&g["level"]),
				text_of(&g["region"]),
			]
		})
		.collect();
	table(&["GAME ID", "TITLE", "STATE", "LEVEL", "REGION"], &rows)
}

/// `library show` for people (SDD-050 section 6.3): identity, image location and status, state
/// and level. The result carries no engine reference or report, so those rows are absent;
/// `Last build` is the id of the latest build or `-`.
#[must_use]
pub fn library_show_text(result: &Value) -> String {
	let game = &result["game"];
	let identity = &result["identity"];
	let status = if result["image_present"].as_bool() == Some(true) {
		"present"
	} else {
		"missing"
	};
	let image = format!(
		"{}  ({}, {status})",
		text_of(&game["image_path"]),
		text_of(&game["image_format"])
	);
	let mut rows = vec![
		("Game ID", text_of(&game["game_id"])),
		("Title", title_or_id(game)),
		("State", text_of(&game["state"])),
		("Region", text_of(&identity["region"])),
		("Image", image),
		("SHA-256", text_of(&game["image_sha256"])),
		("Level", text_of(&game["compat_level"])),
		("Last build", text_of(&game["latest_build_id"])),
		("Added", text_of(&game["added_at"])),
	];
	if let Some(error) = game["last_error"].as_str() {
		rows.push(("Last error", error.to_owned()));
	}
	key_value_block(&rows)
}

/// `library remove` for people (SDD-050 section 6.3): what was removed and what was kept.
#[must_use]
pub fn library_remove_text(result: &Value) -> String {
	let game = sanitize(&text_of(&result["removed"]));
	if result["everything"].as_bool() == Some(true) {
		return format!(
			"Removed {game} and everything stored for it: identity, analysis, builds, reports, saves, patches, mods and settings (the image was not touched)
"
		);
	}
	format!(
		"Removed entry {game} (identity, analysis, builds and older reports deleted; the image, saves, patches, mods and settings kept)
"
	)
}

/// `1234567` as `1,234,567`.
fn grouped(n: u64) -> String {
	let digits = n.to_string();
	let mut out = String::with_capacity(digits.len() + digits.len() / 3);
	for (i, c) in digits.chars().enumerate() {
		if i > 0 && (digits.len() - i).is_multiple_of(3) {
			out.push(',');
		}
		out.push(c);
	}
	out
}

fn count_of(value: &Value) -> u64 {
	value.as_u64().unwrap_or(0)
}

fn list_len(value: &Value) -> usize {
	value.as_array().map_or(0, Vec::len)
}

/// The result of `analyze` for people (SDD-050 section 6.2): the summary rows of the record.
/// Warnings and limits that were hit get a row only when there are some.
#[must_use]
pub fn analyze_text(result: &Value) -> String {
	let game = text_of(&result["game_id"]);
	let elf = &result["elf"];
	let executable = format!(
		"ELF{} {}-endian {}, entry {}",
		elf["class"]
			.as_u64()
			.map_or_else(|| "-".to_owned(), |c| c.to_string()),
		text_of(&elf["endian"]),
		text_of(&elf["machine"]).to_uppercase(),
		text_of(&elf["entry"])
	);
	let segments = result["segments"].as_array().map_or(&[][..], Vec::as_slice);
	let executable_segments = segments
		.iter()
		.filter(|s| s["flags"].as_str().is_some_and(|f| f.contains('x')))
		.count();
	let stats = &result["instruction_stats"];
	let unknown = stats["unknown_share"].as_f64().unwrap_or(0.0) * 100.0;
	let stubs = &result["syscall_stubs"];
	let modules = result["iop_modules"]
		.as_array()
		.map_or(&[][..], Vec::as_slice);
	let embedded = modules
		.iter()
		.filter(|m| m["source"].as_str() == Some("embedded"))
		.count();
	let disc_files = modules
		.iter()
		.filter(|m| m["source"].as_str() == Some("disc-file"))
		.count();
	let vu = list_len(&result["vu_candidates"]);
	let evidence = &result["evidence"];
	let satisfied = if evidence["satisfied"] == true {
		"satisfied"
	} else {
		"not satisfied"
	};
	let mut pairs = vec![
		("Game ID", game.clone()),
		("Executable", executable),
		(
			"Segments",
			format!(
				"{} loadable ({executable_segments} executable)",
				segments.len()
			),
		),
		(
			"Code words",
			format!(
				"{} swept; {unknown:.1}% not classified as instructions",
				grouped(count_of(&stats["words_swept"]))
			),
		),
		(
			"Call stubs",
			format!(
				"{} kernel-call stubs; {} other syscall words",
				grouped(count_of(&stubs["count"])),
				grouped(count_of(&stubs["unmatched_syscall_words"]))
			),
		),
		(
			"IOP modules",
			format!(
				"{} ({embedded} embedded, {disc_files} as disc files)",
				modules.len()
			),
		),
		(
			"VU regions",
			if vu == 0 {
				"0 candidates".to_owned()
			} else {
				format!("{vu} candidates (heuristic)")
			},
		),
		(
			"Evidence",
			format!("{} {satisfied}", text_of(&evidence["level"])),
		),
	];
	let warnings = list_len(&result["warnings"]);
	if warnings > 0 {
		pairs.push(("Warnings", format!("{warnings} (see analysis.json)")));
	}
	let limits: Vec<String> = result["limits_hit"]
		.as_array()
		.map_or(&[][..], Vec::as_slice)
		.iter()
		.map(text_of)
		.collect();
	if !limits.is_empty() {
		pairs.push(("Limits hit", limits.join(", ")));
	}
	pairs.push(("Written", format!("games/{game}/analysis.json")));
	key_value_block(&pairs)
}

fn scalar_text(value: &Value) -> String {
	match value {
		Value::String(s) => s.clone(),
		Value::Null => "-".to_owned(),
		Value::Object(_) | Value::Array(_) => super::json::canonical_value(value).to_string(),
		other => other.to_string(),
	}
}

/// Binary units with one decimal below 100, none from 100 up: `512 B`, `1.5 KiB`, `112 GiB`.
/// The value is truncated, never rounded up into the next unit.
#[must_use]
pub fn format_size(bytes: u64) -> String {
	const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
	let mut unit = 0;
	while unit + 1 < UNITS.len() && bytes >> (10 * (unit + 1)) > 0 {
		unit += 1;
	}
	if unit == 0 {
		return format!("{bytes} B");
	}
	let scaled_tenths = (u128::from(bytes) * 10) >> (10 * unit);
	let (whole, tenth) = (scaled_tenths / 10, scaled_tenths % 10);
	if whole >= 100 {
		format!("{whole} {}", UNITS[unit])
	} else {
		format!("{whole}.{tenth} {}", UNITS[unit])
	}
}

/// `250ms`, `5s`, `3m13s`, `1h02m03s`; sub-second precision is dropped from one second up.
#[must_use]
pub fn format_duration(d: Duration) -> String {
	let secs = d.as_secs();
	if secs == 0 {
		return format!("{}ms", d.subsec_millis());
	}
	let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
	match (h, m) {
		(0, 0) => format!("{s}s"),
		(0, _) => format!("{m}m{s:02}s"),
		_ => format!("{h}h{m:02}m{s:02}s"),
	}
}

/// `error: <message> [RF-XXXX-NNN]` and an optional `hint: ...` line, both newline-terminated.
#[must_use]
pub fn error_text(error: &ErrorReport, style: Style) -> String {
	let mut out = format!(
		"{} {}",
		style.paint(Tone::Fail, "error:"),
		sanitize(&error.message)
	);
	if let Some(code) = &error.code {
		let _ = write!(out, " [{}]", sanitize(code));
	}
	out.push('\n');
	if let Some(hint) = &error.hint {
		let _ = writeln!(out, "hint: {}", sanitize(hint));
	}
	out
}

/// Source of elapsed time, injected so tests never wait.
pub trait Clock {
	fn elapsed(&self) -> Duration;
}

/// Monotonic clock started at construction.
pub struct SystemClock(Instant);

impl SystemClock {
	#[must_use]
	pub fn start() -> Self {
		Self(Instant::now())
	}
}

impl Clock for SystemClock {
	fn elapsed(&self) -> Duration {
		self.0.elapsed()
	}
}

/// Limits progress updates: ten per second on a terminal, one per second otherwise.
#[derive(Debug)]
pub struct Throttle {
	min_interval: Duration,
	last: Option<Duration>,
}

impl Throttle {
	#[must_use]
	pub fn new(terminal: bool) -> Self {
		let min_interval = if terminal {
			Duration::from_millis(100)
		} else {
			Duration::from_secs(1)
		};
		Self {
			min_interval,
			last: None,
		}
	}

	/// True when an update may be shown now; the first update is always allowed.
	pub fn allow(&mut self, clock: &dyn Clock) -> bool {
		let now = clock.elapsed();
		let due = self
			.last
			.is_none_or(|last| now.saturating_sub(last) >= self.min_interval);
		if due {
			self.last = Some(now);
		}
		due
	}
}

#[cfg(test)]
mod tests {
	use std::cell::Cell;

	use super::*;
	use serde_json::json;

	#[test]
	fn sanitize_escapes_bidi_controls_in_a_title() {
		let out = sanitize("Game \u{202E}draH\u{202C} \u{2066}x\u{2069} \u{200F}\u{061C}");
		assert_eq!(
			out,
			r"Game \u{202e}draH\u{202c} \u{2066}x\u{2069} \u{200f}\u{61c}"
		);
	}

	#[test]
	fn sanitize_escapes_zero_width_characters_in_a_path() {
		let out = sanitize("a\u{200B}b\u{200D}c\u{2060}d\u{00AD}e/f\u{2028}g");
		assert_eq!(out, r"a\u{200b}b\u{200d}c\u{2060}d\u{ad}e/f\u{2028}g");
	}

	#[test]
	fn sanitize_escapes_a_byte_order_mark() {
		assert_eq!(sanitize("\u{FEFF}name"), r"\u{feff}name");
	}

	#[test]
	fn sanitize_keeps_ordinary_text_and_other_scripts() {
		let text = "Okami \u{30B2}\u{30FC}\u{30E0} caf\u{e9} \u{5E9}\u{5DC}\u{5D5}\u{5DD}";
		assert_eq!(sanitize(text), text);
	}

	#[test]
	fn sanitize_escapes_residual_invisible_characters() {
		for c in [
			'\u{0890}',
			'\u{0891}',
			'\u{13430}',
			'\u{1343F}',
			'\u{115F}',
			'\u{1160}',
			'\u{3164}',
			'\u{FFA0}',
			'\u{FFF0}',
			'\u{FFF8}',
			'\u{E0000}',
			'\u{E0002}',
			'\u{E00FF}',
			'\u{E01F0}',
			'\u{E0FFF}',
		] {
			let out = sanitize(&format!("a{c}b"));
			assert_eq!(out, format!("a\\u{{{:x}}}b", c as u32), "U+{:X}", c as u32);
		}
	}

	#[test]
	fn sanitize_keeps_variation_selectors_and_combining_grapheme_joiner() {
		for c in ['\u{034F}', '\u{FE00}', '\u{FE0F}', '\u{E0100}', '\u{E01EF}'] {
			let text = format!("a{c}b");
			assert_eq!(sanitize(&text), text, "U+{:X}", c as u32);
		}
	}

	#[test]
	fn sanitize_distinguishes_typed_escape_text_from_a_real_character() {
		assert_eq!(sanitize(r"A\u{202e}B"), r"A\\u{202e}B");
		assert_eq!(sanitize("A\u{202E}B"), r"A\u{202e}B");
	}

	#[test]
	fn sanitize_is_injective_over_backslash_runs() {
		let bs = |n: usize| "\\".repeat(n);
		let mut seen = std::collections::HashMap::new();
		for n in 0..=4 {
			let typed = format!("{}u{{202e}}", bs(n));
			let real = format!("{}\u{202E}", bs(n));
			let typed_out = sanitize(&typed);
			let real_out = sanitize(&real);
			assert_eq!(
				typed_out,
				format!("{}u{{202e}}", bs(if n == 0 { 0 } else { 2 * n }))
			);
			assert_eq!(real_out, format!("{}u{{202e}}", bs(2 * n + 1)));
			assert_eq!(seen.insert(typed_out, typed), None);
			assert_eq!(seen.insert(real_out, real), None);
		}
		let plain: [(&str, &str); 6] = [
			("\n", r"\u{a}"),
			("\\n", "\\n"),
			("\r\t", r"\u{d}\u{9}"),
			(r"Z:\temp\new", r"Z:\temp\new"),
			(r"\server\share", r"\server\share"),
			("a\\", "a\\"),
		];
		for (input, expected) in plain {
			assert_eq!(sanitize(input), expected, "input {input:?}");
		}
	}

	#[test]
	fn sanitize_escapes_a_real_line_feed_distinctly_from_typed_backslash_n() {
		assert_eq!(sanitize("a\nb"), r"a\u{a}b");
		assert_eq!(sanitize(r"a\nb"), r"a\nb");
	}

	#[test]
	fn sanitize_escapes_khmer_inherent_vowels() {
		assert_eq!(sanitize("a\u{17B4}\u{17B5}b"), r"a\u{17b4}\u{17b5}b");
	}

	#[test]
	fn sanitize_keeps_mongolian_variation_selectors() {
		for c in ['\u{180B}', '\u{180C}', '\u{180D}', '\u{180F}'] {
			let text = format!("a{c}b");
			assert_eq!(sanitize(&text), text, "U+{:X}", c as u32);
		}
	}

	#[test]
	fn sanitize_leaves_windows_paths_unchanged() {
		assert_eq!(sanitize(r"Z:\g\x.iso"), r"Z:\g\x.iso");
	}

	#[test]
	fn value_text_escapes_a_hostile_key() {
		let out = value_text(&json!({ "k\u{202E}ey": "v" }));
		assert_eq!(out, "k\\u{202e}ey  v\n");
		assert!(!out.contains('\u{202E}'));
	}

	#[test]
	fn table_widths_count_the_escaped_text() {
		let rows = vec![
			vec!["a\u{202E}b".to_owned(), "x".to_owned()],
			vec!["abcdefgh".to_owned(), "y".to_owned()],
		];
		let out = table(&["K", "V"], &rows);
		let lines: Vec<&str> = out.lines().collect();
		assert_eq!(lines[1], r"a\u{202e}b  x");
		assert_eq!(lines[2], "abcdefgh    y");
	}

	#[test]
	fn key_value_block_escapes_values() {
		let out = key_value_block(&[("k", "v\u{200B}".to_owned())]);
		assert_eq!(out, "k  v\\u{200b}\n");
	}

	#[test]
	fn analyze_text_summarises_the_record_and_groups_thousands() {
		let result = json!({
			"game_id": "SCUS-97481",
			"elf": { "class": 32, "endian": "little", "machine": "mips", "entry": "0x00100008" },
			"segments": [{ "flags": "r-x" }, { "flags": "rw-" }],
			"instruction_stats": { "words_swept": 950_272, "unknown_share": 0.0126 },
			"syscall_stubs": { "count": 120, "unmatched_syscall_words": 20 },
			"iop_modules": [{ "source": "embedded" }, { "source": "disc-file" }, { "source": "disc-file" }],
			"vu_candidates": [{}, {}, {}],
			"warnings": [{}],
			"limits_hit": ["max_vu_candidates"],
			"evidence": { "level": "C2", "satisfied": false },
		});
		let text = analyze_text(&result);
		for row in [
			"Executable   ELF32 little-endian MIPS, entry 0x00100008\n",
			"Segments     2 loadable (1 executable)\n",
			"Code words   950,272 swept; 1.3% not classified as instructions\n",
			"Call stubs   120 kernel-call stubs; 20 other syscall words\n",
			"IOP modules  3 (1 embedded, 2 as disc files)\n",
			"VU regions   3 candidates (heuristic)\n",
			"Evidence     C2 not satisfied\n",
			"Warnings     1 (see analysis.json)\n",
			"Limits hit   max_vu_candidates\n",
			"Written      games/SCUS-97481/analysis.json\n",
		] {
			assert!(text.contains(row), "{row:?} missing in {text}");
		}
	}

	#[test]
	fn library_list_shows_the_game_id_for_a_missing_title_and_sanitises() {
		let data = json!({ "games": [
			{ "game_id": "SLUS-21672", "title": null, "state": "imported", "level": "C1", "region": "NTSC-U" },
			{ "game_id": "SCES-50001", "title": "A\u{1b}B", "state": "built", "level": "C3", "region": null },
		]});
		let text = library_list_text(&data);
		assert_eq!(
			text,
			"GAME ID     TITLE       STATE     LEVEL  REGION\n\
			 SLUS-21672  SLUS-21672  imported  C1     NTSC-U\n\
			 SCES-50001  A\\u{1b}B    built     C3     -\n"
		);
		assert_eq!(
			library_list_text(&json!({ "games": [] })),
			"The library is empty.\n"
		);
	}

	#[test]
	fn library_show_and_remove_render_rows_and_sanitise() {
		let result = json!({
			"game": { "game_id": "SLUS-21672", "title": "A\u{1b}B", "state": "imported",
				"compat_level": "C1", "image_path": "x.iso", "image_format": "iso",
				"image_sha256": "ab", "latest_build_id": null, "added_at": "T", "last_error": null },
			"identity": null, "image_present": false });
		let text = library_show_text(&result);
		assert!(text.contains("Region      -\n"), "{text}");
		assert!(
			text.contains("Image       x.iso  (iso, missing)\n"),
			"{text}"
		);
		assert!(text.contains("Title       A\\u{1b}B\n"), "{text}");
		assert!(!text.contains("Last error"), "{text}");
		assert_eq!(
			library_remove_text(&json!({ "removed": "A\u{1b}" })),
			"Removed entry A\\u{1b} (identity, analysis, builds and older reports deleted; the image, saves, patches, mods and settings kept)\n"
		);
	}

	#[test]
	fn library_add_counts_a_relocated_image_as_updated() {
		let result = json!({ "outcome": "relocated", "entry": {
			"game_id": "SLUS-21672", "title": "Name", "image_format": "chd" } });
		assert_eq!(
			library_add_text(&result),
			"Updated    SLUS-21672  Name  (chd)\n0 added, 1 updated, 0 skipped\n"
		);
	}

	#[test]
	fn identify_text_sanitises_disc_values_and_tolerates_missing_fields() {
		let result = json!({
			"game_id": "SLUS-21672",
			"boot_executable": { "name": "A\u{1b}[31mB", "size_bytes": 4_194_304 },
			"media": "dvd",
		});
		let text = identify_text("game.iso", &result);
		assert!(
			text.contains("Boot file  A\\u{1b}[31mB  (4.0 MiB)\n"),
			"{text}"
		);
		assert!(text.contains("Media      DVD\n"), "{text}");
		assert!(text.contains("Region     -\n"), "{text}");
		assert!(text.contains("Image      game.iso  (-)\n"), "{text}");
		assert!(!text.contains('\u{1b}'));
	}

	#[test]
	fn scan_text_lists_rows_notes_and_totals() {
		let result = json!({
			"added": [{ "game_id": "SLUS-21672", "file": "a.iso" }],
			"skipped": [
				{ "file": "notes.txt", "reason": "extension", "code": null },
				{ "file": "b.iso", "reason": "already-in-library", "code": "RF-LIB-002" },
			],
			"missing_directories": ["/nope"],
			"link_directories": ["/linked"],
			"truncated": true,
			"counts": { "directories": 3, "examined": 3, "added": 1, "skipped": 2, "not_examined": 4 },
		});
		let text = scan_text(&result);
		assert!(text.contains("Added    a.iso      SLUS-21672"), "{text}");
		assert!(text.contains("Skipped  notes.txt  extension"), "{text}");
		assert!(text.contains("already-in-library (RF-LIB-002)"), "{text}");
		assert!(text.contains("Not a folder, not read: /nope"));
		assert!(text.contains("Link, not read: /linked"));
		assert!(text.contains("4 image(s) not examined"));
		assert!(text.contains("cut short"));
		assert!(text.ends_with("1 added, 2 skipped, 3 examined in 3 folder(s)\n"));
	}

	#[test]
	fn scan_text_never_shows_a_control_character_of_a_file_name() {
		let result = json!({
			"added": [],
			"skipped": [{ "file": "x\u{1b}[2Jy\nz.txt", "reason": "extension", "code": null }],
			"missing_directories": [], "link_directories": [], "truncated": false,
			"counts": { "directories": 1, "examined": 1, "added": 0, "skipped": 1, "not_examined": 0 },
		});
		let text = scan_text(&result);
		assert!(!text.contains('\u{1b}'));
		assert_eq!(text.lines().count(), 3, "{text}");
	}

	struct FakeClock(Cell<Duration>);

	impl FakeClock {
		fn at(ms: u64) -> Self {
			Self(Cell::new(Duration::from_millis(ms)))
		}
		fn set(&self, ms: u64) {
			self.0.set(Duration::from_millis(ms));
		}
	}

	impl Clock for FakeClock {
		fn elapsed(&self) -> Duration {
			self.0.get()
		}
	}

	#[test]
	fn key_value_block_golden() {
		let block = key_value_block(&[
			("serial", "SLUS-21672".to_owned()),
			("region", "NTSC-U".to_owned()),
			("boot executable", "SLUS_216.72".to_owned()),
		]);
		assert_eq!(
			block,
			"serial           SLUS-21672\nregion           NTSC-U\nboot executable  SLUS_216.72\n"
		);
	}

	#[test]
	fn table_golden_with_trimmed_trailing_space() {
		let t = table(
			&["KEY", "VALUE", "NOTE"],
			&[
				vec!["run.scale".to_owned(), "1".to_owned(), String::new()],
				vec![
					"run.backend".to_owned(),
					"auto".to_owned(),
					"not yet applied".to_owned(),
				],
			],
		);
		assert_eq!(
			t,
			"KEY          VALUE  NOTE\nrun.scale    1\nrun.backend  auto   not yet applied\n"
		);
	}

	#[test]
	fn value_text_object_array_and_scalars() {
		use serde_json::json;
		assert_eq!(
			value_text(&json!({ "removed": "SLUS-21672", "n": 2, "none": null })),
			"n        2\nnone     -\nremoved  SLUS-21672\n"
		);
		assert_eq!(
			value_text(&json!([{ "id": "a", "state": "built" }, { "id": "b" }])),
			"ID  STATE\na   built\nb\n"
		);
		assert_eq!(value_text(&json!(["x", 3])), "x\n3\n");
		assert_eq!(value_text(&json!("plain")), "plain\n");
		assert_eq!(value_text(&json!({ "o": { "a": 1 } })), "o  {\"a\":1}\n");
		assert_eq!(value_text(&json!([])), "");
	}

	#[test]
	fn short_rows_do_not_panic() {
		let t = table(&["A", "B"], &[vec!["x".to_owned()]]);
		assert_eq!(t, "A  B\nx\n");
		assert_eq!(table(&["A"], &[]), "A\n");
	}

	#[test]
	fn size_formatting_table() {
		for (bytes, want) in [
			(0, "0 B"),
			(1023, "1023 B"),
			(1024, "1.0 KiB"),
			(1536, "1.5 KiB"),
			(1024 * 1024 - 1, "1023 KiB"),
			(1024 * 1024, "1.0 MiB"),
			(100 * 1024 * 1024, "100 MiB"),
			(112 * 1024 * 1024 * 1024, "112 GiB"),
			(4_700_000_000, "4.3 GiB"),
			(u64::MAX, "16383 PiB"),
		] {
			assert_eq!(format_size(bytes), want, "{bytes}");
		}
	}

	#[test]
	fn duration_formatting_table() {
		for (ms, want) in [
			(0, "0ms"),
			(250, "250ms"),
			(999, "999ms"),
			(1000, "1s"),
			(5400, "5s"),
			(59_999, "59s"),
			(60_000, "1m00s"),
			(193_000, "3m13s"),
			(3_600_000, "1h00m00s"),
			(3_723_000, "1h02m03s"),
			(100 * 3_600_000, "100h00m00s"),
		] {
			assert_eq!(format_duration(Duration::from_millis(ms)), want, "{ms}");
		}
	}

	#[test]
	fn error_golden_with_and_without_hint() {
		let plain = Style::new(false);
		let e = ErrorReport {
			code: Some("RF-DISC-003".to_owned()),
			message: "not a PS2 disc".to_owned(),
			hint: Some("check the image".to_owned()),
			exit_code: 12,
		};
		assert_eq!(
			error_text(&e, plain),
			"error: not a PS2 disc [RF-DISC-003]\nhint: check the image\n"
		);
		let e = ErrorReport {
			code: None,
			message: "boom".to_owned(),
			hint: None,
			exit_code: 1,
		};
		assert_eq!(error_text(&e, plain), "error: boom\n");
	}

	#[test]
	fn hostile_text_cannot_inject_escape_sequences_or_lines() {
		let e = ErrorReport {
			code: Some("RF-IO-001".to_owned()),
			message: "bad\x1b[2J\rname\nnext".to_owned(),
			hint: None,
			exit_code: 30,
		};
		let text = error_text(&e, Style::new(false));
		assert_eq!(text.lines().count(), 1);
		assert!(!text.contains('\x1b'));
		assert!(!text.contains('\r'));
		assert!(text.contains("\\u{1b}[2J\\u{d}name\\u{a}next"));
	}

	#[test]
	fn colour_codes_only_when_enabled() {
		let e = ErrorReport {
			code: None,
			message: "m".to_owned(),
			hint: None,
			exit_code: 1,
		};
		assert!(!error_text(&e, Style::new(false)).contains('\x1b'));
		assert!(error_text(&e, Style::new(true)).contains("\x1b[31m"));
		assert_eq!(Style::new(false).paint(Tone::Ok, "ok"), "ok");
		assert_eq!(Style::new(true).paint(Tone::Ok, "ok"), "\x1b[32mok\x1b[0m");
		assert_eq!(Style::new(true).paint(Tone::Warn, "w"), "\x1b[33mw\x1b[0m");
	}

	#[test]
	fn colour_decision() {
		assert!(use_color(None, true));
		assert!(use_color(Some(""), true));
		assert!(!use_color(Some("1"), true));
		assert!(!use_color(None, false));
		assert!(!use_color(Some("1"), false));
	}

	#[test]
	fn throttle_on_a_terminal_allows_ten_updates_per_second() {
		let clock = FakeClock::at(0);
		let mut t = Throttle::new(true);
		assert!(t.allow(&clock));
		clock.set(50);
		assert!(!t.allow(&clock));
		clock.set(99);
		assert!(!t.allow(&clock));
		clock.set(100);
		assert!(t.allow(&clock));
		clock.set(150);
		assert!(!t.allow(&clock));
		clock.set(200);
		assert!(t.allow(&clock));
	}

	#[test]
	fn throttle_without_a_terminal_allows_one_update_per_second() {
		let clock = FakeClock::at(5000);
		let mut t = Throttle::new(false);
		assert!(t.allow(&clock));
		let mut shown = 0;
		for ms in (5001..6000).step_by(10) {
			clock.set(ms);
			shown += u32::from(t.allow(&clock));
		}
		assert_eq!(shown, 0);
		clock.set(6000);
		assert!(t.allow(&clock));
	}

	#[test]
	fn real_clock_is_monotonic() {
		let c = SystemClock::start();
		let a = c.elapsed();
		assert!(c.elapsed() >= a);
	}

	#[test]
	fn rendered_output_is_ascii_without_emoji() {
		let all = format!(
			"{}{}{}{}{}",
			key_value_block(&[("k", "v".to_owned())]),
			table(&["A"], &[vec!["x".to_owned()]]),
			format_size(1 << 30),
			format_duration(Duration::from_secs(193)),
			error_text(
				&ErrorReport {
					code: Some("RF-CFG-004".to_owned()),
					message: "m".to_owned(),
					hint: Some("h".to_owned()),
					exit_code: 2
				},
				Style::new(false)
			),
		);
		assert!(all.is_ascii());
	}
}
