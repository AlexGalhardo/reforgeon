//! What the I/O processor sees on its bus: its RAM, the scratchpad and the hardware registers
//! the emulated kernel libraries do not hide, the SPU2 and its two DMA channels among them.

use std::collections::BTreeSet;

use super::sio2::{SIO2_BASE, SIO2_SIZE, Sio2};
use crate::spu2::{SPU2_REGISTERS, Spu2State};

pub(crate) const SCRATCHPAD_SIZE: usize = 1024;
const SCRATCHPAD: u32 = 0x1F80_0000;
const SPU2_BASE: u32 = 0x1F90_0000;
/// Number of IOP DMA channels (0..=6 on DMAC1, 7..=12 on DMAC2).
pub(crate) const DMA_CHANNELS: usize = 13;
pub(crate) const DMA_CH_SPU2_CORE0: usize = 4;
pub(crate) const DMA_CH_SPU2_CORE1: usize = 7;
pub(crate) const DMA_CH_SIO2_IN: usize = 11;
pub(crate) const DMA_CH_SIO2_OUT: usize = 12;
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
	pub tadr: u32,
	/// The transfer was just started and the machine has not carried it out yet.
	pub started: bool,
}

/// The devices behind the bus.
#[derive(Debug, Clone)]
pub(crate) struct Io {
	pub scratchpad: [u8; SCRATCHPAD_SIZE],
	pub spu2: Spu2State,
	pub sio2: Sio2,
	/// All 13 IOP DMA channels (`0..=6` on DMAC1, `7..=12` on DMAC2).
	pub dma: [DmaChannel; DMA_CHANNELS],
	/// `DPCR`, `DPCR2`, `DPCR3` priority and channel-enable registers.
	pub dpcr: [u32; 3],
	/// `DICR`, `DICR2` interrupt control registers.
	pub dicr: [u32; 2],
	/// DMAC2 extra control words at `0x1F80_1578` and `0x1F80_157C`.
	pub dmac_extra: [u32; 2],
	/// Hardware addresses touched that nothing implements.
	pub unknown: BTreeSet<u32>,
}

impl Default for Io {
	fn default() -> Self {
		Self {
			scratchpad: [0; SCRATCHPAD_SIZE],
			spu2: Spu2State::new(),
			sio2: Sio2::new(),
			dma: [DmaChannel::default(); DMA_CHANNELS],
			dpcr: [0x0777_7777, 0x0777_7777, 0],
			dicr: [0; 2],
			dmac_extra: [0; 2],
			unknown: BTreeSet::new(),
		}
	}
}

impl Io {
	pub(crate) fn any_dma_started(&self) -> bool {
		self.dma.iter().any(|c| c.started)
	}

	fn note_unknown(&mut self, address: u32) {
		if self.unknown.len() < MAX_UNKNOWN {
			self.unknown.insert(address);
		}
	}

	fn dma_register(&mut self, address: u32) -> Option<(&mut DmaChannel, u32)> {
		let (channel, offset) = if (0x1F80_1080..0x1F80_10F0).contains(&address) {
			let rel = address - 0x1F80_1080;
			((rel / 0x10) as usize, rel % 0x10)
		} else if (0x1F80_1500..0x1F80_1560).contains(&address) {
			let rel = address - 0x1F80_1500;
			(7 + (rel / 0x10) as usize, rel % 0x10)
		} else {
			return None;
		};
		self.dma.get_mut(channel).map(|d| (d, offset))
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
		if let Some(offset) = address.checked_sub(SIO2_BASE)
			&& offset < SIO2_SIZE
		{
			return self.sio2.read(offset, size);
		}
		let aligned = address & !3;
		if let Some((channel, register)) = self.dma_register(aligned) {
			let word = match register {
				0 => channel.madr,
				4 => channel.bcr,
				8 => channel.chcr,
				_ => channel.tadr,
			};
			return word >> ((address & 3) * 8);
		}
		let ctrl = match aligned {
			0x1F80_10F0 => Some(self.dpcr[0]),
			0x1F80_10F4 => Some(self.dicr[0]),
			0x1F80_1570 => Some(self.dpcr[1]),
			0x1F80_1574 => Some(self.dicr[1]),
			0x1F80_1578 => Some(self.dmac_extra[0]),
			0x1F80_157C => Some(self.dmac_extra[1]),
			0x1F80_15F0 => Some(self.dpcr[2]),
			_ => None,
		};
		if let Some(word) = ctrl {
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
		if let Some(offset) = address.checked_sub(SIO2_BASE)
			&& offset < SIO2_SIZE
		{
			self.sio2.write(offset, size, value);
			return;
		}
		let aligned = address & !3;
		let shift = (address & 3) * 8;
		let mask = match size {
			1 => 0xFF,
			2 => 0xFFFF,
			_ => u32::MAX,
		} << shift;
		let merge = |old: u32| (old & !mask) | ((value << shift) & mask);
		if let Some((channel, register)) = self.dma_register(aligned) {
			// `BCR` is also written as two halves: block size, then block count.
			match register {
				0 => channel.madr = merge(channel.madr),
				4 => channel.bcr = merge(channel.bcr),
				8 => {
					channel.chcr = merge(channel.chcr);
					channel.started = channel.chcr & CHCR_BUSY != 0;
				}
				_ => channel.tadr = merge(channel.tadr),
			}
			return;
		}
		match aligned {
			0x1F80_10F0 => self.dpcr[0] = merge(self.dpcr[0]),
			0x1F80_10F4 => self.dicr[0] = merge(self.dicr[0]),
			0x1F80_1570 => self.dpcr[1] = merge(self.dpcr[1]),
			0x1F80_1574 => self.dicr[1] = merge(self.dicr[1]),
			0x1F80_1578 => self.dmac_extra[0] = merge(self.dmac_extra[0]),
			0x1F80_157C => self.dmac_extra[1] = merge(self.dmac_extra[1]),
			0x1F80_15F0 => self.dpcr[2] = merge(self.dpcr[2]),
			_ => self.note_unknown(address),
		}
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
