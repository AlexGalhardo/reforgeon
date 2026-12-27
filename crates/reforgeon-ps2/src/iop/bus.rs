//! What the I/O processor sees on its bus: its RAM, the scratchpad and the hardware registers
//! the emulated kernel libraries do not hide, the SPU2 and its two DMA channels among them.

use std::collections::BTreeSet;

use crate::spu2::{SPU2_REGISTERS, Spu2State};

pub(crate) const SCRATCHPAD_SIZE: usize = 1024;
const SCRATCHPAD: u32 = 0x1F80_0000;
const SPU2_BASE: u32 = 0x1F90_0000;
/// `MADR` of the DMA channel of each SPU2 core; `BCR` and `CHCR` follow.
const SPU2_DMA: [u32; 2] = [0x1F80_10C0, 0x1F80_1500];
/// `CHCR` bit that starts a transfer and reads as set while it runs.
pub(crate) const CHCR_BUSY: u32 = 0x0100_0000;
/// `CHCR` bit set for transfers from IOP memory to the device.
pub(crate) const CHCR_FROM_MEMORY: u32 = 0x0000_0001;
/// Distinct unknown registers remembered for tracing.
const MAX_UNKNOWN: usize = 64;

/// Registers of one DMA channel.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DmaChannel {
	pub madr: u32,
	pub bcr: u32,
	pub chcr: u32,
	/// The transfer was just started and the machine has not carried it out yet.
	pub started: bool,
}

/// The devices behind the bus.
#[derive(Debug, Clone)]
pub(crate) struct Io {
	pub scratchpad: [u8; SCRATCHPAD_SIZE],
	pub spu2: Spu2State,
	/// DMA channels 4 and 7, one per SPU2 core.
	pub dma: [DmaChannel; 2],
	/// Hardware addresses touched that nothing implements.
	pub unknown: BTreeSet<u32>,
}

impl Default for Io {
	fn default() -> Self {
		Self {
			scratchpad: [0; SCRATCHPAD_SIZE],
			spu2: Spu2State::new(),
			dma: [DmaChannel::default(); 2],
			unknown: BTreeSet::new(),
		}
	}
}

impl Io {
	fn note_unknown(&mut self, address: u32) {
		if self.unknown.len() < MAX_UNKNOWN {
			self.unknown.insert(address);
		}
	}

	fn dma_register(&mut self, address: u32) -> Option<(&mut DmaChannel, u32)> {
		let core = SPU2_DMA
			.iter()
			.position(|&base| (base..base + 12).contains(&address))?;
		let base = SPU2_DMA[core];
		self.dma.get_mut(core).map(|d| (d, address - base))
	}

	fn read(&mut self, address: u32, size: u32) -> u32 {
		if let Some(offset) = address.checked_sub(SPU2_BASE)
			&& offset < SPU2_REGISTERS
		{
			let low = u32::from(self.spu2.read_register(offset & !1));
			return match size {
				4 => low | (u32::from(self.spu2.read_register((offset & !1) + 2)) << 16),
				1 => (low >> ((offset & 1) * 8)) & 0xFF,
				_ => low,
			};
		}
		if let Some((channel, register)) = self.dma_register(address & !3) {
			let word = match register {
				0 => channel.madr,
				4 => channel.bcr,
				_ => channel.chcr,
			};
			return word >> ((address & 3) * 8);
		}
		self.note_unknown(address);
		0
	}

	fn write(&mut self, address: u32, size: u32, value: u32) {
		if let Some(offset) = address.checked_sub(SPU2_BASE)
			&& offset < SPU2_REGISTERS
		{
			#[expect(clippy::cast_possible_truncation, reason = "16-bit registers")]
			{
				self.spu2.write_register(offset & !1, value as u16);
				if size == 4 {
					self.spu2
						.write_register((offset & !1) + 2, (value >> 16) as u16);
				}
			}
			return;
		}
		if let Some((channel, register)) = self.dma_register(address & !3) {
			// `BCR` is also written as two halves: block size, then block count.
			let shift = (address & 3) * 8;
			let mask = match size {
				1 => 0xFF,
				2 => 0xFFFF,
				_ => u32::MAX,
			} << shift;
			let merge = |old: u32| (old & !mask) | ((value << shift) & mask);
			match register {
				0 => channel.madr = merge(channel.madr),
				4 => channel.bcr = merge(channel.bcr),
				_ => {
					channel.chcr = merge(channel.chcr);
					channel.started = channel.chcr & CHCR_BUSY != 0;
				}
			}
			return;
		}
		self.note_unknown(address);
	}
}

/// RAM and devices for the duration of a run.
pub(crate) struct Bus<'a> {
	pub ram: &'a mut [u8],
	pub io: &'a mut Io,
}

/// Where an address lands.
enum Place {
	Ram(usize),
	Scratchpad(usize),
	Device(u32),
}

impl Bus<'_> {
	fn place(address: u32) -> Place {
		let physical = address & 0x1FFF_FFFF;
		if physical < 0x0080_0000 {
			// 2 MiB of RAM, repeated four times.
			Place::Ram(physical as usize & 0x001F_FFFF)
		} else if (SCRATCHPAD..SCRATCHPAD + 0x400).contains(&physical) {
			Place::Scratchpad((physical - SCRATCHPAD) as usize)
		} else {
			Place::Device(physical)
		}
	}

	/// The instruction at `address`; code only runs from RAM.
	pub(crate) fn fetch(&self, address: u32) -> Option<u32> {
		if !address.is_multiple_of(4) {
			return None;
		}
		match Self::place(address) {
			Place::Ram(at) => {
				let bytes = self.ram.get(at..at + 4)?;
				Some(u32::from_le_bytes(bytes.try_into().ok()?))
			}
			_ => None,
		}
	}

	/// Reads `size` (1, 2 or 4) bytes, or `None` for a misaligned or unmapped access.
	pub(crate) fn load(&mut self, address: u32, size: u32) -> Option<u32> {
		if !address.is_multiple_of(size) {
			return None;
		}
		let length = size as usize;
		let read = |memory: &[u8], at: usize| {
			let mut bytes = [0; 4];
			bytes[..length].copy_from_slice(memory.get(at..at + length)?);
			Some(u32::from_le_bytes(bytes))
		};
		match Self::place(address) {
			Place::Ram(at) => read(self.ram, at),
			Place::Scratchpad(at) => read(&self.io.scratchpad, at),
			Place::Device(physical) if is_hardware(physical) => Some(self.io.read(physical, size)),
			Place::Device(_) => None,
		}
	}

	/// Writes the low `size` bytes of `value`.
	pub(crate) fn store(&mut self, address: u32, size: u32, value: u32) -> Option<()> {
		if !address.is_multiple_of(size) {
			return None;
		}
		let length = size as usize;
		let bytes = value.to_le_bytes();
		match Self::place(address) {
			Place::Ram(at) => self
				.ram
				.get_mut(at..at + length)?
				.copy_from_slice(&bytes[..length]),
			Place::Scratchpad(at) => self
				.io
				.scratchpad
				.get_mut(at..at + length)?
				.copy_from_slice(&bytes[..length]),
			Place::Device(physical) if is_hardware(physical) => {
				self.io.write(physical, size, value);
			}
			Place::Device(_) => return None,
		}
		Some(())
	}
}

/// The regions that hold device registers: CDVD, SIF, the IOP's own hardware, the SPU2 and
/// the cache control word.
fn is_hardware(physical: u32) -> bool {
	matches!(
		physical >> 20,
		0x1D0 | 0x1F4 | 0x1F8 | 0x1F9 | 0x1FA | 0x1FF
	)
}
