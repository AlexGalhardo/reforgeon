//! The key registry equals the key table of SDD-000 section 9.1 (names, order, type, scope,
//! defaults, enum values, ranges).

use std::fs;
use std::path::Path;

use reforgeon_core::{KeyInfo, registry};
use serde_json::Value;

const DOC: &str = "docs/sdds/000-shared-definitions.md";

fn read_doc_from(root: &Path) -> Result<String, String> {
	fs::read_to_string(root.join(DOC)).map_err(|e| format!("cannot read {DOC}: {e}"))
}

fn read_doc() -> Result<String, String> {
	read_doc_from(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

struct Row {
	key: String,
	value_type: String,
	minimum: Option<i64>,
	maximum: Option<i64>,
	choices: Vec<String>,
	default: Value,
	per_game: bool,
}

fn unquote(cell: &str) -> &str {
	cell.trim().trim_matches('`')
}

fn parse_row(cells: &[&str]) -> Result<Row, String> {
	let [key, ty, default, scope, ..] = cells else {
		return Err(format!("row has too few cells: {cells:?}"));
	};
	let key = unquote(key).to_owned();
	let ty = ty.trim();
	let (mut value_type, mut minimum, mut maximum, mut choices) =
		(String::new(), None, None, Vec::new());
	if ty == "array of strings" {
		value_type = "path-list".into();
	} else if ty == "boolean" {
		value_type = "bool".into();
	} else if ty == "string (40 hex)" {
		value_type = "commit".into();
	} else if ty == "string (absolute path)" {
		value_type = "path".into();
	} else if ty == "string (BCP 47 tag)" {
		value_type = "language".into();
	} else if ty == "string" {
		value_type = "text".into();
	} else if let Some(range) = ty.strip_prefix("integer, ") {
		value_type = "int".into();
		// `0 or A to B`: zero is also valid and the registry reports A as the minimum.
		let range = range.strip_prefix("0 or ").unwrap_or(range);
		let (lo, hi) = range
			.split_once(" to ")
			.ok_or_else(|| format!("{key}: bad range {range}"))?;
		minimum = Some(
			lo.trim()
				.parse()
				.map_err(|_| format!("{key}: bad minimum"))?,
		);
		maximum = Some(
			hi.trim()
				.parse()
				.map_err(|_| format!("{key}: bad maximum"))?,
		);
	} else if let Some(list) = ty.strip_prefix("enum ") {
		value_type = "choice".into();
		choices = list.split(',').map(|c| unquote(c).to_owned()).collect();
	}
	if value_type.is_empty() {
		return Err(format!("{key}: unknown type `{ty}`"));
	}
	let default = default.trim();
	// A prose default (no backticks) means the code has no default: Null.
	let default = if default.starts_with('`') {
		serde_json::from_str(unquote(default))
			.map_err(|e| format!("{key}: default `{default}` is not a literal: {e}"))?
	} else {
		Value::Null
	};
	let per_game = match scope.trim() {
		"global" => false,
		"global and per game" => true,
		other => return Err(format!("{key}: unknown scope `{other}`")),
	};
	Ok(Row {
		key,
		value_type,
		minimum,
		maximum,
		choices,
		default,
		per_game,
	})
}

fn parse_table(doc: &str) -> Result<Vec<Row>, String> {
	let start = doc
		.find("### 9.1 Keys")
		.ok_or("section 9.1 not found in the shared definitions")?;
	let mut rows = Vec::new();
	let mut in_table = false;
	for line in doc[start..].lines().skip(1) {
		let line = line.trim();
		if !line.starts_with('|') {
			if in_table {
				break;
			}
			continue;
		}
		let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
		if cells.first() == Some(&"Key") || cells.first().is_some_and(|c| c.starts_with("---")) {
			in_table = true;
			continue;
		}
		in_table = true;
		rows.push(parse_row(&cells)?);
	}
	Ok(rows)
}

fn compare(doc: &str, keys: &[KeyInfo]) -> Result<(), String> {
	let rows = parse_table(doc)?;
	let doc_names: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
	let code_names: Vec<&str> = keys.iter().map(|k| k.name).collect();
	if doc_names != code_names {
		return Err(format!(
			"key list differs: doc {doc_names:?}, code {code_names:?}"
		));
	}
	for (row, key) in rows.iter().zip(keys) {
		let name = &row.key;
		let same = row.value_type == key.value_type
			&& row.minimum == key.minimum
			&& row.maximum == key.maximum
			&& row.choices == key.choices
			&& row.default == key.default
			&& row.per_game == key.per_game;
		if !same {
			return Err(format!(
				"{name}: doc says type {} range {:?}..{:?} choices {:?} default {} per_game {}; \
				 code says type {} range {:?}..{:?} choices {:?} default {} per_game {}",
				row.value_type,
				row.minimum,
				row.maximum,
				row.choices,
				row.default,
				row.per_game,
				key.value_type,
				key.minimum,
				key.maximum,
				key.choices,
				key.default,
				key.per_game,
			));
		}
	}
	Ok(())
}

#[test]
fn the_registry_equals_the_shared_definitions() {
	let doc = read_doc().unwrap_or_else(|e| panic!("{e}"));
	if let Err(why) = compare(&doc, &registry()) {
		panic!("registry drift: {why}");
	}
}

#[test]
fn a_changed_default_range_or_choice_is_detected() {
	let doc = read_doc().unwrap_or_else(|e| panic!("{e}"));
	let keys = registry();
	for (from, to) in [
		("| `\"auto\"` |", "| `\"dx12\"` |"),
		("integer, 1 to 8", "integer, 1 to 9"),
		("integer, 50 to 300", "integer, 50 to 299"),
		("`light`, `dark`, `high-contrast`", "`light`, `dark`"),
		(
			"| `false` | global and per game | Allow an online",
			"| `true` | global and per game | Allow an online",
		),
		("| `\"en\"` | global |", "| `\"fr\"` | global |"),
		("global and per game | Graphics", "global | Graphics"),
	] {
		assert!(
			doc.contains(from),
			"test premise: `{from}` is in the document"
		);
		let changed = doc.replacen(from, to, 1);
		assert!(
			compare(&changed, &keys).is_err(),
			"`{from}` -> `{to}` not detected"
		);
	}
}

#[test]
fn a_default_that_differs_from_the_document_is_detected() {
	let doc = read_doc().unwrap_or_else(|e| panic!("{e}"));
	let mut keys = registry();
	let theme = keys
		.iter_mut()
		.find(|k| k.name == "ui.theme")
		.expect("ui.theme");
	theme.default = Value::String("light".to_owned());
	assert!(compare(&doc, &keys).is_err());
}

#[test]
fn a_missing_table_or_document_is_a_clear_message() {
	let err = compare("# nothing here", &registry()).expect_err("no table");
	assert!(err.contains("section 9.1"), "{err}");
	let err = read_doc_from(Path::new("does-not-exist")).expect_err("missing");
	assert!(err.starts_with("cannot read"), "{err}");
}
