//! Clean-room PlayStation 2 Vector Interface 1 (`VIF1`) packet unpacker & `VU1` / `GS` feeder.
//!
//! Implemented strictly from public PlayStation 2 EE User's Manual specifications in safe Rust
//! (`#![forbid(unsafe_code)]`):
//! - `STCYCL`, `OFFSET`, `BASE`, `ITOP`, `STMOD`, `MARK`, `STMASK`, `STROW`, `STCOL`
//! - `MPG` (uploads VU1 microprograms into 16 KiB MicroMem)
//! - `MSCAL` / `MSCALF` / `MSCNT` (invokes `Vu1State::run_microprogram` -> `XGKICK` -> `GsState`)
//! - `DIRECT` / `DIRECTHL` (streams embedded GIF packets straight into `GsState`)
//! - `UNPACK` (`S-32/16/8`, `V2-32/16/8`, `V3-32/16/8`, `V4-32/16/8/5` into 16 KiB VU1 DataMem).

use crate::gs::GsState;
use crate::vu::Vu1State;

/// Active multi-word VIF1 payload transfer.
#[derive(Debug, Clone, Copy)]
enum VifTransfer {
	Idle,
	StMask,
	StRow {
		idx: usize,
	},
	StCol {
		idx: usize,
	},
	Mpg {
		addr: u16,
		rem_words: usize,
		lo_word: Option<u32>,
	},
	Direct {
		rem_words: usize,
		buf: [u32; 4],
		fill: usize,
	},
	Unpack {
		vn: u8,
		vl: u8,
		usn: bool,
		addr: u16,
		rem_elems: usize,
		word_buf: [u32; 4],
		word_fill: usize,
		cycle_idx: u8,
	},
}

/// Clean-room PlayStation 2 `VIF1` state.
#[derive(Debug, Clone)]
pub struct Vif1State {
	pub cycle_cl: u8,
	pub cycle_wl: u8,
	pub offset: u16,
	pub base: u16,
	pub itop: u16,
	pub tops: u16,
	pub mode: u8,
	pub mark: u16,
	pub mask: u32,
	pub row: [u32; 4],
	pub col: [u32; 4],
	transfer: VifTransfer,
	pub direct_qwords: u64,
	pub unpack_ops: u64,
	pub mscal_ops: u64,
}

impl Default for Vif1State {
	fn default() -> Self {
		Self::new()
	}
}

impl Vif1State {
	#[must_use]
	pub fn new() -> Self {
		Self {
			cycle_cl: 1,
			cycle_wl: 1,
			offset: 0,
			base: 0,
			itop: 0,
			tops: 0,
			mode: 0,
			mark: 0,
			mask: 0,
			row: [0; 4],
			col: [0; 4],
			transfer: VifTransfer::Idle,
			direct_qwords: 0,
			unpack_ops: 0,
			mscal_ops: 0,
		}
	}

	/// Feeds one 128-bit quadword (4 × 32-bit VIFcode words) into VIF1.
	#[allow(clippy::cast_possible_truncation)]
	pub fn write_qword(&mut self, qw: u128, vu1: &mut Vu1State, gs: &mut GsState) {
		for lane in 0..4u32 {
			let word = (qw >> (lane * 32)) as u32;
			self.write_word(word, vu1, gs);
		}
	}

	/// Feeds one 32-bit word into the VIF1 FIFO.
	#[allow(clippy::too_many_lines, clippy::cast_possible_truncation)]
	pub fn write_word(&mut self, word: u32, vu1: &mut Vu1State, gs: &mut GsState) {
		match self.transfer {
			VifTransfer::Idle => self.decode_vifcode(word, vu1, gs),
			VifTransfer::StMask => {
				self.mask = word;
				self.transfer = VifTransfer::Idle;
			}
			VifTransfer::StRow { mut idx } => {
				self.row[idx] = word;
				idx += 1;
				self.transfer = if idx >= 4 {
					VifTransfer::Idle
				} else {
					VifTransfer::StRow { idx }
				};
			}
			VifTransfer::StCol { mut idx } => {
				self.col[idx] = word;
				idx += 1;
				self.transfer = if idx >= 4 {
					VifTransfer::Idle
				} else {
					VifTransfer::StCol { idx }
				};
			}
			VifTransfer::Mpg {
				mut addr,
				mut rem_words,
				lo_word,
			} => {
				let next_lo = if let Some(lo) = lo_word {
					let instr = u64::from(lo) | (u64::from(word) << 32);
					vu1.micro_mem[(addr as usize) & 0x07FF] = instr;
					addr = addr.wrapping_add(1) & 0x07FF;
					None
				} else {
					Some(word)
				};
				rem_words = rem_words.saturating_sub(1);
				self.transfer = if rem_words == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Mpg {
						addr,
						rem_words,
						lo_word: next_lo,
					}
				};
			}
			VifTransfer::Direct {
				mut rem_words,
				mut buf,
				mut fill,
			} => {
				buf[fill] = word;
				fill += 1;
				if fill == 4 {
					let qw = u128::from(buf[0])
						| (u128::from(buf[1]) << 32)
						| (u128::from(buf[2]) << 64)
						| (u128::from(buf[3]) << 96);
					gs.write_gif_qword(qw);
					self.direct_qwords = self.direct_qwords.saturating_add(1);
					fill = 0;
				}
				rem_words = rem_words.saturating_sub(1);
				self.transfer = if rem_words == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Direct {
						rem_words,
						buf,
						fill,
					}
				};
			}
			VifTransfer::Unpack {
				vn,
				vl,
				usn,
				mut addr,
				mut rem_elems,
				mut word_buf,
				mut word_fill,
				mut cycle_idx,
			} => {
				let needed_words = unpack_words_per_elem(vn, vl);
				word_buf[word_fill] = word;
				word_fill += 1;
				if word_fill >= needed_words {
					let qw = self.decode_unpack_elem(vn, vl, usn, &word_buf);
					vu1.write_data_qw(addr, qw);
					addr = self.advance_unpack_addr(addr, &mut cycle_idx);
					rem_elems = rem_elems.saturating_sub(1);
					word_fill = 0;
				}
				self.transfer = if rem_elems == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Unpack {
						vn,
						vl,
						usn,
						addr,
						rem_elems,
						word_buf,
						word_fill,
						cycle_idx,
					}
				};
			}
		}
	}

	#[allow(clippy::cast_possible_truncation)]
	fn decode_vifcode(&mut self, word: u32, vu1: &mut Vu1State, gs: &mut GsState) {
		let cmd = ((word >> 24) & 0x7F) as u8;
		let num = ((word >> 16) & 0xFF) as usize;
		let imm = (word & 0xFFFF) as u16;

		match cmd {
			0x01 => {
				// STCYCL
				self.cycle_cl = (imm & 0xFF) as u8;
				self.cycle_wl = ((imm >> 8) & 0xFF) as u8;
			}
			0x02 => self.offset = imm & 0x03FF,
			0x03 => {
				self.base = imm & 0x03FF;
				self.tops = self.base;
			}
			0x04 => {
				self.itop = imm & 0x03FF;
				vu1.itop = self.itop;
			}
			0x05 => self.mode = (imm & 0x03) as u8,
			0x07 => self.mark = imm,
			0x14 | 0x15 => {
				// MSCAL / MSCALF
				self.mscal_ops = self.mscal_ops.saturating_add(1);
				vu1.xtop = self.tops;
				vu1.itop = self.itop;
				self.tops = if self.tops == self.base {
					self.base.wrapping_add(self.offset) & 0x03FF
				} else {
					self.base
				};
				vu1.run_microprogram(imm & 0x07FF, gs, 16_384);
			}
			0x17 => {
				// MSCNT
				self.mscal_ops = self.mscal_ops.saturating_add(1);
				let resume = vu1.pc;
				vu1.run_microprogram(resume, gs, 16_384);
			}
			0x20 => self.transfer = VifTransfer::StMask,
			0x30 => self.transfer = VifTransfer::StRow { idx: 0 },
			0x31 => self.transfer = VifTransfer::StCol { idx: 0 },
			0x4A => {
				// MPG: load `num` (256 if 0) 64-bit instructions (2 × 32-bit words each)
				let count = if num == 0 { 256 } else { num };
				self.transfer = VifTransfer::Mpg {
					addr: imm & 0x07FF,
					rem_words: count * 2,
					lo_word: None,
				};
			}
			0x50 | 0x51 => {
				// DIRECT / DIRECTHL: transfer `imm` (65536 if 0) quadwords straight to GIF!
				let qwc = if imm == 0 { 65_536 } else { usize::from(imm) };
				self.transfer = VifTransfer::Direct {
					rem_words: qwc * 4,
					buf: [0; 4],
					fill: 0,
				};
			}
			0x60..=0x7F => {
				// UNPACK
				self.unpack_ops = self.unpack_ops.saturating_add(1);
				let vn = (cmd >> 2) & 0x03;
				let vl = cmd & 0x03;
				let usn = ((imm >> 14) & 1) != 0;
				let flg = ((imm >> 15) & 1) != 0;
				let base_addr = if flg {
					self.tops.wrapping_add(imm & 0x03FF) & 0x03FF
				} else {
					imm & 0x03FF
				};
				let count = if num == 0 { 256 } else { num };
				self.transfer = VifTransfer::Unpack {
					vn,
					vl,
					usn,
					addr: base_addr,
					rem_elems: count,
					word_buf: [0; 4],
					word_fill: 0,
					cycle_idx: 0,
				};
			}
			_ => {}
		}
	}

	fn advance_unpack_addr(&self, addr: u16, cycle_idx: &mut u8) -> u16 {
		let wl = self.cycle_wl.max(1);
		let cl = self.cycle_cl.max(1);
		*cycle_idx = cycle_idx.saturating_add(1);
		if *cycle_idx >= wl {
			*cycle_idx = 0;
			let skip = u16::from(cl.saturating_sub(wl));
			addr.wrapping_add(1 + skip) & 0x03FF
		} else {
			addr.wrapping_add(1) & 0x03FF
		}
	}

	#[allow(clippy::cast_possible_truncation)]
	fn decode_unpack_elem(&self, vn: u8, vl: u8, usn: bool, words: &[u32; 4]) -> u128 {
		let comps = usize::from(vn) + 1;
		let mut lanes = [0u32; 4];
		match vl {
			0 => {
				// 32-bit per component
				lanes[..comps].copy_from_slice(&words[..comps]);
			}
			1 => {
				// 16-bit per component
				for (i, slot) in lanes.iter_mut().enumerate().take(comps) {
					let raw = ((words[i / 2] >> ((i % 2) * 16)) & 0xFFFF) as u16;
					*slot = if usn {
						u32::from(raw)
					} else {
						i32::from(raw.cast_signed()).cast_unsigned()
					};
				}
			}
			2 => {
				// 8-bit per component
				for (i, slot) in lanes.iter_mut().enumerate().take(comps) {
					let raw = ((words[0] >> (i * 8)) & 0xFF) as u8;
					*slot = if usn {
						u32::from(raw)
					} else {
						i32::from(raw.cast_signed()).cast_unsigned()
					};
				}
			}
			_ => {
				// V4-5 (RGBA5551 packed in low 16 bits)
				let p = (words[0] & 0xFFFF) as u16;
				lanes[0] = u32::from((p & 0x1F) << 3);
				lanes[1] = u32::from(((p >> 5) & 0x1F) << 3);
				lanes[2] = u32::from(((p >> 10) & 0x1F) << 3);
				lanes[3] = if (p & 0x8000) != 0 { 0x80 } else { 0 };
			}
		}

		// S-* duplicates lane 0 across all 4 lanes per PS2 VIF spec
		if vn == 0 {
			lanes = [lanes[0]; 4];
		}
		if self.mode == 1 {
			for i in 0..4 {
				lanes[i] = lanes[i].wrapping_add(self.row[i]);
			}
		}
		u128::from(lanes[0])
			| (u128::from(lanes[1]) << 32)
			| (u128::from(lanes[2]) << 64)
			| (u128::from(lanes[3]) << 96)
	}
}

const fn unpack_words_per_elem(vn: u8, vl: u8) -> usize {
	let comps = (vn as usize) + 1;
	match vl {
		0 => comps,             // 32-bit
		1 => comps.div_ceil(2), // 16-bit
		_ => 1,                 // 8-bit or V4-5
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vif1_direct_forwards_gif_sprite_straight_to_gs() {
		let mut vif = Vif1State::new();
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(64, 64);

		// VIFcode: DIRECT(5 quadwords) = 0x5000_0005
		vif.write_word(0x5000_0005, &mut vu, &mut gs);
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let prim = 6u128;
		let color = 0x8000_00FFu128 | (0x01u128 << 64);
		let v0 = ((4u128 << 4) | ((4u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((16u128 << 4) | ((16u128 << 4) << 16)) | (0x05u128 << 64);
		for qw in [gif_tag, prim, color, v0, v1] {
			vif.write_qword(qw, &mut vu, &mut gs);
		}
		assert_eq!(vif.direct_qwords, 5);
		assert_eq!(gs.primitives_drawn, 1);
	}

	#[test]
	fn vif1_mpg_unpack_mscal_runs_vu1_xgkick_to_gs() {
		let mut vif = Vif1State::new();
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(64, 64);

		// 1. UNPACK V4-32 (cmd=0x6C, num=5, addr=0)
		vif.write_word(0x6C05_0000, &mut vu, &mut gs);
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let prim = 6u128;
		let color = 0x8000_FF00u128 | (0x01u128 << 64);
		let v0 = ((1u128 << 4) | ((1u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((10u128 << 4) | ((10u128 << 4) << 16)) | (0x05u128 << 64);
		for qw in [gif_tag, prim, color, v0, v1] {
			vif.write_qword(qw, &mut vu, &mut gs);
		}

		// 2. MPG (cmd=0x4A, num=2, addr=0): upload XGKICK + delay NOP
		vif.write_word(0x4A02_0000, &mut vu, &mut gs);
		let lower_xgkick = (0x40u32 << 25) | (0x1Au32 << 6) | 0x3Cu32;
		vif.write_word(lower_xgkick, &mut vu, &mut gs);
		vif.write_word(0x4000_02FF, &mut vu, &mut gs);
		vif.write_word(0x8000_033C, &mut vu, &mut gs);
		vif.write_word(0x0000_02FF, &mut vu, &mut gs);

		// 3. MSCAL(0) = 0x1400_0000
		vif.write_word(0x1400_0000, &mut vu, &mut gs);

		assert_eq!(vif.unpack_ops, 1);
		assert_eq!(vif.mscal_ops, 1);
		assert_eq!(vu.xgkick_count, 1);
		assert_eq!(gs.primitives_drawn, 1);
	}
}
