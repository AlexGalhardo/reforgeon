//! `R3000A` interpreter of the I/O processor: MIPS-I with its load and branch delay slots.
//!
//! The kernel is not emulated instruction by instruction: an import stub holds a reserved
//! opcode that leaves the interpreter, and the kernel answers in Rust.

use super::bus::Bus;

/// Primary opcode the `R3000A` does not define; the low 26 bits name a kernel entry.
pub(crate) const HLE_OPCODE: u32 = 0x3F;

/// `Status.IEc`, the current interrupt enable.
pub(crate) const STATUS_IEC: u32 = 0x0000_0001;

/// Why the interpreter stopped after an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit {
	Continue,
	/// The kernel entry with this index was reached.
	Kernel(u32),
	Syscall,
	Break,
	/// An access or instruction the processor cannot perform, at this address.
	Fault(u32),
}

/// Registers of one `R3000A` context.
#[derive(Debug, Clone, Default)]
pub(crate) struct Cpu {
	pub gpr: [u32; 32],
	pub hi: u32,
	pub lo: u32,
	pub pc: u32,
	/// Address that follows `pc`; a branch changes this one, which makes the delay slot.
	pub next_pc: u32,
	/// A loaded value that reaches its register after the next instruction.
	load: Option<(u8, u32)>,
	pub status: u32,
	pub cause: u32,
	pub epc: u32,
}

const fn field(word: u32, shift: u32) -> u8 {
	((word >> shift) & 31) as u8
}

fn immediate(word: u32) -> u32 {
	#[expect(
		clippy::cast_possible_truncation,
		reason = "the low half is the immediate"
	)]
	let low = word as u16;
	i32::from(low.cast_signed()).cast_unsigned()
}

impl Cpu {
	/// Continues at `address`, outside any delay slot.
	pub(crate) const fn jump(&mut self, address: u32) {
		self.pc = address;
		self.next_pc = address.wrapping_add(4);
	}

	/// Delivers a load still in flight, before the registers are read from outside.
	pub(crate) fn settle(&mut self) {
		if let Some((register, value)) = self.load.take() {
			self.set(register, value);
		}
	}

	pub(crate) fn reg(&self, index: u8) -> u32 {
		self.gpr[usize::from(index & 31)]
	}

	pub(crate) fn set(&mut self, index: u8, value: u32) {
		self.gpr[usize::from(index & 31)] = value;
		self.gpr[0] = 0;
	}

	fn branch(&mut self, word: u32) {
		// Relative to the delay slot, which is where `pc` already points.
		self.next_pc = self.pc.wrapping_add(immediate(word) << 2);
	}

	/// Runs one instruction.
	pub(crate) fn step(&mut self, bus: &mut Bus<'_>) -> Exit {
		let at = self.pc;
		let Some(word) = bus.fetch(at) else {
			return Exit::Fault(at);
		};
		self.pc = self.next_pc;
		self.next_pc = self.pc.wrapping_add(4);
		let pending = self.load.take();
		let mut written = 0;
		let exit = self.execute(word, at, bus, pending, &mut written);
		// A register written by this instruction wins over the load that was in flight.
		if let Some((register, value)) = pending
			&& register != written
		{
			self.set(register, value);
		}
		exit
	}

	#[expect(clippy::too_many_lines, reason = "one arm per instruction")]
	fn execute(
		&mut self,
		word: u32,
		at: u32,
		bus: &mut Bus<'_>,
		pending: Option<(u8, u32)>,
		written: &mut u8,
	) -> Exit {
		let (rs, rt, rd, shift) = (
			field(word, 21),
			field(word, 16),
			field(word, 11),
			field(word, 6),
		);
		let (a, b) = (self.reg(rs), self.reg(rt));
		let imm = immediate(word);
		let address = a.wrapping_add(imm);
		// The link register of a taken or untaken call is the address after the delay slot.
		let link = at.wrapping_add(8);
		let mut set = |cpu: &mut Self, register: u8, value: u32| {
			cpu.set(register, value);
			*written = register;
		};
		match word >> 26 {
			0x00 => match word & 0x3F {
				0x00 => set(self, rd, b << shift),
				0x02 => set(self, rd, b >> shift),
				0x03 => set(self, rd, (b.cast_signed() >> shift).cast_unsigned()),
				0x04 => set(self, rd, b << (a & 31)),
				0x06 => set(self, rd, b >> (a & 31)),
				0x07 => set(self, rd, (b.cast_signed() >> (a & 31)).cast_unsigned()),
				0x08 => self.next_pc = a,
				0x09 => {
					set(self, rd, link);
					self.next_pc = a;
				}
				0x0C => return Exit::Syscall,
				0x0D => return Exit::Break,
				0x10 => set(self, rd, self.hi),
				0x11 => self.hi = a,
				0x12 => set(self, rd, self.lo),
				0x13 => self.lo = a,
				0x18 => {
					let product = i64::from(a.cast_signed()) * i64::from(b.cast_signed());
					self.split(product.cast_unsigned());
				}
				0x19 => self.split(u64::from(a) * u64::from(b)),
				0x1A => {
					let (a, b) = (a.cast_signed(), b.cast_signed());
					(self.lo, self.hi) = if b == 0 {
						(if a >= 0 { u32::MAX } else { 1 }, a.cast_unsigned())
					} else {
						(
							a.wrapping_div(b).cast_unsigned(),
							a.wrapping_rem(b).cast_unsigned(),
						)
					};
				}
				0x1B => {
					(self.lo, self.hi) = match (a.checked_div(b), a.checked_rem(b)) {
						(Some(q), Some(r)) => (q, r),
						_ => (u32::MAX, a),
					};
				}
				0x20 => match a.cast_signed().checked_add(b.cast_signed()) {
					Some(sum) => set(self, rd, sum.cast_unsigned()),
					None => return Exit::Fault(at),
				},
				0x21 => set(self, rd, a.wrapping_add(b)),
				0x22 => match a.cast_signed().checked_sub(b.cast_signed()) {
					Some(difference) => set(self, rd, difference.cast_unsigned()),
					None => return Exit::Fault(at),
				},
				0x23 => set(self, rd, a.wrapping_sub(b)),
				0x24 => set(self, rd, a & b),
				0x25 => set(self, rd, a | b),
				0x26 => set(self, rd, a ^ b),
				0x27 => set(self, rd, !(a | b)),
				0x2A => set(self, rd, u32::from(a.cast_signed() < b.cast_signed())),
				0x2B => set(self, rd, u32::from(a < b)),
				_ => return Exit::Fault(at),
			},
			0x01 => {
				let taken = (a.cast_signed() < 0) == (rt & 1 == 0);
				if rt & 0x1E == 0x10 {
					set(self, 31, link);
				}
				if taken {
					self.branch(word);
				}
			}
			0x02 => self.next_pc = (self.pc & 0xF000_0000) | ((word & 0x03FF_FFFF) << 2),
			0x03 => {
				set(self, 31, link);
				self.next_pc = (self.pc & 0xF000_0000) | ((word & 0x03FF_FFFF) << 2);
			}
			0x04 => {
				if a == b {
					self.branch(word);
				}
			}
			0x05 => {
				if a != b {
					self.branch(word);
				}
			}
			0x06 => {
				if a.cast_signed() <= 0 {
					self.branch(word);
				}
			}
			0x07 => {
				if a.cast_signed() > 0 {
					self.branch(word);
				}
			}
			0x08 => match a.cast_signed().checked_add(imm.cast_signed()) {
				Some(sum) => set(self, rt, sum.cast_unsigned()),
				None => return Exit::Fault(at),
			},
			0x09 => set(self, rt, address),
			0x0A => set(self, rt, u32::from(a.cast_signed() < imm.cast_signed())),
			0x0B => set(self, rt, u32::from(a < imm)),
			0x0C => set(self, rt, a & (word & 0xFFFF)),
			0x0D => set(self, rt, a | (word & 0xFFFF)),
			0x0E => set(self, rt, a ^ (word & 0xFFFF)),
			0x0F => set(self, rt, word << 16),
			0x10 => return self.coprocessor0(word, at, rs, rt, rd),
			0x20 | 0x21 | 0x23..=0x25 => {
				let (size, signed) = match word >> 26 {
					0x20 => (1, true),
					0x21 => (2, true),
					0x23 => (4, false),
					0x24 => (1, false),
					_ => (2, false),
				};
				let Some(mut value) = bus.load(address, size) else {
					return Exit::Fault(address);
				};
				if signed {
					let unused = 32 - size * 8;
					value = ((value << unused).cast_signed() >> unused).cast_unsigned();
				}
				self.load = Some((rt, value));
			}
			0x22 | 0x26 => {
				let Some(memory) = bus.load(address & !3, 4) else {
					return Exit::Fault(address);
				};
				// `lwl` and `lwr` merge with the value still on its way to the register.
				let old = match pending {
					Some((register, value)) if register == rt => value,
					_ => b,
				};
				let bits = (address & 3) * 8;
				let value = if word >> 26 == 0x22 {
					(memory << (24 - bits)) | (old & (0x00FF_FFFF >> bits))
				} else {
					(memory >> bits) | (old & !(u32::MAX >> bits))
				};
				self.load = Some((rt, value));
			}
			0x28 | 0x29 | 0x2B => {
				let size = match word >> 26 {
					0x28 => 1,
					0x29 => 2,
					_ => 4,
				};
				if bus.store(address, size, b).is_none() {
					return Exit::Fault(address);
				}
			}
			0x2A | 0x2E => {
				let aligned = address & !3;
				let Some(memory) = bus.load(aligned, 4) else {
					return Exit::Fault(address);
				};
				let bits = (address & 3) * 8;
				let value = if word >> 26 == 0x2A {
					(b >> (24 - bits)) | (memory & !(u32::MAX >> (24 - bits)))
				} else {
					(b << bits) | (memory & !(u32::MAX << bits))
				};
				if bus.store(aligned, 4, value).is_none() {
					return Exit::Fault(address);
				}
			}
			HLE_OPCODE => return Exit::Kernel(word & 0x03FF_FFFF),
			_ => return Exit::Fault(at),
		}
		Exit::Continue
	}

	#[expect(clippy::cast_possible_truncation, reason = "the two halves of HI/LO")]
	fn split(&mut self, product: u64) {
		self.lo = product as u32;
		self.hi = (product >> 32) as u32;
	}

	/// `mfc0`, `mtc0` and `rfe`; `mfc0` has a load delay like a memory load.
	fn coprocessor0(&mut self, word: u32, at: u32, rs: u8, rt: u8, rd: u8) -> Exit {
		match rs {
			0x00 => {
				let value = match rd {
					12 => self.status,
					13 => self.cause,
					14 => self.epc,
					// `PRId` of the IOP's processor.
					15 => 0x1F,
					_ => 0,
				};
				self.load = Some((rt, value));
			}
			0x04 => match rd {
				12 => self.status = self.reg(rt),
				13 => self.cause = self.reg(rt),
				14 => self.epc = self.reg(rt),
				_ => {}
			},
			0x10 if word & 0x3F == 0x10 => {
				self.status = (self.status & !0x0F) | ((self.status >> 2) & 0x0F);
			}
			_ => return Exit::Fault(at),
		}
		Exit::Continue
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::iop::asm::*;
	use crate::iop::bus::Io;

	/// Runs `program` from address 0x1000 until its `break`.
	fn run(program: &[u32], setup: impl FnOnce(&mut Cpu, &mut Vec<u8>)) -> (Cpu, Vec<u8>) {
		let mut ram = vec![0u8; 2 * 1024 * 1024];
		for (i, word) in program.iter().enumerate() {
			ram[0x1000 + i * 4..][..4].copy_from_slice(&word.to_le_bytes());
		}
		let mut cpu = Cpu::default();
		cpu.jump(0x1000);
		setup(&mut cpu, &mut ram);
		let mut io = Io::default();
		let mut bus = Bus {
			ram: &mut ram,
			io: &mut io,
		};
		for _ in 0..1000 {
			match cpu.step(&mut bus) {
				Exit::Continue => {}
				Exit::Break => return (cpu, ram),
				other => panic!("{other:?} at {:#X}", cpu.pc),
			}
		}
		panic!("the program did not end");
	}

	#[test]
	fn the_instruction_after_a_branch_runs_before_the_target() {
		let (cpu, _) = run(
			&[
				beq(0, 0, 2),
				addiu(T0, 0, 1), // delay slot
				addiu(T1, 0, 1), // skipped
				jal(0x1018),
				addiu(T2, RA, 0), // sees the new link register
				BREAK,
				addu(T3, RA, 0),
				BREAK,
			],
			|_, _| {},
		);
		assert_eq!((cpu.reg(T0), cpu.reg(T1)), (1, 0));
		assert_eq!(cpu.reg(RA), 0x1014);
		assert_eq!(cpu.reg(T2), 0x1014);
		assert_eq!(cpu.reg(T3), 0x1014);
	}

	#[test]
	fn a_loaded_value_arrives_one_instruction_late() {
		let (cpu, _) = run(
			&[
				lw(T0, 0, 0x100),
				addu(T1, T0, 0), // still the old value
				addu(T2, T0, 0),
				lw(T3, 0, 0x100),
				addiu(T3, 0, 9), // the direct write wins
				NOP,
				BREAK,
			],
			|cpu, ram| {
				cpu.set(T0, 7);
				ram[0x100..0x104].copy_from_slice(&42u32.to_le_bytes());
			},
		);
		assert_eq!((cpu.reg(T1), cpu.reg(T2), cpu.reg(T3)), (7, 42, 9));
	}

	#[test]
	fn unaligned_words_are_assembled_and_stored_in_two_halves() {
		let (cpu, ram) = run(
			&[
				lwr(T0, 0, 0x101),
				lwl(T0, 0, 0x104),
				NOP,
				swr(T0, 0, 0x201),
				swl(T0, 0, 0x204),
				BREAK,
			],
			|_, ram| ram[0x100..0x108].copy_from_slice(&[0, 0x11, 0x22, 0x33, 0x44, 0, 0, 0]),
		);
		assert_eq!(cpu.reg(T0), 0x4433_2211);
		assert_eq!(&ram[0x200..0x206], [0, 0x11, 0x22, 0x33, 0x44, 0]);
	}

	#[test]
	fn arithmetic_shifts_multiply_and_divide() {
		let (cpu, ram) = run(
			&[
				lui(T0, 0x8000),
				sra(T1, T0, 4),
				srl(T2, T0, 4),
				addiu(T3, 0, -7),
				addiu(T4, 0, 2),
				mult(T3, T4),
				mflo(T5),
				mfhi(T6),
				div(T3, T4),
				mflo(T7),
				sltu(T8, T3, T4),
				slt(T9, T3, T4),
				sh(T3, 0, 0x300),
				BREAK,
			],
			|_, _| {},
		);
		assert_eq!(
			(cpu.reg(T1), cpu.reg(T2)),
			(0xF800_0000, 0x0800_0000),
			"shifts"
		);
		assert_eq!(cpu.reg(T5).cast_signed(), -14);
		assert_eq!(cpu.reg(T6), u32::MAX);
		assert_eq!(cpu.reg(T7).cast_signed(), -3);
		assert_eq!((cpu.reg(T8), cpu.reg(T9)), (0, 1));
		assert_eq!(&ram[0x300..0x304], [0xF9, 0xFF, 0, 0]);
	}

	#[test]
	fn bad_addresses_and_unknown_instructions_stop_the_processor() {
		for program in [
			[lw(T0, 0, 2), NOP],
			[lui(T0, 0x7000), lw(T1, T0, 0)],
			[0x7000_0000, NOP],
		] {
			let mut ram = vec![0u8; 2 * 1024 * 1024];
			for (i, word) in program.iter().enumerate() {
				ram[i * 4..][..4].copy_from_slice(&word.to_le_bytes());
			}
			let mut io = Io::default();
			let mut bus = Bus {
				ram: &mut ram,
				io: &mut io,
			};
			let mut cpu = Cpu::default();
			cpu.jump(0);
			let exits = [cpu.step(&mut bus), cpu.step(&mut bus)];
			assert!(
				exits.iter().any(|e| matches!(e, Exit::Fault(_))),
				"{program:X?}: {exits:?}"
			);
		}
	}
}
