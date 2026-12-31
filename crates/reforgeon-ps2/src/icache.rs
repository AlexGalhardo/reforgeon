//! Keeps the decoded form of recently executed instructions, so that a loop decodes each word
//! once.
//!
//! An entry is used only when its word equals the word just fetched, and decoding depends on
//! nothing but the word. Code that is overwritten, by the guest or by a DMA transfer, therefore
//! needs no invalidation.

use crate::r5900::{Instr, decode};

/// Direct-mapped by instruction address: 64 Ki entries cover 256 KiB of code.
const ENTRIES: usize = 1 << 16;

#[derive(Debug, Clone, Copy)]
struct Entry {
	word: u32,
	instr: Instr,
}

pub(crate) struct DecodeCache {
	entries: Box<[Entry]>,
}

impl DecodeCache {
	pub(crate) fn new() -> Self {
		// The all-zero word is `nop`, so the initial entries are already correct.
		let empty = Entry {
			word: 0,
			instr: Instr::Nop,
		};
		Self {
			entries: vec![empty; ENTRIES].into_boxed_slice(),
		}
	}

	/// Decodes `word`, which was fetched from `pc`.
	#[inline]
	pub(crate) fn decode(&mut self, pc: u32, word: u32) -> Instr {
		let entry = &mut self.entries[(pc >> 2) as usize % ENTRIES];
		if entry.word != word {
			*entry = Entry {
				word,
				instr: decode(word),
			};
		}
		entry.instr
	}

	/// Drops what is known about `pc`, to compare against decoding afresh.
	#[cfg(test)]
	fn forget(&mut self, pc: u32) {
		self.entries[(pc >> 2) as usize % ENTRIES] = Entry {
			word: 0,
			instr: Instr::Nop,
		};
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ee::{EeState, StepOutcome};

	const CODE: u32 = 0x0010_0000;

	/// A fixed pseudo-random sequence (xorshift32).
	fn next(seed: &mut u32) -> u32 {
		*seed ^= *seed << 13;
		*seed ^= *seed >> 17;
		*seed ^= *seed << 5;
		*seed
	}

	#[test]
	fn every_lookup_equals_plain_decoding_whatever_was_cached_before() {
		let mut cache = DecodeCache::new();
		let mut seed = 0x2545_F491;
		for round in 0..200_000u32 {
			// Few addresses and few words, so that entries are reused, replaced and aliased.
			let pc = (next(&mut seed) % 8) * 4 + (round % 3) * 0x0004_0000;
			let word = match next(&mut seed) % 4 {
				0 => 0,
				1 => 0x2408_002A,
				2 => 0x8D09_0000 | (round & 0xFF),
				_ => next(&mut seed),
			};
			assert_eq!(cache.decode(pc, word), decode(word), "{pc:08X} {word:08X}");
		}
	}

	#[test]
	fn an_untouched_entry_answers_for_the_nop_word() {
		let mut cache = DecodeCache::new();
		assert_eq!(cache.decode(0xFFFF_FFFC, 0), Instr::Nop);
		assert_eq!(cache.decode(0, 0), Instr::Nop);
	}

	fn program(words: &[u32]) -> EeState {
		let mut ee = EeState::new();
		for (address, word) in (CODE..).step_by(4).zip(words) {
			ee.write_u32(address, *word);
		}
		ee.pc = CODE;
		// No event is due, so only the instructions change the state.
		ee.events.next_event = u64::MAX;
		ee
	}

	/// `step` with nothing remembered about the instruction or its delay slot.
	fn plain_step(ee: &mut EeState) -> StepOutcome {
		ee.decoded.forget(ee.pc);
		ee.decoded.forget(ee.pc.wrapping_add(4));
		ee.step()
	}

	#[test]
	fn code_that_rewrites_itself_runs_the_new_instruction() {
		// addiu t0, t0, 1 is overwritten with addiu t0, t0, 100 after its first execution, both
		// in straight code and in a delay slot.
		let mut ee = program(&[
			0x2508_0001, // loop: addiu t0, t0, 1
			0xAD49_0000, // sw t1, 0(t2)
			0xAD49_0010, // sw t1, 16(t2)
			0x1000_FFFC, // beq zero, zero, loop
			0x2508_0001, // delay slot: addiu t0, t0, 1
		]);
		ee.set_gpr_u32(9, 0x2508_0064);
		ee.set_gpr_u32(10, CODE);
		for _ in 0..8 {
			ee.step();
		}
		// First pass: 1 + 100 (the slot was rewritten before it ran). Second: 100 + 100.
		assert_eq!(ee.gpr_u32(8), 301);
	}

	#[test]
	fn code_replaced_behind_the_guest_is_decoded_again() {
		let mut ee = program(&[0x2408_0001, 0x0804_0000, 0]); // li t0, 1; j CODE
		for _ in 0..2 {
			ee.step();
		}
		assert_eq!(ee.gpr_u32(8), 1);
		// As an overlay load or a DMA transfer does, without any store instruction.
		ee.ram[CODE as usize..CODE as usize + 4].copy_from_slice(&0x2408_0002u32.to_le_bytes());
		ee.step();
		assert_eq!(ee.gpr_u32(8), 2);
	}

	#[test]
	fn random_self_modifying_programs_match_plain_interpretation() {
		const WORDS: u32 = 48;
		// addiu t5, t5, 1; addiu t6, t6, 3; nop; xor t7, t5, t6
		let pool = [0x25AD_0001, 0x25CE_0003, 0, 0x01AE_7826];
		let mut seed = 0x9E37_79B9;
		for trial in 0..64 {
			let mut words = Vec::new();
			let mut in_slot = true;
			while words.len() < WORDS as usize {
				let choice = next(&mut seed) % 8;
				let offset = (next(&mut seed) % WORDS) * 4;
				let register = 9 + next(&mut seed) % 4;
				let word = match choice {
					// Overwrite or read an instruction: sw / lw register, offset(t0).
					0 | 1 => 0xAD00_0000 | (register << 16) | offset,
					2 => 0x8D18_0000 | offset,
					// bne t5, t6 and beq t7, zero, a few words ahead.
					3 if !in_slot => 0x15AE_0000 | (1 + next(&mut seed) % 4),
					4 if !in_slot => 0x11E0_0000 | (1 + next(&mut seed) % 4),
					_ => pool[(next(&mut seed) % 4) as usize],
				};
				in_slot = matches!(word >> 26, 4 | 5);
				words.push(word);
			}
			// j CODE, with its slot; forward branches past the end land on these.
			for _ in 0..4 {
				words.extend([0x0804_0000, 0]);
			}
			let build = || {
				let mut ee = program(&words);
				ee.set_gpr_u32(8, CODE);
				for (register, word) in (9..).zip(pool) {
					ee.set_gpr_u32(register, word);
				}
				ee
			};
			let (mut cached, mut plain) = (build(), build());
			for step in 0..600 {
				assert_eq!(cached.step(), plain_step(&mut plain));
				assert_eq!(
					(cached.pc, cached.cycles, cached.gpr),
					(plain.pc, plain.cycles, plain.gpr),
					"trial {trial}, step {step}"
				);
			}
			assert!(cached.ram == plain.ram, "trial {trial}");
			assert!(
				(CODE..CODE + 0x200).contains(&cached.pc),
				"trial {trial}: ran away"
			);
		}
	}
}
