//! Typed errors of the core: every failure carries a registered `RF-` code
//! (SDD-000 section 8) except cancellation, which has none and exits with 40.

use std::fmt;

use crate::table::{EXIT_CANCELLED, lookup};

/// A code that exists in [`crate::ERROR_TABLE`].
///
/// Values come only from the associated constants or from [`ErrorCode::parse`],
/// so a `CoreError` can never carry an unregistered code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErrorCode(&'static str);

impl ErrorCode {
	pub const LIB_NOT_FOUND: Self = Self("RF-LIB-001");
	pub const LIB_ALREADY_ADDED: Self = Self("RF-LIB-002");
	pub const LIB_STORED_FILE: Self = Self("RF-LIB-003");
	pub const LIB_NO_BUILD: Self = Self("RF-LIB-004");
	pub const LIB_JOB_NOT_FOUND: Self = Self("RF-LIB-005");
	pub const LIB_CONFLICT: Self = Self("RF-LIB-006");
	pub const LIB_IMAGE_CHANGED: Self = Self("RF-LIB-007");
	pub const LIB_IMAGE_NOT_RECORDED: Self = Self("RF-LIB-008");
	pub const SAVE_NOT_FOUND: Self = Self("RF-SAVE-001");
	pub const SAVE_EXISTS: Self = Self("RF-SAVE-002");
	pub const SAVE_BACKUP_MISMATCH: Self = Self("RF-SAVE-003");
	pub const CFG_UNKNOWN_KEY: Self = Self("RF-CFG-001");
	pub const CFG_INVALID_VALUE: Self = Self("RF-CFG-002");
	pub const CFG_PARSE: Self = Self("RF-CFG-003");
	pub const CFG_USAGE: Self = Self("RF-CFG-004");
	pub const IO_GENERIC: Self = Self("RF-IO-001");
	pub const IO_PERMISSION: Self = Self("RF-IO-002");
	pub const IO_NO_SPACE: Self = Self("RF-IO-003");
	pub const IO_ESCAPE: Self = Self("RF-IO-004");
	pub const IO_ATOMIC_WRITE: Self = Self("RF-IO-005");
	pub const IO_DATA_DIR: Self = Self("RF-IO-006");
	pub const IO_VALIDATION: Self = Self("RF-IO-007");
	pub const NET_DISABLED: Self = Self("RF-NET-001");
	pub const NET_FAILED: Self = Self("RF-NET-002");
	pub const NET_TLS: Self = Self("RF-NET-003");
	pub const PATCH_REJECTED: Self = Self("RF-PATCH-001");
	pub const PATCH_NOT_FOUND: Self = Self("RF-PATCH-002");
	pub const PATCH_CONFLICT: Self = Self("RF-PATCH-003");
	pub const PATCH_NO_PROVIDER: Self = Self("RF-PATCH-004");
	pub const PATCH_EXPORT_EXISTS: Self = Self("RF-PATCH-005");
	pub const PATCH_NOT_ENABLEABLE: Self = Self("RF-PATCH-006");

	/// Looks `code` up in the registry.
	#[must_use]
	pub fn parse(code: &str) -> Option<Self> {
		lookup(code).map(|info| Self(info.code))
	}

	/// The `RF-<AREA>-NNN` text.
	#[must_use]
	pub fn as_str(self) -> &'static str {
		self.0
	}
}

impl fmt::Display for ErrorCode {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.0)
	}
}

/// Anything that maps to a registered code and a process exit code.
pub trait HasErrorCode {
	/// The registered code, or `None` for a cancellation.
	fn code(&self) -> Option<&'static str>;
	/// Exit code of SDD-000 section 6.3.
	fn exit_code(&self) -> i32;
}

/// Code, short message and optional detail of a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorBody {
	pub code: ErrorCode,
	pub message: String,
	/// Extra context that names no game content; for example `interrupted`.
	pub detail: Option<String>,
}

/// Failure of a core operation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CoreError {
	/// Files, directories, atomic writes.
	Storage(ErrorBody),
	/// Settings and usage.
	Config(ErrorBody),
	/// Library, state machines, locks.
	Library(ErrorBody),
	/// Job scheduling.
	Scheduler(ErrorBody),
	/// A failure of a lower crate (disc, analysis or engine) with its own registered code.
	Lower(ErrorBody),
	/// The job was cancelled; it has no code.
	Cancelled,
}

fn body(code: ErrorCode, message: impl Into<String>) -> ErrorBody {
	ErrorBody {
		code,
		message: message.into(),
		detail: None,
	}
}

impl CoreError {
	#[must_use]
	pub fn storage(code: ErrorCode, message: impl Into<String>) -> Self {
		Self::Storage(body(code, message))
	}

	#[must_use]
	pub fn config(code: ErrorCode, message: impl Into<String>) -> Self {
		Self::Config(body(code, message))
	}

	#[must_use]
	pub fn library(code: ErrorCode, message: impl Into<String>) -> Self {
		Self::Library(body(code, message))
	}

	#[must_use]
	pub fn scheduler(code: ErrorCode, message: impl Into<String>) -> Self {
		Self::Scheduler(body(code, message))
	}

	/// A failure reported by a lower crate; `code` is its registered code.
	#[must_use]
	pub fn lower(code: ErrorCode, message: impl Into<String>) -> Self {
		Self::Lower(body(code, message))
	}

	/// Maps an I/O failure to `RF-IO-002`, `RF-IO-003` or `RF-IO-001`.
	///
	/// `context` names the operation and never a path of the user's.
	#[must_use]
	pub fn from_io(err: &std::io::Error, context: &str) -> Self {
		let code = match err.kind() {
			std::io::ErrorKind::PermissionDenied => ErrorCode::IO_PERMISSION,
			std::io::ErrorKind::StorageFull => ErrorCode::IO_NO_SPACE,
			_ => ErrorCode::IO_GENERIC,
		};
		Self::storage(code, format!("{context}: {}", err.kind()))
	}

	/// Adds a detail string; a cancellation is returned unchanged.
	#[must_use]
	pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
		if let Self::Storage(b)
		| Self::Config(b)
		| Self::Library(b)
		| Self::Scheduler(b)
		| Self::Lower(b) = &mut self
		{
			b.detail = Some(detail.into());
		}
		self
	}

	/// The shared body, `None` for a cancellation.
	#[must_use]
	pub fn body(&self) -> Option<&ErrorBody> {
		match self {
			Self::Storage(b)
			| Self::Config(b)
			| Self::Library(b)
			| Self::Scheduler(b)
			| Self::Lower(b) => Some(b),
			Self::Cancelled => None,
		}
	}

	#[must_use]
	pub fn detail(&self) -> Option<&str> {
		self.body().and_then(|b| b.detail.as_deref())
	}
}

impl HasErrorCode for CoreError {
	fn code(&self) -> Option<&'static str> {
		self.body().map(|b| b.code.as_str())
	}

	fn exit_code(&self) -> i32 {
		match self.body() {
			// Every ErrorCode comes from the table; 1 is the unspecified failure.
			Some(b) => lookup(b.code.as_str()).map_or(1, |i| i.exit_code),
			None => EXIT_CANCELLED,
		}
	}
}

impl fmt::Display for CoreError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self.body() {
			Some(b) => {
				write!(f, "{}: {}", b.code, b.message)?;
				if let Some(d) = &b.detail {
					write!(f, " ({d})")?;
				}
				Ok(())
			}
			None => f.write_str("cancelled"),
		}
	}
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
	use std::collections::HashSet;
	use std::fs;
	use std::path::Path;

	use super::*;
	use crate::table::{ERROR_TABLE, exit_code_for};

	fn registry_codes_from_sdd() -> Vec<String> {
		let path =
			Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/sdds/000-shared-definitions.md");
		let text = fs::read_to_string(path).unwrap_or_default();
		let start = text.find("### 8.1 Initial registry").unwrap_or(text.len());
		let end = text[start..]
			.find("### 8.2")
			.map_or(text.len(), |i| start + i);
		text[start..end]
			.lines()
			.filter_map(|l| l.strip_prefix("| `RF-"))
			.filter_map(|l| l.split('`').next())
			.map(|c| format!("RF-{c}"))
			.collect()
	}

	#[test]
	fn error_table_matches_sdd_registry() {
		let sdd = registry_codes_from_sdd();
		assert_eq!(sdd.len(), 48, "section 8.1 should list 48 codes");
		let table: Vec<&str> = ERROR_TABLE.iter().map(|e| e.code).collect();
		assert_eq!(table, sdd.iter().map(String::as_str).collect::<Vec<_>>());
	}

	#[test]
	fn error_table_has_no_duplicate_codes() {
		let unique: HashSet<&str> = ERROR_TABLE.iter().map(|e| e.code).collect();
		assert_eq!(unique.len(), ERROR_TABLE.len());
	}

	#[test]
	fn error_table_codes_are_well_formed() {
		for e in ERROR_TABLE {
			let parts: Vec<&str> = e.code.split('-').collect();
			assert_eq!(parts.len(), 3, "{}", e.code);
			assert_eq!(parts[0], "RF");
			assert_eq!(parts[2].len(), 3);
			assert!(parts[2].bytes().all(|b| b.is_ascii_digit()));
			assert_ne!(e.meaning, "");
		}
	}

	#[test]
	fn exit_codes_follow_the_documented_table() {
		assert_eq!(exit_code_for("RF-DISC-002"), Some(11));
		assert_eq!(exit_code_for("RF-DISC-003"), Some(12));
		assert_eq!(exit_code_for("RF-DISC-006"), Some(12));
		assert_eq!(exit_code_for("RF-ENGINE-004"), Some(21));
		assert_eq!(exit_code_for("RF-ENGINE-010"), Some(20));
		assert_eq!(exit_code_for("RF-NET-001"), Some(50));
		assert_eq!(exit_code_for("RF-ELF-001"), Some(10));
		assert_eq!(exit_code_for("RF-LIB-004"), Some(22));
		assert_eq!(exit_code_for("RF-LIB-008"), Some(10));
		assert_eq!(exit_code_for("RF-CFG-004"), Some(2));
		assert_eq!(exit_code_for("RF-NET-002"), Some(1));
		assert_eq!(exit_code_for("RF-NET-003"), Some(1));
		for n in 1..=6 {
			assert_eq!(exit_code_for(&format!("RF-PATCH-00{n}")), Some(1));
		}
		assert_eq!(exit_code_for("RF-IO-007"), Some(30));
	}

	#[test]
	fn every_named_constant_is_registered() {
		let all = [
			ErrorCode::LIB_NOT_FOUND,
			ErrorCode::LIB_ALREADY_ADDED,
			ErrorCode::LIB_STORED_FILE,
			ErrorCode::LIB_NO_BUILD,
			ErrorCode::LIB_JOB_NOT_FOUND,
			ErrorCode::LIB_CONFLICT,
			ErrorCode::LIB_IMAGE_CHANGED,
			ErrorCode::LIB_IMAGE_NOT_RECORDED,
			ErrorCode::SAVE_NOT_FOUND,
			ErrorCode::SAVE_EXISTS,
			ErrorCode::SAVE_BACKUP_MISMATCH,
			ErrorCode::CFG_UNKNOWN_KEY,
			ErrorCode::CFG_INVALID_VALUE,
			ErrorCode::CFG_PARSE,
			ErrorCode::CFG_USAGE,
			ErrorCode::IO_GENERIC,
			ErrorCode::IO_PERMISSION,
			ErrorCode::IO_NO_SPACE,
			ErrorCode::IO_ESCAPE,
			ErrorCode::IO_ATOMIC_WRITE,
			ErrorCode::IO_DATA_DIR,
			ErrorCode::IO_VALIDATION,
			ErrorCode::NET_DISABLED,
			ErrorCode::NET_FAILED,
			ErrorCode::NET_TLS,
			ErrorCode::PATCH_REJECTED,
			ErrorCode::PATCH_NOT_FOUND,
			ErrorCode::PATCH_CONFLICT,
			ErrorCode::PATCH_NO_PROVIDER,
			ErrorCode::PATCH_EXPORT_EXISTS,
			ErrorCode::PATCH_NOT_ENABLEABLE,
		];
		for c in all {
			assert_eq!(ErrorCode::parse(c.as_str()), Some(c));
		}
		assert_eq!(ErrorCode::parse("RF-LIB-999"), None);
	}

	#[test]
	fn io_errors_map_by_kind() {
		use std::io::{Error, ErrorKind};
		let code = |k| CoreError::from_io(&Error::from(k), "write").code();
		assert_eq!(code(ErrorKind::PermissionDenied), Some("RF-IO-002"));
		assert_eq!(code(ErrorKind::StorageFull), Some("RF-IO-003"));
		assert_eq!(code(ErrorKind::NotFound), Some("RF-IO-001"));
	}

	#[test]
	fn cancelled_has_no_code_and_exits_40() {
		assert_eq!(CoreError::Cancelled.code(), None);
		assert_eq!(CoreError::Cancelled.exit_code(), 40);
		assert_eq!(CoreError::Cancelled.to_string(), "cancelled");
	}

	#[test]
	fn coded_errors_report_code_exit_and_detail() {
		let e = CoreError::library(ErrorCode::LIB_CONFLICT, "same serial")
			.with_detail("other image hash");
		assert_eq!(e.code(), Some("RF-LIB-006"));
		assert_eq!(e.exit_code(), 1);
		assert_eq!(e.detail(), Some("other image hash"));
		assert_eq!(e.to_string(), "RF-LIB-006: same serial (other image hash)");
		assert_eq!(
			CoreError::storage(ErrorCode::IO_ATOMIC_WRITE, "x").exit_code(),
			30
		);
		assert_eq!(
			CoreError::config(ErrorCode::CFG_UNKNOWN_KEY, "x").exit_code(),
			2
		);
		assert_eq!(
			CoreError::scheduler(ErrorCode::LIB_NO_BUILD, "x").exit_code(),
			22
		);
		assert_eq!(CoreError::Cancelled.with_detail("d"), CoreError::Cancelled);
	}
}
