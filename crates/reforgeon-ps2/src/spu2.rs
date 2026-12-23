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

		for _ in 0..num_frames {
			let mut acc_l = 0i64;
			let mut acc_r = 0i64;
			for voice in &mut self.voices {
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
					advance_voice_block(voice);
					if voice.adsr_phase == AdsrPhase::Off {
						break;
					}
					load_voice_block(&self.ram, voice);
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
}
