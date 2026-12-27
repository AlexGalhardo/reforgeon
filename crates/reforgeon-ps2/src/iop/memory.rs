//! IOP memory allocation (`sysmem`): first fit in 256-byte units.

use std::collections::BTreeMap;

/// Allocation granularity of the real `sysmem`.
const UNIT: u32 = 0x100;
const END: u32 = 0x0020_0000;
/// The kernel's own memory, below anything handed out. It ends past the buffer at `0x10000`
/// that the EE is told to send its command packets to.
const KERNEL_END: u32 = 0x0001_1000;
/// Receive buffers the RPC services answered in Rust advertise to the other processor.
const RESERVED: (u32, u32) = (0x0004_0000, 0x0008_0000);

/// Where a new block may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
	Low,
	High,
	/// Exactly at this address.
	At(u32),
	/// The lowest free address at or above this one.
	Above(u32),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Allocator {
	/// Start of each block and its length.
	blocks: BTreeMap<u32, u32>,
}

impl Allocator {
	/// Free ranges in address order.
	fn gaps(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
		let mut used: Vec<(u32, u32)> = self
			.blocks
			.iter()
			.map(|(&at, &size)| (at, at + size))
			.collect();
		used.push(RESERVED);
		used.sort_unstable();
		let mut free_from = KERNEL_END;
		used.push((END, END));
		used.into_iter().filter_map(move |(start, end)| {
			let gap = (free_from, start);
			free_from = free_from.max(end);
			(gap.1 > gap.0).then_some(gap)
		})
	}

	/// Returns the address of a new block, or `None` when nothing fits.
	pub(crate) fn allocate(&mut self, size: u32, placement: Placement) -> Option<u32> {
		let size = size.max(1).checked_next_multiple_of(UNIT)?;
		let fits = |from: u32, to: u32| to.checked_sub(from).is_some_and(|room| room >= size);
		let at = match placement {
			Placement::Low => self.gaps().find(|&(a, b)| fits(a, b)).map(|g| g.0),
			Placement::High => self
				.gaps()
				.filter(|&(a, b)| fits(a, b))
				.last()
				.map(|g| g.1 - size),
			Placement::Above(floor) => self
				.gaps()
				.find(|&(a, b)| fits(a.max(floor), b))
				.map(|g| g.0.max(floor)),
			Placement::At(wanted) => {
				let wanted = wanted & 0x001F_FF00;
				self.gaps()
					.find(|&(a, b)| wanted >= a && fits(wanted, b))
					.map(|_| wanted)
			}
		}?;
		self.blocks.insert(at, size);
		Some(at)
	}

	/// Frees the block that starts at `address`; returns whether there was one.
	pub(crate) fn free(&mut self, address: u32) -> bool {
		self.blocks.remove(&(address & 0x001F_FFFF)).is_some()
	}

	pub(crate) fn total_free(&self) -> u32 {
		self.gaps().map(|(a, b)| b - a).sum()
	}

	pub(crate) fn largest_free(&self) -> u32 {
		self.gaps().map(|(a, b)| b - a).max().unwrap_or(0)
	}

	/// Start of the block holding `address`, if it lies in one.
	pub(crate) fn block_of(&self, address: u32) -> Option<(u32, u32)> {
		let address = address & 0x001F_FFFF;
		self.blocks
			.range(..=address)
			.next_back()
			.map(|(&at, &size)| (at, size))
			.filter(|&(at, size)| address - at < size)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn blocks_avoid_the_reserved_ranges_and_are_reused() {
		let mut memory = Allocator::default();
		let first = memory.allocate(0x20, Placement::Low).unwrap();
		assert_eq!(first, KERNEL_END);
		let big = memory.allocate(0x3_8000, Placement::Low).unwrap();
		assert_eq!(big, RESERVED.1, "does not fit below the reserved buffers");
		assert_eq!(
			memory.allocate(0x100, Placement::High),
			Some(END - 0x100),
			"from the top"
		);
		assert_eq!(
			memory.allocate(0x100, Placement::Above(0x8_0000)),
			Some(0x0B_8000)
		);
		assert!(memory.free(big));
		assert!(!memory.free(big));
		assert_eq!(
			memory.allocate(0x100, Placement::At(0x10_0000)),
			Some(0x10_0000)
		);
		assert_eq!(memory.allocate(0x100, Placement::At(0x10_0000)), None);
		assert_eq!(memory.allocate(u32::MAX, Placement::Low), None);
		assert_eq!(memory.block_of(0x10_0040), Some((0x10_0000, 0x100)));
		assert_eq!(memory.block_of(0x0F_0000), None);
		assert!(memory.total_free() >= memory.largest_free());
	}
}
