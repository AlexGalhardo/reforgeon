//! Instruction encoders for the programs tests assemble.

#![allow(
	dead_code,
	reason = "a small assembler; not every test uses every encoder"
)]

pub(crate) const V0: u8 = 2;
pub(crate) const V1: u8 = 3;
pub(crate) const A0: u8 = 4;
pub(crate) const A1: u8 = 5;
pub(crate) const A2: u8 = 6;
pub(crate) const A3: u8 = 7;
pub(crate) const T0: u8 = 8;
pub(crate) const T1: u8 = 9;
pub(crate) const T2: u8 = 10;
pub(crate) const T3: u8 = 11;
pub(crate) const T4: u8 = 12;
pub(crate) const T5: u8 = 13;
pub(crate) const T6: u8 = 14;
pub(crate) const T7: u8 = 15;
pub(crate) const S0: u8 = 16;
pub(crate) const S1: u8 = 17;
pub(crate) const T8: u8 = 24;
pub(crate) const T9: u8 = 25;
pub(crate) const GP: u8 = 28;
pub(crate) const SP: u8 = 29;
pub(crate) const RA: u8 = 31;

pub(crate) const NOP: u32 = 0;
pub(crate) const BREAK: u32 = 0x0000_000D;

fn register(op: u32, rs: u8, rt: u8, rd: u8, shift: u32) -> u32 {
	(u32::from(rs) << 21) | (u32::from(rt) << 16) | (u32::from(rd) << 11) | (shift << 6) | op
}

fn immediate(op: u32, rs: u8, rt: u8, value: i32) -> u32 {
	(op << 26) | (u32::from(rs) << 21) | (u32::from(rt) << 16) | (value.cast_unsigned() & 0xFFFF)
}

pub(crate) fn sll(rd: u8, rt: u8, n: u32) -> u32 {
	register(0x00, 0, rt, rd, n)
}
pub(crate) fn srl(rd: u8, rt: u8, n: u32) -> u32 {
	register(0x02, 0, rt, rd, n)
}
pub(crate) fn sra(rd: u8, rt: u8, n: u32) -> u32 {
	register(0x03, 0, rt, rd, n)
}
pub(crate) fn jr(rs: u8) -> u32 {
	register(0x08, rs, 0, 0, 0)
}
pub(crate) fn mfhi(rd: u8) -> u32 {
	register(0x10, 0, 0, rd, 0)
}
pub(crate) fn mflo(rd: u8) -> u32 {
	register(0x12, 0, 0, rd, 0)
}
pub(crate) fn mult(rs: u8, rt: u8) -> u32 {
	register(0x18, rs, rt, 0, 0)
}
pub(crate) fn div(rs: u8, rt: u8) -> u32 {
	register(0x1A, rs, rt, 0, 0)
}
pub(crate) fn addu(rd: u8, rs: u8, rt: u8) -> u32 {
	register(0x21, rs, rt, rd, 0)
}
pub(crate) fn slt(rd: u8, rs: u8, rt: u8) -> u32 {
	register(0x2A, rs, rt, rd, 0)
}
pub(crate) fn sltu(rd: u8, rs: u8, rt: u8) -> u32 {
	register(0x2B, rs, rt, rd, 0)
}
pub(crate) fn jump(target: u32) -> u32 {
	(0x02 << 26) | ((target >> 2) & 0x03FF_FFFF)
}
pub(crate) fn jal(target: u32) -> u32 {
	(0x03 << 26) | ((target >> 2) & 0x03FF_FFFF)
}
/// `offset` in instructions, counted from the delay slot.
pub(crate) fn beq(rs: u8, rt: u8, offset: i32) -> u32 {
	immediate(0x04, rs, rt, offset)
}
pub(crate) fn bne(rs: u8, rt: u8, offset: i32) -> u32 {
	immediate(0x05, rs, rt, offset)
}
pub(crate) fn addiu(rt: u8, rs: u8, value: i32) -> u32 {
	immediate(0x09, rs, rt, value)
}
pub(crate) fn ori(rt: u8, rs: u8, value: u32) -> u32 {
	immediate(0x0D, rs, rt, (value & 0xFFFF).cast_signed())
}
pub(crate) fn lui(rt: u8, value: u32) -> u32 {
	immediate(0x0F, 0, rt, (value & 0xFFFF).cast_signed())
}
pub(crate) fn lwl(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x22, base, rt, offset)
}
pub(crate) fn lw(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x23, base, rt, offset)
}
pub(crate) fn lwr(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x26, base, rt, offset)
}
pub(crate) fn sh(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x29, base, rt, offset)
}
pub(crate) fn swl(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x2A, base, rt, offset)
}
pub(crate) fn sw(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x2B, base, rt, offset)
}
pub(crate) fn swr(rt: u8, base: u8, offset: i32) -> u32 {
	immediate(0x2E, base, rt, offset)
}
