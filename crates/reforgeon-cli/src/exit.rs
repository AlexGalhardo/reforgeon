//! Process exit status (SDD-000 section 6.3).
//!
//! `reforgeon-core` owns the mapping from error codes to exit codes (EPIC-005 decision D-8); this
//! type can only hold the twelve fixed values and converts from the integer a core error reports.

/// One of the twelve fixed exit statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitStatus {
	Success,
	Failure,
	Usage,
	InvalidImage,
	UnsupportedFormat,
	NotPs2Disc,
	PlayerMissing,
	BuildFailed,
	RunFailed,
	Io,
	Cancelled,
	NetworkDisabled,
}

impl ExitStatus {
	/// Every status, in table order.
	pub const ALL: [Self; 12] = [
		Self::Success,
		Self::Failure,
		Self::Usage,
		Self::InvalidImage,
		Self::UnsupportedFormat,
		Self::NotPs2Disc,
		Self::PlayerMissing,
		Self::BuildFailed,
		Self::RunFailed,
		Self::Io,
		Self::Cancelled,
		Self::NetworkDisabled,
	];

	/// The process exit code.
	#[must_use]
	pub fn code(self) -> u8 {
		match self {
			Self::Success => 0,
			Self::Failure => 1,
			Self::Usage => 2,
			Self::InvalidImage => 10,
			Self::UnsupportedFormat => 11,
			Self::NotPs2Disc => 12,
			Self::PlayerMissing => 20,
			Self::BuildFailed => 21,
			Self::RunFailed => 22,
			Self::Io => 30,
			Self::Cancelled => 40,
			Self::NetworkDisabled => 50,
		}
	}

	/// The status for an integer code, or `None` when it is not one of the twelve values.
	#[must_use]
	pub fn from_code(code: i32) -> Option<Self> {
		Self::ALL.into_iter().find(|s| i32::from(s.code()) == code)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::commands::EXIT_CODES;

	#[test]
	fn values_equal_the_sdd_000_table() {
		let codes: Vec<u8> = ExitStatus::ALL.iter().map(|s| s.code()).collect();
		let table: Vec<u8> = EXIT_CODES.iter().map(|(c, _)| *c).collect();
		assert_eq!(codes, table);
		assert_eq!(codes, [0, 1, 2, 10, 11, 12, 20, 21, 22, 30, 40, 50]);
	}

	#[test]
	fn every_table_value_round_trips() {
		for status in ExitStatus::ALL {
			assert_eq!(
				ExitStatus::from_code(i32::from(status.code())),
				Some(status)
			);
		}
	}

	#[test]
	fn values_outside_the_table_are_rejected() {
		for code in [
			-1,
			3,
			9,
			13,
			23,
			31,
			41,
			51,
			255,
			256,
			1000,
			i32::MAX,
			i32::MIN,
		] {
			assert_eq!(ExitStatus::from_code(code), None, "{code}");
		}
	}
}
