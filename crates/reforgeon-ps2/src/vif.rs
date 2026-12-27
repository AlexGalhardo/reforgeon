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
	Unpack(UnpackState),
}

/// Progress of one `UNPACK`: elements are packed back to back in the stream, so bytes are buffered
/// until the next element is complete and only the transfer as a whole is word aligned.
#[derive(Debug, Clone, Copy)]
struct UnpackState {
	vn: u8,
	vl: u8,
	usn: bool,
	masked: bool,
	addr: u16,
	writes_left: usize,
	words_left: usize,
	/// Position inside the current `CL` / `WL` write cycle.
	cycle: usize,
	buf: [u8; 24],
	fill: usize,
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
	/// A VIFcode with its `i` bit set ran and the interrupt is not raised yet.
	pub irq: bool,
	/// `VIFn_CODE`: the last `VIFcode`, held while its interrupt is pending as the stall that
	/// follows the `i` bit would hold it.
	pub code: u32,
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
			irq: false,
			code: 0,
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
					gs.write_gif_path2(qw);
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
			VifTransfer::Unpack(mut unpack) => {
				unpack.buf[unpack.fill..unpack.fill + 4].copy_from_slice(&word.to_le_bytes());
				unpack.fill += 4;
				unpack.words_left = unpack.words_left.saturating_sub(1);
				self.pump_unpack(unpack, vu1);
			}
		}
	}

	/// Performs every `UNPACK` write whose data has arrived.
	fn pump_unpack(&mut self, mut unpack: UnpackState, vu1: &mut Vu1State) {
		let (cl, wl) = self.write_cycle();
		let size = element_bytes(unpack.vn, unpack.vl);
		while unpack.writes_left > 0 {
			// Filling writes (`WL > CL`) take no data once `CL` elements of the cycle are read.
			let needs_data = wl <= cl || unpack.cycle < cl;
			if needs_data && unpack.fill < size {
				break;
			}
			let lanes = needs_data.then(|| {
				let lanes = decode_element(unpack.vn, unpack.vl, unpack.usn, &unpack.buf);
				unpack.buf.copy_within(size..unpack.fill, 0);
				unpack.fill -= size;
				lanes
			});
			let value = self.compose_write(&unpack, lanes, vu1.read_data_qw(unpack.addr));
			vu1.write_data_qw(unpack.addr, value);
			unpack.writes_left -= 1;
			unpack.cycle += 1;
			unpack.addr = unpack.addr.wrapping_add(1) & 0x03FF;
			if unpack.cycle >= wl {
				unpack.cycle = 0;
				if wl < cl {
					#[allow(clippy::cast_possible_truncation, reason = "CL and WL are 8-bit")]
					let skip = (cl - wl) as u16;
					unpack.addr = unpack.addr.wrapping_add(skip) & 0x03FF;
				}
			}
		}
		self.transfer = if unpack.words_left == 0 {
			VifTransfer::Idle
		} else {
			VifTransfer::Unpack(unpack)
		};
	}

	/// `(CL, WL)` with the hardware reading of zero as 256.
	fn write_cycle(&self) -> (usize, usize) {
		let wide = |v: u8| if v == 0 { 256 } else { usize::from(v) };
		(wide(self.cycle_cl), wide(self.cycle_wl))
	}

	/// Merges one unpacked element with the `STMASK`, `STROW`, `STCOL` and `STMOD` settings.
	#[allow(clippy::cast_possible_truncation)]
	fn compose_write(
		&mut self,
		unpack: &UnpackState,
		lanes: Option<[u32; 4]>,
		previous: u128,
	) -> u128 {
		let cycle = unpack.cycle.min(3);
		let mut out = 0u128;
		for lane in 0..4usize {
			let select = if unpack.masked {
				(self.mask >> (8 * cycle + 2 * lane)) & 3
			} else {
				0
			};
			let value = match select {
				1 => self.row[lane],
				2 => self.col[cycle],
				3 => (previous >> (lane * 32)) as u32,
				_ => {
					let data = lanes.map_or(0, |l| l[lane]);
					match self.mode {
						1 => data.wrapping_add(self.row[lane]),
						2 => {
							self.row[lane] = data.wrapping_add(self.row[lane]);
							self.row[lane]
						}
						_ => data,
					}
				}
			};
			out |= u128::from(value) << (lane * 32);
		}
		out
	}

	#[allow(clippy::cast_possible_truncation)]
	fn decode_vifcode(&mut self, word: u32, vu1: &mut Vu1State, gs: &mut GsState) {
		let cmd = ((word >> 24) & 0x7F) as u8;
		let num = ((word >> 16) & 0xFF) as usize;
		let imm = (word & 0xFFFF) as u16;
		// Transfers are instantaneous here, so the stall that follows an `i` bit is not modelled.
		if !self.irq {
			self.code = word;
		}
		self.irq |= word & 0x8000_0000 != 0;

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
				vu1.xtop = self.tops;
				vu1.itop = self.itop;
				self.tops = if self.tops == self.base {
					self.base.wrapping_add(self.offset) & 0x03FF
				} else {
					self.base
				};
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
				let (cl, wl) = self.write_cycle();
				let elements = if wl <= cl {
					count
				} else {
					cl * (count / wl) + (count % wl).min(cl)
				};
				let unpack = UnpackState {
					vn,
					vl,
					usn,
					masked: cmd & 0x10 != 0,
					addr: base_addr,
					writes_left: count,
					words_left: (elements * element_bytes(vn, vl)).div_ceil(4),
					cycle: 0,
					buf: [0; 24],
					fill: 0,
				};
				self.pump_unpack(unpack, vu1);
			}
			_ => {}
		}
	}
}

/// Size in bytes of one `UNPACK` element in the VIF stream.
const fn element_bytes(vn: u8, vl: u8) -> usize {
	let comps = (vn as usize) + 1;
	match vl {
		0 => comps * 4,
		1 => comps * 2,
		2 => comps,
		_ => 2, // V4-5 packs RGBA5551 into one halfword
	}
}

/// Expands one stream element to the four 32-bit lanes written to VU DataMem.
fn decode_element(vn: u8, vl: u8, usn: bool, bytes: &[u8; 24]) -> [u32; 4] {
	if vl == 3 {
		let p = u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
		return [
			(p & 0x1F) << 3,
			((p >> 5) & 0x1F) << 3,
			((p >> 10) & 0x1F) << 3,
			(p >> 15) << 7,
		];
	}
	let comps = usize::from(vn) + 1;
	let mut lanes = [0u32; 4];
	for (i, slot) in lanes.iter_mut().enumerate().take(comps) {
		*slot = match vl {
			0 => u32::from_le_bytes([
				bytes[i * 4],
				bytes[i * 4 + 1],
				bytes[i * 4 + 2],
				bytes[i * 4 + 3],
			]),
			1 => {
				let raw = u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
				if usn {
					u32::from(raw)
				} else {
					i32::from(raw.cast_signed()).cast_unsigned()
				}
			}
			_ => {
				if usn {
					u32::from(bytes[i])
				} else {
					i32::from(bytes[i].cast_signed()).cast_unsigned()
				}
			}
		};
	}
	match vn {
		0 => [lanes[0]; 4],
		1 => [lanes[0], lanes[1], lanes[0], lanes[1]],
		_ => lanes,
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
		let lower_xgkick = (0x40u32 << 25) | (0x1Bu32 << 6) | 0x3Cu32;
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

	#[test]
	fn unpack_packs_narrow_elements_back_to_back_and_stays_in_sync() {
		let mut vif = Vif1State::new();
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(16, 16);

		// STCYCL CL=1 WL=1, UNPACK V3-16 num=2 addr=0: 12 bytes of data, 3 words.
		vif.write_word(0x0100_0101, &mut vu, &mut gs);
		vif.write_word(0x6902_0000, &mut vu, &mut gs);
		for word in [0x0002_0001, 0x0004_0003, 0x0006_0005] {
			vif.write_word(word, &mut vu, &mut gs);
		}
		// The very next word is a VIFcode again.
		vif.write_word(0x0700_1234, &mut vu, &mut gs);

		assert_eq!(vif.mark, 0x1234);
		assert_eq!(vu.data_mem[0], 1 | (2 << 32) | (3 << 64));
		assert_eq!(vu.data_mem[1], 4 | (5 << 32) | (6 << 64));
	}
}
