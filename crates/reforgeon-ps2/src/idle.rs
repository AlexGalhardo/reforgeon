//! Fast-forwards guest busy-wait loops without changing what the guest observes.
//!
//! A loop whose iteration only reads memory and leaves every register as it found it repeats
//! identically until an event changes what it reads. Once one iteration proves that, whole
//! iterations are accounted for in cycles instead of being executed, up to the event check
//! that pure interpretation would have used to act. Registers, memory, cycle counts and the
//! cycle of every event stay exactly as if each instruction had run; only
//! `executed_instructions` counts fewer.

use crate::ee::EeState;
use crate::r5900::{Instr, decode};

/// Longest loop iteration, in executed instructions, that is considered a busy wait.
const MAX_LOOP_INSTRUCTIONS: usize = 128;
/// Back edges to the same address seen before an iteration is probed, so that loops doing
/// real work pay for the probe only rarely.
const PROBE_AFTER: u32 = 64;
/// A control transfer going back at most this many bytes counts as a loop back edge.
pub(crate) const MAX_BACK_EDGE: u32 = 1024;

/// The loop currently being watched.
#[derive(Debug, Clone, Default)]
pub(crate) struct IdleLoop {
	/// Execute every iteration, to compare the two paths in tests.
	pub(crate) disabled: bool,
	head: u32,
	hits: u32,
	proof: Option<Proof>,
}

/// An unbroken run of the proven iteration.
#[derive(Debug, Clone, Copy)]
struct Proof {
	/// Cycle from which the guest has run nothing else.
	since: u64,
	/// Cycle at which the next probe starts if it still has not.
	next_start: u64,
}

impl EeState {
	/// Called when control moved backwards to `self.pc`.
	pub(crate) fn on_back_edge(&mut self) {
		if self.events.in_interrupt || self.events.idle_loop.disabled {
			return;
		}
		let head = self.pc;
		if head != self.events.idle_loop.head {
			self.events.idle_loop.head = head;
			self.events.idle_loop.hits = 0;
			self.events.idle_loop.proof = None;
			return;
		}
		if self.events.idle_loop.hits < PROBE_AFTER {
			self.events.idle_loop.hits += 1;
			return;
		}
		self.probe_idle_loop();
	}

	/// Interprets one iteration and, if it changed nothing, skips the ones that follow.
	/// Every instruction it runs is run exactly as `step` would, so giving up is always safe.
	/// Kept out of line: its 1.5 KiB of locals would otherwise become the frame of `step`.
	#[inline(never)]
	fn probe_idle_loop(&mut self) {
		let head = self.pc;
		let before = self.gpr;
		let start = self.cycles;
		// Cycle offset, from the loop head, at which each step of the iteration starts.
		let mut offsets = [0u64; MAX_LOOP_INSTRUCTIONS];
		let mut steps = 0;
		loop {
			// An event check is due: `step` must take it from here.
			if self.cycles >= self.events.next_event {
				return;
			}
			let pc = self.pc;
			let instr = decode(self.read_u32(pc));
			if steps == MAX_LOOP_INSTRUCTIONS || !self.is_repeatable(instr, pc) {
				self.events.idle_loop.hits = 0;
				return;
			}
			offsets[steps] = self.cycles - start;
			steps += 1;
			self.cycles += 1;
			self.executed_instructions += 1;
			let _ = self.execute_one(instr, pc, pc.wrapping_add(4));
			if self.pc == head {
				break;
			}
		}
		if self.gpr != before {
			self.events.idle_loop.hits = 0;
			return;
		}
		// The first proof only skips to the next check. A check made after it, with the loop
		// still unbroken, shows that no earlier write left anything to act on.
		let since = match self.events.idle_loop.proof {
			Some(proof) if proof.next_start == start => proof.since,
			_ => start,
		};
		let period = self.cycles - start;
		self.skip_iterations(&offsets[..steps], period, since);
		self.events.idle_loop.proof = Some(Proof {
			since,
			next_start: self.cycles + period,
		});
	}

	/// Whether `instr` at `pc` can only change general registers and `pc`, and reads nothing
	/// that changes just because time passes.
	fn is_repeatable(&self, instr: Instr, pc: u32) -> bool {
		if instr.has_delay_slot() {
			let branch = matches!(
				instr,
				Instr::J { .. }
					| Instr::Beq { .. }
					| Instr::Bne { .. }
					| Instr::Blez { .. }
					| Instr::Bgtz { .. }
					| Instr::Beql { .. }
					| Instr::Bnel { .. }
					| Instr::Blezl { .. }
					| Instr::Bgtzl { .. }
					| Instr::Bltz { .. }
					| Instr::Bgez { .. }
					| Instr::Bltzl { .. }
					| Instr::Bgezl { .. }
					| Instr::Bc1 { .. }
			);
			let slot = decode(self.read_u32(pc.wrapping_add(4)));
			return branch && !slot.has_delay_slot() && self.is_repeatable(slot, pc);
		}
		match instr {
			Instr::Lb { rs, offset, .. }
			| Instr::Lbu { rs, offset, .. }
			| Instr::Lh { rs, offset, .. }
			| Instr::Lhu { rs, offset, .. }
			| Instr::Lw { rs, offset, .. }
			| Instr::Lwu { rs, offset, .. }
			| Instr::Ld { rs, offset, .. }
			| Instr::Lq { rs, offset, .. } => {
				let addr = self
					.gpr_u32(rs)
					.wrapping_add(i32::from(offset).cast_unsigned());
				// The timers' counters are the only readable registers that follow the clock.
				!(0x1000_0000..=0x1000_1830).contains(&(addr & 0x1FFF_FFFF))
			}
			Instr::Nop
			| Instr::Sync { .. }
			| Instr::Add { .. }
			| Instr::Addu { .. }
			| Instr::Sub { .. }
			| Instr::Subu { .. }
			| Instr::Dadd { .. }
			| Instr::Daddu { .. }
			| Instr::Dsub { .. }
			| Instr::Dsubu { .. }
			| Instr::And { .. }
			| Instr::Or { .. }
			| Instr::Xor { .. }
			| Instr::Nor { .. }
			| Instr::Slt { .. }
			| Instr::Sltu { .. }
			| Instr::Movz { .. }
			| Instr::Movn { .. }
			| Instr::Sll { .. }
			| Instr::Srl { .. }
			| Instr::Sra { .. }
			| Instr::Sllv { .. }
			| Instr::Srlv { .. }
			| Instr::Srav { .. }
			| Instr::Dsll { .. }
			| Instr::Dsrl { .. }
			| Instr::Dsra { .. }
			| Instr::Dsll32 { .. }
			| Instr::Dsrl32 { .. }
			| Instr::Dsra32 { .. }
			| Instr::Dsllv { .. }
			| Instr::Dsrlv { .. }
			| Instr::Dsrav { .. }
			| Instr::Addi { .. }
			| Instr::Addiu { .. }
			| Instr::Daddi { .. }
			| Instr::Daddiu { .. }
			| Instr::Slti { .. }
			| Instr::Sltiu { .. }
			| Instr::Andi { .. }
			| Instr::Ori { .. }
			| Instr::Xori { .. }
			| Instr::Lui { .. } => true,
			_ => false,
		}
	}

	/// Accounts for the iterations of a proven busy wait. `offsets` are the step boundaries of
	/// one iteration of `period` cycles, starting at the current cycle; the guest has run only
	/// that iteration since cycle `since`.
	fn skip_iterations(&mut self, offsets: &[u64], period: u64, since: u64) {
		let now = self.cycles;
		let mut check = self.events.next_event;
		if check <= now {
			return;
		}
		let horizon = self.event_horizon(since);
		// Walk the event checks that could not act, exactly where `step` would make them.
		loop {
			// The first step starting at or after `check` is the one that makes it.
			let (whole, rest) = ((check - now) / period, (check - now) % period);
			let next_offset = offsets.partition_point(|&offset| offset < rest);
			let at = now + whole * period + offsets.get(next_offset).copied().unwrap_or(period);
			if at >= horizon {
				break;
			}
			if self.dma_overdue(at) {
				// Interrupts are off, so every step checks and none can act before the horizon.
				check = horizon;
				break;
			}
			check = self.next_event_after(at);
		}
		self.cycles = now + (check - now) / period * period;
		self.events.next_event = check;
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ee::{DmacHandler, IntcHandler, KernelAlarm, StepOutcome};

	const CODE: u32 = 0x0010_0000;
	const HANDLER: u32 = 0x0011_0000;

	fn load(ee: &mut EeState, at: u32, words: &[u32]) {
		for (address, word) in (at..).step_by(4).zip(words) {
			ee.write_u32(address, *word);
		}
	}

	/// `lui t0, 0x20; loop: lw t1, offset(t0); beq t1, zero, loop; nop...; break`, with a
	/// handler that stores one at the polled address.
	fn waiting(offset: u16, padding: usize) -> EeState {
		let mut ee = EeState::new();
		let mut program = vec![0x3C08_0020, 0x8D09_0000 | u32::from(offset)];
		let back = u32::try_from(padding + 2).expect("short loop");
		program.extend(std::iter::repeat_n(0, padding));
		program.push(0x1120_0000 | (0x1_0000 - back)); // beq t1, zero, loop
		program.push(0); // delay slot
		program.push(0x0000_000D); // break
		load(&mut ee, CODE, &program);
		// lui t2, 0x20; ori t3, zero, 1; sw t3, offset(t2); jr ra; nop
		load(
			&mut ee,
			HANDLER,
			&[
				0x3C0A_0020,
				0x340B_0001,
				0xAD4B_0000 | u32::from(offset),
				0x03E0_0008,
				0,
			],
		);
		ee.pc = CODE;
		ee
	}

	fn on_vblank(ee: &mut EeState) {
		ee.kernel.intc_handlers.push(IntcHandler {
			id: 1,
			cause: 2,
			func: HANDLER,
			arg: 0,
			gp: 0,
		});
		ee.kernel.intc_enabled_mask = 1 << 2;
	}

	/// Runs both paths to every vertical blank and to the end, comparing all the guest sees,
	/// and returns how many instructions each one executed.
	fn compare(build: impl Fn() -> EeState, fields: u64) -> (u64, u64) {
		let mut plain = build();
		plain.events.idle_loop.disabled = true;
		let mut skipping = build();
		for field in 1..=fields {
			let done = |ee: &mut EeState| loop {
				if ee.gs.frames_presented >= field {
					return false;
				}
				if ee.step() == StepOutcome::Halt {
					return true;
				}
			};
			let halted = done(&mut skipping);
			// One `step` of the skipping path may cover many instructions, so the plain one
			// catches up to the same cycle.
			let mut plain_halted = done(&mut plain);
			while !plain_halted && plain.cycles < skipping.cycles {
				plain_halted = plain.step() == StepOutcome::Halt;
			}
			assert_eq!(plain_halted, halted, "field {field}");
			assert_eq!(skipping.pc, plain.pc, "field {field}");
			assert_eq!(skipping.gpr, plain.gpr, "field {field}");
			assert_eq!(skipping.cycles, plain.cycles, "field {field}");
			assert_eq!(skipping.intc_stat, plain.intc_stat, "field {field}");
			assert_eq!(skipping.gs.csr, plain.gs.csr, "field {field}");
			assert_eq!(skipping.timer_mode, plain.timer_mode, "field {field}");
			for timer in 0..4 {
				assert_eq!(skipping.timer_value(timer), plain.timer_value(timer));
			}
			assert_eq!(
				(
					skipping.kernel.intc_irqs_fired,
					skipping.kernel.dmac_irqs_fired
				),
				(plain.kernel.intc_irqs_fired, plain.kernel.dmac_irqs_fired)
			);
			assert!(skipping.ram == plain.ram, "field {field}");
			if halted {
				break;
			}
		}
		(plain.executed_instructions, skipping.executed_instructions)
	}

	#[test]
	fn a_wait_for_a_vblank_handler_ends_at_the_same_cycle() {
		let (plain, skipped) = compare(
			|| {
				let mut ee = waiting(0, 0);
				on_vblank(&mut ee);
				ee
			},
			2,
		);
		assert!(skipped * 20 < plain, "{skipped} of {plain}");
	}

	#[test]
	fn a_long_wait_loop_is_skipped_too() {
		let (plain, skipped) = compare(
			|| {
				let mut ee = waiting(4, 70);
				on_vblank(&mut ee);
				ee
			},
			2,
		);
		assert!(skipped * 10 < plain, "{skipped} of {plain}");
	}

	#[test]
	fn timer_interrupts_and_alarms_arrive_on_time_during_a_wait() {
		compare(
			|| {
				let mut ee = waiting(0, 3);
				ee.kernel.intc_handlers.push(IntcHandler {
					id: 1,
					cause: 9,
					func: HANDLER,
					arg: 0,
					gp: 0,
				});
				ee.kernel.intc_enabled_mask = 1 << 9;
				ee.write_u32(0x1000_0020, 40_000); // T0_COMP
				ee.write_u32(0x1000_0010, 0x0181); // CUE | CMPE, bus clock / 16
				ee
			},
			2,
		);
		compare(
			|| {
				let mut ee = waiting(0, 1);
				ee.kernel.alarms.push(KernelAlarm {
					id: 1,
					time: 1,
					due: 1_000_003,
					func: HANDLER,
					arg: 0,
					gp: 0,
				});
				ee
			},
			2,
		);
	}

	#[test]
	fn the_cycle_of_every_wake_up_is_the_same_whatever_the_phase_of_the_loop() {
		for padding in [0, 1, 2, 5, 11, 30] {
			for delay in 0..40 {
				let (plain, skipped) = compare(
					|| {
						let mut ee = waiting(0, padding);
						ee.kernel.alarms.push(KernelAlarm {
							id: 1,
							time: 1,
							due: 20_000 + delay * 7,
							func: HANDLER,
							arg: 0,
							gp: 0,
						});
						ee
					},
					1,
				);
				assert!(skipped < plain, "padding {padding}, delay {delay}");
			}
		}
	}

	#[test]
	fn a_dma_completion_reaches_its_handler_on_time_during_a_wait() {
		compare(
			|| {
				let mut ee = waiting(0, 0);
				ee.kernel.dmac_handlers.push(DmacHandler {
					id: 1,
					channel: 2,
					func: HANDLER,
					arg: 0,
					gp: 0,
				});
				ee.kernel.dmac_enabled_mask = 1 << 2;
				ee.raise_dmac(2);
				ee
			},
			1,
		);
	}

	#[test]
	fn a_wait_with_interrupts_disabled_stays_exact() {
		compare(
			|| {
				let mut ee = waiting(0, 0);
				on_vblank(&mut ee);
				ee.cop0[12] = 0;
				ee.raise_dmac(2);
				ee
			},
			2,
		);
	}

	#[test]
	fn polling_a_status_register_stays_exact() {
		// lui t0, 0x1000; ori t0, t0, 0xF000; loop: lw t1, 0(t0); andi t1, t1, 4;
		// beq t1, zero, loop; nop; break
		let (plain, skipped) = compare(
			|| {
				let mut ee = EeState::new();
				load(
					&mut ee,
					CODE,
					&[
						0x3C08_1000,
						0x3508_F000,
						0x8D09_0000,
						0x3129_0004,
						0x1120_FFFD,
						0,
						0x0000_000D,
					],
				);
				ee.pc = CODE;
				ee
			},
			2,
		);
		assert!(skipped <= plain);
	}

	/// `DI`, clear `VBLANK_S`, `EI`, then poll it while a handler for it is installed: the
	/// pattern only ends because the bit can be read before the interrupt is taken.
	#[test]
	fn a_poll_for_a_cause_that_has_a_handler_reads_it_before_the_interrupt() {
		let build = || {
			let mut ee = EeState::new();
			load(
				&mut ee,
				CODE,
				&[
					0x4200_0039, // di
					0x3C03_1000, // lui v1, 0x1000
					0x3463_F000, // ori v1, v1, 0xF000
					0x2404_0004, // addiu a0, zero, 4
					0xAC64_0000, // sw a0, 0(v1)
					0x4200_0038, // ei
					0x8C62_0000, // loop: lw v0, 0(v1)
					0x3042_0004, // andi v0, v0, 4
					0x0000_0000, // nop
					0x0000_0000, // nop
					0x1040_FFFB, // beq v0, zero, loop
					0x0000_0000, // nop
					0x0000_000D, // break
				],
			);
			load(&mut ee, HANDLER, &[0x03E0_0008, 0]); // jr ra; nop
			on_vblank(&mut ee);
			ee.pc = CODE;
			ee
		};
		compare(build, 2);
		let mut ee = build();
		while ee.step() != StepOutcome::Halt {
			assert!(ee.gs.frames_presented < 2, "the poll missed the blank");
		}
		assert_eq!(ee.gs.frames_presented, 1);
		ee.ram[0x0010_0030..0x0010_0034].copy_from_slice(&0u32.to_le_bytes());
		for _ in 0..64 {
			ee.step();
		}
		assert_eq!(ee.kernel.intc_irqs_fired, 1, "the handler still runs");
	}

	#[test]
	fn loops_that_do_work_or_watch_a_timer_run_every_instruction() {
		// A countdown, a store and a poll of `T0_COUNT`, each followed by `break`.
		let programs: [&[u32]; 3] = [
			// ori t0, zero, 5000; loop: addiu t0, t0, -1; bne t0, zero, loop; nop
			&[0x3408_1388, 0x2508_FFFF, 0x1500_FFFE, 0, 0x0000_000D],
			// lui t1, 0x20; ori t0, zero, 5000; loop: sw t0, 0(t1); addiu t0, t0, -1;
			// bne t0, zero, loop; nop
			&[
				0x3C09_0020,
				0x3408_1388,
				0xAD28_0000,
				0x2508_FFFF,
				0x1500_FFFD,
				0,
				0x0000_000D,
			],
			// lui t0, 0x1000; loop: lw t1, 0(t0); sltiu t1, t1, 3000; bne t1, zero, loop; nop
			&[
				0x3C08_1000,
				0x8D09_0000,
				0x2D29_0BB8,
				0x1520_FFFD,
				0,
				0x0000_000D,
			],
		];
		for program in programs {
			let (plain, skipped) = compare(
				|| {
					let mut ee = EeState::new();
					load(&mut ee, CODE, program);
					ee.write_u32(0x1000_0010, 0x0080); // CUE, bus clock
					ee.pc = CODE;
					ee
				},
				2,
			);
			assert_eq!(skipped, plain);
		}
	}
}
