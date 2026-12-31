//! The seam between the command line and the application: everything a command needs from
//! `reforgeon-core` goes through [`Backend`], so handlers and renderers are tested with a fake.

use std::path::Path;

use reforgeon_core::GameId;
use serde_json::Value;

/// Why a backend call failed, as far as rendering is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
	Failed,
	/// The job was cancelled; this is not a failure of the program.
	Cancelled,
}

/// A failure reported by the backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendError {
	/// Registry code `RF-<AREA>-NNN` when the failure has one.
	pub code: Option<String>,
	pub message: String,
	pub hint: Option<String>,
	/// Exit code the core reports; converted through `ExitStatus::from_code` by the dispatcher.
	pub exit_code: i32,
	pub kind: ErrorKind,
}

impl BackendError {
	/// A usage error detected after parsing (for example a missing confirmation flag).
	#[must_use]
	pub fn usage(message: impl Into<String>, hint: Option<String>) -> Self {
		Self {
			code: Some("RF-CFG-004".to_owned()),
			message: message.into(),
			hint,
			exit_code: 2,
			kind: ErrorKind::Failed,
		}
	}
}

/// Receives the complete event objects of a running job, in order.
pub trait EventSink {
	fn event(&mut self, event: &Value);
}

/// One setting as shown by `config get` and `config list`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigEntryView {
	pub key: String,
	pub value: Value,
	/// `default`, `global`, `game`, `env` or `flag`.
	pub source: String,
	/// The player has no option for this key yet.
	pub not_applied: bool,
}

/// Outcome of one `doctor` check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
	Ok,
	Warn,
	Fail,
}

impl CheckStatus {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Ok => "ok",
			Self::Warn => "warn",
			Self::Fail => "fail",
		}
	}
}

/// One `doctor` check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorCheck {
	pub id: String,
	pub status: CheckStatus,
	pub message: Option<String>,
}

/// Result of `doctor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorView {
	pub checks: Vec<DoctorCheck>,
	pub failures: u32,
	pub warnings: u32,
}

/// Everything the commands need from the application.
///
/// One-document commands return the `data` value; job commands emit events into the sink and
/// end with exactly one terminal event.
#[expect(
	clippy::missing_errors_doc,
	reason = "every method fails with the BackendError of the operation it names; one statement on the trait covers them"
)]
pub trait Backend {
	fn config_get(&self, key: &str, game: Option<&GameId>)
	-> Result<ConfigEntryView, BackendError>;
	fn config_set(
		&self,
		key: &str,
		value: &str,
		game: Option<&GameId>,
	) -> Result<ConfigEntryView, BackendError>;
	fn config_unset(
		&self,
		key: &str,
		game: Option<&GameId>,
	) -> Result<ConfigEntryView, BackendError>;
	fn config_list(&self, game: Option<&GameId>) -> Result<Vec<ConfigEntryView>, BackendError>;
	fn doctor(&self) -> Result<DoctorView, BackendError>;

	fn library_list(&self) -> Result<Value, BackendError>;
	fn library_show(&self, game: &str) -> Result<Value, BackendError>;
	/// Removes the library entry; with `everything` also the game's saves, patches, mods,
	/// settings and reports.
	fn library_remove(&self, game: &str, everything: bool) -> Result<Value, BackendError>;

	fn patch_list(&self, game: &str) -> Result<Value, BackendError>;
	fn patch_show(&self, game: &str, name: &str) -> Result<Value, BackendError>;
	fn patch_add(
		&self,
		game: &str,
		file: &str,
		description: Option<&str>,
		author: Option<&str>,
	) -> Result<Value, BackendError>;
	fn patch_set_enabled(
		&self,
		game: &str,
		name: &str,
		enabled: bool,
	) -> Result<Value, BackendError>;
	fn patch_remove(&self, game: &str, name: &str) -> Result<Value, BackendError>;
	fn patch_export(
		&self,
		game: &str,
		name: &str,
		destination: &str,
	) -> Result<Value, BackendError>;
	/// The patch lookup: the gates first, then the provider, then the confirmation `yes`.
	fn patch_lookup(&self, game: &str, yes: bool) -> Result<Value, BackendError>;

	fn saves_list(&self, game: &str) -> Result<Value, BackendError>;
	fn saves_backup(&self, game: &str) -> Result<Value, BackendError>;
	/// Copies one save file to `destination`; with `overwrite` an existing file is replaced.
	fn saves_export(
		&self,
		game: &str,
		name: &str,
		destination: &str,
		overwrite: bool,
	) -> Result<Value, BackendError>;
	fn saves_import(&self, game: &str, source: &str) -> Result<Value, BackendError>;
	fn saves_restore(&self, game: &str, backup: &str) -> Result<Value, BackendError>;
	/// Deletes one save file or `backups/<BackupId>`; the confirmation was the parser's `--yes`.
	fn saves_delete(&self, game: &str, name: &str) -> Result<Value, BackendError>;

	fn identify(&self, image: &str, sink: &mut dyn EventSink) -> Result<(), BackendError>;
	fn analyze(&self, target: &str, sink: &mut dyn EventSink) -> Result<(), BackendError>;
	fn library_add(&self, image: &str, sink: &mut dyn EventSink) -> Result<(), BackendError>;
	fn library_scan(&self, sink: &mut dyn EventSink) -> Result<(), BackendError>;
	/// Makes the game's executable from `player`, or from the player next to the program.
	fn build(
		&self,
		game: &str,
		player: Option<&Path>,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError>;
	fn run(
		&self,
		game: &str,
		build: Option<&str>,
		sink: &mut dyn EventSink,
	) -> Result<(), BackendError>;
	fn report(&self, game: &str, sink: &mut dyn EventSink) -> Result<(), BackendError>;
}

/// Stand-ins for the commands a unit test does not exercise, so a test fake lists only what it
/// uses. Each answers with a usage error that names the call.
#[cfg(test)]
macro_rules! unused_documents {
	() => {
		fn library_list(&self) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: library list",
				None,
			))
		}
		fn library_show(
			&self,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: library show",
				None,
			))
		}
		fn library_remove(
			&self,
			_: &str,
			_: bool,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: library remove",
				None,
			))
		}
		fn patch_list(&self, _: &str) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch list",
				None,
			))
		}
		fn patch_show(
			&self,
			_: &str,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch show",
				None,
			))
		}
		fn patch_add(
			&self,
			_: &str,
			_: &str,
			_: Option<&str>,
			_: Option<&str>,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch add",
				None,
			))
		}
		fn patch_set_enabled(
			&self,
			_: &str,
			_: &str,
			_: bool,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch enable",
				None,
			))
		}
		fn patch_remove(
			&self,
			_: &str,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch remove",
				None,
			))
		}
		fn patch_export(
			&self,
			_: &str,
			_: &str,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch export",
				None,
			))
		}
		fn patch_lookup(
			&self,
			_: &str,
			_: bool,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: patch lookup",
				None,
			))
		}
	};
}

#[cfg(test)]
macro_rules! unused_saves {
	() => {
		fn saves_list(&self, _: &str) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: saves list",
				None,
			))
		}
		fn saves_backup(
			&self,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: saves backup",
				None,
			))
		}
		fn saves_export(
			&self,
			_: &str,
			_: &str,
			_: &str,
			_: bool,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: saves export",
				None,
			))
		}
		fn saves_import(
			&self,
			_: &str,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: saves import",
				None,
			))
		}
		fn saves_restore(
			&self,
			_: &str,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: saves restore",
				None,
			))
		}
		fn saves_delete(
			&self,
			_: &str,
			_: &str,
		) -> Result<serde_json::Value, $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: saves delete",
				None,
			))
		}
	};
}

#[cfg(test)]
macro_rules! unused_jobs {
	() => {
		fn identify(
			&self,
			_: &str,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: identify",
				None,
			))
		}
		fn analyze(
			&self,
			_: &str,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: analyze",
				None,
			))
		}
		fn library_add(
			&self,
			_: &str,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: library add",
				None,
			))
		}
		fn library_scan(
			&self,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage(
				"unused: library scan",
				None,
			))
		}
		fn build(
			&self,
			_: &str,
			_: Option<&std::path::Path>,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage("unused: build", None))
		}
		fn run(
			&self,
			_: &str,
			_: Option<&str>,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage("unused: run", None))
		}
		fn report(
			&self,
			_: &str,
			_: &mut dyn $crate::backend::EventSink,
		) -> Result<(), $crate::backend::BackendError> {
			Err($crate::backend::BackendError::usage("unused: report", None))
		}
	};
}

#[cfg(test)]
pub(crate) use {unused_documents, unused_jobs, unused_saves};

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn usage_errors_carry_the_registry_code_and_exit_2() {
		let e = BackendError::usage("m", Some("h".to_owned()));
		assert_eq!(e.code.as_deref(), Some("RF-CFG-004"));
		assert_eq!(e.exit_code, 2);
		assert_eq!(e.kind, ErrorKind::Failed);
	}
}
