//! Clean-room PlayStation 2 Emotion Engine (`MIPS R5900`) instruction decoder.
//!
//! Decodes MIPS I/II/III integer, 64-bit, 128-bit `LQ`/`SQ`, R5900 `MMI` SIMD, `COP0` system
//! control, `COP1` single-precision FPU, and `COP2` VU0 macro-mode instructions into a typed IR.

/// Decoded MIPS R5900 instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instr {
	Nop,
	// Integer ALU (register)
	Add {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Addu {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Sub {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Subu {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Dadd {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Daddu {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Dsub {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Dsubu {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	And {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Or {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Xor {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Nor {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Slt {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Sltu {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Movz {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Movn {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	// Shifts
	Sll {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Srl {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Sra {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Sllv {
		rd: u8,
		rt: u8,
		rs: u8,
	},
	Srlv {
		rd: u8,
		rt: u8,
		rs: u8,
	},
	Srav {
		rd: u8,
		rt: u8,
		rs: u8,
	},
	Dsll {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Dsrl {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Dsra {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Dsll32 {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Dsrl32 {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Dsra32 {
		rd: u8,
		rt: u8,
		sa: u8,
	},
	Dsllv {
		rd: u8,
		rt: u8,
		rs: u8,
	},
	Dsrlv {
		rd: u8,
		rt: u8,
		rs: u8,
	},
	Dsrav {
		rd: u8,
		rt: u8,
		rs: u8,
	},
	// Multiply / Divide / HI-LO
	Mult {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Multu {
		rd: u8,
		rs: u8,
		rt: u8,
	},
	Div {
		rs: u8,
		rt: u8,
	},
	Divu {
		rs: u8,
		rt: u8,
	},
	Mfhi {
		rd: u8,
	},
	Mthi {
		rs: u8,
	},
	Mflo {
		rd: u8,
	},
	Mtlo {
		rs: u8,
	},
	Mfsa {
		rd: u8,
	},
	Mtsa {
		rs: u8,
	},
	/// `MTSAB`: byte shift amount for `QFSRV`.
	Mtsab {
		rs: u8,
		imm: u16,
	},
	/// `MTSAH`: halfword shift amount for `QFSRV`.
	Mtsah {
		rs: u8,
		imm: u16,
	},
	// Immediate ALU
	Addi {
		rt: u8,
		rs: u8,
		imm: i16,
	},
	Addiu {
		rt: u8,
		rs: u8,
		imm: i16,
	},
	Daddi {
		rt: u8,
		rs: u8,
		imm: i16,
	},
	Daddiu {
		rt: u8,
		rs: u8,
		imm: i16,
	},
	Slti {
		rt: u8,
		rs: u8,
		imm: i16,
	},
	Sltiu {
		rt: u8,
		rs: u8,
		imm: i16,
	},
	Andi {
		rt: u8,
		rs: u8,
		imm: u16,
	},
	Ori {
		rt: u8,
		rs: u8,
		imm: u16,
	},
	Xori {
		rt: u8,
		rs: u8,
		imm: u16,
	},
	Lui {
		rt: u8,
		imm: u16,
	},
	// Branches & Jumps
	J {
		target: u32,
	},
	Jal {
		target: u32,
	},
	Jr {
		rs: u8,
	},
	Jalr {
		rd: u8,
		rs: u8,
	},
	Beq {
		rs: u8,
		rt: u8,
		offset: i16,
	},
	Bne {
		rs: u8,
		rt: u8,
		offset: i16,
	},
	Blez {
		rs: u8,
		offset: i16,
	},
	Bgtz {
		rs: u8,
		offset: i16,
	},
	Beql {
		rs: u8,
		rt: u8,
		offset: i16,
	},
	Bnel {
		rs: u8,
		rt: u8,
		offset: i16,
	},
	Blezl {
		rs: u8,
		offset: i16,
	},
	Bgtzl {
		rs: u8,
		offset: i16,
	},
	Bltz {
		rs: u8,
		offset: i16,
	},
	Bgez {
		rs: u8,
		offset: i16,
	},
	Bltzl {
		rs: u8,
		offset: i16,
	},
	Bgezl {
		rs: u8,
		offset: i16,
	},
	Bltzal {
		rs: u8,
		offset: i16,
	},
	Bgezal {
		rs: u8,
		offset: i16,
	},
	// Loads & Stores
	Lb {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lh {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lw {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lbu {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lhu {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lwu {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Ld {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lq {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lwl {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lwr {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Ldl {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Ldr {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sb {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sh {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sw {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sd {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sq {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Swl {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Swr {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sdl {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Sdr {
		rt: u8,
		rs: u8,
		offset: i16,
	},
	Lwc1 {
		ft: u8,
		rs: u8,
		offset: i16,
	},
	Swc1 {
		ft: u8,
		rs: u8,
		offset: i16,
	},
	Lqc2 {
		ft: u8,
		rs: u8,
		offset: i16,
	},
	Sqc2 {
		ft: u8,
		rs: u8,
		offset: i16,
	},
	// System
	Syscall {
		code: u32,
	},
	Break {
		code: u32,
	},
	Sync {
		stype: u8,
	},
	Cache {
		op: u8,
		rs: u8,
		offset: i16,
	},
	Pref {
		hint: u8,
		rs: u8,
		offset: i16,
	},
	// R5900 MMI 128-bit SIMD
	Mmi {
		funct: u8,
		sub: u8,
		rd: u8,
		rs: u8,
		rt: u8,
	},
	// COP0 System Control
	Mfc0 {
		rt: u8,
		rd: u8,
		sel: u8,
	},
	Mtc0 {
		rt: u8,
		rd: u8,
		sel: u8,
	},
	/// `BC0F`, `BC0T`, `BC0FL`, `BC0TL`: branch on `CPCOND0`, the DMA controller's condition.
	Bc0 {
		likely: bool,
		on_true: bool,
		offset: i16,
	},
	Cop0Op {
		raw: u32,
	},
	// COP1 Single-Precision FPU
	Mfc1 {
		rt: u8,
		fs: u8,
	},
	Mtc1 {
		rt: u8,
		fs: u8,
	},
	Cfc1 {
		rt: u8,
		fs: u8,
	},
	Ctc1 {
		rt: u8,
		fs: u8,
	},
	Bc1 {
		likely: bool,
		on_true: bool,
		offset: i16,
	},
	FpuOp {
		fmt: u8,
		funct: u8,
		fd: u8,
		fs: u8,
		ft: u8,
	},
	// COP2 VU0 Macro-mode
	Cop2Op {
		raw: u32,
	},
	// Unrecognized / data word
	Unknown {
		raw: u32,
	},
}

impl Instr {
	/// True for control-flow transfer instructions that execute a following branch delay slot.
	#[must_use]
	pub const fn has_delay_slot(self) -> bool {
		matches!(
			self,
			Self::J { .. }
				| Self::Jal { .. }
				| Self::Jr { .. }
				| Self::Jalr { .. }
				| Self::Beq { .. }
				| Self::Bne { .. }
				| Self::Blez { .. }
				| Self::Bgtz { .. }
				| Self::Beql { .. }
				| Self::Bnel { .. }
				| Self::Blezl { .. }
				| Self::Bgtzl { .. }
				| Self::Bltz { .. }
				| Self::Bgez { .. }
				| Self::Bltzl { .. }
				| Self::Bgezl { .. }
				| Self::Bltzal { .. }
				| Self::Bgezal { .. }
				| Self::Bc1 { .. }
				| Self::Bc0 { .. }
		) || matches!(self, Self::Cop2Op { raw } if (raw >> 21) & 0x1F == 0x08) // BC2x
	}

	/// True when this instruction terminates a basic block unconditionally (`JR $ra`, `J`, etc.).
	#[must_use]
	pub const fn is_unconditional_branch(self) -> bool {
		matches!(self, Self::J { .. } | Self::Jr { .. })
	}
}

/// Decodes one 32-bit little-endian MIPS R5900 instruction word.
#[must_use]
#[allow(clippy::too_many_lines, clippy::cast_possible_truncation)]
pub const fn decode(word: u32) -> Instr {
	if word == 0 {
		return Instr::Nop;
	}
	let op = ((word >> 26) & 0x3F) as u8;
	let rs = ((word >> 21) & 0x1F) as u8;
	let rt = ((word >> 16) & 0x1F) as u8;
	let rd = ((word >> 11) & 0x1F) as u8;
	let sa = ((word >> 6) & 0x1F) as u8;
	let funct = (word & 0x3F) as u8;
	let imm_u = (word & 0xFFFF) as u16;
	let imm_s = imm_u.cast_signed();
	let target = word & 0x03FF_FFFF;

	match op {
		0x00 => match funct {
			0x00 => Instr::Sll { rd, rt, sa },
			0x02 => Instr::Srl { rd, rt, sa },
			0x03 => Instr::Sra { rd, rt, sa },
			0x04 => Instr::Sllv { rd, rt, rs },
			0x06 => Instr::Srlv { rd, rt, rs },
			0x07 => Instr::Srav { rd, rt, rs },
			0x08 => Instr::Jr { rs },
			0x09 => Instr::Jalr { rd, rs },
			0x0A => Instr::Movz { rd, rs, rt },
			0x0B => Instr::Movn { rd, rs, rt },
			0x0C => Instr::Syscall {
				code: (word >> 6) & 0x000F_FFFF,
			},
			0x0D => Instr::Break {
				code: (word >> 6) & 0x000F_FFFF,
			},
			0x0F => Instr::Sync { stype: sa },
			0x10 => Instr::Mfhi { rd },
			0x11 => Instr::Mthi { rs },
			0x12 => Instr::Mflo { rd },
			0x13 => Instr::Mtlo { rs },
			0x14 => Instr::Dsllv { rd, rt, rs },
			0x16 => Instr::Dsrlv { rd, rt, rs },
			0x17 => Instr::Dsrav { rd, rt, rs },
			0x18 => Instr::Mult { rd, rs, rt },
			0x19 => Instr::Multu { rd, rs, rt },
			0x1A => Instr::Div { rs, rt },
			0x1B => Instr::Divu { rs, rt },
			0x20 => Instr::Add { rd, rs, rt },
			0x21 => Instr::Addu { rd, rs, rt },
			0x22 => Instr::Sub { rd, rs, rt },
			0x23 => Instr::Subu { rd, rs, rt },
			0x24 => Instr::And { rd, rs, rt },
			0x25 => Instr::Or { rd, rs, rt },
			0x26 => Instr::Xor { rd, rs, rt },
			0x27 => Instr::Nor { rd, rs, rt },
			0x28 => Instr::Mfsa { rd },
			0x29 => Instr::Mtsa { rs },
			0x2A => Instr::Slt { rd, rs, rt },
			0x2B => Instr::Sltu { rd, rs, rt },
			0x2C => Instr::Dadd { rd, rs, rt },
			0x2D => Instr::Daddu { rd, rs, rt },
			0x2E => Instr::Dsub { rd, rs, rt },
			0x2F => Instr::Dsubu { rd, rs, rt },
			0x38 => Instr::Dsll { rd, rt, sa },
			0x3A => Instr::Dsrl { rd, rt, sa },
			0x3B => Instr::Dsra { rd, rt, sa },
			0x3C => Instr::Dsll32 { rd, rt, sa },
			0x3E => Instr::Dsrl32 { rd, rt, sa },
			0x3F => Instr::Dsra32 { rd, rt, sa },
			_ => Instr::Unknown { raw: word },
		},
		0x01 => match rt {
			0x00 => Instr::Bltz { rs, offset: imm_s },
			0x01 => Instr::Bgez { rs, offset: imm_s },
			0x02 => Instr::Bltzl { rs, offset: imm_s },
			0x03 => Instr::Bgezl { rs, offset: imm_s },
			0x10 => Instr::Bltzal { rs, offset: imm_s },
			0x11 => Instr::Bgezal { rs, offset: imm_s },
			0x18 => Instr::Mtsab { rs, imm: imm_u },
			0x19 => Instr::Mtsah { rs, imm: imm_u },
			_ => Instr::Unknown { raw: word },
		},
		0x02 => Instr::J { target },
		0x03 => Instr::Jal { target },
		0x04 => Instr::Beq {
			rs,
			rt,
			offset: imm_s,
		},
		0x05 => Instr::Bne {
			rs,
			rt,
			offset: imm_s,
		},
		0x06 => Instr::Blez { rs, offset: imm_s },
		0x07 => Instr::Bgtz { rs, offset: imm_s },
		0x08 => Instr::Addi { rt, rs, imm: imm_s },
		0x09 => Instr::Addiu { rt, rs, imm: imm_s },
		0x0A => Instr::Slti { rt, rs, imm: imm_s },
		0x0B => Instr::Sltiu { rt, rs, imm: imm_s },
		0x0C => Instr::Andi { rt, rs, imm: imm_u },
		0x0D => Instr::Ori { rt, rs, imm: imm_u },
		0x0E => Instr::Xori { rt, rs, imm: imm_u },
		0x0F => Instr::Lui { rt, imm: imm_u },
		0x10 => match rs {
			0x00 => Instr::Mfc0 {
				rt,
				rd,
				sel: (word & 0x07) as u8,
			},
			0x04 => Instr::Mtc0 {
				rt,
				rd,
				sel: (word & 0x07) as u8,
			},
			0x08 if rt < 4 => Instr::Bc0 {
				likely: (rt & 0x02) != 0,
				on_true: (rt & 0x01) != 0,
				offset: imm_s,
			},
			_ => Instr::Cop0Op { raw: word },
		},
		0x11 => match rs {
			0x00 => Instr::Mfc1 { rt, fs: rd },
			0x02 => Instr::Cfc1 { rt, fs: rd },
			0x04 => Instr::Mtc1 { rt, fs: rd },
			0x06 => Instr::Ctc1 { rt, fs: rd },
			0x08 => Instr::Bc1 {
				likely: (rt & 0x02) != 0,
				on_true: (rt & 0x01) != 0,
				offset: imm_s,
			},
			0x10 | 0x14 => Instr::FpuOp {
				fmt: rs,
				funct,
				fd: sa,
				fs: rd,
				ft: rt,
			},
			_ => Instr::Unknown { raw: word },
		},
		0x12 => Instr::Cop2Op { raw: word },
		0x14 => Instr::Beql {
			rs,
			rt,
			offset: imm_s,
		},
		0x15 => Instr::Bnel {
			rs,
			rt,
			offset: imm_s,
		},
		0x16 => Instr::Blezl { rs, offset: imm_s },
		0x17 => Instr::Bgtzl { rs, offset: imm_s },
		0x18 => Instr::Daddi { rt, rs, imm: imm_s },
		0x19 => Instr::Daddiu { rt, rs, imm: imm_s },
		0x1A => Instr::Ldl {
			rt,
			rs,
			offset: imm_s,
		},
		0x1B => Instr::Ldr {
			rt,
			rs,
			offset: imm_s,
		},
		0x1C => Instr::Mmi {
			funct,
			sub: sa,
			rd,
			rs,
			rt,
		},
		0x1E => Instr::Lq {
			rt,
			rs,
			offset: imm_s,
		},
		0x1F => Instr::Sq {
			rt,
			rs,
			offset: imm_s,
		},
		0x20 => Instr::Lb {
			rt,
			rs,
			offset: imm_s,
		},
		0x21 => Instr::Lh {
			rt,
			rs,
			offset: imm_s,
		},
		0x22 => Instr::Lwl {
			rt,
			rs,
			offset: imm_s,
		},
		0x23 => Instr::Lw {
			rt,
			rs,
			offset: imm_s,
		},
		0x24 => Instr::Lbu {
			rt,
			rs,
			offset: imm_s,
		},
		0x25 => Instr::Lhu {
			rt,
			rs,
			offset: imm_s,
		},
		0x26 => Instr::Lwr {
			rt,
			rs,
			offset: imm_s,
		},
		0x27 => Instr::Lwu {
			rt,
			rs,
			offset: imm_s,
		},
		0x28 => Instr::Sb {
			rt,
			rs,
			offset: imm_s,
		},
		0x29 => Instr::Sh {
			rt,
			rs,
			offset: imm_s,
		},
		0x2A => Instr::Swl {
			rt,
			rs,
			offset: imm_s,
		},
		0x2B => Instr::Sw {
			rt,
			rs,
			offset: imm_s,
		},
		0x2C => Instr::Sdl {
			rt,
			rs,
			offset: imm_s,
		},
		0x2D => Instr::Sdr {
			rt,
			rs,
			offset: imm_s,
		},
		0x2E => Instr::Swr {
			rt,
			rs,
			offset: imm_s,
		},
		0x2F => Instr::Cache {
			op: rt,
			rs,
			offset: imm_s,
		},
		0x31 => Instr::Lwc1 {
			ft: rt,
			rs,
			offset: imm_s,
		},
		0x33 => Instr::Pref {
			hint: rt,
			rs,
			offset: imm_s,
		},
		0x36 => Instr::Lqc2 {
			ft: rt,
			rs,
			offset: imm_s,
		},
		0x37 => Instr::Ld {
			rt,
			rs,
			offset: imm_s,
		},
		0x39 => Instr::Swc1 {
			ft: rt,
			rs,
			offset: imm_s,
		},
		0x3E => Instr::Sqc2 {
			ft: rt,
			rs,
			offset: imm_s,
		},
		0x3F => Instr::Sd {
			rt,
			rs,
			offset: imm_s,
		},
		_ => Instr::Unknown { raw: word },
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn decodes_core_r5900_instructions() {
		assert_eq!(decode(0x0000_0000), Instr::Nop);
		assert_eq!(decode(0x03E0_0008), Instr::Jr { rs: 31 });
		assert_eq!(
			decode(0x27BD_FFE0),
			Instr::Addiu {
				rt: 29,
				rs: 29,
				imm: -32
			}
		);
		assert_eq!(
			decode(0x7BA4_0010),
			Instr::Lq {
				rt: 4,
				rs: 29,
				offset: 16
			}
		);
		assert_eq!(
			decode(0x7FA4_0010),
			Instr::Sq {
				rt: 4,
				rs: 29,
				offset: 16
			}
		);
		assert!(matches!(decode(0x0000_000C), Instr::Syscall { code: 0 }));
	}
}
