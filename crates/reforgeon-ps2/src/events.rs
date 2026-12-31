//! Guest-time events of the Emotion Engine: the cycle clock, vertical blank, the four hardware
//! timers, kernel alarms, DMA completion and the delivery of interrupts to guest handlers.
//!
//! Everything here is measured in EE cycles, never in host time, so a slow host slows the guest
//! down without changing the order in which the guest observes events.

use std::time::Duration;

use crate::ee::{DmacHandler, EeState, IntcHandler, StepOutcome};
use crate::idle::IdleLoop;
use crate::iop::EE_CYCLES_PER_CYCLE;

/// EE core clock in Hz.
pub const EE_CLOCK_HZ: u64 = 294_912_000;
/// Cycles per NTSC field (59.94 Hz).
const FRAME_CYCLES_NTSC: u64 = 4_920_115;
/// Cycles per PAL field (50 Hz).
const FRAME_CYCLES_PAL: u64 = 5_898_240;
/// The vertical blank takes roughly one twelfth of a field.
const VBLANK_DIVISOR: u64 = 12;
/// Cycles per scanline.
const HBLANK_CYCLES: u64 = 18_743;
/// Longest stretch of instructions between two event checks.
const EVENT_QUANTUM: u64 = 256;
const DMA_CHANNELS: usize = 10;
/// `INTC` causes raised by the vertical blank: `GS`, `VBLANK_S` and `VBLANK_E`.
const VBLANK_CAUSES: u32 = 0b1101;
/// Delay between a DMA kick and its completion interrupt.
const DMA_IRQ_LATENCY: u64 = 512;
/// Cycles between a vertical blank cause appearing in `INTC_STAT` and the CPU taking its
/// interrupt. Programs that clear a cause and poll for it with a handler installed rely on
/// reading it in between.
const INTC_LATENCY: u64 = 16;
/// Instruction budget of one interrupt handler; a handler that exceeds it is abandoned.
const HANDLER_STEP_LIMIT: u64 = 2_000_000;
/// Return address that marks the end of an interrupt handler.
const HANDLER_RETURN: u32 = 0x0000_0FF0;
/// Interrupt stack inside the first megabyte, which user programs never occupy.
const INTERRUPT_STACK: u32 = 0x0007_F000;
/// `Status.EIE`: interrupts enabled by `EI`, cleared by `DI`.
pub(crate) const STATUS_EIE: u32 = 0x0001_0000;
pub(crate) const STATUS_IE: u32 = 0x0000_0001;

/// Scheduling state of the guest clock.
#[derive(Debug, Clone, Default)]
pub struct EventState {
	/// Cycle at which `step` must next look at the clock.
	pub(crate) next_event: u64,
	frame_start: u64,
	in_vblank: bool,
	timer_clock: u64,
	timer_remainder: [u64; 4],
	hblank_seen: u64,
	/// Cycle before which a vertical blank cause is visible but not yet taken.
	intc_due: u64,
	/// DMA channels whose completion interrupt is still to be delivered.
	pending_dmac: u32,
	/// Pending channels whose `D_STAT` flag is not set yet.
	unflagged_dmac: u32,
	/// Cycle at which each pending channel completes.
	dma_due: [u64; DMA_CHANNELS],
	pub(crate) in_interrupt: bool,
	/// Guest handlers called so far.
	handlers_run: u64,
	/// Cycle of the last event check that ran no handler, so left nothing for the next one.
	quiet_check: u64,
	pub(crate) idle_loop: IdleLoop,
}

impl EventState {
	/// Cycle of the earliest DMA completion still to be delivered.
	fn next_dma_due(&self) -> Option<u64> {
		if self.pending_dmac == 0 {
			return None;
		}
		(self.dma_due.iter().enumerate())
			.filter(|(channel, _)| self.pending_dmac & (1 << channel) != 0)
			.map(|(_, &due)| due)
			.min()
	}
}

impl EeState {
	/// Schedules the completion interrupt of DMA channel `channel`.
	pub(crate) fn raise_dmac(&mut self, channel: usize) {
		let due = self.cycles.saturating_add(DMA_IRQ_LATENCY);
		let Some(slot) = self.events.dma_due.get_mut(channel) else {
			return;
		};
		self.events.unflagged_dmac |= 1 << channel;
		// A completion already on its way keeps its time: programs that start transfers more
		// often than the latency would otherwise never see one.
		if self.events.pending_dmac & (1 << channel) == 0 {
			self.events.pending_dmac |= 1 << channel;
			*slot = due;
		}
		self.events.next_event = self.events.next_event.min(*slot);
	}

	/// Forces a complete vertical blank now: start, handlers, end, handlers.
	pub fn tick_vsync(&mut self) {
		self.begin_vblank();
		self.events.intc_due = self.cycles;
		self.dispatch_interrupts();
		self.end_vblank();
		self.events.intc_due = self.cycles;
		self.dispatch_interrupts();
	}

	/// Raises `INTC` causes 4 and 5 for `VIFcode`s with the `i` bit, once the transfer that
	/// carried them on DMA channel 0 or 1 has ended.
	fn raise_vif_interrupts(&mut self) {
		for (channel, cause) in [(0, 4), (1, 5)] {
			let in_flight = self.events.pending_dmac & (1 << channel) != 0
				&& self.events.dma_due[channel] > self.cycles;
			let vif = if channel == 0 {
				&mut self.vif0
			} else {
				&mut self.vif1
			};
			if vif.irq && !in_flight {
				vif.irq = false;
				vif.int_stat = true;
				self.intc_stat |= 1 << cause;
			}
		}
	}

	/// Sets the `D_STAT` flag of every transfer whose time has come, whether or not the
	/// interrupt can be taken: programs poll the flags and branch on them with interrupts off.
	fn flag_completed_dma(&mut self) {
		for channel in 0..DMA_CHANNELS {
			let bit = 1 << channel;
			if self.events.unflagged_dmac & bit != 0 && self.events.dma_due[channel] <= self.cycles
			{
				self.events.unflagged_dmac &= !bit;
				self.dmac.d_stat |= bit;
			}
		}
	}

	/// Advances every time-driven unit to the current cycle and delivers due interrupts.
	pub(crate) fn process_events(&mut self) {
		let handlers_run = self.events.handlers_run;
		self.advance_timers();

		let frame = self.frame_cycles();
		let vblank_at = self.events.frame_start + frame - frame / VBLANK_DIVISOR;
		// The IOP catches up first, so a blank finds it where the EE is.
		self.run_iop();
		if !self.events.in_vblank && self.cycles >= vblank_at {
			self.begin_vblank();
		}
		if self.events.in_vblank && self.cycles >= self.events.frame_start + frame {
			self.end_vblank();
		}

		let hblank = self.cycles / HBLANK_CYCLES;
		if hblank != self.events.hblank_seen {
			self.events.hblank_seen = hblank;
			self.gs.csr |= 0x0004; // HSINT
			if self.kernel.gs_imr & (1 << 10) == 0 {
				self.intc_stat |= 1;
			}
		}

		self.flag_completed_dma();
		self.raise_vif_interrupts();

		if self.gs.take_signal_irq() && self.kernel.gs_imr & (1 << 8) == 0 {
			self.intc_stat |= 1;
		}
		if self.gs.take_finish_irq() && self.kernel.gs_imr & (1 << 9) == 0 {
			self.intc_stat |= 1;
		}

		self.dispatch_interrupts();

		if !self.events.in_interrupt && self.events.handlers_run == handlers_run {
			self.events.quiet_check = self.cycles;
		}
		self.events.next_event = self.next_event_after(self.cycles);
	}

	/// Runs the IOP up to the current cycle; its packets arrive on `SIF0` (DMAC channel 5).
	fn run_iop(&mut self) {
		if self
			.sif
			.run_iop(self.cycles / EE_CYCLES_PER_CYCLE, &mut self.ram)
		{
			self.raise_dmac(5);
		}
	}

	/// Cycle of the next vertical blank start or end.
	fn vblank_boundary(&self) -> u64 {
		let frame = self.frame_cycles();
		if self.events.in_vblank {
			self.events.frame_start + frame
		} else {
			self.events.frame_start + frame - frame / VBLANK_DIVISOR
		}
	}

	/// Cycle of the check that follows one made at `cycle`, while nothing else changes.
	pub(crate) fn next_event_after(&self, cycle: u64) -> u64 {
		let mut next = self
			.vblank_boundary()
			.min(cycle.saturating_add(EVENT_QUANTUM));
		if let Some(due) = self.events.next_dma_due() {
			next = next.min(due);
		}
		if self.events.intc_due > cycle {
			next = next.min(self.events.intc_due);
		}
		if let Some(wake) = self.sif.iop.next_wake() {
			next = next.min(wake.saturating_mul(EE_CYCLES_PER_CYCLE));
		}
		next.max(cycle.saturating_add(1))
	}

	/// Whether a DMA completion is due at `cycle` and only waits for interrupts to be enabled.
	pub(crate) fn dma_overdue(&self, cycle: u64) -> bool {
		self.events.next_dma_due().is_some_and(|due| due <= cycle)
	}

	/// First cycle at which an event check may change something, assuming the guest writes
	/// nothing after `since`. The current cycle when that cannot be promised.
	pub(crate) fn event_horizon(&self, since: u64) -> u64 {
		// A check that ran handlers, or none since the loop began, may have left work behind,
		// and so may a VIF interrupt that waits for its transfer.
		if self.events.quiet_check < since || self.vif0.irq || self.vif1.irq {
			return self.cycles;
		}
		let mut horizon = self.vblank_boundary();
		if self.gs.csr & 0x0004 == 0 {
			horizon = horizon.min((self.events.hblank_seen + 1) * HBLANK_CYCLES);
		}
		for timer in 0..4 {
			let mode = self.timer_mode[timer];
			if mode & 0x80 == 0 {
				continue;
			}
			let (count, compare) = (
				u64::from(self.timer_count[timer]),
				u64::from(self.timer_comp[timer]),
			);
			let to_compare = if compare > count {
				compare - count
			} else {
				compare + 0x1_0000 - count
			};
			let ticks = to_compare.min(0x1_0000_u64.saturating_sub(count));
			let cycles =
				(ticks * timer_divisor(mode)).saturating_sub(self.events.timer_remainder[timer]);
			horizon = horizon.min(self.events.timer_clock + cycles);
		}
		for alarm in &self.kernel.alarms {
			horizon = horizon.min(alarm.due);
		}
		if self.events.intc_due > self.cycles {
			horizon = horizon.min(self.events.intc_due);
		}
		// A running module may write EE memory at any moment.
		if let Some(wake) = self.sif.iop.next_wake() {
			horizon = horizon.min(wake.saturating_mul(EE_CYCLES_PER_CYCLE));
		}
		if (self.interrupts_enabled() || self.events.unflagged_dmac != 0)
			&& let Some(due) = self.events.next_dma_due()
		{
			horizon = horizon.min(due);
		}
		horizon.max(self.cycles)
	}

	/// Real-time length of one guest video field (59.94 Hz NTSC or 50 Hz PAL).
	#[must_use]
	pub fn frame_duration(&self) -> Duration {
		Duration::from_nanos(self.frame_cycles() * 1_000_000_000 / EE_CLOCK_HZ)
	}

	fn frame_cycles(&self) -> u64 {
		// `SetGsCrt` mode 3 is PAL.
		if self.kernel.gs_crt_mode == 3 {
			FRAME_CYCLES_PAL
		} else {
			FRAME_CYCLES_NTSC
		}
	}

	fn begin_vblank(&mut self) {
		self.events.in_vblank = true;
		self.events.intc_due = self.cycles.saturating_add(INTC_LATENCY);
		self.sif.iop.vertical_blank(false);
		self.intc_stat |= 1 << 2; // VBLANK_S
		self.gs.csr = (self.gs.csr | 0x0008) ^ 0x2000; // VSINT, FIELD
		if self.kernel.gs_imr & (1 << 11) == 0 {
			self.intc_stat |= 1;
		}
		self.gs.frames_presented = self.gs.frames_presented.wrapping_add(1);
		// `SetVSyncFlag` is one-shot: flag = 1 and the CSR value at this blank.
		let flag = std::mem::take(&mut self.kernel.vsync_end_ptr);
		if flag != 0 {
			self.write_u32(flag, 1);
		}
		let csr_copy = std::mem::take(&mut self.kernel.vsync_count_ptr);
		if csr_copy != 0 {
			let csr = self.read_u64(0x1200_1000);
			self.write_u64(csr_copy, csr);
		}
	}

	fn end_vblank(&mut self) {
		self.events.in_vblank = false;
		self.events.intc_due = self.cycles.saturating_add(INTC_LATENCY);
		self.sif.iop.vertical_blank(true);
		self.intc_stat |= 1 << 3; // VBLANK_E
		let frame = self.frame_cycles();
		self.events.frame_start += frame;
		if self.cycles >= self.events.frame_start + frame {
			self.events.frame_start = self.cycles;
		}
	}

	/// Current value of timer `index`, including cycles not yet folded into the counter.
	pub(crate) fn timer_value(&self, index: usize) -> u32 {
		let mode = self.timer_mode[index];
		if mode & 0x80 == 0 {
			return self.timer_count[index];
		}
		let pending = self.events.timer_remainder[index] + (self.cycles - self.events.timer_clock);
		#[allow(clippy::cast_possible_truncation, reason = "timer counters are 16-bit")]
		let ticks = (pending / timer_divisor(mode)) as u32;
		self.timer_count[index].wrapping_add(ticks) & 0xFFFF
	}

	/// Folds elapsed cycles into the enabled timers (`CUE`) and raises their interrupts.
	pub(crate) fn advance_timers(&mut self) {
		let delta = self.cycles.saturating_sub(self.events.timer_clock);
		self.events.timer_clock = self.cycles;
		for t in 0..4 {
			let mode = self.timer_mode[t];
			if mode & 0x80 == 0 {
				continue;
			}
			let divisor = timer_divisor(mode);
			let total = self.events.timer_remainder[t] + delta;
			self.events.timer_remainder[t] = total % divisor;
			let ticks = total / divisor;
			if ticks == 0 {
				continue;
			}
			let old = u64::from(self.timer_count[t]);
			let compare = u64::from(self.timer_comp[t]);
			let mut new = old + ticks;
			let distance = if compare > old {
				compare - old
			} else {
				compare + 0x1_0000 - old
			};
			if ticks >= distance {
				self.flag_timer(t, mode & 0x0100 != 0, 0x0400);
				if mode & 0x40 != 0 {
					// ZRET: the counter restarts at the compare match.
					new = (ticks - distance) % compare.max(1);
				}
			}
			if new > 0xFFFF {
				self.flag_timer(t, mode & 0x0200 != 0, 0x0800);
				new &= 0xFFFF;
			}
			#[allow(clippy::cast_possible_truncation, reason = "masked to 16 bits")]
			{
				self.timer_count[t] = new as u32 & 0xFFFF;
			}
		}
	}

	fn flag_timer(&mut self, timer: usize, interrupt: bool, flag: u32) {
		let fresh = self.timer_mode[timer] & flag == 0;
		self.timer_mode[timer] |= flag;
		if interrupt && fresh {
			self.intc_stat |= 1 << (9 + timer);
		}
	}

	/// Runs the guest handlers of every pending, enabled interrupt, then lets the scheduler
	/// preempt if a handler woke a more urgent thread.
	fn dispatch_interrupts(&mut self) {
		if self.events.in_interrupt {
			return;
		}
		self.fire_due_alarms();
		if !self.interrupts_enabled() {
			return;
		}

		if self.dma_overdue(self.cycles) {
			let now = self.cycles;
			let pending = self.events.pending_dmac;
			let due = (self.events.dma_due.iter().zip(0u32..))
				.filter(|&(&at, channel)| pending & (1 << channel) != 0 && at <= now)
				.fold(0, |mask, (_, channel)| mask | (1 << channel));
			self.events.pending_dmac &= !due;
			for channel in (0u32..).take(DMA_CHANNELS) {
				if due & (1 << channel) != 0 {
					self.deliver_dmac(channel);
				}
			}
		}

		// Causes of the vertical blank that just started or ended are not taken yet.
		let held = if self.cycles < self.events.intc_due {
			VBLANK_CAUSES
		} else {
			0
		};
		let ready = self.intc_stat & self.kernel.intc_enabled_mask & !held;
		if ready != 0 {
			for cause in 0..16u32 {
				if ready & (1 << cause) == 0 {
					continue;
				}
				let handlers: Vec<IntcHandler> = self
					.kernel
					.intc_handlers
					.iter()
					.copied()
					.filter(|h| h.cause == cause)
					.collect();
				if handlers.is_empty() {
					// Nobody to acknowledge it: leave the bit for code that polls INTC_STAT.
					continue;
				}
				self.intc_stat &= !(1 << cause);
				for h in handlers {
					self.kernel.intc_irqs_fired = self.kernel.intc_irqs_fired.saturating_add(1);
					self.call_handler(h.func, h.gp, [cause, h.arg, 0]);
				}
			}
		}

		self.run_scheduler();
	}

	fn deliver_dmac(&mut self, channel: u32) {
		let enabled = self.kernel.dmac_enabled_mask & (1 << channel) != 0;
		let handlers: Vec<DmacHandler> = if enabled {
			self.kernel
				.dmac_handlers
				.iter()
				.copied()
				.filter(|h| h.channel == channel)
				.collect()
		} else {
			Vec::new()
		};
		if !handlers.is_empty() {
			self.dmac.acknowledge(channel);
		}
		if channel == 5 {
			// SIF0 carries the IOP's replies, one packet per interrupt.
			let callbacks = std::mem::take(&mut self.sif.pending_callbacks);
			// A handler may send the next request. Its reply raises the channel again: serving it
			// here would never return for a program that streams from its handlers.
			for _ in 0..self.sif.sif0_replies() {
				self.sif.deliver_sif0_reply(&mut self.ram);
				self.run_dmac_handlers(channel, &handlers);
			}
			// Without a kernel handler, the client's `end_function` is called directly.
			if handlers.is_empty() {
				let gp = self.gpr_u32(28);
				for (func, arg) in callbacks {
					self.call_handler(func, gp, [arg, 0, 0]);
				}
			}
		} else {
			self.run_dmac_handlers(channel, &handlers);
		}
	}

	fn run_dmac_handlers(&mut self, channel: u32, handlers: &[DmacHandler]) {
		for h in handlers {
			self.kernel.dmac_irqs_fired = self.kernel.dmac_irqs_fired.saturating_add(1);
			self.call_handler(h.func, h.gp, [channel, h.arg, 0]);
		}
	}

	fn fire_due_alarms(&mut self) {
		if self.kernel.alarms.iter().all(|a| a.due > self.cycles) {
			return;
		}
		let now = self.cycles;
		let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.kernel.alarms)
			.into_iter()
			.partition(|a| a.due <= now);
		self.kernel.alarms = waiting;
		for alarm in due {
			self.call_handler(
				alarm.func,
				alarm.gp,
				[alarm.id.cast_unsigned(), alarm.time, alarm.arg],
			);
		}
	}

	/// Calls guest `func(a0, a1, a2)` in interrupt context and restores the interrupted registers.
	fn call_handler(&mut self, func: u32, gp: u32, args: [u32; 3]) {
		if func < 0x0001_0000 {
			return;
		}
		self.events.handlers_run += 1;
		let saved_gpr = self.gpr;
		let saved_pc = self.pc;
		let saved_hilo = (self.hi, self.lo, self.hi1, self.lo1, self.sa);
		let was_idle = std::mem::replace(&mut self.kernel.idle, false);
		self.events.in_interrupt = true;

		self.set_gpr_u32(4, args[0]);
		self.set_gpr_u32(5, args[1]);
		self.set_gpr_u32(6, args[2]);
		if gp != 0 {
			self.set_gpr_u32(28, gp);
		}
		self.set_gpr_u32(29, INTERRUPT_STACK);
		self.set_gpr_u32(31, HANDLER_RETURN);
		self.pc = func;

		for _ in 0..HANDLER_STEP_LIMIT {
			if self.pc == HANDLER_RETURN || self.pc < 0x0001_0000 {
				break;
			}
			if self.step() == StepOutcome::Halt {
				break;
			}
		}

		self.events.in_interrupt = false;
		self.kernel.idle = was_idle;
		self.gpr = saved_gpr;
		self.pc = saved_pc;
		(self.hi, self.lo, self.hi1, self.lo1, self.sa) = saved_hilo;
	}
}

/// EE cycles per count for `Tn_MODE.CLKS`: bus clock, /16, /256 (bus = EE / 2) or `HBLANK`.
const fn timer_divisor(mode: u32) -> u64 {
	match mode & 3 {
		0 => 2,
		1 => 32,
		2 => 512,
		_ => HBLANK_CYCLES,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Writes a handler that stores `value` at `flag` and returns.
	fn store_handler(ee: &mut EeState, at: u32, flag: u16, value: u16) {
		let lui = 0x3C08_0020; // lui t0, 0x0020
		let ori = 0x3409_0000 | u32::from(value); // ori t1, zero, value
		let sw = 0xAD09_0000 | u32::from(flag); // sw t1, flag(t0)
		for (i, word) in [lui, ori, sw, 0x03E0_0008, 0].into_iter().enumerate() {
			#[allow(clippy::cast_possible_truncation)]
			ee.write_u32(at + i as u32 * 4, word);
		}
	}

	#[test]
	fn dma_completion_reaches_the_registered_handler_after_a_latency() {
		let mut ee = EeState::new();
		store_handler(&mut ee, 0x0010_0000, 0x10, 0x55);
		ee.kernel.dmac_handlers.push(DmacHandler {
			id: 1,
			channel: 2,
			func: 0x0010_0000,
			arg: 0,
			gp: 0,
		});
		ee.kernel.dmac_enabled_mask = 1 << 2;
		// Spin at 0x0010_1000 with `beq zero, zero, -1`.
		ee.write_u32(0x0010_1000, 0x1000_FFFF);
		ee.pc = 0x0010_1000;
		ee.raise_dmac(2);
		for _ in 0..DMA_IRQ_LATENCY * 2 {
			ee.step();
		}
		assert_eq!(ee.read_u32(0x0020_0010), 0x55);
		assert_eq!(ee.kernel.dmac_irqs_fired, 1);
		assert!((0x0010_1000..0x0010_1008).contains(&ee.pc));
	}

	#[test]
	fn a_reply_requested_by_a_handler_waits_for_its_own_interrupt() {
		const DESCRIPTOR: u32 = 0x0020_0100;
		const PACKET: u32 = 0x0020_0200;
		let mut ee = EeState::new();
		// Counts its calls at 0x0020_0000 and, for the first 49, binds one more service.
		let handler = [
			0x3C08_0020, // lui t0, 0x20
			0x8D09_0000, // lw t1, 0(t0)
			0x2529_0001, // addiu t1, t1, 1
			0xAD09_0000, // sw t1, 0(t0)
			0x2D2A_0032, // sltiu t2, t1, 50
			0x1140_0006, // beq t2, zero, end
			0,
			0x3C04_0020, // lui a0, 0x20
			0x3484_0100, // ori a0, a0, 0x100
			0x2405_0001, // addiu a1, zero, 1
			0x2403_0077, // addiu v1, zero, 0x77 (SifSetDma)
			0x0000_000C, // syscall
			0x03E0_0008, // end: jr ra
			0,
		];
		for (address, word) in (0x0010_0000..).step_by(4).zip(handler) {
			ee.write_u32(address, word);
		}
		ee.write_u32(DESCRIPTOR, PACKET);
		ee.write_u32(DESCRIPTOR + 8, 64);
		ee.write_u32(PACKET + 8, 0x8000_0009); // SIF_CMD_BIND
		ee.write_u32(PACKET + 28, 0x0020_0400); // client
		ee.sif.sys_regs[1] = 0x0020_0300;
		ee.kernel.dmac_handlers.push(DmacHandler {
			id: 1,
			channel: 5,
			func: 0x0010_0000,
			arg: 0,
			gp: 0,
		});
		ee.kernel.dmac_enabled_mask = 1 << 5;
		ee.write_u32(0x0010_1000, 0x1000_FFFF); // beq zero, zero, -1
		ee.pc = 0x0010_1000;
		ee.sif.execute_sif_set_dma(DESCRIPTOR, 1, &mut ee.ram);
		ee.raise_dmac(5);

		while ee.kernel.dmac_irqs_fired == 0 {
			ee.step();
		}
		assert_eq!(ee.kernel.dmac_irqs_fired, 1, "one interrupt, one reply");
		let first = ee.cycles;
		while ee.read_u32(0x0020_0000) < 50 {
			ee.step();
		}
		assert!(ee.cycles - first >= 49 * DMA_IRQ_LATENCY);
	}

	#[test]
	fn a_later_transfer_does_not_postpone_a_completion_that_is_already_due() {
		let mut ee = EeState::new();
		store_handler(&mut ee, 0x0010_0000, 0x10, 0x55);
		ee.kernel.dmac_handlers.push(DmacHandler {
			id: 1,
			channel: 2,
			func: 0x0010_0000,
			arg: 0,
			gp: 0,
		});
		ee.kernel.dmac_enabled_mask = 1 << 2;
		ee.write_u32(0x0010_1000, 0x1000_FFFF); // beq zero, zero, -1
		ee.pc = 0x0010_1000;
		ee.raise_dmac(2);
		for _ in 0..3 {
			let kick = ee.cycles + DMA_IRQ_LATENCY / 2;
			while ee.cycles < kick {
				ee.step();
			}
			ee.raise_dmac(9);
		}
		assert_eq!(ee.kernel.dmac_irqs_fired, 1);
	}

	#[test]
	fn enabled_timer_counts_bus_cycles_and_flags_its_compare_match() {
		let mut ee = EeState::new();
		ee.write_u32(0x1000_0020, 100); // T0_COMP
		ee.write_u32(0x1000_0010, 0x0180); // CUE | CMPE, bus clock
		ee.cycles = 202;
		ee.advance_timers();
		assert_eq!(ee.read_u32(0x1000_0000), 101);
		assert_ne!(ee.read_u32(0x1000_0010) & 0x0400, 0);
		assert_ne!(ee.intc_stat & (1 << 9), 0);
	}

	#[test]
	fn vertical_blank_arrives_once_per_field_of_guest_cycles() {
		let mut ee = EeState::new();
		for _ in 0..3 {
			ee.cycles += FRAME_CYCLES_NTSC;
			ee.process_events();
			ee.process_events();
		}
		assert_eq!(ee.gs.frames_presented, 3);
		assert_ne!(ee.read_u32(0x1200_1000) & 0x0008, 0);
		ee.write_u32(0x1200_1000, 0x0008);
		assert_eq!(ee.read_u32(0x1200_1000) & 0x0008, 0);
	}
}
