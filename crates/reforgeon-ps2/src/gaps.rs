//! What a program used that the runtime does not implement, kept so that a gap is visible
//! instead of silently doing nothing.
//!
//! Only the selector of an operation is kept (a syscall number, a function field or a hardware
//! register address), never guest code or data.

use std::collections::BTreeMap;
use std::fmt;

/// Distinct operations remembered; later ones are only counted.
const MAX_GAPS: usize = 64;

/// Where an unimplemented operation was met.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
	/// An R5900 encoding: the opcode, then the function field or `rt` field that selects it.
	Instruction,
	/// A kernel syscall number.
	Syscall,
	/// A `COP0` operation: the function field.
	Cop0,
	/// A `COP2` transfer: the `rs` field, then the control register.
	Cop2,
	/// An FPU operation: the format, then the function field.
	Fpu,
	/// A multimedia operation: the function field, then the sub-operation.
	Mmi,
	/// A vector unit upper instruction: the function field or extension index.
	VuUpper,
	/// A vector unit lower instruction: the operation or extension index.
	VuLower,
	/// A read of a hardware register: its physical address.
	Read,
	/// A write to a hardware register: its physical address.
	Write,
}

impl Gap {
	const fn label(self) -> &'static str {
		match self {
			Self::Instruction => "instr",
			Self::Syscall => "syscall",
			Self::Cop0 => "cop0",
			Self::Cop2 => "cop2",
			Self::Fpu => "fpu",
			Self::Mmi => "mmi",
			Self::VuUpper => "vu-upper",
			Self::VuLower => "vu-lower",
			Self::Read => "read",
			Self::Write => "write",
		}
	}
}

/// Unimplemented operations seen so far, with how often each one ran.
#[derive(Debug, Clone, Default)]
pub struct Gaps {
	seen: BTreeMap<(Gap, u32), u64>,
	dropped: u64,
}

impl Gaps {
	/// Counts one use of an unimplemented operation.
	#[cold]
	pub(crate) fn record(&mut self, gap: Gap, code: u32) {
		if let Some(count) = self.seen.get_mut(&(gap, code)) {
			*count = count.saturating_add(1);
		} else if self.seen.len() < MAX_GAPS {
			self.seen.insert((gap, code), 1);
		} else {
			self.dropped = self.dropped.saturating_add(1);
		}
	}

	/// Adds the counts of `other`, within the same bound.
	pub(crate) fn merge(&mut self, other: &Self) {
		for (&(gap, code), &count) in &other.seen {
			if let Some(mine) = self.seen.get_mut(&(gap, code)) {
				*mine = mine.saturating_add(count);
			} else if self.seen.len() < MAX_GAPS {
				self.seen.insert((gap, code), count);
			} else {
				self.dropped = self.dropped.saturating_add(count);
			}
		}
		self.dropped = self.dropped.saturating_add(other.dropped);
	}

	/// Uses of the operation `code` of `gap`.
	#[must_use]
	pub fn count(&self, gap: Gap, code: u32) -> u64 {
		self.seen.get(&(gap, code)).copied().unwrap_or(0)
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.seen.is_empty()
	}
}

/// `syscall:0x5B*3,read:0x10003C00*9`, without spaces so that a report stays one field.
impl fmt::Display for Gaps {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		for (index, ((gap, code), count)) in self.seen.iter().enumerate() {
			let comma = if index == 0 { "" } else { "," };
			write!(f, "{comma}{}:0x{code:X}*{count}", gap.label())?;
		}
		if self.dropped > 0 {
			write!(f, ",others*{}", self.dropped)?;
		}
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn repeats_are_counted_and_the_table_stays_bounded() {
		let mut gaps = Gaps::default();
		assert_eq!(gaps.to_string(), "");
		gaps.record(Gap::Syscall, 0x5B);
		gaps.record(Gap::Syscall, 0x5B);
		gaps.record(Gap::Read, 0x1000_3C00);
		assert_eq!(gaps.to_string(), "syscall:0x5B*2,read:0x10003C00*1");
		for code in 0..100 {
			gaps.record(Gap::Mmi, code);
		}
		assert_eq!(gaps.count(Gap::Syscall, 0x5B), 2);
		assert!(gaps.to_string().ends_with(",others*38"), "{gaps}");
	}
}
