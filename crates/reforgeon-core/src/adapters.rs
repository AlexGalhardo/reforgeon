//! Adapters from the errors of the lower crates to [`CoreError`].
//!
//! Codes pass through unchanged (SDD-040 section 11); a cancellation stays a cancellation.
//! The message is the lower error's text without its own `RF-` prefix, because
//! [`CoreError`] prints the code itself.

use reforgeon_analysis::ElfError;
use reforgeon_disc::DiscError;

use crate::error::{CoreError, ErrorCode};

fn without_code(text: &str) -> String {
	match text.split_once(": ") {
		Some((head, rest)) if head.starts_with("RF-") => rest.to_owned(),
		_ => text.to_owned(),
	}
}

fn lower(code: Option<&'static str>, text: &str) -> CoreError {
	// An unregistered code cannot occur (each crate tests its codes against SDD-000);
	// the generic I/O code keeps the function total.
	let code = code
		.and_then(ErrorCode::parse)
		.unwrap_or(ErrorCode::IO_GENERIC);
	CoreError::lower(code, without_code(text))
}

/// `RF-DISC-*` of `reforgeon-disc`.
#[must_use]
pub fn from_disc(err: &DiscError) -> CoreError {
	match err {
		DiscError::Cancelled => CoreError::Cancelled,
		other => lower(other.code(), &other.to_string()),
	}
}

/// `RF-ELF-*` of `reforgeon-analysis`.
#[must_use]
pub fn from_elf(err: &ElfError) -> CoreError {
	match err {
		ElfError::Cancelled => CoreError::Cancelled,
		other => lower(other.code(), &other.to_string()),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::error::HasErrorCode;
	use reforgeon_analysis::ElfError;
	use reforgeon_disc::{DiscError, NotPs2Reason};

	#[test]
	fn disc_codes_and_exit_codes_pass_through() {
		let cases = [
			(DiscError::UnsupportedFormat("x"), "RF-DISC-002", 11),
			(
				DiscError::NotPs2Disc(NotPs2Reason::SystemCnfMissing),
				"RF-DISC-003",
				12,
			),
			(DiscError::InvalidBootEntry("x"), "RF-DISC-006", 12),
			(DiscError::MalformedIso("x"), "RF-DISC-004", 10),
		];
		for (err, code, exit) in cases {
			let core = from_disc(&err);
			assert_eq!(core.code(), Some(code));
			assert_eq!(core.exit_code(), exit);
			assert!(
				!core.to_string()[code.len() + 2..].starts_with("RF-"),
				"{core}"
			);
		}
	}

	#[test]
	fn elf_codes_pass_through() {
		assert_eq!(from_elf(&ElfError::BadMagic).code(), Some("RF-ELF-001"));
		assert_eq!(from_elf(&ElfError::BadMagic).exit_code(), 10);
		assert_eq!(
			from_elf(&ElfError::IopModule { reason: "x" }).code(),
			Some("RF-ELF-005")
		);
	}

	#[test]
	fn cancellation_stays_a_cancellation() {
		assert_eq!(from_disc(&DiscError::Cancelled), CoreError::Cancelled);
		assert_eq!(from_elf(&ElfError::Cancelled), CoreError::Cancelled);
	}
}
