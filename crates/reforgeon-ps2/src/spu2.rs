//! Clean-room PlayStation 2 Sound Processing Unit 2 (`SPU2`).
//!
//! Implemented strictly from public PlayStation 2 SPU2 hardware specifications in
//! `#![forbid(unsafe_code)]` safe Rust:
//! - 2 MiB local Sound RAM (`SPU2_RAM_SIZE`)
//! - 48 hardware ADPCM voices (24 on Core 0 + 24 on Core 1)
//! - Clean-room 4-bit PS2 ADPCM 16-byte block -> 28-sample PCM decoder with standard 5-entry
//!   predictor filter table
//! - Pitch phase accumulator (`0x1000` = 48 kHz native playback)
//! - Per-voice ADSR envelope (`Off` / `Attack` / `Decay` / `Sustain` / `Release`)
//! - Stereo 48 kHz `i16` mixer into a bounded output ring buffer.

/// Size of PlayStation 2 SPU2 local Sound RAM (2 MiB).
pub const SPU2_RAM_SIZE: usize = 2 * 1024 * 1024;
/// Total number of SPU2 hardware voices (24 Core 0 + 24 Core 1).
pub const SPU2_VOICE_COUNT: usize = 48;
/// Native SPU2 output sampling rate (48 kHz).
pub const SPU2_SAMPLE_RATE: u32 = 48_000;

/// Bytes of the register space, from `0x1F90_0000` in IOP memory.
pub const SPU2_REGISTERS: u32 = 0x800;
/// Register offsets of core 0; core 1 repeats them [`CORE_STRIDE`] bytes later.
const CORE_STRIDE: u32 = 0x400;
const REG_VOICE_ADDRESSES: u32 = 0x1C0;
const REG_ATTR: u32 = 0x19A;
const REG_IRQA_HIGH: u32 = 0x19C;
#[cfg(test)]
const REG_IRQA_LOW: u32 = 0x19E;
const REG_KON_LOW: u32 = 0x1A0;
const REG_KON_HIGH: u32 = 0x1A2;
const REG_KOFF_LOW: u32 = 0x1A4;
const REG_KOFF_HIGH: u32 = 0x1A6;
const REG_TSA_HIGH: u32 = 0x1A8;
const REG_TSA_LOW: u32 = 0x1AA;
const REG_FIFO: u32 = 0x1AC;
const REG_ADMAS: u32 = 0x1B0;
const REG_ENDX_LOW: u32 = 0x340;
const REG_ENDX_HIGH: u32 = 0x342;
const REG_STATX: u32 = 0x344;
const REG_IRQ_INFO: u32 = 0x7C2;
/// `ATTR` bit that lets a core raise the SPU2 interrupt.
const ATTR_IRQ_ENABLE: u16 = 0x0040;
/// `STATX`: the transfer buffer accepts data and no transfer is running.
const STATX_READY: u16 = 0x0080;

/// Standard 5-entry PlayStation ADPCM predictor coefficients (scaled by 64).
const ADPCM_FILTER_COEFFS: [(i32, i32); 5] = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];

/// ADSR envelope phase for one SPU2 voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdsrPhase {
	#[default]
	Off,
	Attack,
	Decay,
	Sustain,
	Release,
}

/// Hardware state of one of the 48 SPU2 ADPCM voices.
#[derive(Debug, Clone)]
pub struct Spu2Voice {
	/// Start byte offset in 2 MiB SPU2 Sound RAM (16-byte aligned).
	pub start_addr: u32,
	/// Loop byte offset in 2 MiB SPU2 Sound RAM (16-byte aligned).
	pub loop_addr: u32,
	/// Current 16-byte ADPCM block byte offset.
	pub current_addr: u32,
	/// Playback pitch (`0x1000` = 48 kHz = 1.0x).
	pub pitch: u16,
	/// Left channel volume (`-0x3FFF..=0x3FFF`).
	pub vol_left: i16,
	/// Right channel volume (`-0x3FFF..=0x3FFF`).
	pub vol_right: i16,
	/// Current ADSR amplitude (`0..=0x7FFF`).
	pub adsr_level: i32,
	pub adsr_phase: AdsrPhase,
	/// Attack rate step per sample.
	pub attack_step: i32,
	/// Release rate step per sample.
	pub release_step: i32,
	phase_fp: u32,
	decoded_block: [i16; 28],
	block_flags: u8,
	block_loaded: bool,
	old1: i32,
	old2: i32,
}

impl Default for Spu2Voice {
	fn default() -> Self {
		Self {
			start_addr: 0,
			loop_addr: 0,
			current_addr: 0,
			pitch: 0x1000,
			vol_left: 0x3FFF,
			vol_right: 0x3FFF,
			adsr_level: 0,
			adsr_phase: AdsrPhase::Off,
			attack_step: 0x0400,
			release_step: 0x0200,
			phase_fp: 0,
			decoded_block: [0; 28],
			block_flags: 0,
			block_loaded: false,
			old1: 0,
			old2: 0,
		}
	}
}

/// Decodes one 16-byte PlayStation 2 ADPCM block into 28 signed 16-bit PCM samples, updating
/// predictor history `(old1, old2)` and returning the block's loop flag byte.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn decode_adpcm_block(block: &[u8; 16], old1: &mut i32, old2: &mut i32) -> ([i16; 28], u8) {
	let shift = u32::from(block[0] & 0x0F).min(12);
	let filter_idx = usize::from((block[0] >> 4) & 0x0F).min(ADPCM_FILTER_COEFFS.len() - 1);
	let flags = block[1];
	let (f0, f1) = ADPCM_FILTER_COEFFS[filter_idx];

	let mut out = [0i16; 28];
	let mut s1 = *old1;
	let mut s2 = *old2;

	for (pair_idx, &byte) in block[2..16].iter().enumerate() {
		for nib_idx in 0..2 {
			let raw_nib = if nib_idx == 0 { byte & 0x0F } else { byte >> 4 };
			// Sign-extend 4-bit nibble into top of i16 then arithmetic-shift by `shift`
			let signed_nib = i32::from((i16::from(raw_nib) << 12) >> shift);
			let predicted = (s1 * f0 + s2 * f1 + 32) >> 6;
			let sample = (signed_nib + predicted).clamp(i32::from(i16::MIN), i32::from(i16::MAX));
			out[pair_idx * 2 + nib_idx] = sample as i16;
			s2 = s1;
			s1 = sample;
		}
	}

	*old1 = s1;
	*old2 = s2;
	(out, flags)
}

/// Clean-room PlayStation 2 `SPU2` 48-voice ADPCM audio synthesizer and stereo 48 kHz mixer.
#[derive(Debug, Clone)]
pub struct Spu2State {
	pub sample_rate: u32,
	/// 2 MiB local SPU2 Sound RAM.
	pub ram: Vec<u8>,
	/// 48 hardware ADPCM voices (0..24 Core 0, 24..48 Core 1).
	pub voices: Vec<Spu2Voice>,
	/// Master stereo output volume (`0..=0x3FFF`).
	pub master_vol_left: i16,
	pub master_vol_right: i16,
	/// Bounded interleaved stereo 48 kHz PCM output ring buffer (`[L, R, L, R, ...]`).
	pub pcm_stereo: Vec<i16>,
	pub voices_active: u32,
	pub samples_mixed: u64,
	/// Registers as last written, indexed by halfword.
	registers: Vec<u16>,
	/// Next byte of sound RAM each core's transfer touches.
	transfer: [u32; 2],
	/// Voices that reached the end of their sample since their last key on.
	ended: u64,
	/// Cores whose interrupt address was touched, as the bits of `IRQINFO`.
	irq_info: u16,
	irq_raised: bool,
}

impl Default for Spu2State {
	fn default() -> Self {
		Self::new()
	}
}

impl Spu2State {
	#[must_use]
	pub fn new() -> Self {
		Self {
			sample_rate: SPU2_SAMPLE_RATE,
			ram: vec![0u8; SPU2_RAM_SIZE],
			voices: vec![Spu2Voice::default(); SPU2_VOICE_COUNT],
			master_vol_left: 0x3FFF,
			master_vol_right: 0x3FFF,
			pcm_stereo: Vec::with_capacity(4096),
			voices_active: 0,
			samples_mixed: 0,
			registers: vec![0; SPU2_REGISTERS as usize / 2],
			transfer: [0; 2],
			ended: 0,
			irq_info: 0,
			irq_raised: false,
		}
	}

	/// Writes bytes into the 2 MiB SPU2 Sound RAM (clamped safely within bounds).
	pub fn write_ram(&mut self, byte_addr: u32, data: &[u8]) {
		let start = (byte_addr as usize) & (SPU2_RAM_SIZE - 1);
		let len = data.len().min(SPU2_RAM_SIZE.saturating_sub(start));
		if len > 0 {
			self.ram[start..start + len].copy_from_slice(&data[..len]);
		}
	}

	fn stored(&self, offset: u32) -> u16 {
		self.registers
			.get((offset / 2) as usize)
			.copied()
			.unwrap_or(0)
	}

	/// A sound RAM byte offset held as two registers counting 16-bit words.
	fn address(&self, high: u32) -> u32 {
		let words = (u32::from(self.stored(high)) << 16) | u32::from(self.stored(high + 2));
		words.wrapping_mul(2) & 0x001F_FFFF
	}

	/// Reads the register at byte `offset` of the register space.
	#[must_use]
	pub fn read_register(&self, offset: u32) -> u16 {
		if offset >= REG_IRQ_INFO - 2 {
			return if offset == REG_IRQ_INFO {
				self.irq_info
			} else {
				self.stored(offset)
			};
		}
		if offset >= 2 * CORE_STRIDE {
			return self.stored(offset);
		}
		let core = (offset / CORE_STRIDE) as usize;
		let base = offset - offset % CORE_STRIDE;
		let register = offset % CORE_STRIDE;
		let first = core * 24;
		match register {
			0..0x180 => match register % 16 {
				// `ENVX`, the envelope a driver watches to find a silent voice.
				10 => self
					.voices
					.get(first + (register / 16) as usize)
					.and_then(|v| u16::try_from(v.adsr_level).ok())
					.unwrap_or(0),
				_ => self.stored(offset),
			},
			REG_VOICE_ADDRESSES..0x2E0 => {
				let relative = register - REG_VOICE_ADDRESSES;
				let voice = self.voices.get(first + (relative / 12) as usize);
				let pick = |address: u32, low: bool| {
					let words = address / 2;
					#[expect(clippy::cast_possible_truncation, reason = "one half")]
					let half = if low { words } else { words >> 16 } as u16;
					half
				};
				match (relative % 12, voice) {
					(8, Some(voice)) => pick(voice.current_addr, false),
					(10, Some(voice)) => pick(voice.current_addr, true),
					_ => self.stored(offset),
				}
			}
			REG_ENDX_LOW => low_half(self.ended >> first),
			REG_ENDX_HIGH => low_half((self.ended >> (first + 16)) & 0xFF),
			// `STATX` low 6 bits mirror `ATTR[5:0]` (active transfer/effect mode); bit 7 is DREQ.
			REG_STATX => STATX_READY | (self.stored(base + REG_ATTR) & 0x003F),
			_ => self.stored(offset),
		}
	}

	/// Writes the register at byte `offset` of the register space.
	pub fn write_register(&mut self, offset: u32, value: u16) {
		let Some(slot) = self.registers.get_mut((offset / 2) as usize) else {
			return;
		};
		*slot = value;
		if offset >= 2 * CORE_STRIDE {
			return;
		}
		let core = (offset / CORE_STRIDE) as usize;
		let base = offset - offset % CORE_STRIDE;
		let register = offset % CORE_STRIDE;
		let first = core * 24;
		match register {
			0..0x180 => {
				if let Some(voice) = self.voices.get_mut(first + (register / 16) as usize) {
					match register % 16 {
						// Bit 15 selects a volume sweep, which is taken as full volume.
						0 => voice.vol_left = direct_volume(value),
						2 => voice.vol_right = direct_volume(value),
						4 => voice.pitch = value.min(0x3FFF),
						_ => {}
					}
				}
			}
			REG_VOICE_ADDRESSES..0x2E0 => {
				let relative = register - REG_VOICE_ADDRESSES;
				let start = base + register - relative % 4;
				let address = self.address(start);
				if let Some(voice) = self.voices.get_mut(first + (relative / 12) as usize) {
					match relative % 12 {
						0 | 2 => voice.start_addr = address,
						4 | 6 => voice.loop_addr = address,
						_ => voice.current_addr = address,
					}
				}
			}
			REG_KON_LOW | REG_KON_HIGH | REG_KOFF_LOW | REG_KOFF_HIGH => {
				let (shift, width) = if register & 2 == 0 { (0, 16) } else { (16, 8) };
				for bit in (0..width).filter(|bit| value & (1 << bit) != 0) {
					let voice = first + shift + bit;
					if register < REG_KOFF_LOW {
						self.ended &= !(1 << voice);
						self.key_on(voice);
					} else {
						self.key_off(voice);
					}
				}
			}
			REG_TSA_HIGH | REG_TSA_LOW => {
				self.transfer[core] = self.address(base + REG_TSA_HIGH);
			}
			REG_FIFO => self.dma_write(core, &value.to_le_bytes()),
			// Disabling acknowledges the interrupt of the core.
			REG_ATTR if value & ATTR_IRQ_ENABLE == 0 => self.irq_info &= !(4 << core),
			_ => {}
		}
	}

	/// Whether `core` consumes its transfers as they play instead of storing them (`AutoDMA`).
	#[must_use]
	pub fn auto_dma(&self, core: usize) -> bool {
		let offset = if core == 0 { 0 } else { CORE_STRIDE };
		self.stored(offset + REG_ADMAS) & (1 << core) != 0
	}

	/// Data arriving from IOP memory for `core`, by DMA or through the transfer register.
	pub fn dma_write(&mut self, core: usize, data: &[u8]) {
		if self.auto_dma(core) {
			return;
		}
		let Some(&start) = self.transfer.get(core) else {
			return;
		};
		let mut at = start as usize & (SPU2_RAM_SIZE - 1);
		for chunk in data.chunks(SPU2_RAM_SIZE) {
			let first = chunk.len().min(SPU2_RAM_SIZE - at);
			let (head, tail) = chunk.split_at(first);
			self.ram[at..at + first].copy_from_slice(head);
			self.ram[..tail.len()].copy_from_slice(tail);
			at = (at + chunk.len()) & (SPU2_RAM_SIZE - 1);
		}
		self.finish_transfer(core, start, data.len());
	}

	/// Fills `out` from sound RAM for a transfer of `core` towards IOP memory.
	pub fn dma_read(&mut self, core: usize, out: &mut [u8]) {
		let Some(&start) = self.transfer.get(core) else {
			return;
		};
		let at = start as usize & (SPU2_RAM_SIZE - 1);
		for (i, byte) in out.iter_mut().enumerate() {
			*byte = self.ram[(at + i) & (SPU2_RAM_SIZE - 1)];
		}
		self.finish_transfer(core, start, out.len());
	}

	fn finish_transfer(&mut self, core: usize, start: u32, length: usize) {
		let length = u32::try_from(length).unwrap_or(0);
		self.transfer[core] = start.wrapping_add(length) & 0x001F_FFFF;
		for irq_core in 0..2 {
			if let Some(irqa) = self.irq_address(irq_core)
				&& irqa.wrapping_sub(start) & 0x001F_FFFF < length
			{
				self.raise_irq(irq_core);
			}
		}
	}

	/// Byte address that interrupts when touched, if `core` enabled it.
	fn irq_address(&self, core: u32) -> Option<u32> {
		let base = core * CORE_STRIDE;
		(self.stored(base + REG_ATTR) & ATTR_IRQ_ENABLE != 0)
			.then(|| self.address(base + REG_IRQA_HIGH))
	}

	fn raise_irq(&mut self, core: u32) {
		if self.irq_info & (4 << core) == 0 {
			self.irq_info |= 4 << core;
			self.irq_raised = true;
		}
	}

	/// Whether either core enabled its address interrupt.
	#[must_use]
	pub fn irq_armed(&self) -> bool {
		(0..2).any(|core| self.irq_address(core).is_some())
	}

	/// Whether the SPU2 interrupt fired since the last call.
	pub fn take_irq(&mut self) -> bool {
		std::mem::take(&mut self.irq_raised)
	}

	/// Keys on voice `idx` (`0..48`), resetting its ADPCM decoder to `start_addr` and entering Attack.
	pub fn key_on(&mut self, idx: usize) {
		let Some(voice) = self.voices.get_mut(idx) else {
			return;
		};
		voice.current_addr = voice.start_addr & !0x0F;
		voice.phase_fp = 0;
		voice.old1 = 0;
		voice.old2 = 0;
		voice.block_loaded = false;
		voice.adsr_level = 0x0100;
		voice.adsr_phase = AdsrPhase::Attack;
		self.recount_active();
	}

	/// Keys off voice `idx` (`0..48`), transitioning it into the Release phase.
	pub fn key_off(&mut self, idx: usize) {
		let Some(voice) = self.voices.get_mut(idx) else {
			return;
		};
		if voice.adsr_phase != AdsrPhase::Off {
			voice.adsr_phase = AdsrPhase::Release;
		}
	}

	/// Pushes one stereo sample pair into the bounded 48 kHz output buffer.
	pub fn push_stereo(&mut self, left: i16, right: i16) {
		const MAX_BUF: usize = 48_000 * 2;
		if self.pcm_stereo.len() >= MAX_BUF {
			let drop_count = MAX_BUF / 4;
			self.pcm_stereo.drain(..drop_count);
		}
		self.pcm_stereo.push(left);
		self.pcm_stereo.push(right);
	}

	/// Mixes `num_frames` stereo 48 kHz frames across all 48 active ADPCM voices, appending to
	/// `self.pcm_stereo` and returning the newly mixed interleaved stereo frame slice.
	#[allow(clippy::cast_possible_truncation)]
	pub fn mix_frames(&mut self, num_frames: usize) -> Vec<i16> {
		let mut out = Vec::with_capacity(num_frames * 2);
		let mut active_any = false;
		for v in &self.voices {
			if v.adsr_phase != AdsrPhase::Off {
				active_any = true;
				break;
			}
		}
		if !active_any {
			self.voices_active = 0;
			self.samples_mixed = self.samples_mixed.saturating_add(num_frames as u64);
			out.resize(num_frames * 2, 0);
			return out;
		}

		let irqa = [self.irq_address(0), self.irq_address(1)];
		for _ in 0..num_frames {
			let mut acc_l = 0i64;
			let mut acc_r = 0i64;
			let mut touched = [false; 2];
			for (index, voice) in self.voices.iter_mut().enumerate() {
				if voice.adsr_phase == AdsrPhase::Off {
					continue;
				}
				if !voice.block_loaded {
					load_voice_block(&self.ram, voice);
				}
				let sample_idx = ((voice.phase_fp >> 12) as usize).min(27);
				let raw_pcm = i64::from(voice.decoded_block[sample_idx]);
				let env_pcm = (raw_pcm * i64::from(voice.adsr_level)) >> 15;
				acc_l += (env_pcm * i64::from(voice.vol_left)) >> 14;
				acc_r += (env_pcm * i64::from(voice.vol_right)) >> 14;

				step_voice_adsr(voice);
				voice.phase_fp = voice.phase_fp.saturating_add(u32::from(voice.pitch.max(1)));
				while (voice.phase_fp >> 12) >= 28 {
					voice.phase_fp -= 28 << 12;
					if voice.block_flags & 0x01 != 0 {
						self.ended |= 1 << index;
					}
					advance_voice_block(voice);
					if voice.adsr_phase == AdsrPhase::Off {
						break;
					}
					for (hit, address) in touched.iter_mut().zip(irqa) {
						*hit |= address.is_some_and(|a| a & !0x0F == voice.current_addr);
					}
					load_voice_block(&self.ram, voice);
				}
			}
			for (core, hit) in (0..).zip(touched) {
				if hit {
					self.raise_irq(core);
				}
			}

			let master_l = ((acc_l * i64::from(self.master_vol_left)) >> 14)
				.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
			let master_r = ((acc_r * i64::from(self.master_vol_right)) >> 14)
				.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
			out.push(master_l);
			out.push(master_r);
			self.push_stereo(master_l, master_r);
		}
		self.samples_mixed = self.samples_mixed.saturating_add(num_frames as u64);
		self.recount_active();
		out
	}

	fn recount_active(&mut self) {
		self.voices_active = u32::try_from(
			self.voices
				.iter()
				.filter(|v| v.adsr_phase != AdsrPhase::Off)
				.count(),
		)
		.unwrap_or(0);
	}
}

#[expect(clippy::cast_possible_truncation, reason = "one register of the pair")]
const fn low_half(bits: u64) -> u16 {
	bits as u16
}

const fn direct_volume(value: u16) -> i16 {
	if value & 0x8000 != 0 {
		return 0x3FFF;
	}
	(value << 1).cast_signed()
}

fn load_voice_block(ram: &[u8], voice: &mut Spu2Voice) {
	let off = (voice.current_addr as usize) & (SPU2_RAM_SIZE - 16);
	let mut block = [0u8; 16];
	if off + 16 <= ram.len() {
		block.copy_from_slice(&ram[off..off + 16]);
	}
	let (samples, flags) = decode_adpcm_block(&block, &mut voice.old1, &mut voice.old2);
	voice.decoded_block = samples;
	voice.block_flags = flags;
	voice.block_loaded = true;
	if (flags & 0x04) != 0 {
		// Loop start marker
		voice.loop_addr = voice.current_addr;
	}
}

fn advance_voice_block(voice: &mut Spu2Voice) {
	let loop_end = (voice.block_flags & 0x01) != 0;
	let loop_repeat = (voice.block_flags & 0x02) != 0;
	if loop_end {
		if loop_repeat {
			voice.current_addr = voice.loop_addr & !0x0F;
		} else {
			voice.adsr_phase = AdsrPhase::Off;
			voice.adsr_level = 0;
		}
	} else {
		voice.current_addr = voice.current_addr.wrapping_add(16) & 0x001F_FFFF;
	}
}

fn step_voice_adsr(voice: &mut Spu2Voice) {
	match voice.adsr_phase {
		AdsrPhase::Off | AdsrPhase::Sustain => {}
		AdsrPhase::Attack => {
			voice.adsr_level = (voice.adsr_level + voice.attack_step).min(0x7FFF);
			if voice.adsr_level >= 0x7FFF {
				voice.adsr_phase = AdsrPhase::Sustain;
			}
		}
		AdsrPhase::Decay => {
			voice.adsr_level = (voice.adsr_level - 0x0100).max(0x4000);
			if voice.adsr_level <= 0x4000 {
				voice.adsr_phase = AdsrPhase::Sustain;
			}
		}
		AdsrPhase::Release => {
			voice.adsr_level = (voice.adsr_level - voice.release_step).max(0);
			if voice.adsr_level == 0 {
				voice.adsr_phase = AdsrPhase::Off;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn adpcm_block_decodes_28_samples_with_predictor_filter() {
		// Shift = 4, Filter = 1 (f0=60/64, f1=0), flags = 0, positive nibble impulse
		let mut block = [0u8; 16];
		block[0] = (1 << 4) | 4;
		block[1] = 0;
		block[2] = 0x24; // nib0 = +4 -> +1024, nib1 = +2 -> +512 + predicted
		let mut old1 = 0;
		let mut old2 = 0;
		let (samples, flags) = decode_adpcm_block(&block, &mut old1, &mut old2);
		assert_eq!(flags, 0);
		assert_eq!(samples[0], 1024);
		assert!(
			samples[1] > 1024,
			"predictor filter 1 should accumulate positive history"
		);
		assert_ne!(old1, 0);
	}

	#[test]
	fn a_driver_uploads_a_sample_and_plays_it_through_the_registers() {
		let mut spu = Spu2State::new();
		// Core 1 transfers to word address 0x1_2000 and arms an interrupt on it.
		spu.write_register(0x400 + REG_IRQA_HIGH, 1);
		spu.write_register(0x400 + REG_IRQA_LOW, 0x2000);
		spu.write_register(0x400 + REG_ATTR, ATTR_IRQ_ENABLE);
		spu.write_register(0x400 + REG_TSA_HIGH, 1);
		spu.write_register(0x400 + REG_TSA_LOW, 0x2000);
		let mut block = [0x35u8; 16];
		block[0] = 0x02;
		block[1] = 0x01; // end without repeat
		spu.dma_write(1, &block);
		assert!(spu.take_irq(), "the transfer passed the interrupt address");
		assert_eq!(spu.read_register(REG_IRQ_INFO), 8);
		assert_eq!(&spu.ram[0x2_4000..0x2_4010], &block);

		// Voice 1 of core 1 plays it.
		let voice = 0x400 + REG_VOICE_ADDRESSES + 12;
		spu.write_register(voice, 1);
		spu.write_register(voice + 2, 0x2000);
		spu.write_register(0x400 + 16 + 4, 0x1000);
		spu.write_register(0x400 + REG_KON_LOW, 2);
		assert_eq!(spu.voices[25].start_addr, 0x2_4000);
		let _ = spu.mix_frames(8);
		assert_ne!(spu.read_register(0x400 + 16 + 10), 0, "envelope rises");
		assert_eq!(spu.read_register(0x400 + REG_ENDX_LOW), 0);
		let _ = spu.mix_frames(40);
		assert_eq!(
			spu.read_register(0x400 + REG_ENDX_LOW),
			2,
			"reached its end"
		);
		assert_eq!(spu.read_register(0x400 + 16 + 10), 0);

		let mut back = [0; 16];
		spu.write_register(0x400 + REG_TSA_LOW, 0x2000);
		spu.dma_read(1, &mut back);
		assert_eq!(back, block);
		assert_eq!(spu.read_register(0x400 + REG_STATX), STATX_READY);
	}

	#[test]
	fn auto_dma_data_does_not_land_in_sound_memory() {
		let mut spu = Spu2State::new();
		spu.write_register(REG_ADMAS, 1);
		assert!(spu.auto_dma(0) && !spu.auto_dma(1));
		spu.dma_write(0, &[0xAB; 32]);
		assert_eq!(spu.ram[0], 0);
		spu.write_register(0xFFFF_FFFE, 1);
		assert_eq!(spu.read_register(0xFFFF_FFFE), 0);
	}

	#[test]
	fn spu2_mixes_keyed_voice_and_decays_on_key_off() {
		let mut spu = Spu2State::new();
		// Write a looping non-silent ADPCM block at 0x1000
		let mut block = [0u8; 16];
		block[0] = 0x02; // filter 0, shift 2
		block[1] = 0x07; // loop start + repeat + loop end
		for b in &mut block[2..16] {
			*b = 0x35; // alternating positive nibbles
		}
		spu.write_ram(0x1000, &block);
		spu.voices[0].start_addr = 0x1000;
		spu.voices[0].loop_addr = 0x1000;
		spu.voices[0].pitch = 0x1000;
		spu.key_on(0);
		assert_eq!(spu.voices_active, 1);

		let mixed = spu.mix_frames(64);
		assert_eq!(mixed.len(), 128);
		assert!(
			mixed.iter().any(|&s| s != 0),
			"keyed SPU2 voice must produce non-zero stereo PCM output"
		);

		spu.key_off(0);
		let _ = spu.mix_frames(256);
		assert_eq!(spu.voices[0].adsr_phase, AdsrPhase::Off);
		assert_eq!(spu.voices_active, 0);
	}

	#[test]
	fn statx_mirrors_attr_low_six_bits_per_core() {
		let mut spu = Spu2State::new();
		spu.write_register(REG_ATTR, 0x002A);
		spu.write_register(CORE_STRIDE + REG_ATTR, 0x00D5);
		assert_eq!(spu.read_register(REG_STATX), STATX_READY | 0x002A);
		assert_eq!(
			spu.read_register(CORE_STRIDE + REG_STATX),
			STATX_READY | 0x0015
		);
		spu.write_register(REG_ATTR, 0xC000);
		assert_eq!(spu.read_register(REG_STATX), STATX_READY);
	}
}
