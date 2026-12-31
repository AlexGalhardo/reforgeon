//! IOP threads and the `thbase` library: priority scheduling without time slicing.

use std::collections::BTreeMap;

use super::cpu::{Cpu, STATUS_IEC};
use super::memory::Placement;
use super::{Call, Env, Iop, RETURN_THREAD, read_u32, trampoline, write_u32};

pub(super) const KE_ERROR: u32 = u32::MAX;
pub(super) const KE_ILLEGAL_CONTEXT: u32 = (-100i32).cast_unsigned();
pub(super) const KE_NO_MEMORY: u32 = (-400i32).cast_unsigned();
pub(super) const KE_ILLEGAL_PRIORITY: u32 = (-403i32).cast_unsigned();
pub(super) const KE_UNKNOWN_THID: u32 = (-407i32).cast_unsigned();
pub(super) const KE_NOT_DORMANT: u32 = (-414i32).cast_unsigned();
pub(super) const KE_NOT_WAIT: u32 = (-416i32).cast_unsigned();
pub(super) const KE_RELEASE_WAIT: u32 = (-418i32).cast_unsigned();
const MAX_THREADS: usize = 128;
/// Highest (least urgent) priority a thread may have.
const LOWEST_PRIORITY: u32 = 126;

/// What a thread waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wait {
	/// `SleepThread`.
	Sleep,
	/// `DelayThread`, until this cycle.
	Delay(u64),
	Sema(i32),
	Event {
		id: i32,
		bits: u32,
		mode: u32,
		result: u32,
	},
	Mbox {
		id: i32,
		result: u32,
	},
	/// A block from a fixed-length memory pool (`AllocateFpl`).
	Fpl(i32),
	/// The start of the vertical blank, or its end.
	Vblank {
		end: bool,
	},
	/// An RPC request on this queue (`sceSifRpcLoop`).
	Rpc(u32),
	/// The disc read in progress (`sceCdSync`).
	Disc,
	/// The EE's answer to a bind or a call made with this client structure.
	Reply(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
	Dormant,
	Ready,
	Waiting(Wait),
}

#[derive(Debug, Clone)]
pub(super) struct Thread {
	/// Registers while another context runs.
	pub cpu: Cpu,
	pub state: State,
	pub suspended: bool,
	pub priority: u32,
	initial_priority: u32,
	attr: u32,
	option: u32,
	entry: u32,
	stack: u32,
	stack_size: u32,
	gp: u32,
	wakeups: u32,
	/// Position in the queue of its priority.
	order: u64,
	/// Server data of the request the thread is serving in `sceSifRpcLoop`.
	pub serving: Option<(u32, u32)>,
	/// `(server data, return address)` of a `sceSifExecRequest` in progress.
	pub executing: Option<(u32, u32)>,
}

impl Thread {
	fn runnable(&self) -> bool {
		self.state == State::Ready && !self.suspended
	}
}

#[derive(Debug, Clone, Default)]
pub(super) struct Threads {
	pub all: BTreeMap<i32, Thread>,
	/// Thread whose registers are loaded.
	current: Option<i32>,
	next_id: i32,
	sequence: u64,
}

impl Threads {
	pub(super) const fn current(&self) -> Option<i32> {
		self.current
	}

	pub(super) fn any_ready(&self) -> bool {
		self.all.values().any(Thread::runnable)
	}

	pub(super) fn next_delay(&self) -> Option<u64> {
		self.all
			.values()
			.filter_map(|t| match t.state {
				State::Waiting(Wait::Delay(until)) => Some(until),
				_ => None,
			})
			.min()
	}

	/// The waiting thread of highest urgency that `pick` accepts.
	pub(super) fn first_waiting(&self, pick: impl Fn(Wait) -> bool) -> Option<i32> {
		self.all
			.iter()
			.filter(|(_, t)| matches!(t.state, State::Waiting(wait) if pick(wait)))
			.min_by_key(|(_, t)| (t.priority, t.order))
			.map(|(&id, _)| id)
	}

	/// Every waiting thread that `pick` accepts, most urgent first.
	pub(super) fn waiting(&self, pick: impl Fn(Wait) -> bool) -> Vec<(i32, Wait)> {
		let mut found: Vec<(u32, u64, i32, Wait)> = self
			.all
			.iter()
			.filter_map(|(&id, t)| match t.state {
				State::Waiting(wait) if pick(wait) => Some((t.priority, t.order, id, wait)),
				_ => None,
			})
			.collect();
		found.sort_unstable_by_key(|f| (f.0, f.1));
		found.into_iter().map(|f| (f.2, f.3)).collect()
	}

	/// Makes `id` ready at the back of its priority queue.
	pub(super) fn ready(&mut self, id: i32) {
		self.sequence += 1;
		let order = self.sequence;
		if let Some(t) = self.all.get_mut(&id) {
			t.state = State::Ready;
			t.order = order;
		}
	}

	fn best(&self) -> Option<i32> {
		self.all
			.iter()
			.filter(|(_, t)| t.runnable())
			.min_by_key(|(_, t)| (t.priority, t.order))
			.map(|(&id, _)| id)
	}

	pub(super) fn describe(&self, cpu: &Cpu) -> Vec<String> {
		self.all
			.iter()
			.map(|(&id, t)| {
				let pc = if self.current == Some(id) {
					cpu.pc
				} else {
					t.cpu.pc
				};
				let suspended = if t.suspended { " suspended" } else { "" };
				format!(
					"T{id}(pri={} {:?}{suspended} pc={pc:05X})",
					t.priority, t.state
				)
			})
			.collect()
	}
}

impl Iop {
	/// Creates a dormant thread with its own stack.
	pub(super) fn create_thread(
		&mut self,
		entry: u32,
		stack_size: u32,
		priority: u32,
		gp: u32,
	) -> Option<i32> {
		self.create_thread_with_meta(0x0200_0000, 0, entry, stack_size, priority, gp)
	}

	/// Creates a dormant thread preserving its `CreateThread` `attr` and `option` fields.
	pub(super) fn create_thread_with_meta(
		&mut self,
		attr: u32,
		option: u32,
		entry: u32,
		stack_size: u32,
		priority: u32,
		gp: u32,
	) -> Option<i32> {
		if self.threads.all.len() >= MAX_THREADS {
			return None;
		}
		let stack_size = stack_size.clamp(0x400, 0x2_0000);
		let stack = self.memory.allocate(stack_size, Placement::High)?;
		self.threads.next_id += 1;
		let id = self.threads.next_id;
		self.threads.all.insert(
			id,
			Thread {
				cpu: Cpu::default(),
				state: State::Dormant,
				suspended: false,
				priority,
				initial_priority: priority,
				attr,
				option,
				entry,
				stack,
				stack_size,
				gp,
				wakeups: 0,
				order: 0,
				serving: None,
				executing: None,
			},
		);
		Some(id)
	}

	/// Makes a dormant thread ready at its entry point with `arguments` in `a0..`.
	pub(super) fn start_thread(&mut self, id: i32, arguments: &[u32], ra: u32, ram: &mut [u8]) {
		let Some(t) = self.threads.all.get_mut(&id) else {
			return;
		};
		let mut cpu = Cpu::default();
		cpu.status = STATUS_IEC;
		cpu.jump(t.entry);
		for (register, &value) in (4..8).zip(arguments) {
			cpu.set(register, value);
		}
		cpu.set(28, t.gp);
		// Room for the o32 argument area above the stack pointer.
		let top = t.stack + t.stack_size - 32;
		cpu.set(29, top);
		cpu.set(30, top);
		cpu.set(31, ra);
		t.cpu = cpu;
		t.priority = t.initial_priority;
		t.wakeups = 0;
		t.suspended = false;
		t.serving = None;
		t.executing = None;
		write_u32(ram, top, 0);
		self.threads.ready(id);
	}

	/// Stores the running registers into the current thread.
	fn save_current(&mut self) {
		if let Some(t) = self
			.threads
			.current
			.and_then(|id| self.threads.all.get_mut(&id))
		{
			self.cpu.settle();
			t.cpu = self.cpu.clone();
		}
	}

	/// Gives the processor to the most urgent ready thread.
	pub(super) fn schedule(&mut self) {
		let current = self.threads.current;
		let running = current.and_then(|id| self.threads.all.get(&id));
		let keeps = running.filter(|t| t.runnable()).map(|t| t.priority);
		// With interrupts off the running thread cannot be preempted.
		if keeps.is_some() && self.cpu.status & STATUS_IEC == 0 {
			return;
		}
		let best = self.threads.best();
		let urgency = best.and_then(|id| self.threads.all.get(&id).map(|t| t.priority));
		let switch = match (keeps, urgency) {
			(Some(mine), Some(theirs)) => theirs < mine,
			(Some(_), None) => false,
			(None, _) => true,
		};
		if !switch {
			return;
		}
		self.save_current();
		self.threads.current = best;
		if let Some(t) = best.and_then(|id| self.threads.all.get(&id)) {
			self.cpu = t.cpu.clone();
		}
	}

	/// Blocks the current thread; its registers already hold the return from the kernel.
	pub(super) fn block(&mut self, wait: Wait) -> Call {
		if self.intr.in_handler() {
			return Call::Return(KE_ILLEGAL_CONTEXT);
		}
		let Some(id) = self.threads.current else {
			return Call::Return(KE_ERROR);
		};
		self.cpu.set(2, 0);
		self.save_current();
		if let Some(t) = self.threads.all.get_mut(&id) {
			t.state = State::Waiting(wait);
		}
		self.threads.current = None;
		Call::Done
	}

	/// Ends the wait of `id`, whose kernel call then returns `value`.
	pub(super) fn wake(&mut self, id: i32, value: u32) {
		if let Some(t) = self.threads.all.get_mut(&id) {
			t.cpu.set(2, value);
			self.threads.ready(id);
		}
	}

	pub(super) fn wake_delayed(&mut self, now: u64) {
		if self.threads.next_delay().is_none_or(|due| due > now) {
			return;
		}
		let due = self
			.threads
			.waiting(|w| matches!(w, Wait::Delay(until) if until <= now));
		for (id, _) in due {
			self.wake(id, 0);
		}
	}

	fn delete_current(&mut self) {
		if let Some(id) = self.threads.current.take() {
			self.delete_thread_now(id);
		}
	}

	pub(super) fn delete_thread_now(&mut self, id: i32) {
		if let Some(t) = self.threads.all.remove(&id) {
			self.memory.free(t.stack);
		}
		if self.threads.current == Some(id) {
			self.threads.current = None;
		}
	}

	/// The current thread ends, and is destroyed when `delete` is set.
	pub(super) fn exit_thread(&mut self, delete: bool) {
		if delete {
			self.delete_current();
		} else if let Some(id) = self.threads.current.take()
			&& let Some(t) = self.threads.all.get_mut(&id)
		{
			t.state = State::Dormant;
		}
	}

	/// Whether the current thread runs the start routine of the module being loaded.
	fn starting_thread(&self) -> bool {
		self.loading
			.as_ref()
			.is_some_and(|l| Some(l.thread) == self.threads.current)
	}

	/// Retires the current thread after it did something impossible.
	pub(super) fn abandon_thread(&mut self) {
		if self.starting_thread() {
			// Treated as a start that asked to stay, so the module's memory is not reused.
			if let Some(l) = self.loading.take() {
				self.delete_current();
				if let Some(ticket) = l.ticket {
					self.complete_load(ticket, l.id, 1);
				}
			}
		} else {
			self.exit_thread(false);
		}
	}

	/// The thread a `thbase` argument names; zero is the caller.
	fn target(&self, id: u32) -> Option<i32> {
		let id = id.cast_signed();
		if id == 0 {
			self.threads.current.filter(|_| !self.intr.in_handler())
		} else {
			self.threads.all.contains_key(&id).then_some(id)
		}
	}

	fn refer_thread(&mut self, id: i32, info: u32, ram: &mut [u8]) {
		let Some(t) = self.threads.all.get(&id) else {
			return;
		};
		let running = self.threads.current == Some(id);
		let status = match t.state {
			_ if running => 1,
			State::Ready => 2,
			State::Waiting(_) => 4,
			State::Dormant => 0x10,
		} | if t.suspended { 8 } else { 0 };
		let (wait_type, wait_id) = match t.state {
			State::Waiting(Wait::Sleep) => (1, 0),
			State::Waiting(Wait::Delay(_)) => (2, 0),
			State::Waiting(Wait::Sema(s)) => (3, s),
			State::Waiting(Wait::Event { id, .. }) => (4, id),
			State::Waiting(Wait::Mbox { id, .. }) => (5, id),
			State::Waiting(Wait::Fpl(f)) => (7, f),
			_ => (0, 0),
		};
		let words = [
			t.attr,
			t.option,
			status,
			t.entry,
			t.stack,
			t.stack_size,
			t.gp,
			t.initial_priority,
			t.priority,
			wait_type,
			wait_id.cast_unsigned(),
			t.wakeups,
			0,
			0,
			0,
			0,
			0,
		];
		for (offset, word) in (0..).step_by(4).zip(words) {
			write_u32(ram, info.wrapping_add(offset), word);
		}
	}

	fn microseconds(value: u64) -> u64 {
		value.saturating_mul(super::CLOCK_HZ) / 1_000_000
	}

	#[expect(clippy::too_many_lines, reason = "one arm per library function")]
	pub(super) fn thbase(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2].map(|i| self.argument(env.ram, i));
		let now = self.cycles;
		let value = match ordinal {
			// `CreateThread({attr, option, entry, stack size, priority})`
			4 => {
				let field = |offset| read_u32(env.ram, a[0].wrapping_add(offset));
				let (attr, option, entry, size, priority) =
					(field(0), field(4), field(8), field(12), field(16));
				if priority == 0 || priority > LOWEST_PRIORITY {
					KE_ILLEGAL_PRIORITY
				} else {
					let gp = self.cpu.reg(28);
					self.create_thread_with_meta(attr, option, entry, size, priority, gp)
						.map_or(KE_NO_MEMORY, i32::cast_unsigned)
				}
			}
			5 => match self.target(a[0]) {
				Some(id) if self.threads.all.get(&id).map(|t| t.state) == Some(State::Dormant) => {
					self.delete_thread_now(id);
					0
				}
				Some(_) => KE_NOT_DORMANT,
				None => KE_UNKNOWN_THID,
			},
			// `StartThread(id, argument)` and `StartThreadArgs(id, length, block)`
			6 | 7 => match self.target(a[0]) {
				Some(id) if self.threads.all.get(&id).map(|t| t.state) == Some(State::Dormant) => {
					let arguments = if ordinal == 6 {
						vec![a[1]]
					} else {
						vec![a[1], a[2]]
					};
					self.start_thread(id, &arguments, trampoline(RETURN_THREAD), env.ram);
					0
				}
				Some(_) => KE_NOT_DORMANT,
				None => KE_UNKNOWN_THID,
			},
			8 | 9 => {
				if self.intr.in_handler() {
					KE_ILLEGAL_CONTEXT
				} else if self.starting_thread() {
					// A start routine that exits its thread leaves the module resident.
					self.module_started(0, env);
					return Call::Done;
				} else {
					self.exit_thread(ordinal == 9);
					return Call::Done;
				}
			}
			10 | 11 => match self.target(a[0]) {
				Some(id) if Some(id) != self.threads.current => {
					if let Some(t) = self.threads.all.get_mut(&id) {
						t.state = State::Dormant;
					}
					0
				}
				Some(_) => KE_ERROR,
				None => KE_UNKNOWN_THID,
			},
			// Dispatch control: nothing preempts within a kernel call anyway.
			14 | 15 => match self.target(a[0]) {
				_ if a[1] > LOWEST_PRIORITY => KE_ILLEGAL_PRIORITY,
				Some(id) => {
					let own = self.threads.current.and_then(|c| self.threads.all.get(&c));
					let priority = if a[1] == 0 {
						own.map_or(LOWEST_PRIORITY, |t| t.priority)
					} else {
						a[1]
					};
					if let Some(t) = self.threads.all.get_mut(&id) {
						t.priority = priority;
					}
					0
				}
				None => KE_UNKNOWN_THID,
			},
			16 | 17 => {
				let own = self
					.threads
					.current
					.and_then(|c| self.threads.all.get(&c))
					.map(|t| t.priority);
				let priority = if a[0] == 0 { own.unwrap_or(0) } else { a[0] };
				let head = self
					.threads
					.all
					.iter()
					.filter(|(_, t)| t.priority == priority && t.runnable())
					.min_by_key(|(_, t)| t.order)
					.map(|(&id, _)| id);
				self.cpu.set(2, 0);
				if let Some(id) = head {
					self.threads.ready(id);
					// Hand over at once when the caller rotated itself to the back.
					if self.threads.current == Some(id) && !self.intr.in_handler() {
						self.save_current();
						self.threads.current = None;
						return Call::Done;
					}
				}
				0
			}
			18 | 19 => match self.target(a[0]) {
				Some(id) => match self.threads.all.get(&id).map(|t| t.state) {
					Some(State::Waiting(_)) => {
						self.wake(id, KE_RELEASE_WAIT);
						0
					}
					_ => KE_NOT_WAIT,
				},
				None => KE_UNKNOWN_THID,
			},
			20 => self
				.threads
				.current
				.filter(|_| !self.intr.in_handler())
				.map_or(KE_ILLEGAL_CONTEXT, i32::cast_unsigned),
			22 | 23 => match self.target(a[0]) {
				Some(id) => {
					self.refer_thread(id, a[1], env.ram);
					0
				}
				None => KE_UNKNOWN_THID,
			},
			24 => {
				let Some(id) = self.threads.current else {
					return Call::Return(KE_ERROR);
				};
				if let Some(t) = self.threads.all.get_mut(&id)
					&& t.wakeups > 0
					&& !self.intr.in_handler()
				{
					t.wakeups -= 1;
					0
				} else {
					return self.block(Wait::Sleep);
				}
			}
			25 | 26 => match self.target(a[0]) {
				Some(id) => {
					self.wakeup(id);
					0
				}
				None => KE_UNKNOWN_THID,
			},
			27 | 28 => match self.target(a[0]) {
				Some(id) => self
					.threads
					.all
					.get_mut(&id)
					.map_or(0, |t| std::mem::take(&mut t.wakeups)),
				None => KE_UNKNOWN_THID,
			},
			29..=32 => match self.target(a[0]) {
				Some(id) => {
					let suspend = ordinal < 31;
					if let Some(t) = self.threads.all.get_mut(&id) {
						t.suspended = suspend;
					}
					if suspend && self.threads.current == Some(id) && !self.intr.in_handler() {
						self.cpu.set(2, 0);
						self.save_current();
						self.threads.current = None;
						return Call::Done;
					}
					0
				}
				None => KE_UNKNOWN_THID,
			},
			33 => return self.block(Wait::Delay(now + Self::microseconds(a[0].into()).max(1))),
			// `GetSystemTime(&{low, high})`
			34 => {
				write_clock(env.ram, a[0], now);
				0
			}
			// `SetAlarm(&delay, handler, argument)`
			35 | 36 => {
				let delay = read_clock(env.ram, a[0]);
				self.set_alarm(now.saturating_add(delay.max(1)), a[1], a[2])
			}
			37 | 38 => self.cancel_alarm(a[0], a[1]),
			// `USec2SysClock(microseconds, &clock)`
			39 => {
				write_clock(env.ram, a[1], Self::microseconds(a[0].into()));
				0
			}
			// `SysClock2USec(&clock, &seconds, &microseconds)`
			40 => {
				let ticks = read_clock(env.ram, a[0]);
				let total = ticks.saturating_mul(1_000_000) / super::CLOCK_HZ;
				let (seconds, rest) = ((total / 1_000_000) as u32, (total % 1_000_000) as u32);
				write_u32(env.ram, a[1], seconds);
				write_u32(env.ram, a[2], rest);
				0
			}
			// Dispatch control, `CheckThreadStack` and `GetSystemStatusFlag`: nothing preempts
			// within a kernel call, and there is nothing to report.
			12 | 13 | 21 | 41 => 0,
			42 => self
				.threads
				.current
				.and_then(|c| self.threads.all.get(&c))
				.map_or(KE_ILLEGAL_CONTEXT, |t| t.priority),
			#[expect(clippy::cast_possible_truncation, reason = "the low word")]
			43 => now as u32,
			46 => match self.target(a[0]) {
				Some(id) => self
					.threads
					.all
					.get(&id)
					.map_or(0, |t| t.cpu.reg(29).saturating_sub(t.stack)),
				None => KE_UNKNOWN_THID,
			},
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	/// `WakeupThread`: ends a sleep, or counts the wake for the next one.
	pub(super) fn wakeup(&mut self, id: i32) {
		let Some(t) = self.threads.all.get_mut(&id) else {
			return;
		};
		match t.state {
			State::Waiting(Wait::Sleep) => self.wake(id, 0),
			State::Dormant => {}
			_ => t.wakeups = t.wakeups.saturating_add(1),
		}
	}
}

/// An `iop_sys_clock_t`: low word, then high word.
pub(super) fn read_clock(ram: &[u8], address: u32) -> u64 {
	u64::from(read_u32(ram, address)) | (u64::from(read_u32(ram, address.wrapping_add(4))) << 32)
}

#[expect(
	clippy::cast_possible_truncation,
	reason = "the two halves of the clock"
)]
pub(super) fn write_clock(ram: &mut [u8], address: u32, ticks: u64) {
	write_u32(ram, address, ticks as u32);
	write_u32(ram, address.wrapping_add(4), (ticks >> 32) as u32);
}
