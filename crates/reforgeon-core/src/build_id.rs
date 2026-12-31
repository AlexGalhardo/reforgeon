//! Identity of one build.

use std::fmt;

/// Error from parsing a [`BuildId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildIdError(&'static str);

impl fmt::Display for BuildIdError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "invalid build id: {}", self.0)
	}
}

impl std::error::Error for BuildIdError {}

/// `bld-<yyyymmddThhmmssZ>-<8 hex>` (SDD-000). The hex part is the start of the SHA-256 of the
/// player the build was made from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BuildId(String);

fn valid_utc_stamp(s: &str) -> bool {
	let b = s.as_bytes();
	if b.len() != 16 || b[8] != b'T' || b[15] != b'Z' {
		return false;
	}
	let num = |r: std::ops::Range<usize>| -> Option<u32> {
		let part = s.get(r)?;
		part.bytes()
			.all(|c| c.is_ascii_digit())
			.then(|| part.parse().ok())
			.flatten()
	};
	let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
		num(0..4),
		num(4..6),
		num(6..8),
		num(9..11),
		num(11..13),
		num(13..15),
	) else {
		return false;
	};
	year >= 1970
		&& (1..=12).contains(&month)
		&& (1..=31).contains(&day)
		&& hour < 24
		&& minute < 60
		&& second < 60
}

fn is_lower_hex(s: &str, len: usize) -> bool {
	s.len() == len
		&& s.bytes()
			.all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl BuildId {
	/// Builds an identifier from a UTC timestamp `yyyymmddThhmmssZ` and the 64-digit SHA-256 of
	/// the player.
	///
	/// # Errors
	/// [`BuildIdError`] when either part is malformed.
	pub fn from_parts(utc: &str, player_sha256: &str) -> Result<Self, BuildIdError> {
		if !valid_utc_stamp(utc) {
			return Err(BuildIdError("bad timestamp"));
		}
		if !is_lower_hex(player_sha256, 64) {
			return Err(BuildIdError("the hash must be 64 lowercase hex digits"));
		}
		let short = player_sha256.get(..8).unwrap_or_default();
		Ok(Self(format!("bld-{utc}-{short}")))
	}

	/// Parses the textual form.
	///
	/// # Errors
	/// [`BuildIdError`] when the text is not a valid identifier.
	pub fn parse(s: &str) -> Result<Self, BuildIdError> {
		let (stamp, short) = s
			.strip_prefix("bld-")
			.and_then(|rest| rest.split_once('-'))
			.ok_or(BuildIdError("expected bld-<timestamp>-<8 hex>"))?;
		if !valid_utc_stamp(stamp) {
			return Err(BuildIdError("bad timestamp"));
		}
		if !is_lower_hex(short, 8) {
			return Err(BuildIdError("the hash part must be 8 lowercase hex digits"));
		}
		Ok(Self(s.to_owned()))
	}

	/// Textual form.
	#[must_use]
	pub fn as_str(&self) -> &str {
		&self.0
	}
}

impl fmt::Display for BuildId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.0)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const HASH: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

	#[test]
	fn an_identifier_round_trips() {
		let id = BuildId::from_parts("20261128T140307Z", HASH).expect("parts");
		assert_eq!(id.as_str(), "bld-20261128T140307Z-a1b2c3d4");
		assert_eq!(id.to_string(), id.as_str());
		assert_eq!(BuildId::parse(id.as_str()), Ok(id));
	}

	#[test]
	fn malformed_parts_are_refused() {
		for utc in [
			"",
			"20261128T140307",
			"20261328T140307Z",
			"20261128T250307Z",
			"20261128T146007Z",
			"2026112aT140307Z",
			"20261128 140307Z",
		] {
			assert!(BuildId::from_parts(utc, HASH).is_err(), "{utc}");
		}
		for hash in ["", "a1b2c3d4", &HASH.to_uppercase(), &"g".repeat(64)] {
			assert!(BuildId::from_parts("20261128T140307Z", hash).is_err());
		}
		for s in [
			"",
			"bld-",
			"bld-20261128T140307Z",
			"bld-20261128T140307Z-a1b2c3d",
			"bld-20261128T140307Z-a1b2c3dg",
			"bld-20261128T140307Z-A1B2C3D4",
			"xyz-20261128T140307Z-a1b2c3d4",
			"bld-20261128T140307Z-a1b2c3d4-x",
		] {
			assert!(BuildId::parse(s).is_err(), "{s}");
		}
	}
}
