//! `config get`, `config set` and `config list` (SDD-050 section 6.8).

use reforgeon_core::GameId;
use serde_json::{Value, json};

use super::Rendered;
use crate::backend::{Backend, BackendError, ConfigEntryView};
use crate::render::human;

/// Text of a setting value: strings as they are, everything else as compact JSON.
fn value_text(value: &Value) -> String {
	match value {
		Value::String(s) => s.clone(),
		other => other.to_string(),
	}
}

fn entry_json(entry: &ConfigEntryView) -> Value {
	json!({
		"key": entry.key,
		"value": entry.value,
		"source": entry.source,
		"not_applied": entry.not_applied,
	})
}

/// `run.scale = 2  (game SLUS-21672)`; a game source names the game that was asked for.
fn entry_line(entry: &ConfigEntryView, game: Option<&GameId>) -> String {
	let source = match (entry.source.as_str(), game) {
		("game", Some(id)) => format!("game {id}"),
		(other, _) => other.to_owned(),
	};
	let note = if entry.not_applied {
		", not yet applied"
	} else {
		""
	};
	let line = format!(
		"{} = {}  ({source}{note})",
		entry.key,
		value_text(&entry.value)
	);
	human::sanitize(&line) + "\n"
}

fn single(entry: &ConfigEntryView, game: Option<&GameId>) -> Rendered {
	Rendered {
		data: entry_json(entry),
		text: entry_line(entry, game),
		exit_code: 0,
	}
}

/// `config get <key> [--game <GameId>]`.
///
/// # Errors
/// The backend's error for an unknown key or an unreadable configuration.
pub fn get(
	backend: &dyn Backend,
	key: &str,
	game: Option<&GameId>,
) -> Result<Rendered, BackendError> {
	backend.config_get(key, game).map(|e| single(&e, game))
}

/// `config set <key> <value> [--game <GameId>]`.
///
/// # Errors
/// The backend's error for an unknown key, an invalid value or an unwritable configuration.
pub fn set(
	backend: &dyn Backend,
	key: &str,
	value: &str,
	game: Option<&GameId>,
) -> Result<Rendered, BackendError> {
	backend
		.config_set(key, value, game)
		.map(|e| single(&e, game))
}

/// `config unset <key> [--game <GameId>]`: the value that applies after the reset.
///
/// # Errors
/// The backend's error for an unknown key, a global-only key with a game, an unknown game or
/// an unwritable configuration.
pub fn unset(
	backend: &dyn Backend,
	key: &str,
	game: Option<&GameId>,
) -> Result<Rendered, BackendError> {
	backend.config_unset(key, game).map(|e| single(&e, game))
}

/// `config list [--game <GameId>]`.
///
/// # Errors
/// The backend's error for an unknown key or an unreadable configuration.
pub fn list(backend: &dyn Backend, game: Option<&GameId>) -> Result<Rendered, BackendError> {
	let entries = backend.config_list(game)?;
	let rows: Vec<Vec<String>> = entries
		.iter()
		.map(|e| {
			vec![
				e.key.clone(),
				value_text(&e.value),
				e.source.clone(),
				if e.not_applied {
					"not yet applied".to_owned()
				} else {
					String::new()
				},
			]
		})
		.collect();
	Ok(Rendered {
		data: Value::Array(entries.iter().map(entry_json).collect()),
		text: human::table(&["KEY", "VALUE", "SOURCE", "NOTE"], &rows),
		exit_code: 0,
	})
}

#[cfg(test)]
mod tests {
	use std::cell::RefCell;

	use super::*;
	use crate::backend::{DoctorView, ErrorKind};

	struct Fake {
		entries: Vec<ConfigEntryView>,
		error: Option<BackendError>,
		seen_game: RefCell<Vec<Option<GameId>>>,
	}

	impl Fake {
		fn new(entries: Vec<ConfigEntryView>) -> Self {
			Self {
				entries,
				error: None,
				seen_game: RefCell::new(Vec::new()),
			}
		}

		fn entry(&self, key: &str) -> Result<ConfigEntryView, BackendError> {
			if let Some(e) = &self.error {
				return Err(e.clone());
			}
			self.entries
				.iter()
				.find(|e| e.key == key)
				.cloned()
				.ok_or_else(unknown_key)
		}
	}

	fn unknown_key() -> BackendError {
		BackendError {
			code: Some("RF-CFG-001".to_owned()),
			message: "unknown configuration key".to_owned(),
			hint: None,
			exit_code: 2,
			kind: ErrorKind::Failed,
		}
	}

	impl Backend for Fake {
		fn config_get(
			&self,
			key: &str,
			game: Option<&GameId>,
		) -> Result<ConfigEntryView, BackendError> {
			self.seen_game.borrow_mut().push(game.cloned());
			self.entry(key)
		}
		fn config_set(
			&self,
			key: &str,
			value: &str,
			game: Option<&GameId>,
		) -> Result<ConfigEntryView, BackendError> {
			self.seen_game.borrow_mut().push(game.cloned());
			let mut e = self.entry(key)?;
			e.value = json!(value);
			e.source = if game.is_some() { "game" } else { "global" }.to_owned();
			Ok(e)
		}
		fn config_unset(
			&self,
			key: &str,
			game: Option<&GameId>,
		) -> Result<ConfigEntryView, BackendError> {
			self.seen_game.borrow_mut().push(game.cloned());
			let mut e = self.entry(key)?;
			e.source = if game.is_some() { "global" } else { "default" }.to_owned();
			Ok(e)
		}
		fn config_list(&self, game: Option<&GameId>) -> Result<Vec<ConfigEntryView>, BackendError> {
			self.seen_game.borrow_mut().push(game.cloned());
			match &self.error {
				Some(e) => Err(e.clone()),
				None => Ok(self.entries.clone()),
			}
		}
		fn doctor(&self) -> Result<DoctorView, BackendError> {
			Err(BackendError::usage("unused: doctor", None))
		}
		crate::backend::unused_documents!();
		crate::backend::unused_saves!();
		crate::backend::unused_jobs!();
	}

	fn entry(key: &str, value: Value, source: &str, not_applied: bool) -> ConfigEntryView {
		ConfigEntryView {
			key: key.to_owned(),
			value,
			source: source.to_owned(),
			not_applied,
		}
	}

	fn defaults() -> Fake {
		Fake::new(vec![
			entry("ui.theme", json!("system"), "default", false),
			entry("run.backend", json!("auto"), "default", true),
			entry("run.scale", json!(1), "default", false),
			entry("run.fullscreen", json!(false), "default", true),
		])
	}

	#[test]
	fn get_shows_key_value_and_source() {
		let r = get(&defaults(), "run.scale", None).unwrap();
		assert_eq!(r.text, "run.scale = 1  (default)\n");
		assert_eq!(
			r.data,
			json!({ "key": "run.scale", "value": 1, "source": "default", "not_applied": false })
		);
		assert_eq!(r.exit_code, 0);
		assert_eq!(
			get(&defaults(), "ui.theme", None).unwrap().text,
			"ui.theme = system  (default)\n"
		);
	}

	#[test]
	fn get_marks_entries_the_player_does_not_honour_yet() {
		let r = get(&defaults(), "run.backend", None).unwrap();
		assert_eq!(r.text, "run.backend = auto  (default, not yet applied)\n");
		assert_eq!(r.data["not_applied"], true);
	}

	#[test]
	fn set_with_a_game_names_the_game_and_passes_it_through() {
		let fake = defaults();
		let id: GameId = "SLUS-21672".parse().unwrap();
		let r = set(&fake, "run.scale", "2", Some(&id)).unwrap();
		assert_eq!(r.text, "run.scale = 2  (game SLUS-21672)\n");
		assert_eq!(r.data["value"], "2");
		assert_eq!(r.data["source"], "game");
		assert_eq!(*fake.seen_game.borrow(), [Some(id)]);
		let r = set(&fake, "run.scale", "3", None).unwrap();
		assert_eq!(r.text, "run.scale = 3  (global)\n");
		assert_eq!(fake.seen_game.borrow()[1], None);
	}

	#[test]
	fn config_unset_shows_the_value_that_applies_after_the_reset() {
		let fake = defaults();
		let id: GameId = "SLUS-21672".parse().unwrap();
		let r = unset(&fake, "run.scale", Some(&id)).unwrap();
		assert_eq!(
			r.text,
			"run.scale = 1  (global)
"
		);
		assert_eq!(
			r.data,
			json!({ "key": "run.scale", "value": 1, "source": "global", "not_applied": false })
		);
		assert_eq!(*fake.seen_game.borrow(), [Some(id)]);
		let r = unset(&fake, "run.backend", None).unwrap();
		assert_eq!(
			r.text,
			"run.backend = auto  (default, not yet applied)
"
		);
		assert_eq!(unset(&fake, "nope", None).unwrap_err(), unknown_key());
	}

	#[test]
	fn list_is_a_table_and_marks_not_yet_applied_entries() {
		let r = list(&defaults(), None).unwrap();
		assert_eq!(
			r.text,
			"KEY             VALUE   SOURCE   NOTE\n\
			 ui.theme        system  default\n\
			 run.backend     auto    default  not yet applied\n\
			 run.scale       1       default\n\
			 run.fullscreen  false   default  not yet applied\n"
		);
		assert_eq!(
			r.data,
			json!([
				{ "key": "ui.theme", "value": "system", "source": "default", "not_applied": false },
				{ "key": "run.backend", "value": "auto", "source": "default", "not_applied": true },
				{ "key": "run.scale", "value": 1, "source": "default", "not_applied": false },
				{ "key": "run.fullscreen", "value": false, "source": "default", "not_applied": true },
			])
		);
	}

	#[test]
	fn list_passes_the_game_through() {
		let fake = defaults();
		let id: GameId = "SLUS-21672".parse().unwrap();
		list(&fake, Some(&id)).unwrap();
		assert_eq!(*fake.seen_game.borrow(), [Some(id)]);
	}

	#[test]
	fn an_empty_list_is_an_empty_array_and_a_header() {
		let r = list(&Fake::new(Vec::new()), None).unwrap();
		assert_eq!(r.data, json!([]));
		assert_eq!(r.text, "KEY  VALUE  SOURCE  NOTE\n");
	}

	#[test]
	fn backend_errors_pass_through_unchanged() {
		let fake = defaults();
		assert_eq!(get(&fake, "nope", None).unwrap_err(), unknown_key());
		assert_eq!(set(&fake, "nope", "1", None).unwrap_err(), unknown_key());
		let mut broken = defaults();
		broken.error = Some(unknown_key());
		assert_eq!(list(&broken, None).unwrap_err(), unknown_key());
	}

	#[test]
	fn hostile_values_cannot_inject_control_characters_into_text() {
		let fake = Fake::new(vec![entry(
			"ui.language",
			json!("en\u{1b}[2J\nnext"),
			"global",
			false,
		)]);
		let r = get(&fake, "ui.language", None).unwrap();
		assert_eq!(r.text.lines().count(), 1);
		assert!(!r.text.contains('\u{1b}'));
		let r = list(&fake, None).unwrap();
		assert!(!r.text.contains('\u{1b}'));
		assert_eq!(r.text.lines().count(), 2);
	}
}
