//! Clean-room PlayStation 2 Emotion Engine DMA Controller (`DMAC`, `0x1000_8000..=0x1000_F590`).
//!
//! A transfer moves as far as it can at once, in `#![forbid(unsafe_code)]` safe Rust. Its progress
//! lives in the channel registers (`MADR`, `QWC`, `TADR`, `ASR0`, `ASR1`, `CHCR`) as on the
//! console, so a channel that has to wait stays started and goes on later: while the DMAC is
//! disabled or suspended, when the memory FIFO runs empty, at the stall address and behind a
//! masked `PATH3`.
//!
//! - Channel 0 (`VIF0`) and 1 (`VIF1`, both directions) -> [`crate::vif::Vif1State`]
//! - Channel 2 (`GIF`) -> [`crate::gs::GsState`]
//! - Channel 6 (`SIF1`) -> [`crate::sif::SifState`]
//! - Channels 8 and 9 (`fromSPR`, `toSPR`): normal, chain and interleave
//!
//! Channels 3, 4, 5 and 7 move nothing here and complete at once.

use crate::ee::EeState;
use crate::gs::GsState;
use crate::ipu::IpuState;
use crate::sif::SifState;
use crate::vif::Vif1State;
use crate::vu::Vu1State;

/// Quadwords that one run of a channel may move before it counts as ended (64 MiB): bounds a
/// guest chain that loops on itself.
const MAX_QWORDS_PER_RUN: usize = 1 << 22;
/// Tags walked per run of a channel, for chains that loop without data.
const MAX_TAGS_PER_RUN: usize = 1 << 17;

const CHCR_DIR: u32 = 1;
const CHCR_TTE: u32 = 1 << 6;
const CHCR_TIE: u32 = 1 << 7;
const CHCR_STR: u32 = 1 << 8;

/// `CHCR.MOD`.
const MODE_NORMAL: u32 = 0;
const MODE_INTERLEAVE: u32 = 2;

/// `D_STAT` bits of the stall and of an empty memory FIFO.
const STAT_SIS: u32 = 1 << 13;
const STAT_MEIS: u32 = 1 << 14;

/// `D_ENABLEW.CPND` suspends every channel.
const ENABLE_CPND: u32 = 1 << 16;
/// `D_ENABLER` after reset.
const ENABLE_RESET: u32 = 0x1201;

const ZERO_QWORD: [u8; 16] = [0; 16];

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

/// One piece of a source transfer, in the order the peripheral receives it.
pub(crate) enum Chunk<'a> {
	/// A `DMAtag`, sent ahead of its data when `CHCR.TTE` is set.
	Tag(u128),
	/// Whole quadwords, contiguous in memory.
	Data(&'a [u8]),
	/// Checks whether the sink can accept the next tag (`1`) or is stalled (`0`).
	CanContinue,
}

/// The ring buffer of the memory FIFO.
#[derive(Debug, Clone, Copy)]
struct Ring {
	base: u32,
	/// Ring size in bytes less one quadword.
	mask: u32,
	/// Where `fromSPR` writes its next quadword.
	filled_to: u32,
}

impl Ring {
	const fn wrap(self, address: u32) -> u32 {
		self.base | (address & self.mask)
	}

	/// Quadwords filled and not yet read from `address` on.
	const fn filled_from(self, address: u32) -> usize {
		((self.wrap(self.filled_to).wrapping_sub(self.wrap(address)) & (self.mask | 0x0F)) >> 4)
			as usize
	}

	/// Quadwords from `address` to the end of the ring.
	const fn to_end(self, address: u32) -> usize {
		(((self.mask | 0x0F) - (address & self.mask)) >> 4) as usize + 1
	}
}

/// Feeds one piece of a source transfer to a VIF. Only the two upper words of a tag are
/// `VIFcode`s: padding them to a quadword would push two extra words into a `DIRECT` or `UNPACK`
/// payload that starts in the tag.
#[expect(
	clippy::cast_possible_truncation,
	reason = "splitting into 32-bit words"
)]
fn feed_vif(chunk: &Chunk<'_>, vif: &mut Vif1State, vu: &mut Vu1State, gs: &mut GsState) -> usize {
	match *chunk {
		Chunk::CanContinue => usize::from(!vif.is_stalled()),
		Chunk::Tag(tag) => {
			vif.write_word((tag >> 64) as u32, vu, gs);
			vif.write_word((tag >> 96) as u32, vu, gs);
			0
		}
		Chunk::Data(data) => vif.feed_dma_quadwords(data, vu, gs),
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
	/// `D_SQWC`: what the interleave mode transfers and skips.
	pub d_sqwc: u32,
	/// `D_RBSR` and `D_RBOR`: size mask and base of the memory FIFO's ring buffer.
	pub d_rbsr: u32,
	pub d_rbor: u32,
	/// `D_STADR`: up to where the stall source channel has written.
	pub d_stadr: u32,
	/// `D_ENABLER`, set through `D_ENABLEW`.
	pub d_enable: u32,
	pub vif1_transfers: u64,
	pub gif_transfers: u64,
	pub sif_transfers: u64,
	/// Channels whose transfer ends once `QWC` reaches zero.
	ending: u16,
	/// Started channels that could not end.
	waiting: u16,
}

impl Default for DmacState {
	fn default() -> Self {
		Self::new()
	}
}

/// True when the tag held in `CHCR.TAG` is the last of its source chain: `REFE`, `END`, or
/// `IRQ` with `CHCR.TIE`.
const fn tag_ends_chain(chcr: u32) -> bool {
	let id = (chcr >> 28) & 7;
	id == 0 || id == 7 || (chcr >> 31 != 0 && chcr & CHCR_TIE != 0)
}

impl DmacState {
	#[must_use]
	pub fn new() -> Self {
		Self {
			channels: [DmaChannel::default(); 10],
			d_ctrl: 1,
			d_stat: 0,
			d_pcr: 0,
			d_sqwc: 0,
			d_rbsr: 0,
			d_rbor: 0,
			d_stadr: 0,
			d_enable: ENABLE_RESET,
			vif1_transfers: 0,
			gif_transfers: 0,
			sif_transfers: 0,
			ending: 0,
			waiting: 0,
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
			0x1000_E030 => self.d_sqwc,
			0x1000_E040 => self.d_rbsr,
			0x1000_E050 => self.d_rbor,
			0x1000_E060 => self.d_stadr,
			0x1000_F520 => self.d_enable,
			_ => 0,
		}
	}

	/// Writes a 32-bit DMAC register; returns `Some(channel_idx)` if `CHCR.STR` kicked a transfer.
	pub fn write_u32(&mut self, phys: u32, val: u32) -> Option<usize> {
		if let Some((ch, reg)) = Self::decode_channel(phys) {
			if reg == 0 {
				return self.write_chcr(ch, val);
			}
			let c = &mut self.channels[ch];
			match reg {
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
			0x1000_E030 => self.d_sqwc = val,
			0x1000_E040 => self.d_rbsr = val & 0x7FFF_FFF0,
			0x1000_E050 => self.d_rbor = val & 0x7FFF_FFF0,
			0x1000_E060 => self.d_stadr = val & 0x7FFF_FFF0,
			0x1000_F590 => self.d_enable = val,
			_ => {}
		}
		None
	}

	fn write_chcr(&mut self, ch: usize, val: u32) -> Option<usize> {
		let bit = 1u16 << ch;
		let starts = val & CHCR_STR != 0;
		if starts && self.is_waiting(ch) {
			// A started channel keeps the tag it is working on.
			let c = &mut self.channels[ch];
			c.chcr = (c.chcr & 0xFFFF_0000) | (val & 0xFFFF);
			return Some(ch);
		}
		self.waiting &= !bit;
		let c = &mut self.channels[ch];
		c.chcr = val;
		if !starts {
			return None;
		}
		// A chain started with data left (`QWC` not zero) finishes it under the tag in
		// `CHCR.TAG` before it reads the next one.
		let ends = match (val >> 2) & 3 {
			MODE_NORMAL | MODE_INTERLEAVE => true,
			_ => c.qwc != 0 && tag_ends_chain(val),
		};
		self.ending = (self.ending & !bit) | (u16::from(ends) << ch);
		let count = match ch {
			1 => &mut self.vif1_transfers,
			2 => &mut self.gif_transfers,
			6 => &mut self.sif_transfers,
			_ => return Some(ch),
		};
		*count = count.saturating_add(1);
		Some(ch)
	}

	/// True while no channel may move: `D_CTRL.DMAE` clear or `D_ENABLEW.CPND` set.
	pub(crate) const fn suspended(&self) -> bool {
		self.d_ctrl & 1 == 0 || self.d_enable & ENABLE_CPND != 0
	}

	/// True when `ch` was started, could not end and was not stopped since.
	pub(crate) const fn is_waiting(&self, ch: usize) -> bool {
		self.waiting & (1 << ch) != 0 && self.channels[ch].chcr & CHCR_STR != 0
	}

	pub(crate) fn set_waiting(&mut self, ch: usize, waiting: bool) {
		self.waiting = (self.waiting & !(1 << ch)) | (u16::from(waiting) << ch);
	}

	/// True when channel `ch` moves data from the VIF1 FIFO to memory.
	pub(crate) const fn reads_vif1(&self, ch: usize) -> bool {
		let chcr = self.channels[1].chcr;
		ch == 1 && chcr & CHCR_DIR == 0 && (chcr >> 2) & 3 == MODE_NORMAL
	}

	/// The channel that drains the memory FIFO, when `D_CTRL.MFD` selects one.
	pub(crate) const fn mfifo_drain(&self) -> Option<usize> {
		match (self.d_ctrl >> 2) & 3 {
			2 => Some(1),
			3 => Some(2),
			_ => None,
		}
	}

	const fn ring(&self) -> Ring {
		Ring {
			base: self.d_rbor,
			mask: self.d_rbsr,
			filled_to: self.channels[8].madr,
		}
	}

	/// Quadwords that channel `ch` may still read below the stall address, when `D_CTRL.STD`
	/// selects it. Only `fromSPR` moves `D_STADR` here, so another stall source is not honoured.
	fn below_stall_address(&self, ch: usize) -> Option<usize> {
		let drains = matches!(((self.d_ctrl >> 6) & 3, ch), (1, 1) | (2, 2) | (3, 6));
		let c = &self.channels[ch];
		// Stalling holds back `REFS` data and normal transfers.
		let held = (c.chcr >> 2) & 3 == MODE_NORMAL || (c.chcr >> 28) & 7 == 4;
		(drains && held && (self.d_ctrl >> 4) & 3 == 2)
			.then(|| (self.d_stadr.saturating_sub(c.madr & 0x7FFF_FFF0) / 16) as usize)
	}

	/// Executes a kicked DMA channel against EE `ram` / `scratchpad`, dispatching quadwords to
	/// `vif1` + `vu1` (Channel 1 VIF1), `gs` (Channel 2 GIF), or `sif` (Channel 6 SIF1).
	pub fn execute_channel(&mut self, ch: usize, targets: &mut DmaTargets<'_>) {
		if ch < self.channels.len() {
			let ended = !self.suspended() && self.run_channel(ch, targets);
			self.set_waiting(ch, !ended);
		}
	}

	/// [`Self::execute_channel`] that tells whether the transfer ended; if not, the channel stays
	/// started.
	pub(crate) fn run_channel(&mut self, ch: usize, targets: &mut DmaTargets<'_>) -> bool {
		let DmaTargets {
			ram,
			scratchpad,
			vif1,
			vu1,
			gs,
			sif,
		} = targets;
		let ended = match ch {
			1 if self.reads_vif1(ch) => {
				self.read_vif1_fifo(ram, &mut [], gs);
				true
			}
			1 => {
				let ended = self
					.walk_source(ch, ram, scratchpad, |chunk| feed_vif(&chunk, vif1, vu1, gs))
					&& !vif1.has_buffered_words();
				// The end of the VIF1 transfer is the last chance of a released PATH3.
				gs.path3_sync();
				ended
			}
			2 => {
				// The GIF channel has no tag transfer: with `TTE` set the tag still stays out of
				// the packet, which may continue across tags.
				let walked = self.walk_source(ch, ram, scratchpad, |chunk| match chunk {
					Chunk::Tag(_) => 0,
					Chunk::CanContinue => 1,
					Chunk::Data(data) => gs.feed_path3(data),
				});
				walked && !gs.path3_pending()
			}
			6 => {
				let mut qws = Vec::new();
				let ended = self.walk_source(ch, ram, scratchpad, |chunk| match chunk {
					Chunk::Tag(tag) => {
						qws.push(tag >> 64);
						0
					}
					Chunk::CanContinue => 1,
					Chunk::Data(data) => {
						let (words, _) = data.as_chunks::<16>();
						qws.extend(words.iter().map(|&bytes| u128::from_le_bytes(bytes)));
						words.len()
					}
				});
				sif.receive_ee_qwords(&qws, ram);
				ended
			}
			_ => true,
		};
		if ended {
			self.finish(ch);
		}
		ended
	}

	/// Runs channel 0, whose unit is VU0, and tells whether it ended.
	pub(crate) fn run_vif0(
		&mut self,
		ram: &[u8],
		scratchpad: &[u8],
		vif0: &mut Vif1State,
		vu0: &mut Vu1State,
		gs: &mut GsState,
	) -> bool {
		let ended = self.walk_source(0, ram, scratchpad, |chunk| feed_vif(&chunk, vif0, vu0, gs))
			&& !vif0.has_buffered_words();
		if ended {
			self.finish(0);
		}
		ended
	}

	/// Runs channel 3 (`fromIPU`), pulling decoded quadwords from `IPU_OUT_FIFO` into EE RAM.
	pub(crate) fn run_from_ipu(
		&mut self,
		ram: &mut [u8],
		scratchpad: &mut [u8],
		ipu: &mut IpuState,
	) -> bool {
		let c = &mut self.channels[3];
		while c.qwc > 0 {
			let Some(qw) = ipu.pop_out_qword() else {
				return false;
			};
			let target = if c.madr & 0x8000_0000 != 0 {
				let at = (c.madr & 0x3FF0) as usize;
				scratchpad.get_mut(at..at + 16)
			} else {
				let at = (c.madr & 0x01FF_FFF0) as usize;
				ram.get_mut(at..at + 16)
			};
			if let Some(slot) = target {
				slot.copy_from_slice(&qw);
			}
			c.madr = c.madr.wrapping_add(16);
			c.qwc -= 1;
		}
		self.finish(3);
		true
	}

	/// Runs channel 4 (`toIPU`), feeding bitstream/macroblock quadwords into `IPU_IN_FIFO`.
	pub(crate) fn run_to_ipu(&mut self, ram: &[u8], scratchpad: &[u8], ipu: &mut IpuState) -> bool {
		let ended = self.walk_source(4, ram, scratchpad, |chunk| match chunk {
			Chunk::Tag(_) => 0,
			Chunk::CanContinue => usize::from(ipu.has_input_space()),
			Chunk::Data(data) => ipu.feed_dma_in(data),
		});
		if ended {
			self.finish(4);
		}
		ended
	}

	/// Moves a GS readback from the VIF1 FIFO to memory (channel 1 in the reverse direction).
	pub(crate) fn read_vif1_fifo(&mut self, ram: &mut [u8], scratchpad: &mut [u8], gs: &GsState) {
		let c = &mut self.channels[1];
		for _ in 0..c.qwc {
			let qw = gs.download_qword().to_le_bytes();
			let target = if c.madr & 0x8000_0000 != 0 {
				let at = (c.madr & 0x3FF0) as usize;
				scratchpad.get_mut(at..at + 16)
			} else {
				let at = (c.madr & 0x01FF_FFF0) as usize;
				ram.get_mut(at..at + 16)
			};
			if let Some(target) = target {
				target.copy_from_slice(&qw);
			}
			c.madr = c.madr.wrapping_add(16);
		}
		self.finish(1);
	}

	/// Marks `ch` idle and flags its completion in `D_STAT`.
	pub(crate) fn finish(&mut self, ch: usize) {
		if let Some(channel) = self.channels.get_mut(ch) {
			channel.chcr &= !CHCR_STR;
			channel.qwc = 0;
			self.d_stat |= 1u32 << ch;
			self.set_waiting(ch, false);
		}
	}

	/// Clears the completion flag of `ch`, as the kernel does before calling its handler.
	pub(crate) fn acknowledge(&mut self, ch: u32) {
		self.d_stat &= !(1u32 << (ch & 31));
	}

	/// Runs the scratchpad channels: `fromSPR` (8) and `toSPR` (9).
	pub(crate) fn execute_spr(&mut self, ch: usize, ram: &mut [u8], scratchpad: &mut [u8]) {
		match ch {
			8 => self.run_from_spr(ram, scratchpad),
			9 => self.run_to_spr(ram, scratchpad),
			_ => return,
		}
		self.finish(ch);
	}

	/// `(SQWC, TQWC)` in interleave mode, where the memory side skips `SQWC` quadwords after
	/// every `TQWC` moved.
	const fn interleave(&self, ch: usize) -> Option<(u32, u32)> {
		let skip = self.d_sqwc & 0xFF;
		let block = (self.d_sqwc >> 16) & 0xFF;
		if (self.channels[ch].chcr >> 2) & 3 == MODE_INTERLEAVE && block != 0 {
			Some((skip, block))
		} else {
			None
		}
	}

	/// Moves `count` quadwords from the scratchpad at `spr` to memory at `MADR` of `fromSPR`,
	/// which stays inside the ring while a channel drains the memory FIFO.
	fn spr_to_memory(&mut self, ram: &mut [u8], scratchpad: &[u8], spr: &mut usize, count: u32) {
		let ring = self.mfifo_drain().map(|_| self.ring());
		let interleave = self.interleave(8);
		let mut address = self.channels[8].madr & 0x01FF_FFF0;
		for moved in 1..=count {
			if let Some(ring) = ring {
				address = ring.wrap(address);
			}
			let at = (address & 0x01FF_FFF0) as usize;
			if let (Some(source), Some(target)) =
				(scratchpad.get(*spr..*spr + 16), ram.get_mut(at..at + 16))
			{
				target.copy_from_slice(source);
			}
			*spr = (*spr + 16) & 0x3FF0;
			address = address.wrapping_add(16);
			if let Some((skip, block)) = interleave
				&& moved.is_multiple_of(block)
			{
				address = address.wrapping_add(skip * 16);
			}
		}
		self.channels[8].madr = ring.map_or(address, |ring| ring.wrap(address));
	}

	fn run_from_spr(&mut self, ram: &mut [u8], scratchpad: &[u8]) {
		let mut spr = (self.channels[8].sadr & 0x3FF0) as usize;
		let chcr = self.channels[8].chcr;
		if matches!((chcr >> 2) & 3, MODE_NORMAL | MODE_INTERLEAVE) {
			self.spr_to_memory(ram, scratchpad, &mut spr, self.channels[8].qwc);
		} else {
			// Destination chain: each tag in the scratchpad names where its data goes.
			let mut budget = MAX_QWORDS_PER_RUN;
			for _ in 0..MAX_TAGS_PER_RUN {
				#[expect(clippy::cast_possible_truncation, reason = "below 16 KiB")]
				let tag = read_qword(0x8000_0000 | spr as u32, ram, scratchpad);
				spr = (spr + 16) & 0x3FF0;
				#[expect(clippy::cast_possible_truncation, reason = "tag fields")]
				let (low, address) = (tag as u32, (tag >> 32) as u32);
				self.channels[8].chcr = (self.channels[8].chcr & 0xFFFF) | (low & 0xFFFF_0000);
				self.channels[8].madr = address & 0x01FF_FFF0;
				let count = low & 0xFFFF;
				self.spr_to_memory(ram, scratchpad, &mut spr, count);
				budget = budget.saturating_sub(count as usize + 1);
				// `END`, or `IRQ` with `TIE`; identifier 0 is `CNTS` here and goes on.
				let ends = (low >> 28) & 7 == 7 || (low >> 31 != 0 && chcr & CHCR_TIE != 0);
				if ends || budget == 0 {
					break;
				}
			}
		}
		#[expect(clippy::cast_possible_truncation, reason = "inside 16 KiB")]
		{
			self.channels[8].sadr = spr as u32;
		}
		if (self.d_ctrl >> 4) & 3 == 2 {
			self.d_stadr = self.channels[8].madr;
		}
	}

	fn run_to_spr(&mut self, ram: &[u8], scratchpad: &mut [u8]) {
		let mut spr = (self.channels[9].sadr & 0x3FF0) as usize;
		let mut put = |bytes: &[u8]| {
			if let Some(slot) = scratchpad.get_mut(spr..spr + 16) {
				slot.copy_from_slice(bytes);
			}
			spr = (spr + 16) & 0x3FF0;
		};
		if let Some((skip, block)) = self.interleave(9) {
			let mut address = self.channels[9].madr;
			for moved in 1..=self.channels[9].qwc {
				put(&read_qword(address, ram, &[]).to_le_bytes());
				address = address.wrapping_add(16);
				if moved.is_multiple_of(block) {
					address = address.wrapping_add(skip * 16);
				}
			}
			self.channels[9].madr = address;
		} else {
			self.walk_source(9, ram, &[], |chunk| match chunk {
				Chunk::Tag(tag) => {
					put(&tag.to_le_bytes());
					0
				}
				Chunk::CanContinue => 1,
				Chunk::Data(data) => {
					data.as_chunks::<16>().0.iter().for_each(|qw| put(qw));
					data.len() / 16
				}
			});
		}
		#[expect(clippy::cast_possible_truncation, reason = "inside 16 KiB")]
		{
			self.channels[9].sadr = spr as u32;
		}
	}

	/// Moves the source side of `ch` (normal mode or source chain), handing every piece to
	/// `sink`, which returns how many data quadwords it took. Returns `false` when the channel
	/// has to wait: the sink took less, the memory FIFO ran empty or the stall address was
	/// reached.
	pub(crate) fn walk_source(
		&mut self,
		ch: usize,
		ram: &[u8],
		scratchpad: &[u8],
		mut sink: impl FnMut(Chunk<'_>) -> usize,
	) -> bool {
		let chain = !matches!(
			(self.channels[ch].chcr >> 2) & 3,
			MODE_NORMAL | MODE_INTERLEAVE
		);
		let ring = (self.mfifo_drain() == Some(ch)).then(|| self.ring());
		let mut budget = MAX_QWORDS_PER_RUN;
		let mut tags = MAX_TAGS_PER_RUN;
		loop {
			while self.channels[ch].qwc > 0 {
				if budget == 0 {
					return true;
				}
				let c = self.channels[ch];
				let mut count = (c.qwc as usize).min(budget);
				// `REFE`, `REF` and `REFS` point at their data; the others carry it after the
				// tag, in the ring when the tag is there.
				let ring = ring.filter(|_| !matches!((c.chcr >> 28) & 7, 0 | 3 | 4));
				if let Some(ring) = ring {
					let filled = ring.filled_from(c.madr);
					if filled == 0 {
						self.d_stat |= STAT_MEIS;
						return false;
					}
					count = count.min(filled).min(ring.to_end(c.madr));
				}
				if let Some(allowed) = self.below_stall_address(ch) {
					if allowed == 0 {
						self.d_stat |= STAT_SIS;
						return false;
					}
					count = count.min(allowed);
				}
				let data = contiguous(c.madr, count, ram, scratchpad);
				let count = data.len() / 16;
				let taken = sink(Chunk::Data(data)).min(count);
				#[expect(clippy::cast_possible_truncation, reason = "at most `QWC`")]
				let quadwords = taken as u32;
				let channel = &mut self.channels[ch];
				channel.madr = channel.madr.wrapping_add(quadwords * 16);
				if let Some(ring) = ring {
					channel.madr = ring.wrap(channel.madr);
				}
				channel.qwc -= quadwords;
				budget -= taken;
				if taken < count {
					return false;
				}
			}
			if self.ending & (1 << ch) != 0 || !chain || tags == 0 {
				return true;
			}
			if sink(Chunk::CanContinue) == 0 {
				return false;
			}
			tags -= 1;
			let Some(tag) = self.next_tag(ch, ring, ram, scratchpad) else {
				return false;
			};
			if self.channels[ch].chcr & CHCR_TTE != 0 {
				sink(Chunk::Tag(tag));
			}
		}
	}

	/// Reads the source chain tag at `TADR` into `MADR`, `QWC`, `CHCR.TAG` and the address
	/// stack, and moves `TADR` on. `None` when the memory FIFO holds no tag yet.
	fn next_tag(
		&mut self,
		ch: usize,
		ring: Option<Ring>,
		ram: &[u8],
		scratchpad: &[u8],
	) -> Option<u128> {
		let wrap = |address: u32| ring.map_or(address, |ring| ring.wrap(address));
		let mut c = self.channels[ch];
		c.tadr = wrap(c.tadr);
		if ring.is_some_and(|ring| ring.filled_from(c.tadr) == 0) {
			self.d_stat |= STAT_MEIS;
			return None;
		}
		let tag = read_qword(c.tadr, ram, scratchpad);
		#[expect(clippy::cast_possible_truncation, reason = "tag fields")]
		let (low, target) = (tag as u32, (tag >> 32) as u32 & 0x81FF_FFF0);
		c.qwc = low & 0xFFFF;
		c.chcr = (c.chcr & 0xFFFF) | (low & 0xFFFF_0000);
		let after = wrap(c.tadr.wrapping_add(16));
		let past_data = wrap(after.wrapping_add(c.qwc * 16));
		let mut ends = tag_ends_chain(c.chcr);
		let mut depth = (c.chcr >> 4) & 3;
		c.madr = after;
		match (low >> 28) & 7 {
			// REFE, REF, REFS
			0 | 3 | 4 => (c.madr, c.tadr) = (target, after),
			// CNT
			1 => c.tadr = past_data,
			// NEXT
			2 => c.tadr = target,
			// CALL: the address after the data goes on the stack of two.
			5 => {
				match depth {
					0 => c.asr0 = past_data,
					1 => c.asr1 = past_data,
					_ => ends = true,
				}
				depth = (depth + 1).min(2);
				c.tadr = target;
			}
			// RET
			6 => match depth {
				0 => ends = true,
				1 => (c.tadr, depth) = (c.asr0, 0),
				_ => (c.tadr, depth) = (c.asr1, 1),
			},
			// END
			_ => {}
		}
		c.chcr = (c.chcr & !0x30) | (depth << 4);
		self.channels[ch] = c;
		self.ending = (self.ending & !(1 << ch)) | (u16::from(ends) << ch);
		Some(tag)
	}
}

/// The DMA, VIF and GIF side of the EE's address space. It lives here so that the channels, their
/// peripherals and the registers that gate them stay together.
impl EeState {
	/// Runs channel `ch` as far as it can. `false` leaves it started, to go on when what it
	/// waits for comes.
	pub(crate) fn run_dma_channel(&mut self, ch: usize) -> bool {
		let ended = !self.dmac.suspended()
			&& match ch {
				0 => self.dmac.run_vif0(
					&self.ram,
					&self.scratchpad,
					&mut self.vif0,
					&mut self.vu0,
					&mut self.gs,
				),
				1 if self.dmac.reads_vif1(ch) => {
					self.dmac
						.read_vif1_fifo(&mut self.ram, &mut self.scratchpad, &self.gs);
					true
				}
				3 => self
					.dmac
					.run_from_ipu(&mut self.ram, &mut self.scratchpad, &mut self.ipu),
				4 => self
					.dmac
					.run_to_ipu(&self.ram, &self.scratchpad, &mut self.ipu),
				8 | 9 => {
					self.dmac
						.execute_spr(ch, &mut self.ram, &mut self.scratchpad);
					true
				}
				_ => self.dmac.run_channel(
					ch,
					&mut DmaTargets {
						ram: &mut self.ram,
						scratchpad: &self.scratchpad,
						vif1: &mut self.vif1,
						vu1: &mut self.vu1,
						gs: &mut self.gs,
						sif: &mut self.sif,
					},
				),
			};
		self.dmac.set_waiting(ch, !ended);
		if ch == 1 {
			self.finish_released_path3();
		}
		ended
	}

	/// Goes on with the channels that wait, after something that may let them.
	pub(crate) fn resume_dma(&mut self) {
		for ch in 0..self.dmac.channels.len() {
			if self.dmac.is_waiting(ch) {
				self.kick_dma(ch);
			}
		}
	}

	/// Ends the GIF channel once VIF1 has let the data it held through `PATH3`.
	fn finish_released_path3(&mut self) {
		if self.dmac.is_waiting(2) && !self.gs.path3_pending() {
			self.kick_dma(2);
		}
	}

	/// Words stored to the FIFO of VIF0 (`unit` 0) or VIF1.
	pub(crate) fn write_vif_fifo(&mut self, unit: usize, words: &[u8]) {
		if unit == 0 {
			self.vif0.write_words(words, &mut self.vu0, &mut self.gs);
		} else {
			self.vif1.write_words(words, &mut self.vu1, &mut self.gs);
			self.finish_released_path3();
		}
	}

	/// The GIF, VIF, global DMAC and readable GS registers that the other decoders do not cover.
	pub(crate) fn read_video_register(&self, phys: u32) -> Option<u32> {
		match phys {
			0x1000_3000..0x1000_30B0 => Some(self.gs.read_gif_register(phys - 0x1000_3000)),
			0x1000_3800..0x1000_3A00 => {
				self.vif0
					.read_register(phys - 0x1000_3800, &self.vu0, &self.gs)
			}
			0x1000_3C00..0x1000_3E00 => {
				self.vif1
					.read_register(phys - 0x1000_3C00, &self.vu1, &self.gs)
			}
			0x1000_E030..=0x1000_E060 | 0x1000_F520 => Some(self.dmac.read_u32(phys)),
			// `SIGLBLID`, either half
			#[expect(clippy::cast_possible_truncation, reason = "one half of the register")]
			0x1200_1080 | 0x1200_1084 => Some((self.gs.signal_label_id() >> ((phys & 4) * 8)) as u32),
			_ => None,
		}
	}

	/// Writes a register of [`Self::read_video_register`], or one that lets a waiting channel go
	/// on. `false` when `phys` is none of them.
	pub(crate) fn write_video_register(&mut self, phys: u32, value: u32) -> bool {
		match phys {
			0x1000_3000..0x1000_30B0 => {
				self.gs.write_gif_register(phys - 0x1000_3000, value);
				self.finish_released_path3();
			}
			0x1000_3800..0x1000_3A00 => {
				let reg = phys - 0x1000_3800;
				self.vif0.write_register(reg, value);
				if reg == 0x10 && value & 0x08 != 0 {
					self.vif0.resume_after_stc(&mut self.vu0, &mut self.gs);
					self.resume_dma();
					if self.vif0.irq {
						self.events.next_event =
							self.events.next_event.min(self.cycles.saturating_add(16));
					}
				}
			}
			0x1000_3C00..0x1000_3E00 => {
				let reg = phys - 0x1000_3C00;
				self.vif1.write_register(reg, value);
				if reg == 0x10 && value & 0x08 != 0 {
					self.vif1.resume_after_stc(&mut self.vu1, &mut self.gs);
					self.finish_released_path3();
					self.resume_dma();
					if self.vif1.irq {
						self.events.next_event =
							self.events.next_event.min(self.cycles.saturating_add(16));
					}
				}
			}
			// `D_CTRL`, `D_SQWC` to `D_STADR` and `D_ENABLEW`
			0x1000_E000 | 0x1000_E030..=0x1000_E060 | 0x1000_F590 => {
				self.dmac.write_u32(phys, value);
				self.resume_dma();
			}
			// `GS_IMR` written directly, not through the kernel call.
			0x1200_1010 => self.write_gs_imr(u64::from(value)),
			_ => return false,
		}
		true
	}

	/// A byte stored to a DMA channel register, merged into it: libraries set `CHCR.TTE` and
	/// `CHCR.STR` this way. `false` when `phys` is no such register.
	pub(crate) fn write_dma_byte(&mut self, phys: u32, value: u8) -> bool {
		let word = phys & !3;
		if DmacState::decode_channel(word).is_none() {
			return false;
		}
		let mut bytes = self.dmac.read_u32(word).to_le_bytes();
		bytes[(phys & 3) as usize] = value;
		self.write_u32(word, u32::from_le_bytes(bytes));
		true
	}
}

/// Up to `count` quadwords of memory from `address`, cut at the end of RAM or of the scratchpad.
/// An address outside both reads as one quadword of zeros.
fn contiguous<'a>(address: u32, count: usize, ram: &'a [u8], scratchpad: &'a [u8]) -> &'a [u8] {
	let (memory, at) = if address & 0x8000_0000 != 0 {
		(scratchpad, (address & 0x3FF0) as usize)
	} else {
		(ram, (address & 0x01FF_FFF0) as usize)
	};
	let available = memory.len().saturating_sub(at) / 16;
	match memory.get(at..at + count.min(available) * 16) {
		Some(data) if !data.is_empty() => data,
		_ => &ZERO_QWORD,
	}
}

fn read_qword(address: u32, ram: &[u8], scratchpad: &[u8]) -> u128 {
	contiguous(address, 1, ram, scratchpad)
		.first_chunk::<16>()
		.map_or(0, |&bytes| u128::from_le_bytes(bytes))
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
		let mut ee = EeState::new();
		// END tag with QWC=1 whose upper half is `NOP`, `STMASK`; the data word is the mask.
		ee.write_u128(0x0010_0000, 1 | (7 << 28) | (0x2000_0000 << 96));
		ee.write_u128(0x0010_0010, 0x1234_5678);
		ee.write_u32(0x1000_8030, 0x0010_0000); // D0_TADR
		// The library sets `TTE` with a byte store and then starts the chain.
		ee.write_u8(0x1000_8000, 0x40);
		let chcr = ee.read_u32(0x1000_8000);
		ee.write_u32(0x1000_8000, chcr | 0x105);

		assert_eq!(ee.vif0.mask, 0x1234_5678);
		assert_eq!(ee.read_u32(0x1000_8000) & 0x100, 0);
	}

	/// A `GIFtag` for one `A+D` register, with `EOP`.
	const AD_TAG: u128 = 1 | (1 << 15) | (1 << 60) | (0x0E << 64);
	/// `ALPHA_1 = 7` as an `A+D` quadword.
	const ALPHA_SEVEN: u128 = 7 | (0x42 << 64);

	/// An EE with a GIF chain at 1 MiB that writes `ALPHA_1`.
	fn ee_with_gif_chain() -> EeState {
		let mut ee = EeState::new();
		ee.write_u128(0x0010_0000, 2 | (7 << 28));
		ee.write_u128(0x0010_0010, AD_TAG);
		ee.write_u128(0x0010_0020, ALPHA_SEVEN);
		ee.write_u32(0x1000_A030, 0x0010_0000);
		ee
	}

	#[test]
	fn a_suspended_channel_starts_when_the_suspension_ends() {
		let mut ee = ee_with_gif_chain();
		assert_eq!(ee.read_u32(0x1000_F520), 0x1201);
		ee.write_u32(0x1000_F590, 0x1_1201);
		ee.write_u32(0x1000_A000, 0x105);
		assert_eq!(ee.read_u32(0x1000_A000) & 0x100, 0x100);
		assert_eq!(ee.gs.alpha_1, 0);
		ee.write_u32(0x1000_F590, 0x1201);
		assert_eq!(ee.read_u32(0x1000_A000) & 0x100, 0);
		assert_eq!(ee.gs.alpha_1, 7);
		// Completion flag appears once the scheduled DMA transfer latency elapses.
		ee.cycles += 512;
		ee.process_events();
		assert_eq!(ee.read_u32(0x1000_E010) & 4, 4, "D_STAT.CIS2");
	}

	#[test]
	fn the_gif_channel_stays_started_behind_mskpath3_until_vif1_unmasks_it() {
		let mut ee = ee_with_gif_chain();
		ee.write_u128(0x1000_5000, 0x0600_8000); // MSKPATH3 through the VIF1 FIFO
		ee.write_u32(0x1000_A000, 0x105);
		assert_eq!(ee.read_u32(0x1000_A000) & 0x100, 0x100);
		assert_eq!(ee.read_u32(0x1000_3020) & 2, 2, "GIF_STAT.M3P");
		assert_eq!(ee.gs.alpha_1, 0);
		ee.write_u128(0x1000_5000, 0x0600_0000);
		assert_eq!(ee.read_u32(0x1000_A000) & 0x100, 0);
		assert_eq!(ee.gs.alpha_1, 7);
	}

	#[test]
	fn vif_registers_are_reachable_from_the_ee() {
		let mut ee = EeState::new();
		ee.write_u128(0x1000_4000, 0x0700_0011);
		ee.write_u128(0x1000_5000, 0x0700_0022);
		assert_eq!(
			(ee.read_u32(0x1000_3830), ee.read_u32(0x1000_3C30)),
			(0x11, 0x22)
		);
		// A half fed code is dropped by `FBRST.RST`.
		ee.write_u32(0x1000_5000, 0x2000_0000); // STMASK
		ee.write_u32(0x1000_3C10, 1);
		ee.write_u32(0x1000_5000, 0x0700_0033);
		assert_eq!((ee.vif1.mark, ee.vif1.mask), (0x33, 0));
	}

	#[test]
	fn the_vif1_fifo_gives_a_readback_to_loads() {
		let mut ee = EeState::new();
		ee.gs.write_internal_reg(0x50, 1 << 16);
		ee.gs.write_internal_reg(0x52, 4 | (1 << 32));
		ee.gs.vram[..4].copy_from_slice(&[1, 2, 3, 4]);
		ee.gs.write_internal_reg(0x53, 1);
		ee.write_u32(0x1000_3C00, 1 << 23); // VIF1_STAT.FDR
		assert_eq!(ee.read_u32(0x1000_3C00) >> 24, 1, "FQC");
		assert_eq!(ee.read_u128(0x1000_5000) & 0xFFFF_FFFF, 0x0403_0201);
		assert_eq!(ee.read_u32(0x1000_3C00) >> 24, 0);
	}

	#[test]
	fn a_gif_chain_in_the_memory_fifo_goes_on_when_from_spr_fills_it() {
		const RING: u32 = 0x0020_0000;
		let mut ee = EeState::new();
		ee.write_u32(0x1000_E040, 0x0FF0); // D_RBSR: 4 KiB ring
		ee.write_u32(0x1000_E050, RING); // D_RBOR
		ee.write_u32(0x1000_E000, 1 | (3 << 2)); // D_CTRL: the GIF channel drains
		ee.write_u32(0x1000_A030, RING);
		ee.write_u32(0x1000_D010, RING);
		ee.write_u32(0x1000_A000, 0x105);
		assert_eq!(ee.read_u32(0x1000_A000) & 0x100, 0x100, "the ring is empty");

		ee.write_u128(0x7000_0000, 2 | (7 << 28));
		ee.write_u128(0x7000_0010, AD_TAG);
		ee.write_u128(0x7000_0020, ALPHA_SEVEN);
		ee.write_u32(0x1000_D020, 3);
		ee.write_u32(0x1000_D000, 0x100);
		assert_eq!(ee.read_u32(0x1000_A000) & 0x100, 0);
		assert_eq!(ee.gs.alpha_1, 7);
	}

	const D2: u32 = 0x1000_A000;
	const TADR: u32 = 0x30;

	/// A tag of `qwc` quadwords with identifier `id` pointing at `address`.
	fn tag(qwc: u128, id: u128, address: u128) -> u128 {
		qwc | (id << 28) | (address << 32)
	}

	fn put(memory: &mut [u8], at: usize, quadwords: &[u128]) {
		for (i, qw) in quadwords.iter().enumerate() {
			memory[at + i * 16..at + i * 16 + 16].copy_from_slice(&qw.to_le_bytes());
		}
	}

	/// The first word of every quadword that channel `ch` hands to its peripheral, and whether
	/// the transfer ended.
	fn walk(dmac: &mut DmacState, ch: usize, ram: &[u8]) -> (Vec<u32>, bool) {
		let mut seen = Vec::new();
		let ended = dmac.walk_source(ch, ram, &[], |chunk| match chunk {
			Chunk::Tag(_) => 0,
			Chunk::CanContinue => 1,
			Chunk::Data(data) => {
				seen.extend(
					data.as_chunks::<16>()
						.0
						.iter()
						.map(|qw| u32::from_le_bytes([qw[0], qw[1], qw[2], qw[3]])),
				);
				data.len() / 16
			}
		});
		(seen, ended)
	}

	#[test]
	fn a_chain_follows_call_and_ret_and_leaves_its_state_in_the_registers() {
		let mut ram = vec![0u8; 0x4000];
		// CALL 0x200, its own data 1; then END with data 4. The callee calls again and returns.
		put(&mut ram, 0x100, &[tag(1, 5, 0x200), 1, tag(1, 7, 0), 4]);
		put(&mut ram, 0x200, &[tag(0, 5, 0x300), tag(1, 6, 0), 3]);
		put(&mut ram, 0x300, &[tag(1, 6, 0), 2]);
		let mut dmac = DmacState::new();
		dmac.write_u32(D2 + TADR, 0x100);
		dmac.write_u32(D2, 0x105);
		assert_eq!(walk(&mut dmac, 2, &ram), (vec![1, 2, 3, 4], true));
		assert_eq!(
			dmac.read_u32(D2) >> 16,
			0x7000,
			"CHCR.TAG holds the END tag"
		);
		assert_eq!((dmac.read_u32(D2) >> 4) & 3, 0, "CHCR.ASP");
		assert_eq!(dmac.channels[2].madr, 0x140);
		assert_eq!(dmac.channels[2].asr0, 0x120);
		assert_eq!(dmac.channels[2].asr1, 0x210);
	}

	#[test]
	fn a_chain_started_with_data_left_ends_it_under_the_tag_in_chcr() {
		let mut ram = vec![0u8; 0x4000];
		put(&mut ram, 0x200, &[5, 6]);
		put(&mut ram, 0x100, &[tag(1, 7, 0), 9]);
		for (tag_in_chcr, expected) in [(0x7000_0000, vec![5, 6]), (0x1000_0000, vec![5, 6, 9])] {
			let mut dmac = DmacState::new();
			dmac.write_u32(D2 + 0x10, 0x200);
			dmac.write_u32(D2 + 0x20, 2);
			dmac.write_u32(D2 + TADR, 0x100);
			dmac.write_u32(D2, tag_in_chcr | 0x105);
			assert_eq!(walk(&mut dmac, 2, &ram), (expected, true));
		}
	}

	#[test]
	fn a_chain_longer_than_one_mebibyte_is_transferred_whole() {
		let mut ram = vec![0u8; 8 * 1024 * 1024];
		put(
			&mut ram,
			0x100,
			&[tag(0xFFFF, 3, 0x1000), tag(0xFFFF, 0, 0x1000)],
		);
		let mut dmac = DmacState::new();
		dmac.write_u32(D2 + TADR, 0x100);
		dmac.write_u32(D2, 0x105);
		assert_eq!(walk(&mut dmac, 2, &ram).0.len(), 2 * 0xFFFF);
	}

	#[test]
	fn the_stall_address_holds_back_refs_data_until_from_spr_moves_it() {
		let mut ram = vec![0u8; 0x4000];
		put(&mut ram, 0x100, &[tag(2, 4, 0x1000), tag(0, 7, 0)]);
		let mut spr = vec![0u8; 16 * 1024];
		put(&mut spr, 0, &[7, 8]);
		let mut dmac = DmacState::new();
		// STS = fromSPR, STD = GIF.
		dmac.write_u32(0x1000_E000, 1 | (2 << 4) | (2 << 6));
		dmac.write_u32(0x1000_E060, 0x1000);
		dmac.write_u32(D2 + TADR, 0x100);
		dmac.write_u32(D2, 0x105);
		assert_eq!(walk(&mut dmac, 2, &ram), (vec![], false));
		assert_eq!(dmac.d_stat & STAT_SIS, STAT_SIS);

		dmac.write_u32(0x1000_D010, 0x1000);
		dmac.write_u32(0x1000_D020, 2);
		dmac.write_u32(0x1000_D000, 0x101);
		dmac.execute_spr(8, &mut ram, &mut spr);
		assert_eq!(dmac.d_stadr, 0x1020);
		assert_eq!(walk(&mut dmac, 2, &ram), (vec![7, 8], true));
	}

	#[test]
	fn the_memory_fifo_drain_waits_for_data_and_wraps_in_the_ring() {
		let mut ram = vec![0u8; 0x4000];
		let mut dmac = DmacState::new();
		// GIF drains a ring of 64 bytes at 0x1000, starting in its last slot.
		dmac.write_u32(0x1000_E040, 0x30);
		dmac.write_u32(0x1000_E050, 0x1000);
		dmac.write_u32(0x1000_E000, 1 | (3 << 2));
		dmac.write_u32(D2 + TADR, 0x1030);
		dmac.write_u32(0x1000_D010, 0x1030);
		dmac.write_u32(D2, 0x105);
		assert_eq!(walk(&mut dmac, 2, &ram), (vec![], false), "empty");
		assert_eq!(dmac.d_stat & STAT_MEIS, STAT_MEIS);
		// An END tag with two quadwords: the tag and one of them arrive first.
		put(&mut ram, 0x1030, &[tag(2, 7, 0)]);
		put(&mut ram, 0x1000, &[11]);
		dmac.write_u32(0x1000_D010, 0x1010);
		assert_eq!(walk(&mut dmac, 2, &ram), (vec![11], false));
		put(&mut ram, 0x1010, &[12]);
		dmac.write_u32(0x1000_D010, 0x1020);
		assert_eq!(walk(&mut dmac, 2, &ram), (vec![12], true));
	}

	#[test]
	fn interleave_skips_quadwords_on_the_memory_side_of_the_scratchpad_channels() {
		let mut ram = vec![0u8; 0x4000];
		let mut spr = vec![0u8; 16 * 1024];
		put(&mut ram, 0x100, &[1, 2, 0, 3, 4]);
		let mut dmac = DmacState::new();
		// Move two quadwords, skip one.
		dmac.write_u32(0x1000_E030, 1 | (2 << 16));
		dmac.write_u32(0x1000_D410, 0x100);
		dmac.write_u32(0x1000_D420, 4);
		dmac.write_u32(0x1000_D400, 0x109);
		dmac.execute_spr(9, &mut ram, &mut spr);
		assert_eq!([spr[0], spr[16], spr[32], spr[48]], [1, 2, 3, 4]);

		dmac.write_u32(0x1000_D010, 0x200);
		dmac.write_u32(0x1000_D020, 4);
		dmac.write_u32(0x1000_D000, 0x108);
		dmac.execute_spr(8, &mut ram, &mut spr);
		assert_eq!(
			[ram[0x200], ram[0x210], ram[0x220], ram[0x230], ram[0x240]],
			[1, 2, 0, 3, 4]
		);
		assert_eq!(dmac.channels[8].madr, 0x260);
	}

	#[test]
	fn from_spr_in_chain_mode_takes_each_address_from_the_scratchpad() {
		let mut ram = vec![0u8; 0x4000];
		let mut spr = vec![0u8; 16 * 1024];
		// CNT tag (identifier 1) to 0x200, then END to 0x300.
		put(&mut spr, 0, &[tag(1, 1, 0x200), 21, tag(1, 7, 0x300), 22]);
		let mut dmac = DmacState::new();
		dmac.write_u32(0x1000_D000, 0x104);
		dmac.execute_spr(8, &mut ram, &mut spr);
		assert_eq!((ram[0x200], ram[0x300]), (21, 22));
		assert_eq!(dmac.channels[8].sadr, 0x40);
	}

	#[test]
	fn vif1_in_the_reverse_direction_writes_a_gs_readback_to_memory() {
		let mut ram = vec![0u8; 0x4000];
		let spr = [0u8; 16 * 1024];
		let mut dmac = DmacState::new();
		let mut gs = GsState::new(16, 16);
		// Four pixels of row 0 of block 0, uploaded and read back.
		gs.write_internal_reg(0x50, 1 << 48);
		gs.write_internal_reg(0x52, 4 | (1 << 32));
		gs.write_internal_reg(0x53, 0);
		gs.write_internal_reg(0x54, 1 | (2 << 32));
		gs.write_internal_reg(0x54, 3 | (4 << 32));
		gs.write_internal_reg(0x50, 1 << 16);
		gs.write_internal_reg(0x53, 1);
		dmac.write_u32(0x1000_9010, 0x200);
		dmac.write_u32(0x1000_9020, 1);
		dmac.write_u32(0x1000_9000, 0x100);
		dmac.execute_channel(
			1,
			&mut DmaTargets {
				ram: &mut ram,
				scratchpad: &spr,
				vif1: &mut Vif1State::new(),
				vu1: &mut Vu1State::new(),
				gs: &mut gs,
				sif: &mut SifState::new(),
			},
		);
		assert_eq!(
			ram[0x200..0x210],
			(1u128 | (2 << 32) | (3 << 64) | (4 << 96)).to_le_bytes()
		);
		assert_eq!(dmac.read_u32(0x1000_9000) & 0x100, 0);
	}

	#[test]
	fn vif1_i_bit_stalls_dma_until_fbrst_stc_resumes_each_segment() {
		let mut ee = EeState::new();
		// Single END chain on VIF1 with two i-bit NOPs separating MARK(1), MARK(2), MARK(3).
		let base = 0x0010_0000u32;
		let qwords: [u128; 3] = [
			tag(2, 7, 0),
			u128::from(0x0700_0001u32)
				| (u128::from(0x8000_0000u32) << 32)
				| (u128::from(0x0700_0002u32) << 64)
				| (u128::from(0x8000_0000u32) << 96),
			u128::from(0x0700_0003u32),
		];
		for (i, qw) in qwords.into_iter().enumerate() {
			ee.write_u128(base + u32::try_from(i).unwrap() * 16, qw);
		}
		ee.write_u32(0x1000_9030, base); // D1_TADR
		ee.write_u32(0x1000_9000, 0x0000_0105); // Chain + STR + DIR=1

		// Stalled after MARK(1) + first i-bit NOP; DMA channel 1 stays active.
		assert_eq!(ee.vif1.mark, 1);
		assert!(ee.vif1.is_stalled());
		assert!(ee.vif1.irq);
		assert_ne!(ee.read_u32(0x1000_9000) & 0x100, 0);
		assert_ne!(ee.read_u32(0x1000_3C00) & (1 << 11), 0);

		// First FBRST.STC runs MARK(2) and stalls again on the second i-bit NOP.
		ee.vif1.irq = false;
		ee.write_u32(0x1000_3C10, 0x08);
		assert_eq!(ee.vif1.mark, 2);
		assert!(ee.vif1.is_stalled());
		assert!(ee.vif1.irq);
		assert_ne!(ee.read_u32(0x1000_9000) & 0x100, 0);

		// Second FBRST.STC runs MARK(3) and completes the DMA transfer.
		ee.vif1.irq = false;
		ee.write_u32(0x1000_3C10, 0x08);
		assert_eq!(ee.vif1.mark, 3);
		assert!(!ee.vif1.is_stalled());
		assert_eq!(ee.read_u32(0x1000_9000) & 0x100, 0);
	}
}
