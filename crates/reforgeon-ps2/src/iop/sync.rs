//! Semaphores (`thsemap`), event flags (`thevent`), message boxes (`thmsgbx`) and fixed-length
//! memory pools (`thfpool`).

use std::collections::{BTreeMap, VecDeque};

use super::memory::Placement;
use super::thread::{KE_ILLEGAL_CONTEXT, KE_NO_MEMORY, Wait};
use super::{Call, Env, Iop, read_u32, write_u32};

const KE_ILLEGAL_MEMSIZE: u32 = (-401i32).cast_unsigned();
const KE_ILLEGAL_MEMBLOCK: u32 = (-402i32).cast_unsigned();
const KE_UNKNOWN_SEMID: u32 = (-408i32).cast_unsigned();
const KE_UNKNOWN_EVFID: u32 = (-409i32).cast_unsigned();
const KE_UNKNOWN_MBXID: u32 = (-410i32).cast_unsigned();
const KE_UNKNOWN_FPLID: u32 = (-412i32).cast_unsigned();
const KE_SEMA_ZERO: u32 = (-419i32).cast_unsigned();
const KE_SEMA_OVF: u32 = (-420i32).cast_unsigned();
const KE_EVF_COND: u32 = (-421i32).cast_unsigned();
const KE_EVF_ILPAT: u32 = (-423i32).cast_unsigned();
const KE_MBOX_NOMSG: u32 = (-424i32).cast_unsigned();
const KE_WAIT_DELETE: u32 = (-425i32).cast_unsigned();
/// `WaitEventFlag` modes.
const WEF_OR: u32 = 0x01;
const WEF_CLEAR: u32 = 0x10;
/// `CreateFpl` attribute: allocate the pool's backing memory from the top of IOP RAM.
const FA_MEMBTM: u32 = 0x200;
const MAX_OBJECTS: usize = 256;
const MAX_MESSAGES: usize = 256;
const MAX_POOL_BLOCKS: u32 = 4096;

#[derive(Debug, Clone)]
struct Semaphore {
	attribute: u32,
	option: u32,
	initial: u32,
	max: u32,
	count: u32,
}

#[derive(Debug, Clone)]
struct EventFlag {
	attribute: u32,
	option: u32,
	initial: u32,
	bits: u32,
}

#[derive(Debug, Clone)]
struct FixedPool {
	attribute: u32,
	option: u32,
	block_size: u32,
	stride: u32,
	blocks: u32,
	base: u32,
	free: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Objects {
	semaphores: BTreeMap<i32, Semaphore>,
	events: BTreeMap<i32, EventFlag>,
	boxes: BTreeMap<i32, VecDeque<u32>>,
	pools: BTreeMap<i32, FixedPool>,
	next_id: i32,
}

impl Objects {
	fn id(&mut self) -> i32 {
		self.next_id += 1;
		self.next_id
	}
}

fn satisfies(bits: u32, wanted: u32, mode: u32) -> bool {
	if mode & WEF_OR != 0 {
		bits & wanted != 0
	} else {
		bits & wanted == wanted
	}
}

impl Iop {
	/// Releases every thread waiting on a deleted object.
	fn release_waiters(&mut self, pick: impl Fn(Wait) -> bool) {
		for (id, _) in self.threads.waiting(pick) {
			self.wake(id, KE_WAIT_DELETE);
		}
	}

	pub(super) fn signal_semaphore(&mut self, id: i32) -> u32 {
		if !self.sync.semaphores.contains_key(&id) {
			return KE_UNKNOWN_SEMID;
		}
		if let Some(thread) = self.threads.first_waiting(|w| w == Wait::Sema(id)) {
			self.wake(thread, 0);
			return 0;
		}
		match self.sync.semaphores.get_mut(&id) {
			Some(s) if s.count < s.max => {
				s.count += 1;
				0
			}
			_ => KE_SEMA_OVF,
		}
	}

	pub(super) fn thsemap(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1].map(|i| self.argument(env.ram, i));
		let id = a[0].cast_signed();
		let value = match ordinal {
			// `CreateSema({attr, option, initial, max})`
			4 => {
				if self.sync.semaphores.len() >= MAX_OBJECTS {
					KE_NO_MEMORY
				} else {
					let field = |offset| read_u32(env.ram, a[0].wrapping_add(offset));
					let semaphore = Semaphore {
						attribute: field(0),
						option: field(4),
						initial: field(8),
						max: field(12),
						count: field(8),
					};
					let id = self.sync.id();
					self.sync.semaphores.insert(id, semaphore);
					id.cast_unsigned()
				}
			}
			5 => {
				if self.sync.semaphores.remove(&id).is_some() {
					self.release_waiters(|w| w == Wait::Sema(id));
					0
				} else {
					KE_UNKNOWN_SEMID
				}
			}
			6 | 7 => self.signal_semaphore(id),
			8 | 9 => match self.sync.semaphores.get_mut(&id) {
				None => KE_UNKNOWN_SEMID,
				Some(s) if s.count > 0 => {
					s.count -= 1;
					0
				}
				Some(_) if ordinal == 9 => KE_SEMA_ZERO,
				Some(_) => return self.block(Wait::Sema(id)),
			},
			11 | 12 => match self.sync.semaphores.get(&id) {
				None => KE_UNKNOWN_SEMID,
				Some(s) => {
					let waiting = self.threads.waiting(|w| w == Wait::Sema(id)).len();
					let words = [
						s.attribute,
						s.option,
						s.initial,
						s.max,
						s.count,
						u32::try_from(waiting).unwrap_or(0),
					];
					write_words(env.ram, a[1], &words);
					0
				}
			},
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	pub(super) fn set_event_flag(&mut self, ram: &mut [u8], id: i32, bits: u32) -> u32 {
		let Some(event) = self.sync.events.get_mut(&id) else {
			return KE_UNKNOWN_EVFID;
		};
		event.bits |= bits;
		let waiting = self
			.threads
			.waiting(|w| matches!(w, Wait::Event { id: other, .. } if other == id));
		for (thread, wait) in waiting {
			let Wait::Event {
				bits: wanted,
				mode,
				result,
				..
			} = wait
			else {
				continue;
			};
			let Some(event) = self.sync.events.get_mut(&id) else {
				break;
			};
			if satisfies(event.bits, wanted, mode) {
				if result != 0 {
					write_u32(ram, result, event.bits);
				}
				if mode & WEF_CLEAR != 0 {
					event.bits = 0;
				}
				self.wake(thread, 0);
			}
		}
		0
	}

	pub(super) fn thevent(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let id = a[0].cast_signed();
		let value = match ordinal {
			// `CreateEventFlag({attr, option, bits})`
			4 => {
				if self.sync.events.len() >= MAX_OBJECTS {
					KE_NO_MEMORY
				} else {
					let field = |offset| read_u32(env.ram, a[0].wrapping_add(offset));
					let event = EventFlag {
						attribute: field(0),
						option: field(4),
						initial: field(8),
						bits: field(8),
					};
					let id = self.sync.id();
					self.sync.events.insert(id, event);
					id.cast_unsigned()
				}
			}
			5 => {
				if self.sync.events.remove(&id).is_some() {
					self.release_waiters(|w| matches!(w, Wait::Event { id: o, .. } if o == id));
					0
				} else {
					KE_UNKNOWN_EVFID
				}
			}
			6 | 7 => self.set_event_flag(env.ram, id, a[1]),
			// `ClearEventFlag` keeps only the bits of its argument.
			8 | 9 => self.sync.events.get_mut(&id).map_or(KE_UNKNOWN_EVFID, |e| {
				e.bits &= a[1];
				0
			}),
			// `WaitEventFlag(id, bits, mode, &result)` and `PollEventFlag`
			10 | 11 => {
				let (wanted, mode, result) = (a[1], a[2], a[3]);
				match self.sync.events.get_mut(&id) {
					None => KE_UNKNOWN_EVFID,
					Some(_) if wanted == 0 => KE_EVF_ILPAT,
					Some(e) if satisfies(e.bits, wanted, mode) => {
						if result != 0 {
							write_u32(env.ram, result, e.bits);
						}
						if mode & WEF_CLEAR != 0 {
							e.bits = 0;
						}
						0
					}
					Some(e) if ordinal == 11 => {
						if result != 0 {
							write_u32(env.ram, result, e.bits);
						}
						KE_EVF_COND
					}
					Some(_) => {
						return self.block(Wait::Event {
							id,
							bits: wanted,
							mode,
							result,
						});
					}
				}
			}
			13 | 14 => match self.sync.events.get(&id) {
				None => KE_UNKNOWN_EVFID,
				Some(e) => {
					let waiting = self
						.threads
						.waiting(|w| matches!(w, Wait::Event { id: o, .. } if o == id))
						.len();
					let words = [
						e.attribute,
						e.option,
						e.initial,
						e.bits,
						u32::try_from(waiting).unwrap_or(0),
					];
					write_words(env.ram, a[1], &words);
					0
				}
			},
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	pub(super) fn thmsgbx(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1].map(|i| self.argument(env.ram, i));
		let id = a[0].cast_signed();
		let value = match ordinal {
			4 => {
				if self.sync.boxes.len() >= MAX_OBJECTS {
					KE_NO_MEMORY
				} else {
					let id = self.sync.id();
					self.sync.boxes.insert(id, VecDeque::new());
					id.cast_unsigned()
				}
			}
			5 => {
				if self.sync.boxes.remove(&id).is_some() {
					self.release_waiters(|w| matches!(w, Wait::Mbox { id: o, .. } if o == id));
					0
				} else {
					KE_UNKNOWN_MBXID
				}
			}
			6 | 7 => {
				let message = a[1];
				let waiting = self
					.threads
					.waiting(|w| matches!(w, Wait::Mbox { id: o, .. } if o == id));
				match (self.sync.boxes.get_mut(&id), waiting.first()) {
					(None, _) => KE_UNKNOWN_MBXID,
					(Some(_), Some(&(thread, Wait::Mbox { result, .. }))) => {
						write_u32(env.ram, result, message);
						self.wake(thread, 0);
						0
					}
					(Some(queue), _) => {
						if queue.len() < MAX_MESSAGES {
							queue.push_back(message);
							0
						} else {
							KE_NO_MEMORY
						}
					}
				}
			}
			// `ReceiveMbx(&message, id)` and `PollMbx`
			8 | 9 => {
				let (result, id) = (a[0], a[1].cast_signed());
				match self.sync.boxes.get_mut(&id).map(VecDeque::pop_front) {
					None => KE_UNKNOWN_MBXID,
					Some(Some(message)) => {
						write_u32(env.ram, result, message);
						0
					}
					Some(None) if ordinal == 9 => KE_MBOX_NOMSG,
					Some(None) if self.intr.in_handler() => KE_ILLEGAL_CONTEXT,
					Some(None) => return self.block(Wait::Mbox { id, result }),
				}
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	fn create_fpl(&mut self, ram: &[u8], param_addr: u32) -> u32 {
		let field = |offset| read_u32(ram, param_addr.wrapping_add(offset));
		let (attribute, option, block_size, blocks) = (field(0), field(4), field(8), field(12));
		let stride = block_size.checked_add(3).map_or(0, |n| n & !3);
		let Some(total) = stride.checked_mul(blocks) else {
			return KE_ILLEGAL_MEMSIZE;
		};
		if block_size == 0 || blocks == 0 || blocks > MAX_POOL_BLOCKS {
			return KE_ILLEGAL_MEMSIZE;
		}
		if self.sync.pools.len() >= MAX_OBJECTS {
			return KE_NO_MEMORY;
		}
		let placement = if attribute & FA_MEMBTM != 0 {
			Placement::High
		} else {
			Placement::Low
		};
		let Some(base) = self.memory.allocate(total, placement) else {
			return KE_NO_MEMORY;
		};
		let free = (0..blocks)
			.rev()
			.map(|index| base + index * stride)
			.collect();
		let id = self.sync.id();
		self.sync.pools.insert(
			id,
			FixedPool {
				attribute,
				option,
				block_size,
				stride,
				blocks,
				base,
				free,
			},
		);
		id.cast_unsigned()
	}

	pub(super) fn thfpool(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1].map(|i| self.argument(env.ram, i));
		let id = a[0].cast_signed();
		let value = match ordinal {
			// `CreateFpl({attr, option, block_size, blocks})`
			4 => self.create_fpl(env.ram, a[0]),
			5 => match self.sync.pools.remove(&id) {
				Some(pool) => {
					self.memory.free(pool.base);
					for (thread, _) in self.threads.waiting(|w| w == Wait::Fpl(id)) {
						self.wake(thread, 0);
					}
					0
				}
				None => KE_UNKNOWN_FPLID,
			},
			// `AllocateFpl`, `pAllocateFpl`, `ipAllocateFpl` return the block pointer, or NULL.
			6..=8 => match self.sync.pools.get_mut(&id) {
				None => 0,
				Some(pool) => {
					if let Some(block) = pool.free.pop() {
						block
					} else if ordinal == 6 && !self.intr.in_handler() {
						return self.block(Wait::Fpl(id));
					} else {
						0
					}
				}
			},
			// `FreeFpl(id, block)`
			9 => {
				let block = a[1];
				let valid = self.sync.pools.get(&id).map(|pool| {
					let end = pool.base + pool.stride * pool.blocks;
					let offset = block.checked_sub(pool.base);
					offset.is_some_and(|off| {
						block < end
							&& off.is_multiple_of(pool.stride)
							&& !pool.free.contains(&block)
					})
				});
				match valid {
					None => KE_UNKNOWN_FPLID,
					Some(false) => KE_ILLEGAL_MEMBLOCK,
					Some(true) => {
						if let Some(thread) = self.threads.first_waiting(|w| w == Wait::Fpl(id)) {
							self.wake(thread, block);
						} else if let Some(pool) = self.sync.pools.get_mut(&id) {
							pool.free.push(block);
						}
						0
					}
				}
			}
			// `ReferFplStatus(id, &info)` and `iReferFplStatus`
			11 | 12 => match self.sync.pools.get(&id) {
				None => KE_UNKNOWN_FPLID,
				Some(pool) => {
					let waiting = self.threads.waiting(|w| w == Wait::Fpl(id)).len();
					let words = [
						pool.attribute,
						pool.option,
						pool.block_size,
						pool.blocks,
						u32::try_from(pool.free.len()).unwrap_or(0),
						u32::try_from(waiting).unwrap_or(0),
						0,
						0,
						0,
						0,
					];
					write_words(env.ram, a[1], &words);
					0
				}
			},
			_ => return Call::Missing,
		};
		Call::Return(value)
	}
}

fn write_words(ram: &mut [u8], address: u32, words: &[u32]) {
	for (offset, &word) in (0..).step_by(4).zip(words) {
		write_u32(ram, address.wrapping_add(offset), word);
	}
}
