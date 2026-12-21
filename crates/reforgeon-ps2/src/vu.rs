//! Clean-room PlayStation 2 Vector Unit 1 (`VU1`) micro-mode execution engine.
//!
//! Implemented strictly from public PlayStation 2 VU User's Manual specifications in safe Rust
//! (`#![forbid(unsafe_code)]`):
//! - 16 KiB MicroMem (`2048 × 64-bit` dual-issue Upper + Lower instruction words)
//! - 16 KiB DataMem (`1024 × 128-bit` quadwords)
//! - `VF00..VF31`, `VI00..VI15`, `ACC`, `Q`, `P`, `I`, `R`, `XTOP`, `ITOP`
//! - Core Upper vector arithmetic/conversion ops + Lower memory/integer/branch + `XGKICK` -> `GS`!

use crate::gs::GsState;

/// Number of 64-bit instruction slots in 16 KiB VU1 MicroMem.
pub const VU1_MICRO_WORDS: usize = 2048;
/// Number of 128-bit quadwords in 16 KiB VU1 DataMem.
pub const VU1_DATA_QWORDS: usize = 1024;

/// Clean-room PlayStation 2 `VU1` vector co-processor state.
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
	pub r_reg: f32,
	pub pc: u16,
	pub xtop: u16,
	pub itop: u16,
	pub clip_flags: u32,
	pub instructions_executed: u64,
	pub xgkick_count: u64,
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
			r_reg: 1.0,
			pc: 0,
			xtop: 0,
			itop: 0,
			clip_flags: 0,
			instructions_executed: 0,
			xgkick_count: 0,
		}
	}

	/// Reads a 128-bit quadword from VU1 DataMem (wrapping at 1024 quadwords).
	#[must_use]
	pub fn read_data_qw(&self, qaddr: u16) -> u128 {
		self.data_mem[(qaddr as usize) & (VU1_DATA_QWORDS - 1)]
	}

	/// Writes a 128-bit quadword into VU1 DataMem (wrapping at 1024 quadwords).
	pub fn write_data_qw(&mut self, qaddr: u16, qw: u128) {
		self.data_mem[(qaddr as usize) & (VU1_DATA_QWORDS - 1)] = qw;
	}

	/// Executes a VU1 microprogram starting at `start_qaddr` (in 8-byte instruction units) until
	/// an `E`-bit end-of-program instruction finishes its delay slot or `max_cycles` elapses.
	#[allow(clippy::cast_possible_truncation)]
	pub fn run_microprogram(&mut self, start_qaddr: u16, gs: &mut GsState, max_cycles: usize) {
		self.pc = start_qaddr & 0x07FF;
		let mut ending = false;
		for _ in 0..max_cycles {
			let word = self.micro_mem[(self.pc as usize) & (VU1_MICRO_WORDS - 1)];
			let lower = word as u32;
			let upper = (word >> 32) as u32;
			let has_i = (upper & 0x8000_0000) != 0;
			let has_e = (upper & 0x4000_0000) != 0;

			let next_pc = self.pc.wrapping_add(1) & 0x07FF;
			self.instructions_executed = self.instructions_executed.saturating_add(1);

			if has_i {
				self.i_reg = f32::from_bits(lower);
			}
			self.exec_upper(upper);

			let branch_target = if has_i {
				None
			} else {
				self.exec_lower(lower, next_pc, gs)
			};
			// Re-enforce hardwired registers VF00 and VI00
			self.vf[0] = [0.0, 0.0, 0.0, 1.0];
			self.vi[0] = 0;

			if ending {
				break;
			}
			if has_e {
				ending = true;
			}
			self.pc = branch_target.unwrap_or(next_pc);
		}
	}

	#[allow(
		clippy::too_many_lines,
		clippy::cast_possible_truncation,
		clippy::cast_precision_loss,
		clippy::cast_sign_loss
	)]
	fn exec_upper(&mut self, upper: u32) {
		let dest = ((upper >> 21) & 0x0F) as u8; // bit3=x, bit2=y, bit1=z, bit0=w
		let ft = ((upper >> 16) & 0x1F) as usize;
		let fs = ((upper >> 11) & 0x1F) as usize;
		let fd = ((upper >> 6) & 0x1F) as usize;
		let funct = (upper & 0x3F) as u8;

		let s_vec = self.vf[fs];
		let t_vec = self.vf[ft];

		match funct {
			0x00..=0x03 => {
				// ADDbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] + bc, s_vec[1] + bc, s_vec[2] + bc, s_vec[3] + bc],
				);
			}
			0x04..=0x07 => {
				// SUBbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] - bc, s_vec[1] - bc, s_vec[2] - bc, s_vec[3] - bc],
				);
			}
			0x08..=0x0B => {
				// MADDbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[
						self.acc[0] + s_vec[0] * bc,
						self.acc[1] + s_vec[1] * bc,
						self.acc[2] + s_vec[2] * bc,
						self.acc[3] + s_vec[3] * bc,
					],
				);
			}
			0x0C..=0x0F => {
				// MSUBbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[
						self.acc[0] - s_vec[0] * bc,
						self.acc[1] - s_vec[1] * bc,
						self.acc[2] - s_vec[2] * bc,
						self.acc[3] - s_vec[3] * bc,
					],
				);
			}
			0x10..=0x13 => {
				// MAXbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0].max(bc),
						s_vec[1].max(bc),
						s_vec[2].max(bc),
						s_vec[3].max(bc),
					],
				);
			}
			0x14..=0x17 => {
				// MINIbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0].min(bc),
						s_vec[1].min(bc),
						s_vec[2].min(bc),
						s_vec[3].min(bc),
					],
				);
			}
			0x18..=0x1B => {
				// MULbc
				let bc = t_vec[(funct & 3) as usize];
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] * bc, s_vec[1] * bc, s_vec[2] * bc, s_vec[3] * bc],
				);
			}
			0x1C => {
				// MULq
				let q = self.q;
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] * q, s_vec[1] * q, s_vec[2] * q, s_vec[3] * q],
				);
			}
			0x1D => {
				// MAXi
				let iv = self.i_reg;
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0].max(iv),
						s_vec[1].max(iv),
						s_vec[2].max(iv),
						s_vec[3].max(iv),
					],
				);
			}
			0x1E => {
				// MULi
				let iv = self.i_reg;
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] * iv, s_vec[1] * iv, s_vec[2] * iv, s_vec[3] * iv],
				);
			}
			0x1F => {
				// MINIi
				let iv = self.i_reg;
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0].min(iv),
						s_vec[1].min(iv),
						s_vec[2].min(iv),
						s_vec[3].min(iv),
					],
				);
			}
			0x20 => {
				// ADDq
				let q = self.q;
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] + q, s_vec[1] + q, s_vec[2] + q, s_vec[3] + q],
				);
			}
			0x22 => {
				// ADDi
				let iv = self.i_reg;
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] + iv, s_vec[1] + iv, s_vec[2] + iv, s_vec[3] + iv],
				);
			}
			0x24 => {
				// SUBq
				let q = self.q;
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] - q, s_vec[1] - q, s_vec[2] - q, s_vec[3] - q],
				);
			}
			0x26 => {
				// SUBi
				let iv = self.i_reg;
				self.write_vf_masked(
					fd,
					dest,
					[s_vec[0] - iv, s_vec[1] - iv, s_vec[2] - iv, s_vec[3] - iv],
				);
			}
			0x28 => {
				// ADD
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0] + t_vec[0],
						s_vec[1] + t_vec[1],
						s_vec[2] + t_vec[2],
						s_vec[3] + t_vec[3],
					],
				);
			}
			0x29 => {
				// MADD
				self.write_vf_masked(
					fd,
					dest,
					[
						self.acc[0] + s_vec[0] * t_vec[0],
						self.acc[1] + s_vec[1] * t_vec[1],
						self.acc[2] + s_vec[2] * t_vec[2],
						self.acc[3] + s_vec[3] * t_vec[3],
					],
				);
			}
			0x2A => {
				// MUL
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0] * t_vec[0],
						s_vec[1] * t_vec[1],
						s_vec[2] * t_vec[2],
						s_vec[3] * t_vec[3],
					],
				);
			}
			0x2B => {
				// MAX
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0].max(t_vec[0]),
						s_vec[1].max(t_vec[1]),
						s_vec[2].max(t_vec[2]),
						s_vec[3].max(t_vec[3]),
					],
				);
			}
			0x2C => {
				// SUB
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0] - t_vec[0],
						s_vec[1] - t_vec[1],
						s_vec[2] - t_vec[2],
						s_vec[3] - t_vec[3],
					],
				);
			}
			0x2D => {
				// MSUB
				self.write_vf_masked(
					fd,
					dest,
					[
						self.acc[0] - s_vec[0] * t_vec[0],
						self.acc[1] - s_vec[1] * t_vec[1],
						self.acc[2] - s_vec[2] * t_vec[2],
						self.acc[3] - s_vec[3] * t_vec[3],
					],
				);
			}
			0x2E => {
				// OPMSUB
				let res = [
					self.acc[0] - s_vec[1] * t_vec[2],
					self.acc[1] - s_vec[2] * t_vec[0],
					self.acc[2] - s_vec[0] * t_vec[1],
					0.0,
				];
				self.write_vf_masked(fd, dest, res);
			}
			0x2F => {
				// MINI
				self.write_vf_masked(
					fd,
					dest,
					[
						s_vec[0].min(t_vec[0]),
						s_vec[1].min(t_vec[1]),
						s_vec[2].min(t_vec[2]),
						s_vec[3].min(t_vec[3]),
					],
				);
			}
			0x3C..=0x3F => self.exec_upper_special2(upper, dest, fs, ft),
			_ => {}
		}
	}

	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_precision_loss,
		clippy::cast_sign_loss
	)]
	fn exec_upper_special2(&mut self, upper: u32, dest: u8, fs: usize, ft: usize) {
		let op = (((upper >> 6) & 0x1F) << 2) | (upper & 0x03);
		let s_vec = self.vf[fs];
		let t_vec = self.vf[ft];
		match op {
			0x00..=0x03 => {
				let bc = t_vec[(op & 3) as usize];
				self.write_acc_masked(dest, s_vec.map(|v| v + bc));
			}
			0x08..=0x0B => {
				let bc = t_vec[(op & 3) as usize];
				let res = [
					self.acc[0] + s_vec[0] * bc,
					self.acc[1] + s_vec[1] * bc,
					self.acc[2] + s_vec[2] * bc,
					self.acc[3] + s_vec[3] * bc,
				];
				self.write_acc_masked(dest, res);
			}
			0x18..=0x1B => {
				let bc = t_vec[(op & 3) as usize];
				self.write_acc_masked(dest, s_vec.map(|v| v * bc));
			}
			0x14 => self.write_vf_masked(ft, dest, s_vec.map(|v| v.to_bits().cast_signed() as f32)),
			0x15 => self.write_vf_masked(
				ft,
				dest,
				s_vec.map(|v| v.to_bits().cast_signed() as f32 * (1.0 / 16.0)),
			),
			0x1C => self.write_vf_masked(
				ft,
				dest,
				s_vec.map(|v| f32::from_bits((v.trunc() as i32).cast_unsigned())),
			),
			0x1D => self.write_vf_masked(
				ft,
				dest,
				s_vec.map(|v| f32::from_bits(((v * 16.0).trunc() as i32).cast_unsigned())),
			),
			0x1F => self.update_clip_flags(s_vec, t_vec[3].abs()),
			0x28 => self.write_acc_masked(
				dest,
				[
					s_vec[0] + t_vec[0],
					s_vec[1] + t_vec[1],
					s_vec[2] + t_vec[2],
					s_vec[3] + t_vec[3],
				],
			),
			0x2A => self.write_acc_masked(
				dest,
				[
					s_vec[0] * t_vec[0],
					s_vec[1] * t_vec[1],
					s_vec[2] * t_vec[2],
					s_vec[3] * t_vec[3],
				],
			),
			0x2E => self.write_acc_masked(
				dest,
				[
					s_vec[1] * t_vec[2],
					s_vec[2] * t_vec[0],
					s_vec[0] * t_vec[1],
					self.acc[3],
				],
			),
			_ => {}
		}
	}

	fn update_clip_flags(&mut self, s_vec: [f32; 4], w_abs: f32) {
		let mut flags = 0u32;
		if s_vec[0] > w_abs {
			flags |= 1 << 0;
		}
		if s_vec[0] < -w_abs {
			flags |= 1 << 1;
		}
		if s_vec[1] > w_abs {
			flags |= 1 << 2;
		}
		if s_vec[1] < -w_abs {
			flags |= 1 << 3;
		}
		if s_vec[2] > w_abs {
			flags |= 1 << 4;
		}
		if s_vec[2] < -w_abs {
			flags |= 1 << 5;
		}
		self.clip_flags = (self.clip_flags << 6) | flags;
	}

	#[allow(
		clippy::too_many_lines,
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss
	)]
	fn exec_lower(&mut self, lower: u32, next_pc: u16, gs: &mut GsState) -> Option<u16> {
		let top_op = (lower >> 25) & 0x7F;
		let dest = ((lower >> 21) & 0x0F) as u8;
		let it = ((lower >> 16) & 0x1F) as usize;
		let is = ((lower >> 11) & 0x1F) as usize;
		let id = ((lower >> 6) & 0x1F) as usize;
		let imm11 = sign_extend_11(lower & 0x7FF);

		match top_op {
			0x00 => {
				// LQ
				let addr = self.vi[is & 15].wrapping_add(imm11.cast_unsigned());
				let qw = self.read_data_qw(addr);
				let vec = qw_to_f32x4(qw);
				self.write_vf_masked(it, dest, vec);
			}
			0x01 => {
				// SQ
				let addr = self.vi[it & 15].wrapping_add(imm11.cast_unsigned());
				let mut cur = qw_to_f32x4(self.read_data_qw(addr));
				apply_mask(&mut cur, self.vf[is], dest);
				self.write_data_qw(addr, f32x4_to_qw(cur));
			}
			0x04 => {
				// ILW
				let addr = self.vi[is & 15].wrapping_add(imm11.cast_unsigned());
				let qw = self.read_data_qw(addr);
				let lane = dest_lane(dest);
				self.vi[it & 15] = ((qw >> (lane * 32)) & 0xFFFF) as u16;
			}
			0x05 => {
				// ISW
				let addr = self.vi[is & 15].wrapping_add(imm11.cast_unsigned());
				let mut qw = self.read_data_qw(addr);
				let val = u128::from(self.vi[it & 15]);
				for lane in 0..4u32 {
					if (dest & (1 << (3 - lane))) != 0 {
						let shift = lane * 32;
						qw = (qw & !(0xFFFF_FFFFu128 << shift)) | (val << shift);
					}
				}
				self.write_data_qw(addr, qw);
			}
			0x08 => {
				// IADDIU
				let imm15 = ((lower & 0x7FF) | (((lower >> 21) & 0x0F) << 11)) as u16;
				self.vi[it & 15] = self.vi[is & 15].wrapping_add(imm15);
			}
			0x09 => {
				// ISUBIU
				let imm15 = ((lower & 0x7FF) | (((lower >> 21) & 0x0F) << 11)) as u16;
				self.vi[it & 15] = self.vi[is & 15].wrapping_sub(imm15);
			}
			0x20 => {
				// B (unconditional branch)
				return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
			}
			0x21 => {
				// BAL
				self.vi[it & 15] = next_pc.wrapping_add(1) & 0x07FF;
				return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
			}
			0x24 => {
				// JR
				return Some(self.vi[is & 15] & 0x07FF);
			}
			0x25 => {
				// JALR
				self.vi[it & 15] = next_pc.wrapping_add(1) & 0x07FF;
				return Some(self.vi[is & 15] & 0x07FF);
			}
			0x28 => {
				// IBEQ
				if self.vi[it & 15] == self.vi[is & 15] {
					return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
				}
			}
			0x29 => {
				// IBNE
				if self.vi[it & 15] != self.vi[is & 15] {
					return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
				}
			}
			0x2C => {
				// IBLTZ
				if self.vi[is & 15].cast_signed() < 0 {
					return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
				}
			}
			0x2D => {
				// IBGTZ
				if self.vi[is & 15].cast_signed() > 0 {
					return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
				}
			}
			0x2E => {
				// IBLEZ
				if self.vi[is & 15].cast_signed() <= 0 {
					return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
				}
			}
			0x2F => {
				// IBGEZ
				if self.vi[is & 15].cast_signed() >= 0 {
					return Some(next_pc.wrapping_add(imm11.cast_unsigned()) & 0x07FF);
				}
			}
			0x40 => {
				// Lower Special1/2
				let funct = (lower & 0x3F) as u8;
				match funct {
					0x30 => self.vi[id & 15] = self.vi[is & 15].wrapping_add(self.vi[it & 15]), // IADD
					0x31 => self.vi[id & 15] = self.vi[is & 15].wrapping_sub(self.vi[it & 15]), // ISUB
					0x34 => self.vi[id & 15] = self.vi[is & 15] & self.vi[it & 15], // IAND
					0x35 => self.vi[id & 15] = self.vi[is & 15] | self.vi[it & 15], // IOR
					0x3C..=0x3F => {
						let sub = (((lower >> 6) & 0x1F) << 2) | (lower & 0x03);
						match sub {
							0x30 => {
								// MOVE
								self.write_vf_masked(it, dest, self.vf[is]);
							}
							0x31 => {
								// MR32 (rotate right by 32 bits: y,z,w,x)
								let v = self.vf[is];
								self.write_vf_masked(it, dest, [v[1], v[2], v[3], v[0]]);
							}
							0x34 => {
								// LQI
								let addr = self.vi[is & 15];
								self.vi[is & 15] = addr.wrapping_add(1);
								self.write_vf_masked(
									it,
									dest,
									qw_to_f32x4(self.read_data_qw(addr)),
								);
							}
							0x35 => {
								// SQI
								let addr = self.vi[it & 15];
								self.vi[it & 15] = addr.wrapping_add(1);
								let mut cur = qw_to_f32x4(self.read_data_qw(addr));
								apply_mask(&mut cur, self.vf[is], dest);
								self.write_data_qw(addr, f32x4_to_qw(cur));
							}
							0x36 => {
								// LQD
								let addr = self.vi[is & 15].wrapping_sub(1);
								self.vi[is & 15] = addr;
								self.write_vf_masked(
									it,
									dest,
									qw_to_f32x4(self.read_data_qw(addr)),
								);
							}
							0x37 => {
								// SQD
								let addr = self.vi[it & 15].wrapping_sub(1);
								self.vi[it & 15] = addr;
								let mut cur = qw_to_f32x4(self.read_data_qw(addr));
								apply_mask(&mut cur, self.vf[is], dest);
								self.write_data_qw(addr, f32x4_to_qw(cur));
							}
							0x38 => {
								// DIV
								let fsf = ((lower >> 21) & 3) as usize;
								let ftf = ((lower >> 23) & 3) as usize;
								let denom = self.vf[it][ftf];
								self.q = if denom == 0.0 {
									0.0
								} else {
									self.vf[is][fsf] / denom
								};
							}
							0x39 => {
								// SQRT
								let ftf = ((lower >> 23) & 3) as usize;
								self.q = self.vf[it][ftf].abs().sqrt();
							}
							0x3A => {
								// RSQRT
								let fsf = ((lower >> 21) & 3) as usize;
								let ftf = ((lower >> 23) & 3) as usize;
								let denom = self.vf[it][ftf].abs().sqrt();
								self.q = if denom == 0.0 {
									0.0
								} else {
									self.vf[is][fsf] / denom
								};
							}
							0x3C => {
								// MTIR
								let fsf = ((lower >> 21) & 3) as usize;
								self.vi[it & 15] = (self.vf[is][fsf].to_bits() & 0xFFFF) as u16;
							}
							0x3D => {
								// MFIR
								let val = f32::from_bits(
									i32::from(self.vi[is & 15].cast_signed()).cast_unsigned(),
								);
								self.write_vf_masked(it, dest, [val; 4]);
							}
							0x68 => {
								// XGKICK: stream GIFtag + data directly from VU1 DataMem into GS!
								let start = self.vi[is & 15];
								self.execute_xgkick(start, gs);
							}
							0x6C => self.vi[it & 15] = self.xtop, // XTOP
							0x6D => self.vi[it & 15] = self.itop, // XITOP
							_ => {}
						}
					}
					_ => {}
				}
			}
			_ => {}
		}
		None
	}

	/// Streams GIF packets starting at `start_qaddr` in VU1 DataMem into `GsState` until a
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

	fn write_acc_masked(&mut self, dest: u8, vals: [f32; 4]) {
		apply_mask(&mut self.acc, vals, dest);
	}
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

		// Microprogram at PC=0:
		//  [0] Upper: NOP | E-bit (0x4000_02FF) ; Lower: XGKICK vi00 (top_op=0x40, sub=0x68)
		//  [1] Delay slot: NOP ; NOP
		let upper_e_nop = 0x4000_02FFu64;
		// sub = ((id << 2) | (funct & 3)) = 0x68 => id = 0x1A, funct = 0x3C
		let lower_xgkick = (0x40u32 << 25) | (0x1Au32 << 6) | 0x3Cu32;
		vu.micro_mem[0] = (upper_e_nop << 32) | u64::from(lower_xgkick);
		vu.micro_mem[1] = (0x0000_02FFu64 << 32) | 0x8000_033Cu64;

		vu.run_microprogram(0, &mut gs, 32);
		assert_eq!(vu.xgkick_count, 1);
		assert_eq!(gs.primitives_drawn, 1);
	}
}
