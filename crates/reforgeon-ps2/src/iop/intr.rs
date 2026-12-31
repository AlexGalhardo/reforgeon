//! Interrupts (`intrman`), the vertical blank (`vblank`), hardware timers (`timrman`) and the
//! alarms of `thbase`.
//!
//! A handler runs as a context of its own on the interrupt stack, one at a time.

use std::collections::{BTreeMap, VecDeque};

use super::cpu::{Cpu, STATUS_IEC};
use super::thread::{KE_ERROR, Wait};
use super::{Call, Env, Iop, RETURN_INTERRUPT, read_u32, trampoline, write_u32};

pub(super) const IRQ_VBLANK: u32 = 0;
pub(super) const IRQ_SPU2: u32 = 9;
pub(super) const IRQ_END_VBLANK: u32 = 11;
pub(super) const IRQ_SIO2: u32 = 17;

/// Completion interrupt line of IOP DMA channel `channel` (`0..=6` -> `32..=38`, `7..=12` -> `40..=45`).
pub(super) const fn dma_irq(channel: usize) -> u32 {
	#[expect(clippy::cast_possible_truncation, reason = "channel < 13")]
	if channel < 7 {
		32 + channel as u32
	} else {
		40 + (channel - 7) as u32
	}
}
const IRQS: u32 = 64;
/// Interrupt codes of the six hardware timers.
const TIMER_IRQS: [u32; 6] = [4, 5, 6, 14, 15, 16];
/// Interrupt stack inside the kernel's memory.
const INTERRUPT_STACK: u32 = 0x0000_8000;
/// A handler that runs this long is stuck.
const HANDLER_LIMIT: u64 = super::CLOCK_HZ / 4;
const MAX_PENDING: usize = 64;
const MAX_VBLANK_HANDLERS: usize = 32;
const MAX_ALARMS: usize = 64;
const KE_ILLEGAL_INTRCODE: u32 = (-101i32).cast_unsigned();
const KE_NOTFOUND_HANDLER: u32 = (-105i32).cast_unsigned();

/// What a handler's return value decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
	/// An interrupt line; a zero return disables it.
	Line(u32),
	/// A vertical blank, command or DMA callback.
	Plain,
	/// An alarm; a non-zero return arms it again after that many cycles.
	Alarm { handler: u32, argument: u32 },
	/// A timer compare; a non-zero return is the next compare value.
	Timer(u32),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Handler {
	pub entry: u32,
	pub arguments: [u32; 2],
	pub gp: u32,
	pub source: Source,
}

#[derive(Debug, Clone, Copy)]
struct Alarm {
	due: u64,
	handler: u32,
	argument: u32,
	gp: u32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Timer {
	/// Cycles per count.
	divisor: u64,
	/// Counter bit width (`16` or `32`), deciding the period when `compare == 0`.
	width: u32,
	compare: u32,
	mode: u32,
	/// Cycle at which the counter was zero.
	origin: u64,
	/// `(entry, argument, gp)` called when the counter reaches the compare value.
	handler: Option<(u32, u32, u32)>,
	due: Option<u64>,
	running: bool,
}

impl Timer {
	fn period(&self) -> u64 {
		let counts = if self.compare != 0 {
			u64::from(self.compare)
		} else if self.width <= 16 {
			0x1_0000
		} else {
			0x1_0000_0000
		};
		counts.saturating_mul(self.divisor.max(1))
	}
}

#[derive(Debug, Clone, Default)]
pub(super) struct Interrupts {
	/// Registered handler of each line.
	lines: BTreeMap<u32, (u32, u32, u32)>,
	enabled: u64,
	pending: VecDeque<Handler>,
	/// The handler that runs, with the context it interrupted and its cycle limit.
	active: Option<(Source, Cpu, u64)>,
	/// `(end of blank, priority, entry, argument, gp)`.
	vblank: Vec<(bool, u32, u32, u32, u32)>,
	alarms: Vec<Alarm>,
	timers: BTreeMap<u32, Timer>,
	next_timer: u32,
	dma_due: [Option<u64>; super::bus::DMA_CHANNELS],
}

impl Interrupts {
	pub(super) const fn in_handler(&self) -> bool {
		self.active.is_some()
	}

	/// Whether a handler waits and can be let in: `masked` says the running thread turned
	/// interrupts off.
	pub(super) fn deliverable(&self, masked: bool) -> bool {
		!self.pending.is_empty() && !masked
	}

	pub(super) fn queue(&mut self, handler: Handler) {
		if self.pending.len() < MAX_PENDING {
			self.pending.push_back(handler);
		}
	}

	pub(super) fn dma_done_at(&mut self, channel: usize, cycle: u64) {
		if let Some(slot) = self.dma_due.get_mut(channel) {
			*slot = Some(cycle);
		}
	}

	pub(super) fn next_due(&self) -> Option<u64> {
		self.alarms
			.iter()
			.map(|a| a.due)
			.chain(self.timers.values().filter_map(|t| t.due))
			.chain(self.dma_due.iter().flatten().copied())
			.chain(self.active.as_ref().map(|a| a.2))
			.min()
	}
}

impl Iop {
	/// Signals an interrupt line; its handler runs if one is registered and enabled.
	pub(super) fn raise_irq(&mut self, line: u32) {
		if self.intr.enabled & (1 << (line % IRQS)) == 0 {
			return;
		}
		if let Some(&(entry, argument, gp)) = self.intr.lines.get(&line) {
			self.intr.queue(Handler {
				entry,
				arguments: [argument, 0],
				gp,
				source: Source::Line(line),
			});
		}
	}

	/// The vertical blank starts, or ends.
	pub(crate) fn vertical_blank(&mut self, end: bool) {
		if !self.active {
			return;
		}
		let mut handlers: Vec<_> = self
			.intr
			.vblank
			.iter()
			.filter(|h| h.0 == end)
			.copied()
			.collect();
		handlers.sort_by_key(|h| h.1);
		for (_, _, entry, argument, gp) in handlers {
			self.intr.queue(Handler {
				entry,
				arguments: [argument, 0],
				gp,
				source: Source::Plain,
			});
		}
		self.raise_irq(if end { IRQ_END_VBLANK } else { IRQ_VBLANK });
		let waiting = self
			.threads
			.waiting(|w| matches!(w, Wait::Vblank { end: e } if e == end));
		for (id, _) in waiting {
			self.wake(id, 0);
		}
		if self.runnable() {
			self.stir();
		}
	}

	pub(super) fn enter_interrupt(&mut self) {
		let Some(handler) = self.intr.pending.pop_front() else {
			return;
		};
		self.cpu.settle();
		let interrupted = self.cpu.clone();
		let mut cpu = Cpu::default();
		cpu.jump(handler.entry);
		cpu.set(4, handler.arguments[0]);
		cpu.set(5, handler.arguments[1]);
		cpu.set(28, handler.gp);
		cpu.set(29, INTERRUPT_STACK - 32);
		cpu.set(31, trampoline(RETURN_INTERRUPT));
		self.cpu = cpu;
		self.intr.active = Some((handler.source, interrupted, self.cycles + HANDLER_LIMIT));
	}

	/// The running handler returned.
	pub(super) fn leave_interrupt(&mut self, env: &mut Env<'_>) {
		let value = self.cpu.reg(2);
		let gp = self.cpu.reg(28);
		let Some((source, interrupted, _)) = self.intr.active.take() else {
			return;
		};
		self.cpu = interrupted;
		match source {
			Source::Line(line) => {
				if value == 0 {
					self.intr.enabled &= !(1 << (line % IRQS));
				}
			}
			Source::Alarm { handler, argument } => {
				if value != 0 {
					let due = self.cycles + u64::from(value);
					self.intr.alarms.push(Alarm {
						due,
						handler,
						argument,
						gp,
					});
				}
			}
			Source::Timer(id) => {
				if let Some(timer) = self.intr.timers.get_mut(&id) {
					if value == 0 {
						timer.running = false;
						timer.due = None;
					} else if value != timer.compare {
						timer.compare = value;
						timer.due = timer.running.then(|| timer.origin + timer.period());
					}
				}
			}
			Source::Plain => {}
		}
		let _ = env;
	}

	pub(super) fn abandon_interrupt(&mut self) {
		if let Some((_, interrupted, _)) = self.intr.active.take() {
			self.cpu = interrupted;
		}
	}

	pub(super) fn fire_timers(&mut self, now: u64) {
		if self.intr.active.as_ref().is_some_and(|a| a.2 <= now) {
			self.record_message("fault: an interrupt handler never returned");
			self.abandon_interrupt();
		}
		for channel in 0..self.intr.dma_due.len() {
			if self.intr.dma_due[channel].is_some_and(|due| due <= now) {
				self.intr.dma_due[channel] = None;
				self.dma_finished(channel);
			}
		}
		let mut index = 0;
		while index < self.intr.alarms.len() {
			if self.intr.alarms[index].due <= now {
				let alarm = self.intr.alarms.remove(index);
				self.intr.queue(Handler {
					entry: alarm.handler,
					arguments: [alarm.argument, 0],
					gp: alarm.gp,
					source: Source::Alarm {
						handler: alarm.handler,
						argument: alarm.argument,
					},
				});
			} else {
				index += 1;
			}
		}
		let due: Vec<u32> = self
			.intr
			.timers
			.iter()
			.filter(|(_, t)| t.due.is_some_and(|due| due <= now))
			.map(|(&id, _)| id)
			.collect();
		for id in due {
			let Some(timer) = self.intr.timers.get_mut(&id) else {
				continue;
			};
			let period = timer.period();
			timer.origin = now - (now - timer.origin) % period;
			timer.due = Some(timer.origin + period);
			let handler = timer.handler;
			if let Some((entry, argument, gp)) = handler {
				self.intr.queue(Handler {
					entry,
					arguments: [argument, 0],
					gp,
					source: Source::Timer(id),
				});
			}
			if let Some(line) = TIMER_IRQS.get((id as usize).wrapping_sub(1)) {
				self.raise_irq(*line);
			}
		}
	}

	pub(super) fn set_alarm(&mut self, due: u64, handler: u32, argument: u32) -> u32 {
		if self.intr.alarms.len() >= MAX_ALARMS {
			return KE_ERROR;
		}
		let gp = self.cpu.reg(28);
		self.intr.alarms.push(Alarm {
			due,
			handler,
			argument,
			gp,
		});
		0
	}

	pub(super) fn cancel_alarm(&mut self, handler: u32, argument: u32) -> u32 {
		let before = self.intr.alarms.len();
		self.intr
			.alarms
			.retain(|a| a.handler != handler || a.argument != argument);
		if self.intr.alarms.len() < before {
			0
		} else {
			KE_NOTFOUND_HANDLER
		}
	}

	pub(super) fn intrman(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let line = a[0];
		let value = match ordinal {
			// `RegisterIntrHandler(line, mode, handler, argument)`
			4 => {
				if line >= IRQS {
					KE_ILLEGAL_INTRCODE
				} else {
					let gp = self.cpu.reg(28);
					self.intr.lines.insert(line, (a[2], a[3], gp));
					0
				}
			}
			5 => {
				if self.intr.lines.remove(&line).is_some() {
					0
				} else {
					KE_NOTFOUND_HANDLER
				}
			}
			6 => {
				self.intr.enabled |= 1 << (line % IRQS);
				0
			}
			// `DisableIntr(line, &previous)`
			7 => {
				let was = self.intr.enabled & (1 << (line % IRQS)) != 0;
				self.intr.enabled &= !(1 << (line % IRQS));
				if a[1] != 0 {
					write_u32(env.ram, a[1], if was { line } else { KE_ILLEGAL_INTRCODE });
				}
				0
			}
			8 => {
				self.cpu.status &= !STATUS_IEC;
				0
			}
			9 => {
				self.cpu.status |= STATUS_IEC;
				0
			}
			// `CpuSuspendIntr(&state)`
			17 => {
				if a[0] != 0 {
					write_u32(env.ram, a[0], self.cpu.status & STATUS_IEC);
				}
				self.cpu.status &= !STATUS_IEC;
				0
			}
			18 => {
				self.cpu.status = (self.cpu.status & !STATUS_IEC) | (a[0] & STATUS_IEC);
				0
			}
			// `QueryIntrContext()`
			// `QueryIntrStack` answers like `QueryIntrContext`.
			23 | 24 => u32::from(self.intr.in_handler()),
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	pub(super) fn vblank_library(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let value = match ordinal {
			4 | 6 => return self.block(Wait::Vblank { end: false }),
			5 | 7 => return self.block(Wait::Vblank { end: true }),
			// `RegisterVblankHandler(end, priority, handler, argument)`
			8 => {
				if self.intr.vblank.len() >= MAX_VBLANK_HANDLERS {
					KE_ERROR
				} else {
					let gp = self.cpu.reg(28);
					self.intr.vblank.push((a[0] != 0, a[1], a[2], a[3], gp));
					0
				}
			}
			9 => {
				self.intr
					.vblank
					.retain(|h| h.0 != (a[0] != 0) || h.2 != a[1]);
				0
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	pub(super) fn timrman(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let now = self.cycles;
		let gp = self.cpu.reg(28);
		let id = a[0];
		if ordinal == 4 {
			// `AllocHardTimer(source, width, prescale)`
			if self.intr.next_timer >= 6 {
				return Call::Return(KE_ERROR);
			}
			self.intr.next_timer += 1;
			let timer = Timer {
				divisor: source_divisor(a[0]) * u64::from(a[2].max(1)),
				width: if a[1] == 32 { 32 } else { 16 },
				..Timer::default()
			};
			self.intr.timers.insert(self.intr.next_timer, timer);
			return Call::Return(self.intr.next_timer);
		}
		if ordinal == 16 {
			let line = TIMER_IRQS.get((id as usize).wrapping_sub(1));
			return Call::Return(line.copied().unwrap_or(KE_ERROR));
		}
		let Some(timer) = self.intr.timers.get_mut(&id) else {
			return Call::Return(KE_ERROR);
		};
		let count = |timer: &Timer| {
			#[expect(clippy::cast_possible_truncation, reason = "a 32-bit counter")]
			let value = ((now - timer.origin) / timer.divisor.max(1)) as u32;
			value
		};
		let value = match ordinal {
			6 => {
				self.intr.timers.remove(&id);
				self.intr.next_timer = self.intr.timers.keys().copied().max().unwrap_or(0);
				0
			}
			// `SetTimerMode(id, mode)`: the compare interrupt runs while bit 4 is set.
			7 => {
				timer.mode = a[1];
				timer.origin = now;
				timer.running = a[1] != 0;
				timer.due = (a[1] & 0x10 != 0).then(|| now.saturating_add(timer.period()));
				0
			}
			8 => timer.mode,
			9 => {
				timer.origin = now.saturating_sub(u64::from(a[1]) * timer.divisor.max(1));
				if timer.due.is_some() {
					timer.due = Some(timer.origin.saturating_add(timer.period()));
				}
				0
			}
			10 => count(timer),
			11 => {
				timer.compare = a[1];
				if timer.due.is_some() || (timer.running && timer.mode & 0x10 != 0) {
					timer.due = Some(timer.origin.saturating_add(timer.period()));
				}
				0
			}
			12 => timer.compare,
			// `SetTimerHandler(id, compare, handler, argument)`
			20 => {
				timer.compare = a[1];
				timer.handler = (a[2] != 0).then_some((a[2], a[3], gp));
				0
			}
			// An overflow takes minutes of guest time on a 32-bit counter.
			21 => 0,
			// `SetupHardTimer(id, source, mode, prescale)`
			22 => {
				timer.divisor = source_divisor(a[1]) * u64::from(a[3].max(1));
				0
			}
			23 => {
				timer.origin = now;
				timer.running = true;
				timer.due = timer.handler.is_some().then(|| now + timer.period());
				0
			}
			24 => {
				timer.running = false;
				timer.due = None;
				0
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}
}

/// IOP cycles per count of a timer clock source: system clock, pixel clock or horizontal blank.
fn source_divisor(source: u32) -> u64 {
	match source {
		2 => 3,
		4 => super::CLOCK_HZ / 15_734,
		_ => 1,
	}
}

/// The handler a module passes as a `(function, argument)` pair in IOP memory.
pub(super) fn read_pair(ram: &[u8], address: u32) -> (u32, u32) {
	(
		read_u32(ram, address),
		read_u32(ram, address.wrapping_add(4)),
	)
}
