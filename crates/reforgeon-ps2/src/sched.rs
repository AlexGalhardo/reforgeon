//! Priority scheduler of the kernel HLE.
//!
//! The PlayStation 2 kernel is priority based and has no time slicing: the runnable thread with
//! the lowest priority number runs until it blocks, yields, or a more urgent thread wakes.

use crate::ee::{EeState, HleThread, KernelHle};

impl HleThread {
	fn is_runnable(&self) -> bool {
		self.active && !self.sleeping && !self.suspended && self.waiting_sema.is_none()
	}
}

impl KernelHle {
	/// Puts `tid` at the back of its priority queue.
	pub(crate) fn enqueue(&mut self, tid: i32) {
		self.ready_sequence += 1;
		let sequence = self.ready_sequence;
		if let Some(t) = self.threads.get_mut(&tid) {
			t.ready_order = sequence;
		}
	}

	/// Most urgent runnable thread other than `except`.
	fn best_ready(&self, except: Option<i32>) -> Option<&HleThread> {
		self.threads
			.values()
			.filter(|t| Some(t.id) != except && t.is_runnable())
			.min_by_key(|t| (t.priority, t.ready_order))
	}

	/// Re-evaluates which thread owns the CPU. With nothing runnable the CPU idles until an
	/// interrupt wakes a thread.
	pub(crate) fn reschedule(&mut self, ee: &mut EeState) {
		if self.idle {
			if let Some(next) = self.best_ready(None).map(|t| t.id) {
				self.load_context(ee, next);
			}
			return;
		}
		let current = self.current_thread;
		let running = self.threads.get(&current);
		let runnable = running.is_some_and(HleThread::is_runnable);
		let priority = running.map_or(i32::MAX, |t| t.priority);
		match self.best_ready(Some(current)).map(|t| (t.id, t.priority)) {
			Some((next, urgency)) if !runnable || urgency < priority => {
				self.save_context(ee);
				self.load_context(ee, next);
			}
			None if !runnable => {
				self.save_context(ee);
				self.idle = true;
			}
			_ => {}
		}
	}

	/// `RotateThreadReadyQueue`: moves the head of the `priority` queue to its back.
	pub(crate) fn rotate(&mut self, ee: &mut EeState, priority: i32) {
		let current = self.current_thread;
		let running_here = self
			.threads
			.get(&current)
			.is_some_and(|t| t.priority == priority);
		if running_here {
			self.enqueue(current);
			let next = self
				.best_ready(Some(current))
				.filter(|t| t.priority <= priority)
				.map(|t| t.id);
			if let Some(next) = next {
				self.save_context(ee);
				self.load_context(ee, next);
			}
		} else if let Some(head) = self
			.threads
			.values()
			.filter(|t| t.priority == priority && t.is_runnable())
			.min_by_key(|t| t.ready_order)
			.map(|t| t.id)
		{
			self.enqueue(head);
		}
	}

	/// Wakes the most urgent thread waiting on semaphore `sid`; returns whether one was waiting.
	pub(crate) fn wake_sema_waiter(&mut self, sid: i32, value: u32) -> bool {
		let Some(tid) = self
			.threads
			.values()
			.filter(|t| t.active && t.waiting_sema == Some(sid))
			.min_by_key(|t| (t.priority, t.ready_order))
			.map(|t| t.id)
		else {
			return false;
		};
		if let Some(t) = self.threads.get_mut(&tid) {
			t.waiting_sema = None;
			t.gpr[2] = u128::from(value);
		}
		self.enqueue(tid);
		true
	}

	fn save_context(&mut self, ee: &EeState) {
		if let Some(t) = self.threads.get_mut(&self.current_thread) {
			t.pc = ee.pc;
			t.gpr = ee.gpr;
			t.hi = ee.hi;
			t.lo = ee.lo;
		}
	}

	fn load_context(&mut self, ee: &mut EeState, tid: i32) {
		if let Some(t) = self.threads.get(&tid) {
			ee.pc = t.pc;
			ee.gpr = t.gpr;
			ee.hi = t.hi;
			ee.lo = t.lo;
			self.current_thread = tid;
			self.idle = false;
		}
	}
}
