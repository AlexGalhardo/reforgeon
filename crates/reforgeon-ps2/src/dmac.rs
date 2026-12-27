//! Clean-room PlayStation 2 Emotion Engine DMA Controller (`DMAC`, `0x1000_8000..=0x1000_E030`).
//!
//! Supports Normal and Source-Chain (`REFE`, `CNT`, `NEXT`, `REF`, `REFS`, `CALL`, `RET`, `END`)
//! transfers in `#![forbid(unsafe_code)]` safe Rust, routing:
//! - Channel 2 (`GIF`, `0x1000_A000`) -> [`crate::gs::GsState`]
//! - Channel 6 (`SIF1`, `0x1000_C400`) -> [`crate::sif::SifState`]

use crate::gs::GsState;
use crate::sif::SifState;
use crate::vif::Vif1State;
use crate::vu::Vu1State;

/// Maximum quadwords transferred in one DMA kick (guards against cyclic guest chains).
const MAX_QWORDS_PER_KICK: usize = 65_536;
/// Maximum chain tags walked per kick.
const MAX_TAGS_PER_KICK: usize = 4_096;

/// State of one EE DMA channel (`CHCR`, `MADR`, `QWC`, `TADR`, `ASR0`, `ASR1`).
#[derive(Debug, Clone, Copy, Default)]
pub struct DmaChannel {
	pub chcr: u32,
	pub madr: u32,
	pub qwc: u32,
	pub tadr: u32,
	pub asr0: u32,
	pub asr1: u32,
	/// Scratchpad address of the `fromSPR` / `toSPR` channels.
	pub sadr: u32,
}

/// One unit that a source transfer hands to its peripheral.
#[derive(Debug, Clone, Copy)]
enum SourceUnit {
	/// A full data quadword.
	Data(u128),
	/// Upper 64 bits of a `DMAtag`, sent ahead of its data when `CHCR.TTE` is set.
	Tag(u64),
}

impl SourceUnit {
	/// The unit as a quadword, for the peripherals that only accept whole quadwords.
	fn qword(self) -> u128 {
		match self {
			Self::Data(qw) => qw,
			Self::Tag(half) => u128::from(half),
		}
	}
}

/// Feeds one source unit to a VIF. A `DMAtag` half is exactly two VIFcode words: padding it to a
/// quadword would push two extra words into a `DIRECT` or `UNPACK` payload that starts in the tag.
#[allow(
	clippy::cast_possible_truncation,
	reason = "splitting into 32-bit words"
)]
fn feed_vif(unit: SourceUnit, vif: &mut Vif1State, vu: &mut Vu1State, gs: &mut GsState) {
	match unit {
		SourceUnit::Data(qw) => vif.write_qword(qw, vu, gs),
		SourceUnit::Tag(half) => {
			vif.write_word(half as u32, vu, gs);
			vif.write_word((half >> 32) as u32, vu, gs);
		}
	}
}

/// Mutable hardware targets passed to [`DmacState::execute_channel`].
pub struct DmaTargets<'a> {
	pub ram: &'a mut [u8],
	pub scratchpad: &'a [u8],
	pub vif1: &'a mut Vif1State,
	pub vu1: &'a mut Vu1State,
	pub gs: &'a mut GsState,
	pub sif: &'a mut SifState,
}

/// All 10 Emotion Engine DMA channels + global DMAC control/status registers.
#[derive(Debug, Clone)]
pub struct DmacState {
	pub channels: [DmaChannel; 10],
	pub d_ctrl: u32,
	pub d_stat: u32,
	pub d_pcr: u32,
	pub vif1_transfers: u64,
	pub gif_transfers: u64,
	pub sif_transfers: u64,
}

impl Default for DmacState {
	fn default() -> Self {
		Self::new()
	}
}

impl DmacState {
	#[must_use]
	pub fn new() -> Self {
		Self {
			channels: [DmaChannel::default(); 10],
			d_ctrl: 1,
			d_stat: 0,
			d_pcr: 0,
			vif1_transfers: 0,
			gif_transfers: 0,
			sif_transfers: 0,
		}
	}

	/// Maps a physical MMIO address (`0x1000_8000..0x1000_E000`) to `(channel_index, reg_offset)`.
	#[must_use]
	pub const fn decode_channel(phys: u32) -> Option<(usize, u32)> {
		let ch = match phys & 0xFFFF_FF00 {
			0x1000_8000 => 0, // VIF0
			0x1000_9000 => 1, // VIF1
			0x1000_A000 => 2, // GIF
			0x1000_B000 => 3, // fromIPU
			0x1000_B400 => 4, // toIPU
			0x1000_C000 => 5, // SIF0 (IOP -> EE)
			0x1000_C400 => 6, // SIF1 (EE -> IOP)
			0x1000_C800 => 7, // SIF2
			0x1000_D000 => 8, // fromSPR
			0x1000_D400 => 9, // toSPR
			_ => return None,
		};
		Some((ch, phys & 0xFF))
	}

	/// Reads a 32-bit DMAC channel or global register.
	#[must_use]
	pub fn read_u32(&self, phys: u32) -> u32 {
		if let Some((ch, reg)) = Self::decode_channel(phys) {
			let c = &self.channels[ch];
			return match reg {
				0x00 => c.chcr,
				0x10 => c.madr,
				0x20 => c.qwc,
				0x30 => c.tadr,
				0x40 => c.asr0,
				0x50 => c.asr1,
				0x80 => c.sadr,
				_ => 0,
			};
		}
		match phys {
			0x1000_E000 => self.d_ctrl,
			0x1000_E010 => self.d_stat,
			0x1000_E020 => self.d_pcr,
			_ => 0,
		}
	}

	/// Writes a 32-bit DMAC register; returns `Some(channel_idx)` if `CHCR.STR` kicked a transfer.
	pub fn write_u32(&mut self, phys: u32, val: u32) -> Option<usize> {
		if let Some((ch, reg)) = Self::decode_channel(phys) {
			let c = &mut self.channels[ch];
			match reg {
				0x00 => {
					c.chcr = val;
					if (val & 0x100) != 0 {
						return Some(ch);
					}
				}
				0x10 => c.madr = val & 0x81FF_FFF0,
				0x20 => c.qwc = val & 0xFFFF,
				0x30 => c.tadr = val & 0x81FF_FFF0,
				0x40 => c.asr0 = val & 0x81FF_FFF0,
				0x50 => c.asr1 = val & 0x81FF_FFF0,
				0x80 => c.sadr = val & 0x3FF0,
				_ => {}
			}
			return None;
		}
		match phys {
			0x1000_E000 => self.d_ctrl = val,
			0x1000_E010 => {
				// Low 16 bits clear on write-1; high 16 bits toggle masks on write-1
				self.d_stat &= !(val & 0xFFFF);
				self.d_stat ^= val & 0xFFFF_0000;
			}
			0x1000_E020 => self.d_pcr = val,
			_ => {}
		}
		None
	}

	/// Executes a kicked DMA channel against EE `ram` / `scratchpad`, dispatching quadwords to
	/// `vif1` + `vu1` (Channel 1 VIF1), `gs` (Channel 2 GIF), or `sif` (Channel 6 SIF1).
	pub fn execute_channel(&mut self, ch: usize, targets: &mut DmaTargets<'_>) {
		if ch >= self.channels.len() {
			return;
		}
		match ch {
			1 => {
				self.vif1_transfers = self.vif1_transfers.saturating_add(1);
				let DmaTargets {
					ram,
					scratchpad,
					vif1,
					vu1,
					gs,
					..
				} = targets;
				self.walk_source(ch, ram, scratchpad, |unit| feed_vif(unit, vif1, vu1, gs));
			}
			2 => {
				self.gif_transfers = self.gif_transfers.saturating_add(1);
				let DmaTargets {
					ram,
					scratchpad,
					gs,
					..
				} = targets;
				// The GIF channel has no tag transfer: with `TTE` set the tag still stays out of
				// the packet, which may continue across tags.
				self.walk_source(ch, ram, scratchpad, |unit| {
					if let SourceUnit::Data(qw) = unit {
						gs.feed_path3(&qw.to_le_bytes());
					}
				});
			}
			6 => {
				self.sif_transfers = self.sif_transfers.saturating_add(1);
				let qws = self.source_qwords(ch, targets.ram, targets.scratchpad);
				targets.sif.receive_ee_qwords(&qws, targets.ram);
			}
			_ => {}
		}

		self.finish(ch);
	}

	/// Marks `ch` idle and flags its completion in `D_STAT`.
	pub(crate) fn finish(&mut self, ch: usize) {
		if let Some(channel) = self.channels.get_mut(ch) {
			channel.chcr &= !0x100;
			channel.qwc = 0;
			self.d_stat |= 1u32 << ch;
		}
	}

	/// Clears the completion flag of `ch`, as the kernel does before calling its handler.
	pub(crate) fn acknowledge(&mut self, ch: u32) {
		self.d_stat &= !(1u32 << (ch & 31));
	}

	/// Consumes the source chain of `ch` and returns its quadwords. The two VIF channels pack the
	/// stream word by word and pad only its end with `NOP`.
	pub(crate) fn take_source(&mut self, ch: usize, ram: &[u8], scratchpad: &[u8]) -> Vec<u128> {
		if ch >= self.channels.len() {
			return Vec::new();
		}
		let qws = if ch <= 1 {
			let mut words = Vec::new();
			self.walk_source(ch, ram, scratchpad, |unit| {
				let (value, count) = match unit {
					SourceUnit::Data(qw) => (qw, 4u32),
					SourceUnit::Tag(half) => (u128::from(half), 2),
				};
				#[allow(clippy::cast_possible_truncation, reason = "one word of the unit")]
				words.extend((0..count).map(|lane| (value >> (lane * 32)) as u32));
			});
			words
				.chunks(4)
				.map(|chunk| {
					chunk
						.iter()
						.rev()
						.fold(0u128, |qw, &word| (qw << 32) | u128::from(word))
				})
				.collect()
		} else {
			self.source_qwords(ch, ram, scratchpad)
		};
		self.finish(ch);
		qws
	}

	fn source_qwords(&mut self, ch: usize, ram: &[u8], scratchpad: &[u8]) -> Vec<u128> {
		let mut qws = Vec::new();
		self.walk_source(ch, ram, scratchpad, |unit| qws.push(unit.qword()));
		qws
	}

	/// Runs the scratchpad channels: `fromSPR` (8) and `toSPR` (9).
	pub(crate) fn execute_spr(&mut self, ch: usize, ram: &mut [u8], scratchpad: &mut [u8]) {
		if ch != 8 && ch != 9 {
			return;
		}
		// The scratchpad address register sits at offset 0x80 of the channel.
		let mut spr = (self.channels[ch].sadr & 0x3FF0) as usize;
		if ch == 9 {
			let qws = self.source_qwords(ch, ram, scratchpad);
			for qw in qws {
				if let Some(slot) = scratchpad.get_mut(spr..spr + 16) {
					slot.copy_from_slice(&qw.to_le_bytes());
				}
				spr = (spr + 16) & 0x3FF0;
			}
		} else {
			let count = (self.channels[ch].qwc as usize).min(MAX_QWORDS_PER_KICK);
			let mut addr = (self.channels[ch].madr & 0x01FF_FFF0) as usize;
			for _ in 0..count {
				if let (Some(source), Some(target)) =
					(scratchpad.get(spr..spr + 16), ram.get_mut(addr..addr + 16))
				{
					target.copy_from_slice(source);
				}
				spr = (spr + 16) & 0x3FF0;
				addr += 16;
			}
			#[allow(clippy::cast_possible_truncation, reason = "inside 32 MiB")]
			{
				self.channels[ch].madr = addr as u32;
			}
		}
		#[allow(clippy::cast_possible_truncation, reason = "inside 16 KiB")]
		{
			self.channels[ch].sadr = spr as u32;
		}
		self.finish(ch);
	}

	/// Walks the normal or source-chain transfer of `ch`, handing every unit to `sink`.
	fn walk_source(
		&mut self,
		ch: usize,
		ram: &[u8],
		scratchpad: &[u8],
		mut sink: impl FnMut(SourceUnit),
	) {
		let mode = (self.channels[ch].chcr >> 2) & 0x03;
		let tte = ((self.channels[ch].chcr >> 6) & 1) != 0;
		if mode == 0 {
			// Normal mode: read `qwc` contiguous quadwords from `madr`
			let count = (self.channels[ch].qwc as usize).min(MAX_QWORDS_PER_KICK);
			let mut addr = self.channels[ch].madr;
			for _ in 0..count {
				sink(SourceUnit::Data(read_dma_qw(addr, ram, scratchpad)));
				addr = addr.wrapping_add(16);
			}
			self.channels[ch].madr = addr;
			return;
		}

		// Source Chain mode (`mode == 1`)
		let mut tadr = self.channels[ch].tadr;
		let mut asp = ((self.channels[ch].chcr >> 4) & 0x03) as u8;
		let mut asr0 = self.channels[ch].asr0;
		let mut asr1 = self.channels[ch].asr1;

		let mut sent = 0usize;
		for _ in 0..MAX_TAGS_PER_KICK {
			if sent >= MAX_QWORDS_PER_KICK {
				break;
			}
			let tag = read_dma_qw(tadr, ram, scratchpad);
			#[allow(clippy::cast_possible_truncation)]
			let lo = tag as u64;
			let qwc = (lo & 0xFFFF) as usize;
			let id = ((lo >> 28) & 0x07) as u8;
			let irq = ((lo >> 31) & 1) != 0;
			let tag_addr = ((lo >> 32) & 0x81FF_FFF0) as u32;

			if tte {
				// Tag Transfer Enable: the upper 64 bits of the DMAtag go first
				sink(SourceUnit::Tag((tag >> 64) as u64));
				sent += 1;
			}

			let data_addr = match id {
				0 | 3 | 4 => tag_addr,      // REFE, REF, REFS
				_ => tadr.wrapping_add(16), // CNT, NEXT, CALL, RET, END
			};
			let limit = qwc.min(MAX_QWORDS_PER_KICK.saturating_sub(sent));
			sent += limit;
			for i in 0..limit {
				#[allow(clippy::cast_possible_truncation)]
				let a = data_addr.wrapping_add((i as u32).wrapping_mul(16));
				sink(SourceUnit::Data(read_dma_qw(a, ram, scratchpad)));
			}

			#[allow(clippy::cast_possible_truncation)]
			let next_seq = tadr.wrapping_add(16u32.wrapping_mul((qwc as u32).saturating_add(1)));
			let mut stop = false;
			match id {
				1 => tadr = next_seq,                  // CNT
				2 => tadr = tag_addr,                  // NEXT
				3 | 4 => tadr = tadr.wrapping_add(16), // REF / REFS
				5 => {
					// CALL
					if asp == 0 {
						asr0 = next_seq;
						asp = 1;
					} else if asp == 1 {
						asr1 = next_seq;
						asp = 2;
					}
					tadr = tag_addr;
				}
				6 => {
					// RET
					if asp == 2 {
						tadr = asr1;
						asp = 1;
					} else if asp == 1 {
						tadr = asr0;
						asp = 0;
					} else {
						stop = true;
					}
				}
				// REFE (0), END (7), or reserved
				_ => stop = true,
			}

			if stop || (irq && ((self.channels[ch].chcr >> 7) & 1) != 0) {
				break;
			}
		}

		self.channels[ch].tadr = tadr;
		self.channels[ch].asr0 = asr0;
		self.channels[ch].asr1 = asr1;
	}
}

fn read_dma_qw(addr: u32, ram: &[u8], scratchpad: &[u8]) -> u128 {
	let aligned = (addr & !0x0F) as usize;
	let is_spr = (addr & 0x8000_0000) != 0;
	let slice = if is_spr {
		let off = aligned & 0x3FF0;
		scratchpad.get(off..off + 16)
	} else {
		let off = aligned & 0x01FF_FFF0;
		ram.get(off..off + 16)
	};
	let Some(bytes) = slice else {
		return 0;
	};
	let mut arr = [0u8; 16];
	arr.copy_from_slice(bytes);
	u128::from_le_bytes(arr)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn dmac_channel2_chain_dispatches_gif_sprite_to_gs() {
		let mut ram = vec![0u8; 32 * 1024 * 1024];
		let spr = [0u8; 16 * 1024];
		let mut dmac = DmacState::new();
		let mut vif1 = Vif1State::new();
		let mut vu1 = Vu1State::new();
		let mut gs = GsState::new(64, 64);
		let mut sif = SifState::new();

		// Build a 1-tag END DMA chain at 0x0010_0000 containing 5 quadwords (1 GIFtag + 4 A+D)
		let base = 0x0010_0000usize;
		let dma_tag = 5u128 | (7u128 << 28); // QWC=5, ID=END(7)
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let prim = 6u128; // PRIM = SPRITE
		let rgba = (0x8000_FF00u128) | (0x01u128 << 64); // Green
		let v0 = ((4u128 << 4) | ((4u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((20u128 << 4) | ((20u128 << 4) << 16)) | (0x05u128 << 64);

		for (i, qw) in [dma_tag, gif_tag, prim, rgba, v0, v1].iter().enumerate() {
			ram[base + i * 16..base + (i + 1) * 16].copy_from_slice(&qw.to_le_bytes());
		}

		assert!(dmac.write_u32(0x1000_A030, 0x0010_0000).is_none()); // D2_TADR
		let kicked = dmac.write_u32(0x1000_A000, 0x0000_0105); // Chain mode + STR=1
		assert_eq!(kicked, Some(2));
		dmac.execute_channel(
			2,
			&mut DmaTargets {
				ram: &mut ram,
				scratchpad: &spr,
				vif1: &mut vif1,
				vu1: &mut vu1,
				gs: &mut gs,
				sif: &mut sif,
			},
		);

		assert_eq!(dmac.gif_transfers, 1);
		assert_eq!(gs.primitives_drawn, 1);
		assert_eq!(dmac.read_u32(0x1000_A000) & 0x100, 0);
	}

	#[test]
	fn gif_channel_ignores_tag_transfer_inside_a_packet() {
		let mut ram = vec![0u8; 2 * 1024 * 1024];
		let spr = [0u8; 16 * 1024];
		let mut dmac = DmacState::new();
		let mut vif1 = Vif1State::new();
		let mut vu1 = Vu1State::new();
		let mut gs = GsState::new(64, 64);
		let mut sif = SifState::new();

		// One A+D packet split over two tags: CNT carries the GIFtag, END carries the registers.
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let rgba = 0x8000_FF00u128 | (0x01u128 << 64);
		let v0 = ((4u128 << 4) | ((4u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((20u128 << 4) | ((20u128 << 4) << 16)) | (0x05u128 << 64);
		let cnt = 1u128 | (1u128 << 28);
		let end = 4u128 | (7u128 << 28);
		let base = 0x0010_0000usize;
		for (i, qw) in [cnt, gif_tag, end, 6u128, rgba, v0, v1].iter().enumerate() {
			ram[base + i * 16..base + (i + 1) * 16].copy_from_slice(&qw.to_le_bytes());
		}

		dmac.write_u32(0x1000_A030, 0x0010_0000); // D2_TADR
		assert_eq!(dmac.write_u32(0x1000_A000, 0x0000_0145), Some(2)); // chain + TTE
		dmac.execute_channel(
			2,
			&mut DmaTargets {
				ram: &mut ram,
				scratchpad: &spr,
				vif1: &mut vif1,
				vu1: &mut vu1,
				gs: &mut gs,
				sif: &mut sif,
			},
		);

		assert_eq!(gs.gif_qwords, 5);
		assert_eq!(gs.primitives_drawn, 1);
	}

	#[test]
	fn vif1_tag_transfer_adds_only_the_two_tag_words_ahead_of_a_direct_payload() {
		let mut ram = vec![0u8; 2 * 1024 * 1024];
		let spr = [0u8; 16 * 1024];
		let mut dmac = DmacState::new();
		let mut vif1 = Vif1State::new();
		let mut vu1 = Vu1State::new();
		let mut gs = GsState::new(64, 64);
		let mut sif = SifState::new();

		// END tag with QWC=5 whose upper half is `NOP`, `DIRECT 5`.
		let dma_tag = 5u128 | (7u128 << 28) | (0x5000_0005u128 << 96);
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let rgba = 0x8000_FF00u128 | (0x01u128 << 64);
		let v0 = ((4u128 << 4) | ((4u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((20u128 << 4) | ((20u128 << 4) << 16)) | (0x05u128 << 64);
		let base = 0x0010_0000usize;
		for (i, qw) in [dma_tag, gif_tag, 6u128, rgba, v0, v1].iter().enumerate() {
			ram[base + i * 16..base + (i + 1) * 16].copy_from_slice(&qw.to_le_bytes());
		}

		dmac.write_u32(0x1000_9030, 0x0010_0000); // D1_TADR
		assert_eq!(dmac.write_u32(0x1000_9000, 0x0000_0145), Some(1)); // chain + TTE
		dmac.execute_channel(
			1,
			&mut DmaTargets {
				ram: &mut ram,
				scratchpad: &spr,
				vif1: &mut vif1,
				vu1: &mut vu1,
				gs: &mut gs,
				sif: &mut sif,
			},
		);

		assert_eq!(vif1.direct_qwords, 5);
		assert_eq!(gs.gif_qwords, 5);
		assert_eq!(gs.primitives_drawn, 1);
	}

	#[test]
	fn vif0_source_keeps_the_payload_adjacent_to_the_tag_words() {
		let mut ram = vec![0u8; 2 * 1024 * 1024];
		let spr = [0u8; 16 * 1024];
		let mut dmac = DmacState::new();
		let mut vif0 = Vif1State::new();
		let mut vu0 = Vu1State::new();
		let mut gs = GsState::new(16, 16);

		// END tag with QWC=1 whose upper half is `NOP`, `STMASK`; the data word is the mask.
		let dma_tag = 1u128 | (7u128 << 28) | (0x2000_0000u128 << 96);
		let base = 0x0010_0000usize;
		ram[base..base + 16].copy_from_slice(&dma_tag.to_le_bytes());
		ram[base + 16..base + 32].copy_from_slice(&0x1234_5678u128.to_le_bytes());

		dmac.write_u32(0x1000_8030, 0x0010_0000); // D0_TADR
		assert_eq!(dmac.write_u32(0x1000_8000, 0x0000_0145), Some(0));
		for qw in dmac.take_source(0, &ram, &spr) {
			vif0.write_qword(qw, &mut vu0, &mut gs);
		}

		assert_eq!(vif0.mask, 0x1234_5678);
		assert_eq!(dmac.read_u32(0x1000_8000) & 0x100, 0);
	}
}
