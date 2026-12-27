//! Clean-room PlayStation 2 Vector Unit (`VU0` / `VU1`) execution engine.
//!
//! Implemented from the PlayStation 2 VU User's Manual encodings in safe Rust
//! (`#![forbid(unsafe_code)]`). The same state runs `VU1` micro-mode programs started by the VIF
//! and the EE's `COP2` macro-mode instructions on `VU0`:
//! - 16 KiB MicroMem (`2048 × 64-bit` dual-issue Upper + Lower instruction words)
//! - 16 KiB DataMem (`1024 × 128-bit` quadwords)
//! - `VF00..VF31`, `VI00..VI15`, `ACC`, `Q`, `P`, `I`, `R`, MAC / status / clipping flags
//! - `XGKICK` streaming straight into the `GS`

use crate::gaps::{Gap, Gaps};
use crate::gs::GsState;

/// Number of 64-bit instruction slots in 16 KiB VU MicroMem.
pub const VU1_MICRO_WORDS: usize = 2048;
/// Number of 128-bit quadwords in 16 KiB VU DataMem.
pub const VU1_DATA_QWORDS: usize = 1024;

/// Cycles until a `DIV` / `SQRT` result reaches `Q`.
const DIV_LATENCY: u8 = 7;
/// Cycles until an `RSQRT` result reaches `Q`.
const RSQRT_LATENCY: u8 = 13;

/// Clean-room PlayStation 2 vector co-processor state.
#[derive(Debug, Clone)]
pub struct Vu1State {
	pub micro_mem: Vec<u64>,
	pub data_mem: Vec<u128>,
	pub vf: [[f32; 4]; 32],
	pub vi: [u16; 16],
	pub acc: [f32; 4],
	pub q: f32,
	pub p: f32,
	pub i_reg: f32,
	/// 23-bit pseudo-random register used by `RINIT` / `RNEXT` / `RGET` / `RXOR`.
	pub r_reg: u32,
	pub pc: u16,
	pub xtop: u16,
	pub itop: u16,
	pub clip_flags: u32,
	pub mac_flags: u16,
	pub status_flags: u16,
	pub instructions_executed: u64,
	pub xgkick_count: u64,
	/// Micro subroutine address for `VCALLMSR`, written with `CTC2`.
	pub cmsar: u16,
	/// What the microprograms used that is not implemented.
	pub gaps: Gaps,
	/// `Q` value still travelling down the divide pipeline, with the cycles left.
	q_pending: Option<(f32, u8)>,
}

impl Default for Vu1State {
	fn default() -> Self {
		Self::new()
	}
}

impl Vu1State {
	#[must_use]
	pub fn new() -> Self {
		let mut vf = [[0.0f32; 4]; 32];
		vf[0] = [0.0, 0.0, 0.0, 1.0]; // VF00 is hardwired to (0, 0, 0, 1)
		Self {
			micro_mem: vec![0u64; VU1_MICRO_WORDS],
			data_mem: vec![0u128; VU1_DATA_QWORDS],
			vf,
			vi: [0; 16],
			acc: [0.0; 4],
			q: 1.0,
			p: 1.0,
			i_reg: 0.0,
			r_reg: 0,
			pc: 0,
			xtop: 0,
			itop: 0,
			clip_flags: 0,
			mac_flags: 0,
			status_flags: 0,
			instructions_executed: 0,
			xgkick_count: 0,
			cmsar: 0,
			gaps: Gaps::default(),
			q_pending: None,
		}
	}

	/// Reads a 128-bit quadword from VU DataMem (wrapping at 1024 quadwords).
	#[must_use]
	pub fn read_data_qw(&self, qaddr: u16) -> u128 {
		self.data_mem[(qaddr as usize) & (VU1_DATA_QWORDS - 1)]
	}

	/// Writes a 128-bit quadword into VU DataMem (wrapping at 1024 quadwords).
	pub fn write_data_qw(&mut self, qaddr: u16, qw: u128) {
		self.data_mem[(qaddr as usize) & (VU1_DATA_QWORDS - 1)] = qw;
	}

	/// Executes a VU microprogram starting at `start_qaddr` (in 8-byte instruction units) until
	/// an `E`-bit end-of-program instruction finishes its delay slot or `max_cycles` elapses.
	/// Branches take effect after one delay slot, and `pc` is left at the resume address.
	#[allow(clippy::cast_possible_truncation)]
	pub fn run_microprogram(&mut self, start_qaddr: u16, gs: &mut GsState, max_cycles: usize) {
		self.pc = start_qaddr & 0x07FF;
		let mut ending = false;
		let mut branch_pending: Option<u16> = None;
		for _ in 0..max_cycles {
			let word = self.micro_mem[(self.pc as usize) & (VU1_MICRO_WORDS - 1)];
			let lower = word as u32;
			let upper = (word >> 32) as u32;
			let has_i = (upper & 0x8000_0000) != 0;
			let has_e = (upper & 0x4000_0000) != 0;

			let next_pc = self.pc.wrapping_add(1) & 0x07FF;
			self.instructions_executed = self.instructions_executed.saturating_add(1);
			self.advance_q_pipeline();

			let branch_target = if has_i {
				// The lower word is a float immediate for `I`, not an instruction.
				self.i_reg = f32::from_bits(lower);
				self.exec_upper(upper);
				None
			} else {
				self.exec_pair(upper, lower, next_pc, gs)
			};
			// Re-enforce hardwired registers VF00 and VI00
			self.vf[0] = [0.0, 0.0, 0.0, 1.0];
			self.vi[0] = 0;

			self.pc = branch_pending.take().unwrap_or(next_pc);
			branch_pending = branch_target;
			if ending {
				break;
			}
			ending = has_e;
		}
		self.flush_q();
	}

	/// Executes one `COP2` macro-mode instruction (`CO` bit set) against this unit.
	pub fn execute_macro(&mut self, word: u32, gs: &mut GsState) {
		let funct = word & 0x3F;
		match funct {
			0x00..=0x2F => self.exec_upper(word),
			0x30..=0x32 | 0x34 | 0x35 => {
				let _ = self.exec_lower_special(word, gs);
			}
			0x38 | 0x39 => {
				#[allow(clippy::cast_possible_truncation, reason = "11-bit micro address")]
				let start = if funct == 0x38 {
					((word >> 6) & 0x7FFF) as u16
				} else {
					self.cmsar
				};
				self.run_microprogram(start, gs, 16_384);
			}
			0x3C..=0x3F => {
				if special2_index(word) < 0x30 {
					self.exec_upper(word);
				} else {
					let _ = self.exec_lower_special(word, gs);
				}
			}
			_ => self.gaps.record(Gap::VuUpper, funct),
		}
		// Macro mode interlocks on `Q`, so a divide is visible to the very next instruction.
		self.flush_q();
		self.vf[0] = [0.0, 0.0, 0.0, 1.0];
		self.vi[0] = 0;
	}

	/// Upper and lower halves of one pair execute in parallel: the lower half must observe the
	/// register value from before this pair's upper write.
	fn exec_pair(&mut self, upper: u32, lower: u32, next_pc: u16, gs: &mut GsState) -> Option<u16> {
		let Some(dst) = upper_vf_destination(upper) else {
			self.exec_upper(upper);
			return self.exec_lower(lower, next_pc, gs);
		};
		let before = self.vf[dst];
		self.exec_upper(upper);
		let after = self.vf[dst];
		self.vf[dst] = before;
		let branch = self.exec_lower(lower, next_pc, gs);
		// The upper result wins when both halves target the same register.
		apply_mask(&mut self.vf[dst], after, dest_mask(upper));
		branch
	}

	fn advance_q_pipeline(&mut self) {
		if let Some((value, left)) = self.q_pending {
			if left <= 1 {
				self.q = value;
				self.q_pending = None;
			} else {
				self.q_pending = Some((value, left - 1));
			}
		}
	}

	fn flush_q(&mut self) {
		if let Some((value, _)) = self.q_pending.take() {
			self.q = value;
		}
	}

	#[allow(clippy::too_many_lines)]
	fn exec_upper(&mut self, upper: u32) {
		let dest = dest_mask(upper);
		let ft = ((upper >> 16) & 0x1F) as usize;
		let fs = ((upper >> 11) & 0x1F) as usize;
		let fd = ((upper >> 6) & 0x1F) as usize;
		let funct = (upper & 0x3F) as u8;

		let s = self.vf[fs];
		let t = self.vf[ft];
		let bc = [t[(funct & 3) as usize]; 4];
		let (q, i) = ([self.q; 4], [self.i_reg; 4]);
		let acc = self.acc;

		match funct {
			0x00..=0x03 => self.fmac_vf(fd, dest, add(s, bc)),
			0x04..=0x07 => self.fmac_vf(fd, dest, sub(s, bc)),
			0x08..=0x0B => self.fmac_vf(fd, dest, add(acc, mul(s, bc))),
			0x0C..=0x0F => self.fmac_vf(fd, dest, sub(acc, mul(s, bc))),
			0x10..=0x13 => self.write_vf_masked(fd, dest, max(s, bc)),
			0x14..=0x17 => self.write_vf_masked(fd, dest, min(s, bc)),
			0x18..=0x1B => self.fmac_vf(fd, dest, mul(s, bc)),
			0x1C => self.fmac_vf(fd, dest, mul(s, q)),
			0x1D => self.write_vf_masked(fd, dest, max(s, i)),
			0x1E => self.fmac_vf(fd, dest, mul(s, i)),
			0x1F => self.write_vf_masked(fd, dest, min(s, i)),
			0x20 => self.fmac_vf(fd, dest, add(s, q)),
			0x21 => self.fmac_vf(fd, dest, add(acc, mul(s, q))),
			0x22 => self.fmac_vf(fd, dest, add(s, i)),
			0x23 => self.fmac_vf(fd, dest, add(acc, mul(s, i))),
			0x24 => self.fmac_vf(fd, dest, sub(s, q)),
			0x25 => self.fmac_vf(fd, dest, sub(acc, mul(s, q))),
			0x26 => self.fmac_vf(fd, dest, sub(s, i)),
			0x27 => self.fmac_vf(fd, dest, sub(acc, mul(s, i))),
			0x28 => self.fmac_vf(fd, dest, add(s, t)),
			0x29 => self.fmac_vf(fd, dest, add(acc, mul(s, t))),
			0x2A => self.fmac_vf(fd, dest, mul(s, t)),
			0x2B => self.write_vf_masked(fd, dest, max(s, t)),
			0x2C => self.fmac_vf(fd, dest, sub(s, t)),
			0x2D => self.fmac_vf(fd, dest, sub(acc, mul(s, t))),
			0x2E => {
				// OPMSUB: cross-product second half
				self.fmac_vf(fd, dest, sub(acc, mul(rotate_yzx(s), rotate_zxy(t))));
			}
			0x2F => self.write_vf_masked(fd, dest, min(s, t)),
			0x3C..=0x3F => self.exec_upper_special2(upper, dest, fs, ft),
			_ => self.gaps.record(Gap::VuUpper, u32::from(funct)),
		}
	}

	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_precision_loss,
		clippy::cast_sign_loss
	)]
	fn exec_upper_special2(&mut self, upper: u32, dest: u8, fs: usize, ft: usize) {
		let op = special2_index(upper);
		let s = self.vf[fs];
		let t = self.vf[ft];
		let bc = [t[(op & 3) as usize]; 4];
		let (q, i) = ([self.q; 4], [self.i_reg; 4]);
		let acc = self.acc;
		match op {
			0x00..=0x03 => self.fmac_acc(dest, add(s, bc)),
			0x04..=0x07 => self.fmac_acc(dest, sub(s, bc)),
			0x08..=0x0B => self.fmac_acc(dest, add(acc, mul(s, bc))),
			0x0C..=0x0F => self.fmac_acc(dest, sub(acc, mul(s, bc))),
			0x10..=0x13 => {
				let scale = [1.0, 1.0 / 16.0, 1.0 / 4096.0, 1.0 / 32768.0][(op & 3) as usize];
				self.write_vf_masked(
					ft,
					dest,
					s.map(|v| v.to_bits().cast_signed() as f32 * scale),
				);
			}
			0x14..=0x17 => {
				let scale = [1.0, 16.0, 4096.0, 32768.0][(op & 3) as usize];
				self.write_vf_masked(
					ft,
					dest,
					s.map(|v| f32::from_bits(((v * scale) as i32).cast_unsigned())),
				);
			}
			0x18..=0x1B => self.fmac_acc(dest, mul(s, bc)),
			0x1C => self.fmac_acc(dest, mul(s, q)),
			0x1D => self.write_vf_masked(ft, dest, s.map(f32::abs)),
			0x1E => self.fmac_acc(dest, mul(s, i)),
			0x1F => self.update_clip_flags(s, t[3].abs()),
			0x20 => self.fmac_acc(dest, add(s, q)),
			0x21 => self.fmac_acc(dest, add(acc, mul(s, q))),
			0x22 => self.fmac_acc(dest, add(s, i)),
			0x23 => self.fmac_acc(dest, add(acc, mul(s, i))),
			0x24 => self.fmac_acc(dest, sub(s, q)),
			0x25 => self.fmac_acc(dest, sub(acc, mul(s, q))),
			0x26 => self.fmac_acc(dest, sub(s, i)),
			0x27 => self.fmac_acc(dest, sub(acc, mul(s, i))),
			0x28 => self.fmac_acc(dest, add(s, t)),
			0x29 => self.fmac_acc(dest, add(acc, mul(s, t))),
			0x2A => self.fmac_acc(dest, mul(s, t)),
			0x2C => self.fmac_acc(dest, sub(s, t)),
			0x2D => self.fmac_acc(dest, sub(acc, mul(s, t))),
			// OPMULA: cross-product first half
			0x2E => self.fmac_acc(dest, mul(rotate_yzx(s), rotate_zxy(t))),
			// NOP
			0x2F => {}
			_ => self.gaps.record(Gap::VuUpper, 0x100 | op),
		}
	}

	fn update_clip_flags(&mut self, s: [f32; 4], w_abs: f32) {
		let mut flags = 0u32;
		for (axis, value) in s.iter().take(3).enumerate() {
			if *value > w_abs {
				flags |= 1 << (axis * 2);
			}
			if *value < -w_abs {
				flags |= 1 << (axis * 2 + 1);
			}
		}
		self.clip_flags = ((self.clip_flags << 6) | flags) & 0x00FF_FFFF;
	}

	#[allow(
		clippy::too_many_lines,
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss
	)]
	fn exec_lower(&mut self, lower: u32, next_pc: u16, gs: &mut GsState) -> Option<u16> {
		let top_op = (lower >> 25) & 0x7F;
		let dest = dest_mask(lower);
		let it = ((lower >> 16) & 0x1F) as usize;
		let is = ((lower >> 11) & 0x1F) as usize;
		let imm11 = sign_extend_11(lower & 0x7FF).cast_unsigned();
		let imm12 = (((lower >> 21) & 1) << 11 | (lower & 0x7FF)) as u16;
		let imm15 = ((lower & 0x7FF) | (((lower >> 21) & 0x0F) << 11)) as u16;
		let imm24 = lower & 0x00FF_FFFF;
		let vs = self.vi[is & 15];
		let vt = self.vi[it & 15];
		let target = next_pc.wrapping_add(imm11) & 0x07FF;

		match top_op {
			0x00 => {
				// LQ
				let value = qw_to_f32x4(self.read_data_qw(vs.wrapping_add(imm11)));
				self.write_vf_masked(it, dest, value);
			}
			0x01 => self.store_vector(vt.wrapping_add(imm11), is, dest),
			0x04 => self.load_integer(it, vs.wrapping_add(imm11), dest),
			0x05 => self.store_integer(it, vs.wrapping_add(imm11), dest),
			0x08 => self.set_vi(it, vs.wrapping_add(imm15)),
			0x09 => self.set_vi(it, vs.wrapping_sub(imm15)),
			0x10 => self.set_vi(1, u16::from(self.clip_flags & 0x00FF_FFFF == imm24)),
			0x11 => self.clip_flags = imm24,
			0x12 => self.set_vi(1, u16::from(self.clip_flags & imm24 != 0)),
			0x13 => self.set_vi(
				1,
				u16::from((self.clip_flags | imm24) & 0x00FF_FFFF == 0x00FF_FFFF),
			),
			0x14 => self.set_vi(it, u16::from(self.status_flags & 0x0FFF == imm12)),
			0x15 => self.status_flags = (self.status_flags & 0x003F) | (imm12 & 0x0FC0),
			0x16 => self.set_vi(it, self.status_flags & imm12),
			0x17 => self.set_vi(it, self.status_flags | imm12),
			0x18 => self.set_vi(it, u16::from(self.mac_flags == vs)),
			0x1A => self.set_vi(it, self.mac_flags & vs),
			0x1B => self.set_vi(it, self.mac_flags | vs),
			0x1C => self.set_vi(it, (self.clip_flags & 0x0FFF) as u16),
			0x20 => return Some(target),
			0x21 => {
				self.set_vi(it, next_pc.wrapping_add(1) & 0x07FF);
				return Some(target);
			}
			0x24 => return Some(vs & 0x07FF),
			0x25 => {
				self.set_vi(it, next_pc.wrapping_add(1) & 0x07FF);
				return Some(vs & 0x07FF);
			}
			0x28 => return (vt == vs).then_some(target),
			0x29 => return (vt != vs).then_some(target),
			0x2C => return (vs.cast_signed() < 0).then_some(target),
			0x2D => return (vs.cast_signed() > 0).then_some(target),
			0x2E => return (vs.cast_signed() <= 0).then_some(target),
			0x2F => return (vs.cast_signed() >= 0).then_some(target),
			0x40 => return self.exec_lower_special(lower, gs),
			_ => self.gaps.record(Gap::VuLower, top_op),
		}
		None
	}

	/// Lower "special" group (`top_op == 0x40`), shared with macro mode.
	#[allow(
		clippy::too_many_lines,
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss
	)]
	fn exec_lower_special(&mut self, lower: u32, gs: &mut GsState) -> Option<u16> {
		let dest = dest_mask(lower);
		let it = ((lower >> 16) & 0x1F) as usize;
		let is = ((lower >> 11) & 0x1F) as usize;
		let id = ((lower >> 6) & 0x1F) as usize;
		let fsf = ((lower >> 21) & 3) as usize;
		let ftf = ((lower >> 23) & 3) as usize;
		let vs = self.vi[is & 15];
		let vt = self.vi[it & 15];
		match lower & 0x3F {
			0x30 => self.set_vi(id, vs.wrapping_add(vt)),
			0x31 => self.set_vi(id, vs.wrapping_sub(vt)),
			0x32 => {
				let imm5 = ((id as u16) << 11).cast_signed() >> 11;
				self.set_vi(it, vs.wrapping_add(imm5.cast_unsigned()));
			}
			0x34 => self.set_vi(id, vs & vt),
			0x35 => self.set_vi(id, vs | vt),
			0x3C..=0x3F => match special2_index(lower) {
				0x30 => self.write_vf_masked(it, dest, self.vf[is]),
				0x31 => {
					// MR32 (rotate right by 32 bits: y,z,w,x)
					let v = self.vf[is];
					self.write_vf_masked(it, dest, [v[1], v[2], v[3], v[0]]);
				}
				0x34 => {
					// LQI
					let value = qw_to_f32x4(self.read_data_qw(vs));
					self.write_vf_masked(it, dest, value);
					self.set_vi(is, vs.wrapping_add(1));
				}
				0x35 => {
					// SQI
					self.store_vector(vt, is, dest);
					self.set_vi(it, vt.wrapping_add(1));
				}
				0x36 => {
					// LQD
					let addr = vs.wrapping_sub(1);
					self.set_vi(is, addr);
					let value = qw_to_f32x4(self.read_data_qw(addr));
					self.write_vf_masked(it, dest, value);
				}
				0x37 => {
					// SQD
					let addr = vt.wrapping_sub(1);
					self.set_vi(it, addr);
					self.store_vector(addr, is, dest);
				}
				0x38 => {
					// DIV
					let (num, den) = (self.vf[is][fsf], self.vf[it][ftf]);
					let value = if den == 0.0 {
						f32::MAX.copysign(if num.is_sign_negative() == den.is_sign_negative() {
							1.0
						} else {
							-1.0
						})
					} else {
						clamp_ps2(num / den)
					};
					self.start_divide(value, DIV_LATENCY);
				}
				0x39 => self.start_divide(self.vf[it][ftf].abs().sqrt(), DIV_LATENCY),
				0x3A => {
					// RSQRT
					let den = self.vf[it][ftf].abs().sqrt();
					let value = if den == 0.0 {
						f32::MAX
					} else {
						clamp_ps2(self.vf[is][fsf] / den)
					};
					self.start_divide(value, RSQRT_LATENCY);
				}
				0x3B => self.flush_q(),
				0x3C => self.set_vi(it, (self.vf[is][fsf].to_bits() & 0xFFFF) as u16),
				0x3D => {
					let value = f32::from_bits(i32::from(vs.cast_signed()).cast_unsigned());
					self.write_vf_masked(it, dest, [value; 4]);
				}
				0x3E => self.load_integer(it, vs, dest),
				0x3F => self.store_integer(it, vs, dest),
				0x40 => {
					self.r_reg = next_random(self.r_reg);
					self.write_vf_masked(it, dest, [self.random_float(); 4]);
				}
				0x41 => self.write_vf_masked(it, dest, [self.random_float(); 4]),
				0x42 => self.r_reg = self.vf[is][fsf].to_bits() & 0x007F_FFFF,
				0x43 => self.r_reg ^= self.vf[is][fsf].to_bits() & 0x007F_FFFF,
				0x64 => self.write_vf_masked(it, dest, [self.p; 4]),
				0x68 => self.set_vi(it, self.xtop),
				0x69 => self.set_vi(it, self.itop),
				// XGKICK: stream GIFtag + data directly from DataMem into the GS
				0x6C => self.execute_xgkick(vs, gs),
				// WAITP: `P` is available as soon as it is computed.
				0x7B => {}
				op @ 0x70..=0x7E => self.exec_elementary(op, is, fsf),
				op => self.gaps.record(Gap::VuLower, 0x100 | op),
			},
			funct => self.gaps.record(Gap::VuLower, 0x200 | funct),
		}
		None
	}

	/// `EFU` elementary functions, which write the `P` register.
	fn exec_elementary(&mut self, op: u32, is: usize, fsf: usize) {
		let v = self.vf[is];
		let x = v[fsf];
		let sum_squares = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
		let reciprocal = |value: f32| {
			if value == 0.0 { f32::MAX } else { 1.0 / value }
		};
		let value = match op {
			0x70 => sum_squares,
			0x71 => reciprocal(sum_squares),
			0x72 => sum_squares.sqrt(),
			0x73 => reciprocal(sum_squares.sqrt()),
			0x74 => v[1].atan2(v[0]),
			0x75 => v[2].atan2(v[0]),
			0x76 => v[0] + v[1] + v[2] + v[3],
			0x78 => x.abs().sqrt(),
			0x79 => reciprocal(x.abs().sqrt()),
			0x7A => reciprocal(x),
			0x7C => x.sin(),
			0x7D => x.atan(),
			0x7E => (-x).exp(),
			_ => return self.gaps.record(Gap::VuLower, 0x100 | op),
		};
		self.p = clamp_ps2(value);
	}

	fn start_divide(&mut self, value: f32, latency: u8) {
		self.flush_q();
		self.q_pending = Some((value, latency));
	}

	fn random_float(&self) -> f32 {
		f32::from_bits(0x3F80_0000 | (self.r_reg & 0x007F_FFFF))
	}

	fn set_vi(&mut self, reg: usize, value: u16) {
		if reg & 15 != 0 {
			self.vi[reg & 15] = value;
		}
	}

	fn store_vector(&mut self, addr: u16, source: usize, dest: u8) {
		let mut cur = qw_to_f32x4(self.read_data_qw(addr));
		apply_mask(&mut cur, self.vf[source], dest);
		self.write_data_qw(addr, f32x4_to_qw(cur));
	}

	#[allow(
		clippy::cast_possible_truncation,
		reason = "integer registers are 16-bit"
	)]
	fn load_integer(&mut self, reg: usize, addr: u16, dest: u8) {
		let qw = self.read_data_qw(addr);
		self.set_vi(reg, (qw >> (dest_lane(dest) * 32)) as u16);
	}

	fn store_integer(&mut self, reg: usize, addr: u16, dest: u8) {
		let mut qw = self.read_data_qw(addr);
		let value = u128::from(self.vi[reg & 15]);
		for lane in 0..4u32 {
			if (dest & (1 << (3 - lane))) != 0 {
				let shift = lane * 32;
				qw = (qw & !(0xFFFF_FFFFu128 << shift)) | (value << shift);
			}
		}
		self.write_data_qw(addr, qw);
	}

	/// Streams GIF packets starting at `start_qaddr` in DataMem into `GsState` until a
	/// `GIFtag` with `EOP = 1` completes (capped at 1024 quadwords for safety).
	#[allow(clippy::cast_possible_truncation)]
	fn execute_xgkick(&mut self, start_qaddr: u16, gs: &mut GsState) {
		self.xgkick_count = self.xgkick_count.saturating_add(1);
		let mut cursor = start_qaddr & 0x03FF;
		let mut sent = 0usize;
		while sent < VU1_DATA_QWORDS {
			let tag = self.read_data_qw(cursor);
			cursor = (cursor + 1) & 0x03FF;
			sent += 1;
			gs.write_gif_qword(tag);

			let lo = tag as u64;
			let nloop = (lo & 0x7FFF) as usize;
			let eop = ((lo >> 15) & 1) != 0;
			let flg = ((lo >> 58) & 0x03) as u8;
			let raw_nreg = ((lo >> 60) & 0x0F) as usize;
			let nreg = if raw_nreg == 0 { 16 } else { raw_nreg };

			let data_qws = match flg {
				0 => nloop.saturating_mul(nreg),
				1 => nloop.saturating_mul(nreg).div_ceil(2),
				_ => nloop,
			};
			let limit = data_qws.min(VU1_DATA_QWORDS.saturating_sub(sent));
			for _ in 0..limit {
				let qw = self.read_data_qw(cursor);
				cursor = (cursor + 1) & 0x03FF;
				sent += 1;
				gs.write_gif_qword(qw);
			}
			if eop {
				break;
			}
		}
	}

	fn write_vf_masked(&mut self, reg: usize, dest: u8, vals: [f32; 4]) {
		if reg == 0 || reg >= 32 {
			return;
		}
		apply_mask(&mut self.vf[reg], vals, dest);
	}

	/// Writes a multiply/add result to `VF[reg]`, updating the MAC and status flags.
	fn fmac_vf(&mut self, reg: usize, dest: u8, vals: [f32; 4]) {
		let vals = vals.map(clamp_ps2);
		self.update_mac_flags(dest, vals);
		self.write_vf_masked(reg, dest, vals);
	}

	/// Writes a multiply/add result to `ACC`, updating the MAC and status flags.
	fn fmac_acc(&mut self, dest: u8, vals: [f32; 4]) {
		let vals = vals.map(clamp_ps2);
		self.update_mac_flags(dest, vals);
		apply_mask(&mut self.acc, vals, dest);
	}

	/// MAC flag layout: zero bits `0..4` and sign bits `4..8`, both ordered `w, z, y, x`.
	fn update_mac_flags(&mut self, dest: u8, vals: [f32; 4]) {
		let mut mac = 0u16;
		for (lane, value) in vals.iter().enumerate() {
			let bit = 3 - lane;
			if dest & (1 << bit) == 0 {
				continue;
			}
			if *value == 0.0 {
				mac |= 1 << bit;
			}
			if value.is_sign_negative() {
				mac |= 1 << (bit + 4);
			}
		}
		self.mac_flags = mac;
		let now = u16::from(mac & 0x000F != 0) | (u16::from(mac & 0x00F0 != 0) << 1);
		self.status_flags = (self.status_flags & !0x000F) | now | (now << 6);
	}
}

/// The VU has no infinities or NaNs: overflowing results saturate at the largest finite value.
fn clamp_ps2(value: f32) -> f32 {
	if value.is_finite() {
		value
	} else if value.is_sign_negative() {
		f32::MIN
	} else {
		f32::MAX
	}
}

fn add(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}

fn sub(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
	[a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]]
}

fn max(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
	[
		a[0].max(b[0]),
		a[1].max(b[1]),
		a[2].max(b[2]),
		a[3].max(b[3]),
	]
}

fn min(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
	[
		a[0].min(b[0]),
		a[1].min(b[1]),
		a[2].min(b[2]),
		a[3].min(b[3]),
	]
}

const fn rotate_yzx(v: [f32; 4]) -> [f32; 4] {
	[v[1], v[2], v[0], 0.0]
}

const fn rotate_zxy(v: [f32; 4]) -> [f32; 4] {
	[v[2], v[0], v[1], 0.0]
}

/// Galois-style step of the 23-bit `R` generator.
const fn next_random(r: u32) -> u32 {
	let bit = ((r >> 4) ^ (r >> 22)) & 1;
	((r << 1) ^ bit) & 0x007F_FFFF
}

/// Destination field mask: bit 3 = x, bit 2 = y, bit 1 = z, bit 0 = w.
const fn dest_mask(word: u32) -> u8 {
	((word >> 21) & 0x0F) as u8
}

/// Index inside the `0x3C..=0x3F` extension tables: bits `10..6` above bits `1..0`.
const fn special2_index(word: u32) -> u32 {
	(((word >> 6) & 0x1F) << 2) | (word & 0x03)
}

/// `VF` register written by an upper instruction, if it writes one.
const fn upper_vf_destination(upper: u32) -> Option<usize> {
	let funct = upper & 0x3F;
	let reg = match funct {
		0x00..=0x2F => (upper >> 6) & 0x1F,
		0x3C..=0x3F => match special2_index(upper) {
			0x10..=0x17 | 0x1D => (upper >> 16) & 0x1F,
			_ => return None,
		},
		_ => return None,
	};
	if reg == 0 { None } else { Some(reg as usize) }
}

fn apply_mask(target: &mut [f32; 4], src: [f32; 4], dest: u8) {
	if (dest & 0x08) != 0 {
		target[0] = src[0];
	}
	if (dest & 0x04) != 0 {
		target[1] = src[1];
	}
	if (dest & 0x02) != 0 {
		target[2] = src[2];
	}
	if (dest & 0x01) != 0 {
		target[3] = src[3];
	}
}

const fn dest_lane(dest: u8) -> u32 {
	if (dest & 0x08) != 0 {
		0
	} else if (dest & 0x04) != 0 {
		1
	} else if (dest & 0x02) != 0 {
		2
	} else {
		3
	}
}

#[allow(clippy::cast_possible_truncation)]
const fn sign_extend_11(raw: u32) -> i16 {
	let v = (raw & 0x7FF) as i16;
	if (v & 0x400) != 0 { v | !0x7FF } else { v }
}

#[allow(clippy::cast_possible_truncation)]
fn qw_to_f32x4(qw: u128) -> [f32; 4] {
	[
		f32::from_bits(qw as u32),
		f32::from_bits((qw >> 32) as u32),
		f32::from_bits((qw >> 64) as u32),
		f32::from_bits((qw >> 96) as u32),
	]
}

fn f32x4_to_qw(v: [f32; 4]) -> u128 {
	u128::from(v[0].to_bits())
		| (u128::from(v[1].to_bits()) << 32)
		| (u128::from(v[2].to_bits()) << 64)
		| (u128::from(v[3].to_bits()) << 96)
}

#[cfg(test)]
mod tests {
	use super::*;

	const UPPER_NOP: u32 = 0x0000_02FF;
	const UPPER_E_NOP: u32 = 0x4000_02FF;
	const LOWER_NOP: u32 = 0x8000_033C;

	/// Lower special word: `top_op = 0x40`, `sub = (fd << 2) | bc`.
	fn lower_special(sub: u32, it: u32, is: u32) -> u32 {
		(0x40 << 25) | (it << 16) | (is << 11) | ((sub >> 2) << 6) | 0x3C | (sub & 3)
	}

	fn pair(upper: u32, lower: u32) -> u64 {
		(u64::from(upper) << 32) | u64::from(lower)
	}

	#[test]
	fn vu1_xgkick_streams_gif_sprite_from_datamem_to_gs() {
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(64, 64);

		// Place a GIF A+D sprite packet at VU1 DataMem[0..5]
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let prim = 6u128; // SPRITE
		let color = 0x80FF_8000u128 | (0x01u128 << 64);
		let v0 = ((2u128 << 4) | ((2u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((12u128 << 4) | ((12u128 << 4) << 16)) | (0x05u128 << 64);
		for (i, qw) in [gif_tag, prim, color, v0, v1].iter().enumerate() {
			vu.data_mem[i] = *qw;
		}

		vu.micro_mem[0] = pair(UPPER_E_NOP, lower_special(0x6C, 0, 0));
		vu.micro_mem[1] = pair(UPPER_NOP, LOWER_NOP);

		vu.run_microprogram(0, &mut gs, 32);
		assert_eq!(vu.xgkick_count, 1);
		assert_eq!(gs.primitives_drawn, 1);
	}

	#[test]
	fn branch_executes_its_delay_slot_and_program_resumes_after_the_end() {
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(16, 16);
		// IADDIU vi1, vi0, imm
		let iaddiu = |it: u32, imm: u32| (0x08 << 25) | (it << 16) | imm;
		let branch_forward = (0x20 << 25) | 2; // B +2 -> pc 3
		vu.micro_mem[0] = pair(UPPER_NOP, branch_forward);
		vu.micro_mem[1] = pair(UPPER_NOP, iaddiu(1, 7)); // delay slot runs
		vu.micro_mem[2] = pair(UPPER_NOP, iaddiu(2, 9)); // skipped
		vu.micro_mem[3] = pair(UPPER_E_NOP, LOWER_NOP);
		vu.micro_mem[4] = pair(UPPER_NOP, LOWER_NOP);

		vu.run_microprogram(0, &mut gs, 32);
		assert_eq!(vu.vi[1], 7);
		assert_eq!(vu.vi[2], 0);
		assert_eq!(vu.pc, 5);
	}

	#[test]
	fn conversions_clip_flags_and_macro_mode_divide_follow_the_manual_encodings() {
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(16, 16);
		vu.vf[1] = [2.5, -3.0, 8.0, 2.0];
		// FTOI4.xyzw vf2, vf1 (special2 index 0x15)
		vu.execute_macro(0x4BE0_017D | (2 << 16) | (1 << 11), &mut gs);
		assert_eq!(vu.vf[2][0].to_bits(), 40);
		assert_eq!(vu.vf[2][1].to_bits(), (-48i32).cast_unsigned());

		// CLIPw.xyz vf1, vf1w (special2 index 0x1F): x>+w, y<-w, z>+w
		vu.execute_macro(0x4BC0_01FF | (1 << 16) | (1 << 11), &mut gs);
		assert_eq!(vu.clip_flags & 0x3F, 0b01_1001);

		// DIV Q, vf1z, vf1w (index 0x38), then MULq.x vf3, vf1, Q
		vu.execute_macro(
			0x4A00_03BC | (3 << 23) | (2 << 21) | (1 << 16) | (1 << 11),
			&mut gs,
		);
		vu.execute_macro(0x4B00_001C | (1 << 11) | (3 << 6), &mut gs);
		assert!((vu.vf[3][0] - 10.0).abs() < 1e-6);
	}
}
