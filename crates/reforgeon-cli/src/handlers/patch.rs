//! The `patch` command group (EPIC-011). Every user-supplied text (names, descriptions,
//! authors, origins) passes through `human::sanitize` before display, either directly or
//! through the table and key-value helpers, which sanitise each cell.

use std::fmt::Write as _;

use serde_json::Value;

use super::Rendered;
use crate::backend::{Backend, BackendError};
use crate::render::human;

fn text(value: &Value) -> String {
	value.as_str().map_or_else(|| "-".to_owned(), str::to_owned)
}

fn flag(value: &Value) -> String {
	if value.as_bool() == Some(true) {
		"yes".to_owned()
	} else {
		"no".to_owned()
	}
}

fn size(value: &Value) -> String {
	value
		.as_u64()
		.map_or_else(|| "-".to_owned(), human::format_size)
}

fn line(prefix: &str, name: &Value, suffix: &str) -> String {
	format!("{prefix}{}{suffix}\n", human::sanitize(&text(name)))
}

/// `patch list <GameId>`.
///
/// # Errors
/// The backend's error.
pub fn list(backend: &dyn Backend, game: &str) -> Result<Rendered, BackendError> {
	let data = backend.patch_list(game)?;
	let patches = data["patches"].as_array().map_or(&[][..], Vec::as_slice);
	let mut out = String::new();
	if patches.is_empty() {
		out.push_str("No patches are stored for this game.\n");
	} else {
		let rows: Vec<Vec<String>> = patches
			.iter()
			.map(|p| {
				vec![
					text(&p["name"]),
					text(&p["status"]),
					flag(&p["enabled"]),
					size(&p["size_bytes"]),
					text(&p["origin"]),
				]
			})
			.collect();
		out.push_str(&human::table(
			&["NAME", "STATUS", "ENABLED", "SIZE", "ORIGIN"],
			&rows,
		));
	}
	if let Some(files) = data["unregistered"].as_array().filter(|f| !f.is_empty()) {
		out.push_str("Files in the patch directory that are not registered:\n");
		for file in files {
			out.push_str(&line("  ", file, ""));
		}
	}
	if let Some(n) = data["ignored"].as_u64().filter(|n| *n > 0) {
		let _ = writeln!(out, "{n} other entries in the patch directory are ignored.");
	}
	if let Some(hash) = data["patch_set_sha256"].as_str() {
		let _ = writeln!(out, "Enabled set hash: {}", human::sanitize(hash));
	}
	Ok(Rendered {
		data,
		text: out,
		exit_code: 0,
	})
}

fn view_block(data: &Value) -> String {
	human::key_value_block(&[
		("Name", text(&data["name"])),
		("Status", text(&data["status"])),
		("Enabled", flag(&data["enabled"])),
		("Size", size(&data["size_bytes"])),
		("SHA-256", text(&data["sha256"])),
		("Description", text(&data["description"])),
		("Author", text(&data["author"])),
		("Origin", text(&data["origin"])),
		("Declared CRC", text(&data["declared_crc"])),
		("Disc version", text(&data["disc_version"])),
		("Added", text(&data["added_at"])),
	])
}

/// `patch show <GameId> <name>`.
///
/// # Errors
/// The backend's error.
pub fn show(backend: &dyn Backend, game: &str, name: &str) -> Result<Rendered, BackendError> {
	let data = backend.patch_show(game, name)?;
	Ok(Rendered {
		text: view_block(&data),
		data,
		exit_code: 0,
	})
}

/// `patch add <GameId> <file> [--description <text>] [--author <text>]`.
///
/// # Errors
/// The backend's error.
pub fn add(
	backend: &dyn Backend,
	game: &str,
	file: &str,
	description: Option<&str>,
	author: Option<&str>,
) -> Result<Rendered, BackendError> {
	let data = backend.patch_add(game, file, description, author)?;
	let out = format!(
		"Added {}. Stored disabled; only the text rules were checked, not that the patch works. Enable it with 'reforgeon patch enable {game} <name>'.\n",
		human::sanitize(&text(&data["name"]))
	);
	Ok(Rendered {
		data,
		text: out,
		exit_code: 0,
	})
}

/// `patch enable|disable <GameId> <name>`.
///
/// # Errors
/// The backend's error.
pub fn set_enabled(
	backend: &dyn Backend,
	game: &str,
	name: &str,
	enabled: bool,
) -> Result<Rendered, BackendError> {
	let data = backend.patch_set_enabled(game, name, enabled)?;
	let verb = if enabled { "Enabled " } else { "Disabled " };
	Ok(Rendered {
		text: line(verb, &data["name"], ""),
		data,
		exit_code: 0,
	})
}

/// `patch remove <GameId> <name> --yes`.
///
/// # Errors
/// The backend's error.
pub fn remove(backend: &dyn Backend, game: &str, name: &str) -> Result<Rendered, BackendError> {
	let data = backend.patch_remove(game, name)?;
	Ok(Rendered {
		text: line("Removed ", &data["removed"], ""),
		data,
		exit_code: 0,
	})
}

/// `patch export <GameId> <name> <destination>`.
///
/// # Errors
/// The backend's error.
pub fn export(
	backend: &dyn Backend,
	game: &str,
	name: &str,
	destination: &str,
) -> Result<Rendered, BackendError> {
	let data = backend.patch_export(game, name, destination)?;
	let bytes = data["bytes"].as_u64().unwrap_or_default();
	Ok(Rendered {
		text: format!(
			"Exported {} ({bytes} bytes) to {}\n",
			human::sanitize(&text(&data["name"])),
			human::sanitize(destination)
		),
		data,
		exit_code: 0,
	})
}

/// `patch lookup <GameId> --yes`.
///
/// # Errors
/// The backend's error: the gates (`RF-NET-001`) first, then `RF-PATCH-004` while no provider
/// exists.
pub fn lookup(backend: &dyn Backend, game: &str, yes: bool) -> Result<Rendered, BackendError> {
	let data = backend.patch_lookup(game, yes)?;
	let stored = data["stored"].as_array().map_or(0, Vec::len);
	let rejected = data["rejected"].as_array().map_or(0, Vec::len);
	Ok(Rendered {
		text: format!("Stored {stored} candidate(s) disabled; {rejected} rejected.\n"),
		data,
		exit_code: 0,
	})
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::*;
	use crate::backend::ErrorKind;

	struct Fake {
		doc: Value,
	}

	impl Backend for Fake {
		fn config_get(
			&self,
			_: &str,
			_: Option<&reforgeon_core::GameId>,
		) -> Result<crate::backend::ConfigEntryView, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn config_set(
			&self,
			_: &str,
			_: &str,
			_: Option<&reforgeon_core::GameId>,
		) -> Result<crate::backend::ConfigEntryView, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn config_unset(
			&self,
			_: &str,
			_: Option<&reforgeon_core::GameId>,
		) -> Result<crate::backend::ConfigEntryView, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn config_list(
			&self,
			_: Option<&reforgeon_core::GameId>,
		) -> Result<Vec<crate::backend::ConfigEntryView>, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn doctor(&self) -> Result<crate::backend::DoctorView, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn library_list(&self) -> Result<Value, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn library_show(&self, _: &str) -> Result<Value, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn library_remove(&self, _: &str, _: bool) -> Result<Value, BackendError> {
			Err(BackendError::usage("unused", None))
		}
		fn patch_list(&self, _: &str) -> Result<Value, BackendError> {
			Ok(self.doc.clone())
		}
		fn patch_show(&self, _: &str, _: &str) -> Result<Value, BackendError> {
			Ok(self.doc.clone())
		}
		fn patch_add(
			&self,
			_: &str,
			_: &str,
			_: Option<&str>,
			_: Option<&str>,
		) -> Result<Value, BackendError> {
			Ok(self.doc.clone())
		}
		fn patch_set_enabled(&self, _: &str, _: &str, _: bool) -> Result<Value, BackendError> {
			Ok(self.doc.clone())
		}
		fn patch_remove(&self, _: &str, _: &str) -> Result<Value, BackendError> {
			Ok(self.doc.clone())
		}
		fn patch_export(&self, _: &str, _: &str, _: &str) -> Result<Value, BackendError> {
			Ok(self.doc.clone())
		}
		fn patch_lookup(&self, _: &str, _: bool) -> Result<Value, BackendError> {
			Err(BackendError {
				code: Some("RF-PATCH-004".to_owned()),
				message: "none".to_owned(),
				hint: None,
				exit_code: 1,
				kind: ErrorKind::Failed,
			})
		}
		crate::backend::unused_saves!();
		crate::backend::unused_jobs!();
	}

	fn hostile() -> Value {
		json!({
			"game_id": "SLUS-21672",
			"patches": [{
				"name": "synthetic-a.pnach",
				"status": "ok",
				"enabled": true,
				"size_bytes": 2048,
				"sha256": "a".repeat(64),
				"description": "bad\u{202e}text\u{1b}[31m",
				"author": "someone\nelse",
				"origin": "user",
				"declared_crc": null,
				"disc_version": "1.00",
				"added_at": "2026-01-01T00:00:00Z"
			}],
			"unregistered": ["synthetic-u.pnach"],
			"ignored": 2,
			"patch_set_sha256": "b".repeat(64)
		})
	}

	#[test]
	fn list_shows_the_table_the_unregistered_files_and_the_hash() {
		let fake = Fake { doc: hostile() };
		let out = list(&fake, "SLUS-21672").expect("list");
		assert!(out.text.contains("NAME"));
		assert!(out.text.contains("synthetic-a.pnach"));
		assert!(out.text.contains("2.0 KiB"));
		assert!(out.text.contains("synthetic-u.pnach"));
		assert!(out.text.contains("2 other entries"));
		assert!(out.text.contains("Enabled set hash"));
		assert_eq!(out.data["patches"][0]["status"], "ok");
	}

	#[test]
	fn show_sanitises_hostile_text() {
		let fake = Fake {
			doc: hostile()["patches"][0].clone(),
		};
		let out = show(&fake, "SLUS-21672", "synthetic-a.pnach").expect("show");
		assert!(!out.text.contains('\u{202e}'));
		assert!(!out.text.contains('\u{1b}'));
		assert!(out.text.contains("\\u{202e}"));
		assert!(out.text.contains("\\u{a}"));
	}

	#[test]
	fn the_other_commands_name_the_patch_and_an_empty_list_says_so() {
		let one = json!({ "name": "synthetic-a.pnach", "removed": "synthetic-a.pnach",
			"bytes": 4, "stored": [], "rejected": [] });
		let fake = Fake { doc: one };
		assert!(
			add(&fake, "SLUS-21672", "x", None, None)
				.expect("add")
				.text
				.contains("Stored disabled")
		);
		assert!(
			set_enabled(&fake, "SLUS-21672", "n", true)
				.expect("enable")
				.text
				.starts_with("Enabled synthetic-a.pnach")
		);
		assert!(
			set_enabled(&fake, "SLUS-21672", "n", false)
				.expect("disable")
				.text
				.starts_with("Disabled ")
		);
		assert_eq!(
			remove(&fake, "SLUS-21672", "n").expect("remove").text,
			"Removed synthetic-a.pnach\n"
		);
		assert!(
			export(&fake, "SLUS-21672", "n", "dest.pnach")
				.expect("export")
				.text
				.contains("(4 bytes)")
		);
		let empty = Fake {
			doc: json!({ "patches": [], "unregistered": [], "ignored": 0, "patch_set_sha256": null }),
		};
		assert!(
			list(&empty, "SLUS-21672")
				.expect("list")
				.text
				.starts_with("No patches")
		);
		assert_eq!(
			lookup(&fake, "SLUS-21672", true).err().and_then(|e| e.code),
			Some("RF-PATCH-004".to_owned())
		);
	}
}
