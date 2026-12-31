//! Clean-room PlayStation 2 Emotion Engine (`EE`) CPU state, 32 MiB Main RAM + 16 KiB Scratchpad,
//! MIPS R5900 executor, and PS2 Kernel HLE syscall layer.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::dmac::DmacState;
use crate::elf::ElfImage;
use crate::events::{EventState, STATUS_EIE, STATUS_IE};
use crate::gaps::{Gap, Gaps};
use crate::gs::GsState;
use crate::icache::DecodeCache;
use crate::idle::MAX_BACK_EDGE;
use crate::ipu::IpuState;
use crate::mmi::{signed_divide, unsigned_divide};
use crate::r5900::Instr;
use crate::sif::SifState;
use crate::vif::Vif1State;
use crate::vu::Vu1State;

/// Size of PlayStation 2 Emotion Engine main RAM (32 MiB).
pub const EE_RAM_SIZE: usize = 32 * 1024 * 1024;
/// Size of Emotion Engine fast scratchpad RAM (16 KiB at `0x7000_0000`).
pub const EE_SCRATCHPAD_SIZE: usize = 16 * 1024;

/// Objects the kernel holds at once; creating one more fails with -1.
const MAX_THREADS: usize = 256;
const MAX_SEMAPHORES: usize = 256;
/// Handlers of each interrupt controller.
const MAX_HANDLERS: usize = 128;

/// The encoding of `ERET`.
const ERET: u32 = 0x4200_0018;
/// `Status.EXL` and `Status.ERL`: the CPU is handling an exception or an error.
const STATUS_EXL: u32 = 1 << 1;
const STATUS_ERL: u32 = 1 << 2;
/// Return address of a thread's entry function: reaching it ends the thread.
const EXIT_SENTINEL: u32 = 0x0000_0FF4;

/// Offset into main RAM for the cached, uncached, accelerated and kernel segment mirrors.
#[inline]
fn ram_offset(addr: u32) -> Option<usize> {
	matches!(addr >> 25, 0x00 | 0x10 | 0x18 | 0x40 | 0x50).then_some((addr & 0x01FF_FFFF) as usize)
}

/// VU memories mapped at `0x1100_0000`: `(unit, byte offset, is micro memory)`.
fn vu_memory(addr: u32) -> Option<(u8, usize, bool)> {
	let phys = addr & 0x1FFF_FFFF;
	let offset = (phys & 0x3FFF) as usize;
	match phys {
		0x1100_0000..=0x1100_0FFF => Some((0, offset & 0x0FFF, true)),
		0x1100_4000..=0x1100_4FFF => Some((0, offset & 0x0FFF, false)),
		0x1100_8000..=0x1100_BFFF => Some((1, offset, true)),
		0x1100_C000..=0x1100_FFFF => Some((1, offset, false)),
		_ => None,
	}
}

/// Result of executing one R5900 step or basic block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
	Continue,
	Syscall(u32),
	Halt,
}

/// Thread control block tracked by the clean-room PS2 Kernel HLE with saved register context
/// for multi-thread switching (`StartThread` / `SleepThread` / `RotateThreadReadyQueue`).
#[derive(Debug, Clone)]
pub struct HleThread {
	pub id: i32,
	pub entry: u32,
	pub stack_top: u32,
	pub stack_size: u32,
	pub gp: u32,
	pub priority: i32,
	pub active: bool,
	pub sleeping: bool,
	pub suspended: bool,
	/// `WakeupThread` calls that arrived before the matching `SleepThread`.
	pub wakeup_count: u32,
	/// Position inside the priority queue; the lowest runs first.
	pub ready_order: u64,
	pub waiting_sema: Option<i32>,
	pub pc: u32,
	pub gpr: [u128; 32],
	pub hi: u64,
	pub lo: u64,
}

/// Semaphore tracked by the clean-room PS2 Kernel HLE.
#[derive(Debug, Clone)]
pub struct HleSema {
	pub id: i32,
	pub count: i32,
	pub max_count: i32,
}

/// Registered EE INTC interrupt handler (`AddIntcHandler`, `syscall 0x10`).
#[derive(Debug, Clone, Copy)]
pub struct IntcHandler {
	pub id: i32,
	pub cause: u32,
	pub func: u32,
	pub arg: u32,
	/// `$gp` of the registering code, restored for the handler.
	pub gp: u32,
}

/// Registered EE DMAC interrupt handler (`AddDmacHandler`, `syscall 0x12`).
#[derive(Debug, Clone, Copy)]
pub struct DmacHandler {
	pub id: i32,
	pub channel: u32,
	pub func: u32,
	pub arg: u32,
	/// `$gp` of the registering code, restored for the handler.
	pub gp: u32,
}

/// Registered EE kernel alarm (`SetAlarm`, `syscall 0xFC`).
#[derive(Debug, Clone, Copy)]
pub struct KernelAlarm {
	pub id: i32,
	/// Requested delay in scanlines.
	pub time: u32,
	/// Guest cycle at which the alarm fires.
	pub due: u64,
	pub func: u32,
	pub arg: u32,
	/// `$gp` of the registering code, restored for the callback.
	pub gp: u32,
}

/// Clean-room PlayStation 2 BIOS / Kernel HLE (`syscall 0x00..=0xFF`).
#[derive(Debug, Default)]
pub struct KernelHle {
	pub threads: BTreeMap<i32, HleThread>,
	pub semas: BTreeMap<i32, HleSema>,
	pub intc_handlers: Vec<IntcHandler>,
	pub intc_enabled_mask: u32,
	pub dmac_handlers: Vec<DmacHandler>,
	pub dmac_enabled_mask: u32,
	pub alarms: Vec<KernelAlarm>,
	pub next_alarm_id: i32,
	pub next_handler_id: i32,
	pub next_thread_id: i32,
	pub next_sema_id: i32,
	pub current_thread: i32,
	/// No thread can run; the CPU waits for an interrupt.
	pub idle: bool,
	pub ready_sequence: u64,
	/// Lowest address of the main thread's stack, which bounds the heap.
	pub main_stack_bottom: u32,
	/// Boot executable path (e.g. `cdrom0:\SLUS_200.00;1`) written into `SetupThread`'s `args`.
	pub boot_arg: Option<String>,
	pub gs_imr: u64,
	pub gs_crt_interlace: u32,
	pub gs_crt_mode: u32,
	pub gs_crt_ffmd: u32,
	pub osd_config: u32,
	pub heap_end: u32,
	pub vsync_end_ptr: u32,
	pub vsync_count_ptr: u32,
	pub syscalls_handled: u64,
	pub intc_irqs_fired: u64,
	pub dmac_irqs_fired: u64,
}

impl KernelHle {
	#[must_use]
	pub fn new() -> Self {
		let mut threads = BTreeMap::new();
		threads.insert(
			1,
			HleThread {
				id: 1,
				entry: 0,
				stack_top: 0x01FF_FFF0,
				stack_size: 0,
				gp: 0,
				priority: 64,
				active: true,
				sleeping: false,
				suspended: false,
				wakeup_count: 0,
				ready_order: 0,
				waiting_sema: None,
				pc: 0,
				gpr: [0; 32],
				hi: 0,
				lo: 0,
			},
		);
		Self {
			threads,
			semas: BTreeMap::new(),
			intc_handlers: Vec::new(),
			intc_enabled_mask: 0,
			dmac_handlers: Vec::new(),
			dmac_enabled_mask: 0,
			alarms: Vec::new(),
			next_alarm_id: 1,
			next_handler_id: 1,
			next_thread_id: 2,
			next_sema_id: 1,
			current_thread: 1,
			idle: false,
			ready_sequence: 0,
			main_stack_bottom: 0x01F0_0000,
			boot_arg: None,
			// Every GS interrupt source starts masked.
			gs_imr: 0xFF00,
			gs_crt_interlace: 1,
			gs_crt_mode: 2,
			gs_crt_ffmd: 1,
			osd_config: 0x0000_0001,
			heap_end: 0x01F0_0000,
			vsync_end_ptr: 0,
			vsync_count_ptr: 0,
			syscalls_handled: 0,
			intc_irqs_fired: 0,
			dmac_irqs_fired: 0,
		}
	}

	/// Dispatches a PS2 Emotion Engine kernel syscall (`$v1` holds syscall number).
	#[allow(clippy::too_many_lines)]
	pub fn handle_syscall(&mut self, ee: &mut EeState) -> StepOutcome {
		self.syscalls_handled = self.syscalls_handled.saturating_add(1);
		// Negative 32-bit syscall IDs (-1..-127) are interrupt-safe `i*` variants; positive
		// IDs 0x80..0xFF remain positive (must NOT be truncated via `i8`).
		let raw_v1 = ee.gpr_u32(3).cast_signed();
		let num = raw_v1.unsigned_abs() & 0xFF;
		match num {
			0x01 => {
				// ResetEE
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x02 => {
				// SetGsCrt(interlace, mode, ffmd)
				self.gs_crt_interlace = ee.gpr_u32(4);
				self.gs_crt_mode = ee.gpr_u32(5);
				self.gs_crt_ffmd = ee.gpr_u32(6);
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x04 => StepOutcome::Halt, // Exit
			0x07 => {
				// ExecPS2(entry, gp, argc, argv): restart on a program already in memory.
				let (entry, gp) = (ee.gpr_u32(4), ee.gpr_u32(5));
				let (count, strings) = (ee.gpr_u32(6), ee.gpr_u32(7));
				ee.pc = entry;
				ee.set_gpr_u32(28, gp);
				ee.set_gpr_u32(4, count);
				ee.set_gpr_u32(5, strings);
				StepOutcome::Continue
			}
			0x10 => {
				// AddIntcHandler(cause, func, next, arg)
				if self.intc_handlers.len() >= MAX_HANDLERS {
					ee.set_gpr_u32(2, u32::MAX);
					return StepOutcome::Continue;
				}
				let cause = ee.gpr_u32(4);
				let func = ee.gpr_u32(5);
				let arg = ee.gpr_u32(7);
				let id = self.next_handler_id;
				self.next_handler_id = self.next_handler_id.saturating_add(1);
				if func >= 0x0001_0000 {
					self.intc_handlers.push(IntcHandler {
						id,
						cause,
						func,
						arg,
						gp: ee.gpr_u32(28),
					});
				}
				#[allow(clippy::cast_sign_loss, reason = "positive handler id")]
				ee.set_gpr_u32(2, id as u32);
				StepOutcome::Continue
			}
			0x11 => {
				// RemoveIntcHandler(cause, id)
				let cause = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 handler id is signed i32")]
				let id = ee.gpr_u32(5) as i32;
				self.intc_handlers
					.retain(|h| !(h.cause == cause && h.id == id));
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x14 | 0x1A => {
				// EnableIntc(cause)
				let cause = ee.gpr_u32(4) & 31;
				let prev = (self.intc_enabled_mask >> cause) & 1;
				self.intc_enabled_mask |= 1u32 << cause;
				ee.set_gpr_u32(2, prev);
				StepOutcome::Continue
			}
			0x15 | 0x1B => {
				// DisableIntc(cause)
				let cause = ee.gpr_u32(4) & 31;
				let prev = (self.intc_enabled_mask >> cause) & 1;
				self.intc_enabled_mask &= !(1u32 << cause);
				ee.set_gpr_u32(2, prev);
				StepOutcome::Continue
			}
			0x12 => {
				// AddDmacHandler(channel, func, next, arg)
				if self.dmac_handlers.len() >= MAX_HANDLERS {
					ee.set_gpr_u32(2, u32::MAX);
					return StepOutcome::Continue;
				}
				let channel = ee.gpr_u32(4);
				let func = ee.gpr_u32(5);
				let arg = ee.gpr_u32(7);
				let id = self.next_handler_id;
				self.next_handler_id = self.next_handler_id.saturating_add(1);
				if func >= 0x0001_0000 {
					self.dmac_handlers.push(DmacHandler {
						id,
						channel,
						func,
						arg,
						gp: ee.gpr_u32(28),
					});
				}
				#[allow(clippy::cast_sign_loss, reason = "positive handler id")]
				ee.set_gpr_u32(2, id as u32);
				StepOutcome::Continue
			}
			0x13 => {
				// RemoveDmacHandler(channel, id)
				let channel = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 handler id is signed i32")]
				let id = ee.gpr_u32(5) as i32;
				self.dmac_handlers
					.retain(|h| !(h.channel == channel && h.id == id));
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x16 | 0x1C => {
				// EnableDmac(channel)
				let ch = ee.gpr_u32(4) & 31;
				let prev = (self.dmac_enabled_mask >> ch) & 1;
				self.dmac_enabled_mask |= 1u32 << ch;
				ee.set_gpr_u32(2, prev);
				StepOutcome::Continue
			}
			0x17 | 0x1D => {
				// DisableDmac(channel)
				let ch = ee.gpr_u32(4) & 31;
				let prev = (self.dmac_enabled_mask >> ch) & 1;
				self.dmac_enabled_mask &= !(1u32 << ch);
				ee.set_gpr_u32(2, prev);
				StepOutcome::Continue
			}
			0x20 => {
				// CreateThread
				if self.threads.len() >= MAX_THREADS {
					ee.set_gpr_u32(2, u32::MAX);
					return StepOutcome::Continue;
				}
				let tid = self.next_thread_id;
				self.next_thread_id = self.next_thread_id.saturating_add(1);
				let param_addr = ee.gpr_u32(4);
				let entry = ee.read_u32(param_addr.wrapping_add(4));
				let stack = ee.read_u32(param_addr.wrapping_add(8));
				let stack_sz = ee.read_u32(param_addr.wrapping_add(12));
				let gp = ee.read_u32(param_addr.wrapping_add(16));
				#[allow(
					clippy::cast_possible_wrap,
					reason = "PS2 thread priority is signed i32"
				)]
				let prio = ee.read_u32(param_addr.wrapping_add(20)) as i32;
				let mut init_gpr = [0u128; 32];
				let sp = stack.wrapping_add(stack_sz) & !0x0F;
				init_gpr[28] = u128::from(gp);
				init_gpr[29] = u128::from(if sp >= 0x0001_0000 { sp } else { 0x01FE_0000 });
				init_gpr[31] = u128::from(0x0000_0FF4u32); // ExitThread return sentinel
				self.threads.insert(
					tid,
					HleThread {
						id: tid,
						entry,
						stack_top: stack.wrapping_add(stack_sz),
						stack_size: stack_sz,
						gp,
						priority: prio,
						active: false,
						sleeping: false,
						suspended: false,
						wakeup_count: 0,
						ready_order: 0,
						waiting_sema: None,
						pc: entry,
						gpr: init_gpr,
						hi: 0,
						lo: 0,
					},
				);
				#[allow(clippy::cast_sign_loss, reason = "positive thread id")]
				ee.set_gpr_u32(2, tid as u32);
				StepOutcome::Continue
			}
			0x21 => {
				// DeleteThread
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = ee.gpr_u32(4) as i32;
				if tid != self.current_thread {
					self.threads.remove(&tid);
				}
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x22 => {
				// StartThread(tid, arg)
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = ee.gpr_u32(4) as i32;
				let arg = ee.gpr_u32(5);
				ee.set_gpr_u32(2, 0);
				if tid != self.current_thread
					&& let Some(t) = self.threads.get_mut(&tid)
				{
					t.active = true;
					t.sleeping = false;
					t.suspended = false;
					t.wakeup_count = 0;
					t.waiting_sema = None;
					t.pc = t.entry;
					t.gpr = [0; 32];
					t.gpr[4] = u128::from(arg);
					t.gpr[28] = u128::from(t.gp);
					t.gpr[29] = u128::from(t.stack_top & !0x0F);
					t.gpr[31] = u128::from(EXIT_SENTINEL);
					self.enqueue(tid);
				}
				StepOutcome::Continue
			}
			0x23 => {
				// ExitThread
				if let Some(cur) = self.threads.get_mut(&self.current_thread) {
					cur.active = false;
				}
				StepOutcome::Continue
			}
			0x24 => {
				// ExitDeleteThread
				self.threads.remove(&self.current_thread);
				StepOutcome::Continue
			}
			0x25 | 0x26 => {
				// TerminateThread / iTerminateThread
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = ee.gpr_u32(4) as i32;
				if let Some(t) = self.threads.get_mut(&tid) {
					t.active = false;
				}
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x29 | 0x2A => {
				// ChangeThreadPriority(tid, prio)
				#[allow(
					clippy::cast_possible_wrap,
					reason = "PS2 thread id and priority are i32"
				)]
				let tid = ee.gpr_u32(4) as i32;
				#[allow(clippy::cast_possible_wrap, reason = "PS2 priority is i32")]
				let prio = ee.gpr_u32(5) as i32;
				let old = self.threads.get_mut(&tid).map_or(64, |t| {
					let prev = t.priority;
					t.priority = prio;
					prev
				});
				#[allow(clippy::cast_sign_loss, reason = "priority returned in $v0")]
				ee.set_gpr_u32(2, old as u32);
				StepOutcome::Continue
			}
			0x2B | 0x2C => {
				// RotateThreadReadyQueue(priority)
				#[allow(clippy::cast_possible_wrap, reason = "PS2 priority is i32")]
				let prio = ee.gpr_u32(4) as i32;
				ee.set_gpr_u32(2, 0);
				self.rotate(ee, prio);
				StepOutcome::Continue
			}
			0x2D | 0x2E => {
				// ReleaseWaitThread(tid)
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = ee.gpr_u32(4) as i32;
				if let Some(t) = self.threads.get_mut(&tid) {
					t.sleeping = false;
					t.waiting_sema = None;
					self.enqueue(tid);
				}
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x2F => {
				// GetThreadId
				#[allow(clippy::cast_sign_loss, reason = "positive thread id")]
				ee.set_gpr_u32(2, self.current_thread as u32);
				StepOutcome::Continue
			}
			0x30 | 0x31 => {
				// ReferThreadStatus(tid, ee_thread_status_t *)
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let raw_tid = ee.gpr_u32(4) as i32;
				let tid = if raw_tid == 0 {
					self.current_thread
				} else {
					raw_tid
				};
				let ptr = ee.gpr_u32(5);
				let current = self.current_thread;
				let mut status = 0;
				if let Some(t) = self.threads.get(&tid) {
					let waiting = t.sleeping || t.waiting_sema.is_some();
					// THS_RUN, THS_READY, THS_WAIT, THS_SUSPEND or THS_DORMANT.
					status = if !t.active {
						0x10
					} else if waiting {
						if t.suspended { 0x0C } else { 0x04 }
					} else if t.suspended {
						0x08
					} else if tid == current {
						0x01
					} else {
						0x02
					};
					if ptr >= 0x0001_0000 {
						let wait_type = if t.sleeping {
							1
						} else {
							u32::from(t.waiting_sema.is_some()) * 2
						};
						let fields = [
							(0, status),
							(4, t.entry),
							// `StartThread` of the kernel library builds the first context there.
							(8, t.stack_top.wrapping_sub(t.stack_size)),
							(12, t.stack_size),
							(16, t.gp),
							(20, t.priority.cast_unsigned()),
							(24, t.priority.cast_unsigned()),
							(36, wait_type),
							(40, t.waiting_sema.unwrap_or(0).cast_unsigned()),
							(44, t.wakeup_count),
						];
						for (offset, value) in fields {
							ee.write_u32(ptr.wrapping_add(offset), value);
						}
					}
				}
				ee.set_gpr_u32(2, status);
				StepOutcome::Continue
			}
			0x32 => {
				// SleepThread: consume a queued wakeup, otherwise block.
				ee.set_gpr_u32(2, self.current_thread.cast_unsigned());
				if let Some(cur) = self.threads.get_mut(&self.current_thread) {
					if cur.wakeup_count > 0 {
						cur.wakeup_count -= 1;
					} else {
						cur.sleeping = true;
					}
				}
				StepOutcome::Continue
			}
			0x33 | 0x34 => {
				// WakeupThread / iWakeupThread(tid)
				let raw_tid = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = raw_tid as i32;
				if let Some(t) = self.threads.get_mut(&tid) {
					if t.sleeping {
						t.sleeping = false;
						self.enqueue(tid);
					} else {
						t.wakeup_count = t.wakeup_count.saturating_add(1);
					}
				}
				ee.set_gpr_u32(2, raw_tid);
				StepOutcome::Continue
			}
			0x35 | 0x36 => {
				// CancelWakeupThread(tid) -> returns the discarded count
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let raw_tid = ee.gpr_u32(4) as i32;
				let tid = if raw_tid == 0 {
					self.current_thread
				} else {
					raw_tid
				};
				let count = self
					.threads
					.get_mut(&tid)
					.map_or(0, |t| std::mem::take(&mut t.wakeup_count));
				ee.set_gpr_u32(2, count);
				StepOutcome::Continue
			}
			0x37..=0x3A => {
				// SuspendThread (0x37/0x38) and ResumeThread (0x39/0x3A)
				let raw_tid = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = raw_tid as i32;
				if let Some(t) = self.threads.get_mut(&tid) {
					t.suspended = num <= 0x38;
					if num > 0x38 {
						self.enqueue(tid);
					}
				}
				ee.set_gpr_u32(2, raw_tid);
				StepOutcome::Continue
			}
			0x3C => {
				// RFU060_InitMainThread -> returns stack top
				let stack_base = ee.gpr_u32(5);
				let stack_size = ee.gpr_u32(6);
				// A base of -1 places the stack at the very end of memory.
				let top = if stack_base == 0 || stack_base == 0xFFFF_FFFF {
					self.main_stack_bottom = 0x0200_0000u32.saturating_sub(stack_size);
					0x01FF_FFF0
				} else {
					self.main_stack_bottom = stack_base;
					stack_base.wrapping_add(stack_size)
				};
				if let Some(main) = self.threads.get_mut(&self.current_thread) {
					main.stack_top = top;
					main.stack_size = stack_size;
					main.gp = ee.gpr_u32(4);
				}
				ee.set_gpr_u32(28, ee.gpr_u32(4));
				let args_ptr = ee.gpr_u32(7);
				if args_ptr >= 0x0001_0000
					&& let Some(arg) = &self.boot_arg
				{
					// Sony crt0 `_args` layout: `{ u32 argc; u32 argv[16]; char payload[256]; }`.
					let str_ptr = args_ptr.wrapping_add(68);
					ee.write_u32(args_ptr, 1);
					ee.write_u32(args_ptr.wrapping_add(4), str_ptr);
					ee.write_u32(args_ptr.wrapping_add(8), 0);
					for (i, &b) in arg.as_bytes().iter().take(255).enumerate() {
						#[expect(clippy::cast_possible_truncation, reason = "capped at 255")]
						ee.write_u8(str_ptr.wrapping_add(i as u32), b);
					}
					#[expect(clippy::cast_possible_truncation, reason = "capped at 255")]
					ee.write_u8(str_ptr.wrapping_add(arg.len().min(255) as u32), 0);
				}
				ee.set_gpr_u32(2, top);
				StepOutcome::Continue
			}
			0x3D => {
				// RFU061_InitHeap(heap_start, heap_size) -> returns heap end
				let heap_start = ee.gpr_u32(4);
				let heap_size = ee.gpr_u32(5);
				let end = if heap_size == 0 || heap_size == 0xFFFF_FFFF {
					self.main_stack_bottom
				} else {
					heap_start.wrapping_add(heap_size).min(0x01F8_0000)
				};
				self.heap_end = end.max(heap_start);
				ee.set_gpr_u32(2, self.heap_end);
				StepOutcome::Continue
			}
			0x3E => {
				// EndOfHeap -> returns end of EE user heap
				ee.set_gpr_u32(2, self.heap_end);
				StepOutcome::Continue
			}
			0x40 => {
				// CreateSema
				if self.semas.len() >= MAX_SEMAPHORES {
					ee.set_gpr_u32(2, u32::MAX);
					return StepOutcome::Continue;
				}
				let sid = self.next_sema_id;
				self.next_sema_id = self.next_sema_id.saturating_add(1);
				let param = ee.gpr_u32(4);
				// ee_sema_t: count, max_count, init_count, wait_threads, attr, option.
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema counts are i32")]
				let init_c = ee.read_u32(param.wrapping_add(8)) as i32;
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema counts are i32")]
				let max_c = ee.read_u32(param.wrapping_add(4)) as i32;
				self.semas.insert(
					sid,
					HleSema {
						id: sid,
						count: init_c,
						max_count: max_c.max(1),
					},
				);
				#[allow(clippy::cast_sign_loss, reason = "positive sema id")]
				ee.set_gpr_u32(2, sid as u32);
				StepOutcome::Continue
			}
			0x41 | 0x49 => {
				// DeleteSema / iDeleteSema(sid): waiters are released with -1.
				let raw_sid = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = raw_sid as i32;
				while self.wake_sema_waiter(sid, u32::MAX) {}
				self.semas.remove(&sid);
				ee.set_gpr_u32(2, raw_sid);
				StepOutcome::Continue
			}
			0x42 | 0x43 => {
				// SignalSema / iSignalSema -> wake one waiting thread or increment count; returns sid
				let raw_sid = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = raw_sid as i32;
				if !self.wake_sema_waiter(sid, raw_sid)
					&& let Some(s) = self.semas.get_mut(&sid)
				{
					s.count = s.count.saturating_add(1).min(s.max_count);
				}
				ee.set_gpr_u32(2, raw_sid);
				StepOutcome::Continue
			}
			0x44 => {
				// WaitSema(sid) -> acquire if count > 0, else block until a signal.
				let raw_sid = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = raw_sid as i32;
				match self.semas.get_mut(&sid) {
					Some(s) if s.count > 0 => {
						s.count -= 1;
						ee.set_gpr_u32(2, raw_sid);
					}
					// A handler cannot block, and a missing semaphore is an error.
					Some(_) if !ee.events.in_interrupt => {
						ee.set_gpr_u32(2, raw_sid);
						if let Some(cur) = self.threads.get_mut(&self.current_thread) {
							cur.waiting_sema = Some(sid);
						}
					}
					_ => ee.set_gpr_u32(2, 0xFFFF_FFFF),
				}
				StepOutcome::Continue
			}
			0x45 | 0x46 => {
				// PollSema(sid) -> returns `sid` if acquired, or -1 if count == 0
				let raw_sid = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = raw_sid as i32;
				let acquired = if let Some(s) = self.semas.get_mut(&sid)
					&& s.count > 0
				{
					s.count -= 1;
					true
				} else {
					false
				};
				ee.set_gpr_u32(2, if acquired { raw_sid } else { 0xFFFF_FFFF });
				StepOutcome::Continue
			}
			0x47 | 0x48 => {
				// ReferSemaStatus(sid, param_ptr) -> writes current/max counts and returns sid
				let raw_sid = ee.gpr_u32(4);
				let ptr = ee.gpr_u32(5);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = raw_sid as i32;
				if let Some(s) = self.semas.get(&sid)
					&& ptr >= 0x0001_0000
				{
					#[allow(clippy::cast_sign_loss, reason = "PS2 sema struct fields")]
					{
						ee.write_u32(ptr, s.count as u32);
						ee.write_u32(ptr.wrapping_add(4), s.max_count as u32);
						let waiting = self
							.threads
							.values()
							.filter(|t| t.waiting_sema == Some(sid))
							.count();
						ee.write_u32(ptr.wrapping_add(12), u32::try_from(waiting).unwrap_or(0));
					}
				}
				ee.set_gpr_u32(2, raw_sid);
				StepOutcome::Continue
			}
			0x4A => {
				// SetOsdConfigParam(void *addr)
				let ptr = ee.gpr_u32(4);
				if ptr >= 0x0001_0000 {
					self.osd_config = ee.read_u32(ptr);
				} else {
					self.osd_config = ptr;
				}
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x4B => {
				// GetOsdConfigParam(void *addr)
				let ptr = ee.gpr_u32(4);
				if ptr >= 0x0001_0000 {
					ee.write_u32(ptr, self.osd_config);
				}
				ee.set_gpr_u32(2, self.osd_config);
				StepOutcome::Continue
			}
			0x61 | 0x62 | 0x64 | 0x66 | 0x68 | 0x6A => {
				// EnableCache, DisableCache, FlushCache, CpuConfig and their `i*` forms: there
				// are no caches to manage.
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x63 | 0x67 => {
				// GetCop0(register) / iGetCop0
				let value = ee.cop0_register((ee.gpr_u32(4) & 31) as u8);
				ee.set_gpr_u32(2, value);
				StepOutcome::Continue
			}
			0x70 => {
				// GsGetIMR
				ee.set_gpr_u64(2, self.gs_imr);
				StepOutcome::Continue
			}
			0x71 => {
				// GsPutIMR
				let prev = self.gs_imr;
				let next = ee.gpr_u64(4);
				self.gs_imr = next;
				let unmasked = prev & !next;
				let active = (ee.gs.csr & 0x000F) << 8;
				if unmasked & active != 0 {
					ee.intc_stat |= 1;
				}
				ee.set_gpr_u64(2, prev);
				StepOutcome::Continue
			}
			0x73 => {
				// SetVSyncFlag(end_of_frame_ptr, vsync_count_ptr)
				self.vsync_end_ptr = ee.gpr_u32(4);
				self.vsync_count_ptr = ee.gpr_u32(5);
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x74 => {
				// SetSyscall(num, handler): store handler pointer in the kernel syscall table
				// inside low EE kernel RAM (`0x8001_0000 + num * 4`).
				let sys_num = ee.gpr_u32(4) & 0xFF;
				let handler = ee.gpr_u32(5);
				let table_entry = 0x8001_0000u32.wrapping_add(sys_num * 4);
				ee.write_u32(table_entry, handler);
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x76 => {
				// SifDmaStat(id) -> -1 means DMA transfer already completed
				ee.set_gpr_u32(2, 0xFFFF_FFFF);
				StepOutcome::Continue
			}
			0x77 => {
				// SifSetDma(SifDmaTransfer_t *sdd, int len)
				let sdd = ee.gpr_u32(4);
				let len = ee.gpr_u32(5);
				let id = ee.sif.execute_sif_set_dma(sdd, len, &mut ee.ram);
				ee.set_gpr_u32(2, id);
				// The IOP's reply arrives later on SIF0 (DMAC channel 5).
				if ee.sif.has_sif0_reply() || !ee.sif.pending_callbacks.is_empty() {
					ee.raise_dmac(5);
				}
				StepOutcome::Continue
			}
			0x78 => {
				// SifSetDChain
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x79 => {
				// SifSetReg(reg, val)
				let reg = ee.gpr_u32(4);
				let val = ee.gpr_u32(5);
				ee.sif.set_kernel_reg(reg, val);
				ee.set_gpr_u32(2, 1);
				StepOutcome::Continue
			}
			0x7A => {
				// SifGetReg(reg)
				let val = ee.sif.get_kernel_reg(ee.gpr_u32(4));
				ee.set_gpr_u32(2, val);
				StepOutcome::Continue
			}
			0x7C => {
				// Deci2Call: on retail PS2 consoles without a TOOL devkit, returns -1 so games
				// do not spin forever waiting on DECI2 host TTY acknowledgements.
				ee.set_gpr_u32(2, 0xFFFF_FFFF);
				StepOutcome::Continue
			}
			0x7E | 0x7F => {
				// GetMemorySize -> 32 MiB EE RAM
				#[allow(clippy::cast_possible_truncation, reason = "32 MiB fits u32")]
				ee.set_gpr_u32(2, EE_RAM_SIZE as u32);
				StepOutcome::Continue
			}
			0x83 => {
				// FindAddress(start, end, target_word): scan `[start..end)` in 4-byte steps for
				// `target_word` (used by libkernel to locate `&syscall_table[num]` in kernel RAM).
				let mut cur = ee.gpr_u32(4) & !3;
				let end_addr = ee.gpr_u32(5) & !3;
				let needle = ee.gpr_u32(6);
				let mut found = 0u32;
				let max_words = 131_072u32;
				let mut scanned = 0u32;
				while cur < end_addr && scanned < max_words {
					if ee.read_u32(cur) == needle {
						found = cur;
						break;
					}
					cur = cur.wrapping_add(4);
					scanned += 1;
				}
				ee.set_gpr_u32(2, found);
				StepOutcome::Continue
			}
			0x18 | 0x1E | 0xFC | 0xFE => {
				// SetAlarm(u16 time, void (*callback)(s32 id, u16 time, void *arg), void *arg)
				let time = ee.gpr_u32(4) & 0xFFFF;
				let func = ee.gpr_u32(5);
				let arg = ee.gpr_u32(6);
				let id = self.next_alarm_id;
				self.next_alarm_id = self.next_alarm_id.saturating_add(1);
				if func >= 0x0001_0000 && self.alarms.len() < 32 {
					let delay = u64::from(time.max(1)) * 18_743;
					self.alarms.push(KernelAlarm {
						id,
						time,
						due: ee.cycles.saturating_add(delay),
						func,
						arg,
						gp: ee.gpr_u32(28),
					});
				}
				#[allow(clippy::cast_sign_loss, reason = "positive alarm id")]
				ee.set_gpr_u32(2, id as u32);
				StepOutcome::Continue
			}
			0x19 | 0x1F | 0xFD | 0xFF => {
				// ReleaseAlarm(s32 id)
				#[allow(clippy::cast_possible_wrap, reason = "PS2 alarm id is signed i32")]
				let id = ee.gpr_u32(4) as i32;
				self.alarms.retain(|a| a.id != id);
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			_ => {
				ee.note_gap(Gap::Syscall, num);
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
		}
	}
}

/// Complete PlayStation 2 Emotion Engine state with tightly-coupled MMIO (`DMAC`, `GS`, `SIF`).
pub struct EeState {
	pub gpr: [u128; 32],
	pub hi: u64,
	pub lo: u64,
	pub hi1: u64,
	pub lo1: u64,
	pub sa: u32,
	pub pc: u32,
	pub fpr: [f32; 32],
	pub facc: f32,
	pub fcr31: u32,
	/// Vector Unit 0, driven by `COP2` macro instructions and by `VCALLMS` microprograms.
	pub vu0: Vu1State,
	pub cop0: [u32; 32],
	pub ram: Vec<u8>,
	pub scratchpad: [u8; EE_SCRATCHPAD_SIZE],
	pub cycles: u64,
	/// Instructions actually executed; `cycles` also counts skipped waits.
	pub executed_instructions: u64,
	pub intc_stat: u32,
	/// EE Hardware Timers T0..T3 (`COUNT`, `MODE`, `COMP`, `HOLD` at `0x1000_0000..=0x1000_1830`).
	pub timer_count: [u32; 4],
	pub timer_mode: [u32; 4],
	pub timer_comp: [u32; 4],
	pub timer_hold: [u32; 4],
	pub kernel: KernelHle,
	pub dmac: DmacState,
	/// VIF0 feeds `vu0`; it decodes the same packet format as VIF1.
	pub vif0: Vif1State,
	pub vif1: Vif1State,
	pub vu1: Vu1State,
	pub ipu: IpuState,
	pub gs: GsState,
	pub sif: SifState,
	pub events: EventState,
	/// What the EE used that is not implemented; a `RefCell` because register reads record too.
	gaps: RefCell<Gaps>,
	/// Decoded instructions of the code that runs; holds no guest state.
	pub(crate) decoded: DecodeCache,
}

impl Default for EeState {
	fn default() -> Self {
		Self::new()
	}
}

impl EeState {
	#[must_use]
	pub fn new() -> Self {
		let mut cop0 = [0; 32];
		// The kernel starts a program with both `IE` and `EIE` set; libraries read them and refuse
		// thread calls when interrupts look disabled.
		cop0[12] = STATUS_IE | STATUS_EIE;
		let mut ee = Self {
			gpr: [0; 32],
			hi: 0,
			lo: 0,
			hi1: 0,
			lo1: 0,
			sa: 0,
			pc: 0,
			fpr: [0.0; 32],
			facc: 0.0,
			fcr31: 0,
			vu0: Vu1State::new(),
			cop0,
			ram: vec![0u8; EE_RAM_SIZE],
			scratchpad: [0u8; EE_SCRATCHPAD_SIZE],
			cycles: 0,
			executed_instructions: 0,
			intc_stat: 0,
			timer_count: [0; 4],
			timer_mode: [0; 4],
			timer_comp: [0; 4],
			timer_hold: [0; 4],
			kernel: KernelHle::new(),
			dmac: DmacState::new(),
			vif0: Vif1State::vif0(),
			vif1: Vif1State::new(),
			vu1: Vu1State::new(),
			ipu: IpuState::new(),
			gs: GsState::default(),
			sif: SifState::new(),
			events: EventState::default(),
			gaps: RefCell::new(Gaps::default()),
			decoded: DecodeCache::new(),
		};
		ee.set_gpr_u32(29, 0x01FF_FFF0); // default $sp near top of 32 MiB EE RAM
		ee
	}

	/// `CPCOND0`: every DMA channel that `D_PCR` selects has flagged its completion in `D_STAT`.
	fn dmac_condition(&self) -> bool {
		const CHANNELS: u32 = 0x3FF;
		let status = self.dmac.read_u32(0x1000_E010);
		let selected = self.dmac.read_u32(0x1000_E020);
		(!selected | status) & CHANNELS == CHANNELS
	}

	/// A `COP0` register as `MFC0` reads it: `Count` follows the guest clock.
	#[inline]
	#[allow(
		clippy::cast_possible_truncation,
		reason = "Count is the low word of the clock"
	)]
	const fn cop0_register(&self, index: u8) -> u32 {
		if index == 9 {
			self.cycles as u32
		} else {
			self.cop0[(index & 31) as usize]
		}
	}

	/// Whether an interrupt may be taken: `IE` and `EIE` set, no exception or error level.
	pub(crate) const fn interrupts_enabled(&self) -> bool {
		let wanted = STATUS_IE | STATUS_EIE;
		self.cop0[12] & (wanted | STATUS_EXL | STATUS_ERL) == wanted
	}

	/// `ERET`: resumes at `ErrorEPC` from the error level, at `EPC` otherwise, and leaves it.
	/// It has no delay slot. Libraries also use it, after writing `ErrorEPC`, to leave a level
	/// they set themselves.
	fn return_from_exception(&mut self) -> u32 {
		let (level, register) = if self.cop0[12] & STATUS_ERL != 0 {
			(STATUS_ERL, 30)
		} else {
			(STATUS_EXL, 14)
		};
		self.cop0[12] &= !level;
		self.cop0[register]
	}

	/// Counts a use of something that is not implemented.
	#[cold]
	#[inline(never)]
	pub(crate) fn note_gap(&self, gap: Gap, code: u32) {
		self.gaps.borrow_mut().record(gap, code);
	}

	/// What the program used that the EE, its kernel and the vector units do not implement.
	#[must_use]
	pub fn gaps(&self) -> Gaps {
		let mut all = self.gaps.borrow().clone();
		all.merge(&self.vu0.gaps);
		all.merge(&self.vu1.gaps);
		all
	}

	#[cold]
	fn note_mmi_gap(&self, funct: u8, sub: u8) {
		self.note_gap(Gap::Mmi, (u32::from(funct) << 8) | u32::from(sub));
	}

	/// An access that nothing answers: hardware registers by address, anything else by the
	/// mebibyte it lies in.
	#[cold]
	fn note_unmapped(&self, gap: Gap, addr: u32) {
		let phys = addr & 0x1FFF_FFFF;
		let code = if (0x1000_0000..0x1400_0000).contains(&phys) {
			phys
		} else {
			addr & 0xFFF0_0000
		};
		self.note_gap(gap, code);
	}

	/// Runs the pending syscall. Kept out of line: inlined, the kernel's unwinding and large
	/// frame would be set up on every interpreted instruction.
	#[inline(never)]
	fn enter_kernel(&mut self) -> StepOutcome {
		let mut kernel = std::mem::take(&mut self.kernel);
		let outcome = kernel.handle_syscall(self);
		// Blocking, waking or re-prioritising may hand the CPU to another thread.
		if !self.events.in_interrupt {
			kernel.reschedule(self);
		}
		self.kernel = kernel;
		outcome
	}

	/// Lets the kernel pick the thread that owns the CPU.
	pub(crate) fn run_scheduler(&mut self) {
		let mut kernel = std::mem::take(&mut self.kernel);
		kernel.reschedule(self);
		self.kernel = kernel;
	}

	/// Loads an [`ElfImage`]'s segments into 32 MiB EE RAM and sets `pc` to `elf.entry`.
	/// Also used to (re)start a program.
	pub fn load_elf(&mut self, elf: &ElfImage) {
		for seg in &elf.segments {
			let base = (seg.vaddr & 0x01FF_FFFF) as usize;
			let copy_len = seg.data.len().min(self.ram.len().saturating_sub(base));
			if copy_len > 0 {
				self.ram[base..base + copy_len].copy_from_slice(&seg.data[..copy_len]);
			}
			let bss_len = (seg.memsz as usize)
				.saturating_sub(copy_len)
				.min(self.ram.len().saturating_sub(base + copy_len));
			if bss_len > 0 {
				self.ram[base + copy_len..base + copy_len + bss_len].fill(0);
			}
		}
		self.pc = elf.entry;
	}

	#[must_use]
	#[allow(
		clippy::cast_possible_truncation,
		reason = "low 32 bits of 128-bit GPR"
	)]
	#[inline]
	pub fn gpr_u32(&self, r: u8) -> u32 {
		// `gpr[0]` stays zero: every setter skips register 0.
		self.gpr[usize::from(r & 31)] as u32
	}

	#[must_use]
	#[allow(
		clippy::cast_possible_truncation,
		reason = "low 64 bits of 128-bit GPR"
	)]
	#[inline]
	pub fn gpr_u64(&self, r: u8) -> u64 {
		self.gpr[usize::from(r & 31)] as u64
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		reason = "MIPS sign-extends 32-bit GPR writes to 64 bits"
	)]
	#[inline]
	pub fn set_gpr_u32(&mut self, r: u8, val: u32) {
		self.set_gpr_u64(r, i64::from(val as i32) as u64);
	}

	/// Writes the low 64 bits. The upper 64 bits of the 128-bit register are kept, as only the
	/// quadword and multimedia instructions write them.
	#[inline]
	pub fn set_gpr_u64(&mut self, r: u8, val: u64) {
		if r != 0 {
			let register = &mut self.gpr[usize::from(r & 31)];
			*register = (*register & !u128::from(u64::MAX)) | u128::from(val);
		}
	}

	pub fn set_gpr_u128(&mut self, r: u8, val: u128) {
		if r != 0 {
			self.gpr[usize::from(r & 31)] = val;
		}
	}

	/// Bytes backing `addr` when it names plain memory: main RAM (and its mirrors) or scratchpad.
	#[inline]
	fn memory(&self, addr: u32, len: usize) -> Option<&[u8]> {
		if let Some(offset) = ram_offset(addr) {
			return self.ram.get(offset..offset + len);
		}
		if (0x7000_0000..0x7000_4000).contains(&addr) {
			let offset = (addr - 0x7000_0000) as usize;
			return self.scratchpad.get(offset..offset + len);
		}
		None
	}

	#[inline]
	fn memory_mut(&mut self, addr: u32, len: usize) -> Option<&mut [u8]> {
		if let Some(offset) = ram_offset(addr) {
			return self.ram.get_mut(offset..offset + len);
		}
		if (0x7000_0000..0x7000_4000).contains(&addr) {
			let offset = (addr - 0x7000_0000) as usize;
			return self.scratchpad.get_mut(offset..offset + len);
		}
		None
	}

	#[must_use]
	pub fn read_u8(&self, addr: u32) -> u8 {
		match self.memory(addr, 1) {
			Some(m) => m[0],
			// A byte of a hardware register or of vector unit memory.
			None => self.read_u32(addr & !3).to_le_bytes()[(addr & 3) as usize],
		}
	}

	#[must_use]
	pub fn read_u16(&self, addr: u32) -> u16 {
		u16::from_le_bytes([self.read_u8(addr), self.read_u8(addr.wrapping_add(1))])
	}

	#[must_use]
	pub fn read_u32(&self, addr: u32) -> u32 {
		if let Some(m) = self.memory(addr, 4) {
			return u32::from_le_bytes([m[0], m[1], m[2], m[3]]);
		}
		if let Some((unit, offset, is_micro)) = vu_memory(addr) {
			let vu = if unit == 0 { &self.vu0 } else { &self.vu1 };
			let value = if is_micro {
				u128::from(vu.micro_mem[offset / 8]) >> ((offset % 8) * 8)
			} else {
				vu.data_mem[offset / 16] >> ((offset % 16) * 8)
			};
			#[allow(clippy::cast_possible_truncation, reason = "one word of the slot")]
			return value as u32;
		}
		let phys = addr & 0x1FFF_FFFF;
		if (0x1000_2000..=0x1000_203F).contains(&phys) {
			return self.ipu.read_reg_u32(phys - 0x1000_2000);
		}
		if let Some(value) = self.read_video_register(phys) {
			return value;
		}
		if (0x1000_8000..=0x1000_E030).contains(&phys) {
			return self.dmac.read_u32(phys);
		}
		if (0x1000_F200..=0x1000_F260).contains(&phys) {
			return self.sif.read_u32(phys);
		}
		if let Some(val) = self.read_timer_mmio(phys) {
			return val;
		}
		match phys {
			// INTC_STAT / INTC_MASK (edge-triggered: set by events, cleared by write-1)
			0x1000_F000 => self.intc_stat,
			// VIF0_MARK and VIF1_MARK, which an interrupt handler reads to see where it is.
			0x1000_3830 => u32::from(self.vif0.mark),
			0x1000_3C30 => u32::from(self.vif1.mark),
			0x1000_3880 => self.vif0.code,
			0x1000_3C80 => self.vif1.code,
			0x1000_F010 => self.kernel.intc_enabled_mask,
			// GS_CSR: status bits, FIFO "empty", revision 0x1B and ID 0x55
			0x1200_1000 => {
				#[allow(clippy::cast_possible_truncation, reason = "CSR is a 32-bit view")]
				let status = self.gs.csr as u32;
				status | 0x551B_4000
			}
			// The upper half of a doubleword read of GS_CSR, and the FIFO status of the GIF and
			// VIF units, which are idle: a transfer completes when it is started.
			0x1200_1004 | 0x1000_3020 | 0x1000_3800 | 0x1000_3C00 => 0,
			_ => {
				self.note_unmapped(Gap::Read, addr);
				0
			}
		}
	}

	#[must_use]
	pub fn read_u64(&self, addr: u32) -> u64 {
		let lo = u64::from(self.read_u32(addr));
		let hi = u64::from(self.read_u32(addr.wrapping_add(4)));
		lo | (hi << 32)
	}

	#[must_use]
	pub fn read_u128(&self, addr: u32) -> u128 {
		let aligned = addr & !0x0F;
		// The VIF1 FIFO gives a GS readback out once.
		if addr & 0x1FFF_FFF0 == 0x1000_5000 {
			return self.gs.download_qword();
		}
		let lo = u128::from(self.read_u64(aligned));
		let hi = u128::from(self.read_u64(aligned.wrapping_add(8)));
		lo | (hi << 64)
	}

	pub fn write_u8(&mut self, addr: u32, val: u8) {
		if let Some(m) = self.memory_mut(addr, 1) {
			m[0] = val;
			return;
		}
		if self.write_dma_byte(addr & 0x1FFF_FFFF, val) {
			return;
		}
		if vu_memory(addr).is_some() {
			let mut word = self.read_u32(addr & !3).to_le_bytes();
			word[(addr & 3) as usize] = val;
			self.write_u32(addr & !3, u32::from_le_bytes(word));
			return;
		}
		// Hardware registers have write-one-to-clear bits, so a byte cannot be merged blindly.
		self.note_unmapped(Gap::Write, addr);
	}

	pub fn write_u16(&mut self, addr: u32, val: u16) {
		let b = val.to_le_bytes();
		self.write_u8(addr, b[0]);
		self.write_u8(addr.wrapping_add(1), b[1]);
	}

	pub fn write_u32(&mut self, addr: u32, val: u32) {
		if let Some(m) = self.memory_mut(addr, 4) {
			m.copy_from_slice(&val.to_le_bytes());
			return;
		}
		if let Some((unit, offset, is_micro)) = vu_memory(addr) {
			let vu = if unit == 0 {
				&mut self.vu0
			} else {
				&mut self.vu1
			};
			if is_micro {
				let shift = (offset % 8) * 8;
				let slot = &mut vu.micro_mem[offset / 8];
				*slot = (*slot & !(0xFFFF_FFFF << shift)) | (u64::from(val) << shift);
			} else {
				let shift = (offset % 16) * 8;
				let slot = &mut vu.data_mem[offset / 16];
				*slot = (*slot & !(0xFFFF_FFFF << shift)) | (u128::from(val) << shift);
			}
			return;
		}
		let phys = addr & 0x1FFF_FFFF;
		if (0x1000_2000..=0x1000_203F).contains(&phys) {
			self.ipu.write_reg_u32(phys - 0x1000_2000, val);
			self.pump_ipu();
			return;
		}
		if (0x1000_7010..=0x1000_701F).contains(&phys) {
			self.ipu.write_in_fifo_u32(phys - 0x1000_7010, val);
			self.pump_ipu();
			return;
		}
		if self.write_timer_mmio(phys, val) || self.write_video_register(phys, val) {
			return;
		}
		if (0x1000_8000..=0x1000_E030).contains(&phys) {
			if let Some(ch) = self.dmac.write_u32(phys, val) {
				self.kick_dma(ch);
				if matches!(ch, 3 | 4) {
					self.pump_ipu();
				}
			}
			return;
		}
		if phys == 0x1000_4000 || phys == 0x1000_5000 {
			// Direct VIF0 or VIF1 FIFO 32-bit word write
			self.write_vif_fifo(usize::from(phys == 0x1000_5000), &val.to_le_bytes());
			return;
		}
		if (0x1000_F200..=0x1000_F260).contains(&phys) {
			self.sif.write_u32(phys, val);
			return;
		}
		if phys == 0x1000_F000 {
			self.intc_stat &= !val;
			return;
		}
		if phys == 0x1000_F010 {
			// The same mask `EnableIntc` and `DisableIntc` change.
			self.kernel.intc_enabled_mask ^= val;
			return;
		}
		if (0x1200_0000..=0x1200_1080).contains(&phys) {
			self.gs.write_privileged(phys, u64::from(val));
			return;
		}
		self.note_unmapped(Gap::Write, addr);
	}

	/// Advances any active IPU command together with waiting `fromIPU` (ch3) and `toIPU` (ch4)
	/// DMA channels, raising `INTC 8` (`IPU`) on command completion.
	pub(crate) fn pump_ipu(&mut self) {
		for _ in 0..4096 {
			let progressed = self.ipu.step();
			let dma3 = self.dmac.is_waiting(3) && self.ipu.has_output();
			let dma4 = self.dmac.is_waiting(4) && self.ipu.has_input_space();
			if dma3 {
				self.kick_dma(3);
			}
			if dma4 {
				self.kick_dma(4);
			}
			if !progressed && !dma3 && !dma4 {
				break;
			}
		}
		if self.ipu.irq {
			self.ipu.irq = false;
			self.intc_stat |= 1 << 8;
		}
	}

	/// Runs a DMA channel that `CHCR.STR` just started, or one that waited, and schedules its
	/// completion.
	pub(crate) fn kick_dma(&mut self, ch: usize) {
		let flag = 1u32 << ch;
		let flagged_before = self.dmac.d_stat & flag;
		if !self.run_dma_channel(ch) {
			if self.vif0.irq || self.vif1.irq {
				self.events.next_event = self.events.next_event.min(self.cycles.saturating_add(16));
			}
			return;
		}
		// The data has moved, but the completion flag appears when the transfer would end:
		// programs clear it right after starting one.
		if flagged_before == 0 {
			self.dmac.d_stat &= !flag;
		}
		self.raise_dmac(ch);
		if ch == 6 && self.sif.has_sif0_reply() {
			self.raise_dmac(5);
		}
		self.resume_dma();
	}

	fn read_timer_mmio(&self, phys: u32) -> Option<u32> {
		if !(0x1000_0000..=0x1000_1830).contains(&phys) {
			return None;
		}
		let off = phys - 0x1000_0000;
		let idx = (off >> 11) as usize;
		if idx >= 4 {
			return None;
		}
		match off & 0x7FF {
			0x00 => Some(self.timer_value(idx)),
			0x10 => Some(self.timer_mode[idx]),
			0x20 => Some(self.timer_comp[idx]),
			0x30 => Some(self.timer_hold[idx]),
			_ => None,
		}
	}

	fn write_timer_mmio(&mut self, phys: u32, val: u32) -> bool {
		if !(0x1000_0000..=0x1000_1830).contains(&phys) {
			return false;
		}
		let off = phys - 0x1000_0000;
		let idx = (off >> 11) as usize;
		if idx >= 4 {
			return false;
		}
		self.advance_timers();
		match off & 0x7FF {
			0x00 => {
				self.timer_count[idx] = val & 0xFFFF;
				true
			}
			0x10 => {
				// Bits 10 (EQUF) and 11 (OVFF) are write-1-to-clear; bits 0..=9 are config
				let flags = (self.timer_mode[idx] & 0x0C00) & !(val & 0x0C00);
				self.timer_mode[idx] = (val & 0x03FF) | flags;
				true
			}
			0x20 => {
				self.timer_comp[idx] = val & 0xFFFF;
				true
			}
			0x30 => {
				self.timer_hold[idx] = val & 0xFFFF;
				true
			}
			_ => false,
		}
	}

	/// Writes `GS_IMR` (`0x1200_1010`), raising `INTC 0` if an already-set `GS_CSR` event
	/// transitions from masked to unmasked.
	pub(crate) fn write_gs_imr(&mut self, val: u64) {
		let prev = self.kernel.gs_imr;
		self.kernel.gs_imr = val;
		let unmasked = prev & !val;
		let active = (self.gs.csr & 0x000F) << 8;
		if unmasked & active != 0 {
			self.intc_stat |= 1;
		}
	}

	pub fn write_u64(&mut self, addr: u32, val: u64) {
		let phys = addr & 0x1FFF_FFFF;
		if phys == 0x1200_1010 {
			self.write_gs_imr(val);
			return;
		}
		if (0x1200_0000..=0x1200_1080).contains(&phys) {
			self.gs.write_privileged(phys, val);
			return;
		}
		#[allow(clippy::cast_possible_truncation, reason = "low/high 32-bit halves")]
		{
			self.write_u32(addr, val as u32);
			self.write_u32(addr.wrapping_add(4), (val >> 32) as u32);
		}
	}

	pub fn write_u128(&mut self, addr: u32, val: u128) {
		let phys = addr & 0x1FFF_FFF0;
		if phys == 0x1000_4000 || phys == 0x1000_5000 {
			// Direct VIF0 or VIF1 FIFO 128-bit quadword write
			self.write_vif_fifo(usize::from(phys == 0x1000_5000), &val.to_le_bytes());
			return;
		}
		if phys == 0x1000_6000 {
			// Direct GIF FIFO write (PATH3)
			self.gs.feed_path3(&val.to_le_bytes());
			return;
		}
		if phys == 0x1000_7010 {
			// Direct IPU_IN_FIFO 128-bit quadword write
			let _ = self.ipu.push_in_qword(val.to_le_bytes());
			self.pump_ipu();
			return;
		}
		let aligned = addr & !0x0F;
		#[allow(clippy::cast_possible_truncation, reason = "low/high 64-bit halves")]
		{
			self.write_u64(aligned, val as u64);
			self.write_u64(aligned.wrapping_add(8), (val >> 64) as u64);
		}
	}

	/// Executes one instruction at `self.pc` (including delay slot for branches/jumps).
	#[inline]
	pub fn step(&mut self) -> StepOutcome {
		if self.cycles >= self.events.next_event || self.kernel.idle || self.pc == EXIT_SENTINEL {
			return self.step_outside_the_fast_path();
		}
		self.step_instruction()
	}

	/// Events, the idle CPU and the end of a thread. Kept out of line so that the frame and the
	/// spills they need are not set up again for every guest instruction.
	#[inline(never)]
	fn step_outside_the_fast_path(&mut self) -> StepOutcome {
		if self.cycles >= self.events.next_event {
			self.process_events();
		}
		if self.kernel.idle {
			// Nothing can run: jump straight to the next event.
			self.cycles = self.events.next_event.max(self.cycles + 1);
			return StepOutcome::Continue;
		}
		if self.pc == EXIT_SENTINEL {
			let current = self.kernel.current_thread;
			if let Some(cur) = self.kernel.threads.get_mut(&current) {
				cur.active = false;
			}
			self.run_scheduler();
			return StepOutcome::Continue;
		}
		self.step_instruction()
	}

	/// The word at `pc`. Code runs from plain memory, which is looked up without the MMIO
	/// decoding of [`Self::read_u32`].
	#[inline]
	fn fetch(&self, pc: u32) -> u32 {
		match self.memory(pc, 4) {
			Some(m) => u32::from_le_bytes([m[0], m[1], m[2], m[3]]),
			None => self.read_u32(pc),
		}
	}

	#[inline]
	fn step_instruction(&mut self) -> StepOutcome {
		let pc = self.pc;
		let word = self.fetch(pc);
		let instr = self.decoded.decode(pc, word);
		self.cycles = self.cycles.saturating_add(1);
		self.executed_instructions += 1;
		let next_pc = pc.wrapping_add(4);
		let outcome = self.execute_one(instr, pc, next_pc);
		if pc.wrapping_sub(self.pc) < MAX_BACK_EDGE && outcome == StepOutcome::Continue {
			self.on_back_edge();
		}
		outcome
	}

	#[allow(
		clippy::too_many_lines,
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	#[inline]
	pub(crate) fn execute_one(&mut self, instr: Instr, pc: u32, next_pc: u32) -> StepOutcome {
		match instr {
			Instr::Add { rd, rs, rt } | Instr::Addu { rd, rs, rt } => {
				self.set_gpr_u32(rd, self.gpr_u32(rs).wrapping_add(self.gpr_u32(rt)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sub { rd, rs, rt } | Instr::Subu { rd, rs, rt } => {
				self.set_gpr_u32(rd, self.gpr_u32(rs).wrapping_sub(self.gpr_u32(rt)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dadd { rd, rs, rt } | Instr::Daddu { rd, rs, rt } => {
				self.set_gpr_u64(rd, self.gpr_u64(rs).wrapping_add(self.gpr_u64(rt)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsub { rd, rs, rt } | Instr::Dsubu { rd, rs, rt } => {
				self.set_gpr_u64(rd, self.gpr_u64(rs).wrapping_sub(self.gpr_u64(rt)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::And { rd, rs, rt } => {
				self.set_gpr_u64(rd, self.gpr_u64(rs) & self.gpr_u64(rt));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Or { rd, rs, rt } => {
				self.set_gpr_u64(rd, self.gpr_u64(rs) | self.gpr_u64(rt));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Xor { rd, rs, rt } => {
				self.set_gpr_u64(rd, self.gpr_u64(rs) ^ self.gpr_u64(rt));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Nor { rd, rs, rt } => {
				self.set_gpr_u64(rd, !(self.gpr_u64(rs) | self.gpr_u64(rt)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Slt { rd, rs, rt } => {
				self.set_gpr_u64(
					rd,
					u64::from((self.gpr_u64(rs) as i64) < (self.gpr_u64(rt) as i64)),
				);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sltu { rd, rs, rt } => {
				self.set_gpr_u64(rd, u64::from(self.gpr_u64(rs) < self.gpr_u64(rt)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Movz { rd, rs, rt } => {
				if self.gpr_u64(rt) == 0 {
					self.set_gpr_u64(rd, self.gpr_u64(rs));
				}
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Movn { rd, rs, rt } => {
				if self.gpr_u64(rt) != 0 {
					self.set_gpr_u64(rd, self.gpr_u64(rs));
				}
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sll { rd, rt, sa } => {
				self.set_gpr_u32(rd, self.gpr_u32(rt).wrapping_shl(u32::from(sa)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Srl { rd, rt, sa } => {
				self.set_gpr_u32(rd, self.gpr_u32(rt).wrapping_shr(u32::from(sa)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sra { rd, rt, sa } => {
				self.set_gpr_u32(
					rd,
					(self.gpr_u32(rt) as i32).wrapping_shr(u32::from(sa)) as u32,
				);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sllv { rd, rt, rs } => {
				self.set_gpr_u32(rd, self.gpr_u32(rt).wrapping_shl(self.gpr_u32(rs) & 31));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Srlv { rd, rt, rs } => {
				self.set_gpr_u32(rd, self.gpr_u32(rt).wrapping_shr(self.gpr_u32(rs) & 31));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Srav { rd, rt, rs } => {
				self.set_gpr_u32(
					rd,
					(self.gpr_u32(rt) as i32).wrapping_shr(self.gpr_u32(rs) & 31) as u32,
				);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsll { rd, rt, sa } => {
				self.set_gpr_u64(rd, self.gpr_u64(rt).wrapping_shl(u32::from(sa)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsrl { rd, rt, sa } => {
				self.set_gpr_u64(rd, self.gpr_u64(rt).wrapping_shr(u32::from(sa)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsra { rd, rt, sa } => {
				self.set_gpr_u64(
					rd,
					(self.gpr_u64(rt) as i64).wrapping_shr(u32::from(sa)) as u64,
				);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsll32 { rd, rt, sa } => {
				self.set_gpr_u64(rd, self.gpr_u64(rt).wrapping_shl(u32::from(sa) + 32));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsrl32 { rd, rt, sa } => {
				self.set_gpr_u64(rd, self.gpr_u64(rt).wrapping_shr(u32::from(sa) + 32));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsra32 { rd, rt, sa } => {
				self.set_gpr_u64(
					rd,
					(self.gpr_u64(rt) as i64).wrapping_shr(u32::from(sa) + 32) as u64,
				);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Addi { rt, rs, imm } | Instr::Addiu { rt, rs, imm } => {
				self.set_gpr_u32(rt, self.gpr_u32(rs).wrapping_add(i32::from(imm) as u32));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Daddi { rt, rs, imm } | Instr::Daddiu { rt, rs, imm } => {
				self.set_gpr_u64(rt, self.gpr_u64(rs).wrapping_add(i64::from(imm) as u64));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Slti { rt, rs, imm } => {
				self.set_gpr_u64(rt, u64::from((self.gpr_u64(rs) as i64) < i64::from(imm)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sltiu { rt, rs, imm } => {
				self.set_gpr_u64(rt, u64::from(self.gpr_u64(rs) < (i64::from(imm) as u64)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Andi { rt, rs, imm } => {
				self.set_gpr_u64(rt, self.gpr_u64(rs) & u64::from(imm));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Ori { rt, rs, imm } => {
				self.set_gpr_u64(rt, self.gpr_u64(rs) | u64::from(imm));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Xori { rt, rs, imm } => {
				self.set_gpr_u64(rt, self.gpr_u64(rs) ^ u64::from(imm));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lui { rt, imm } => {
				self.set_gpr_u32(rt, u32::from(imm) << 16);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lb { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let v = i32::from(self.read_u8(addr) as i8) as u32;
				self.set_gpr_u32(rt, v);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lbu { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.set_gpr_u64(rt, u64::from(self.read_u8(addr)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lh { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let v = i32::from(self.read_u16(addr) as i16) as u32;
				self.set_gpr_u32(rt, v);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lhu { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.set_gpr_u64(rt, u64::from(self.read_u16(addr)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lw { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.set_gpr_u32(rt, self.read_u32(addr));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lwu { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.set_gpr_u64(rt, u64::from(self.read_u32(addr)));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Ld { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.set_gpr_u64(rt, self.read_u64(addr));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lq { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.set_gpr_u128(rt, self.read_u128(addr));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sb { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.write_u8(addr, self.gpr_u32(rt) as u8);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sh { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.write_u16(addr, self.gpr_u32(rt) as u16);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sw { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.write_u32(addr, self.gpr_u32(rt));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sd { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.write_u64(addr, self.gpr_u64(rt));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sq { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let val = self.gpr[usize::from(rt & 31)];
				self.write_u128(addr, val);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::J { target } => {
				let dest = (next_pc & 0xF000_0000) | (target << 2);
				self.exec_delay_slot(next_pc);
				self.pc = dest;
				StepOutcome::Continue
			}
			Instr::Jal { target } => {
				let dest = (next_pc & 0xF000_0000) | (target << 2);
				self.set_gpr_u32(31, pc.wrapping_add(8));
				self.exec_delay_slot(next_pc);
				self.pc = dest;
				StepOutcome::Continue
			}
			Instr::Jr { rs } => {
				let dest = self.gpr_u32(rs);
				self.exec_delay_slot(next_pc);
				self.pc = dest;
				StepOutcome::Continue
			}
			Instr::Jalr { rd, rs } => {
				let dest = self.gpr_u32(rs);
				self.set_gpr_u32(rd, pc.wrapping_add(8));
				self.exec_delay_slot(next_pc);
				self.pc = dest;
				StepOutcome::Continue
			}
			Instr::Beq { rs, rt, offset } => {
				let taken = self.gpr_u64(rs) == self.gpr_u64(rt);
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Bne { rs, rt, offset } => {
				let taken = self.gpr_u64(rs) != self.gpr_u64(rt);
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Beql { rs, rt, offset } => {
				let taken = self.gpr_u64(rs) == self.gpr_u64(rt);
				self.branch(next_pc, offset, taken, true)
			}
			Instr::Bnel { rs, rt, offset } => {
				let taken = self.gpr_u64(rs) != self.gpr_u64(rt);
				self.branch(next_pc, offset, taken, true)
			}
			Instr::Blez { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) <= 0;
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Bgtz { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) > 0;
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Bltz { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) < 0;
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Bgez { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) >= 0;
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Blezl { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) <= 0;
				self.branch(next_pc, offset, taken, true)
			}
			Instr::Bgtzl { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) > 0;
				self.branch(next_pc, offset, taken, true)
			}
			Instr::Bltzl { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) < 0;
				self.branch(next_pc, offset, taken, true)
			}
			Instr::Bgezl { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) >= 0;
				self.branch(next_pc, offset, taken, true)
			}
			Instr::Bltzal { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) < 0;
				self.set_gpr_u32(31, pc.wrapping_add(8));
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Bgezal { rs, offset } => {
				let taken = (self.gpr_u64(rs) as i64) >= 0;
				self.set_gpr_u32(31, pc.wrapping_add(8));
				self.branch(next_pc, offset, taken, false)
			}
			Instr::Bc0 {
				likely,
				on_true,
				offset,
			} => {
				let taken = self.dmac_condition() == on_true;
				self.branch(next_pc, offset, taken, likely)
			}
			Instr::Bc1 {
				likely,
				on_true,
				offset,
			} => {
				let cond = ((self.fcr31 >> 23) & 1) != 0;
				let taken = cond == on_true;
				self.branch(next_pc, offset, taken, likely)
			}
			Instr::Dsllv { rd, rt, rs } => {
				self.set_gpr_u64(rd, self.gpr_u64(rt).wrapping_shl(self.gpr_u32(rs) & 63));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsrlv { rd, rt, rs } => {
				self.set_gpr_u64(rd, self.gpr_u64(rt).wrapping_shr(self.gpr_u32(rs) & 63));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Dsrav { rd, rt, rs } => {
				self.set_gpr_u64(
					rd,
					(self.gpr_u64(rt) as i64).wrapping_shr(self.gpr_u32(rs) & 63) as u64,
				);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Mult { .. }
			| Instr::Multu { .. }
			| Instr::Div { .. }
			| Instr::Divu { .. }
			| Instr::Mfhi { .. }
			| Instr::Mthi { .. }
			| Instr::Mflo { .. }
			| Instr::Mtlo { .. }
			| Instr::Mfsa { .. }
			| Instr::Mtsa { .. }
			| Instr::Mtsab { .. }
			| Instr::Mtsah { .. } => {
				self.execute_mul_div(instr);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lwl { .. }
			| Instr::Lwr { .. }
			| Instr::Swl { .. }
			| Instr::Swr { .. }
			| Instr::Ldl { .. }
			| Instr::Ldr { .. }
			| Instr::Sdl { .. }
			| Instr::Sdr { .. } => {
				self.execute_unaligned_mem(instr);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lwc1 { ft, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.fpr[usize::from(ft & 31)] = f32::from_bits(self.read_u32(addr));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Swc1 { ft, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				self.write_u32(addr, self.fpr[usize::from(ft & 31)].to_bits());
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Lqc2 { ft, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32) & !0x0F;
				let idx = usize::from(ft & 31);
				if idx != 0 {
					for lane in 0..4u32 {
						self.vu0.vf[idx][lane as usize] =
							f32::from_bits(self.read_u32(addr.wrapping_add(lane * 4)));
					}
				}
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Sqc2 { ft, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32) & !0x0F;
				let idx = usize::from(ft & 31);
				for lane in 0..4u32 {
					self.write_u32(
						addr.wrapping_add(lane * 4),
						self.vu0.vf[idx][lane as usize].to_bits(),
					);
				}
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Mfc0 { rt, rd, .. } => {
				self.set_gpr_u32(rt, self.cop0_register(rd));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Mtc0 { rt, rd, .. } => {
				self.cop0[usize::from(rd & 31)] = self.gpr_u32(rt);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Mfc1 { rt, fs } => {
				self.set_gpr_u32(rt, self.fpr[usize::from(fs & 31)].to_bits());
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Mtc1 { rt, fs } => {
				self.fpr[usize::from(fs & 31)] = f32::from_bits(self.gpr_u32(rt));
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Cfc1 { rt, fs } => {
				let v = if fs == 31 { self.fcr31 } else { 0x0000_2E00 };
				self.set_gpr_u32(rt, v);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Ctc1 { rt, fs } => {
				if fs == 31 {
					self.fcr31 = self.gpr_u32(rt);
				}
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::FpuOp {
				fmt,
				funct,
				fd,
				fs,
				ft,
			} => {
				self.execute_fpu(fmt, funct, fd, fs, ft);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Mmi {
				funct,
				sub,
				rd,
				rs,
				rt,
			} => {
				self.execute_mmi(funct, sub, rd, rs, rt);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Cop2Op { raw } => {
				if (raw >> 21) & 0x1F == 0x08 {
					// BC2F / BC2T / BC2FL / BC2TL: the condition is "VU busy", which never holds
					// because microprograms complete when they are started.
					let taken = raw & (1 << 16) == 0;
					let likely = raw & (1 << 17) != 0;
					#[allow(clippy::cast_possible_truncation, reason = "low 16 bits offset")]
					let offset = (raw as u16).cast_signed();
					return self.branch(next_pc, offset, taken, likely);
				}
				self.execute_cop2(raw);
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Cop0Op { raw } => {
				if raw == ERET {
					self.pc = self.return_from_exception();
					return StepOutcome::Continue;
				}
				match raw & 0x3F {
					0x38 => self.cop0[12] |= STATUS_EIE,  // EI
					0x39 => self.cop0[12] &= !STATUS_EIE, // DI
					funct => self.note_gap(Gap::Cop0, funct),
				}
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Syscall { .. } => {
				self.pc = next_pc;
				self.enter_kernel()
			}
			Instr::Break { .. } => StepOutcome::Halt,
			Instr::Nop | Instr::Sync { .. } | Instr::Cache { .. } | Instr::Pref { .. } => {
				self.pc = next_pc;
				StepOutcome::Continue
			}
			Instr::Unknown { raw } => {
				self.note_gap(Gap::Instruction, instruction_selector(raw));
				self.pc = next_pc;
				StepOutcome::Continue
			}
		}
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	fn execute_mul_div(&mut self, instr: Instr) {
		match instr {
			Instr::Mult { rd, rs, rt } => {
				let prod = i64::from(self.gpr_u32(rs) as i32) * i64::from(self.gpr_u32(rt) as i32);
				self.lo = i64::from(prod as i32) as u64;
				self.hi = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			Instr::Multu { rd, rs, rt } => {
				let prod = u64::from(self.gpr_u32(rs)) * u64::from(self.gpr_u32(rt));
				self.lo = i64::from(prod as i32) as u64;
				self.hi = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			Instr::Div { rs, rt } => {
				let (q, r) = signed_divide(self.gpr_u32(rs) as i32, self.gpr_u32(rt) as i32);
				self.lo = i64::from(q.cast_signed()) as u64;
				self.hi = i64::from(r.cast_signed()) as u64;
			}
			Instr::Divu { rs, rt } => {
				let (q, r) = unsigned_divide(self.gpr_u32(rs), self.gpr_u32(rt));
				self.lo = i64::from(q.cast_signed()) as u64;
				self.hi = i64::from(r.cast_signed()) as u64;
			}
			Instr::Mfhi { rd } => self.set_gpr_u64(rd, self.hi),
			Instr::Mthi { rs } => self.hi = self.gpr_u64(rs),
			Instr::Mflo { rd } => self.set_gpr_u64(rd, self.lo),
			Instr::Mtlo { rs } => self.lo = self.gpr_u64(rs),
			Instr::Mfsa { rd } => self.set_gpr_u64(rd, u64::from(self.sa)),
			Instr::Mtsa { rs } => self.sa = self.gpr_u32(rs) & 0x0F,
			// `sa` counts bytes.
			Instr::Mtsab { rs, imm } => self.sa = (self.gpr_u32(rs) ^ u32::from(imm)) & 0x0F,
			Instr::Mtsah { rs, imm } => {
				self.sa = ((self.gpr_u32(rs) ^ u32::from(imm)) & 0x07) * 2;
			}
			_ => {}
		}
	}

	#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
	fn execute_unaligned_mem(&mut self, instr: Instr) {
		match instr {
			Instr::Lwl { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 3) * 8;
				let mem = self.read_u32(addr & !3);
				let cur = self.gpr_u32(rt);
				let mask = 0xFFFF_FFFFu32.checked_shr(shift + 8).unwrap_or(0);
				self.set_gpr_u32(rt, (cur & mask) | (mem << (24 - shift)));
			}
			Instr::Lwr { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 3) * 8;
				let mem = self.read_u32(addr & !3);
				let cur = self.gpr_u32(rt);
				if shift == 0 {
					self.set_gpr_u32(rt, mem);
				} else {
					// A partial word leaves bits 63..32 alone.
					let merged = (cur & (u32::MAX << (32 - shift))) | (mem >> shift);
					let high = self.gpr_u64(rt) & 0xFFFF_FFFF_0000_0000;
					self.set_gpr_u64(rt, high | u64::from(merged));
				}
			}
			Instr::Swl { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 3) * 8;
				let aligned = addr & !3;
				let mem = self.read_u32(aligned);
				let reg = self.gpr_u32(rt);
				let mask = 0xFFFF_FFFFu32.checked_shl(shift + 8).unwrap_or(0);
				self.write_u32(aligned, (mem & mask) | (reg >> (24 - shift)));
			}
			Instr::Swr { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 3) * 8;
				let aligned = addr & !3;
				let mem = self.read_u32(aligned);
				let reg = self.gpr_u32(rt);
				let mask = if shift == 0 {
					0
				} else {
					0xFFFF_FFFFu32 >> (32 - shift)
				};
				self.write_u32(aligned, (mem & mask) | (reg << shift));
			}
			Instr::Ldl { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 7) * 8;
				let mem = self.read_u64(addr & !7);
				let cur = self.gpr_u64(rt);
				let mask = 0xFFFF_FFFF_FFFF_FFFFu64.checked_shr(shift + 8).unwrap_or(0);
				self.set_gpr_u64(rt, (cur & mask) | (mem << (56 - shift)));
			}
			Instr::Ldr { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 7) * 8;
				let mem = self.read_u64(addr & !7);
				let cur = self.gpr_u64(rt);
				let mask = if shift == 0 {
					0
				} else {
					0xFFFF_FFFF_FFFF_FFFFu64 << (64 - shift)
				};
				self.set_gpr_u64(rt, (cur & mask) | (mem >> shift));
			}
			Instr::Sdl { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 7) * 8;
				let aligned = addr & !7;
				let mem = self.read_u64(aligned);
				let reg = self.gpr_u64(rt);
				let mask = 0xFFFF_FFFF_FFFF_FFFFu64.checked_shl(shift + 8).unwrap_or(0);
				self.write_u64(aligned, (mem & mask) | (reg >> (56 - shift)));
			}
			Instr::Sdr { rt, rs, offset } => {
				let addr = self.gpr_u32(rs).wrapping_add(i32::from(offset) as u32);
				let shift = (addr & 7) * 8;
				let aligned = addr & !7;
				let mem = self.read_u64(aligned);
				let reg = self.gpr_u64(rt);
				let mask = if shift == 0 {
					0
				} else {
					0xFFFF_FFFF_FFFF_FFFFu64 >> (64 - shift)
				};
				self.write_u64(aligned, (mem & mask) | (reg << shift));
			}
			_ => {}
		}
	}

	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_precision_loss,
		clippy::cast_possible_wrap,
		clippy::cast_sign_loss
	)]
	fn execute_fpu(&mut self, fmt: u8, funct: u8, fd: u8, fs: u8, ft: u8) {
		let dst = usize::from(fd & 31);
		let src = usize::from(fs & 31);
		let rhs = usize::from(ft & 31);
		if fmt == 20 && funct == 0x20 {
			// W format: CVT.S.W
			let bits = self.fpr[src].to_bits() as i32;
			self.fpr[dst] = bits as f32;
			return;
		}
		if fmt != 16 {
			self.note_gap(Gap::Fpu, (u32::from(fmt) << 8) | u32::from(funct));
			return;
		}
		// `ABS`, `NEG` and `MOV` copy bits; everything else reads and writes the FPU's own
		// number set, which has no infinities, NaNs or denormals.
		let raw = self.fpr[src];
		let (lhs, val) = (fpu_number(raw), fpu_number(self.fpr[rhs]));
		let acc = fpu_number(self.facc);
		match funct {
			0x00 => self.fpr[dst] = fpu_number(lhs + val),
			0x01 => self.fpr[dst] = fpu_number(lhs - val),
			0x02 => self.fpr[dst] = fpu_number(lhs * val),
			// Division by zero saturates.
			0x03 => {
				self.fpr[dst] = if val == 0.0 {
					signed_max(lhs.to_bits() ^ val.to_bits())
				} else {
					fpu_number(lhs / val)
				};
			}
			// SQRT.S and RSQRT.S take the root of the magnitude; a zero keeps its sign.
			0x04 => {
				self.fpr[dst] = if val == 0.0 { val } else { val.abs().sqrt() };
			}
			0x05 => self.fpr[dst] = raw.abs(),
			0x06 => self.fpr[dst] = raw,
			0x07 => self.fpr[dst] = -raw,
			0x16 => {
				self.fpr[dst] = if val == 0.0 {
					signed_max(lhs.to_bits())
				} else {
					fpu_number(lhs / val.abs().sqrt())
				};
			}
			0x18 => self.facc = fpu_number(lhs + val),
			0x19 => self.facc = fpu_number(lhs - val),
			0x1A => self.facc = fpu_number(lhs * val),
			0x1C => self.fpr[dst] = fpu_number(acc + fpu_number(lhs * val)),
			0x1D => self.fpr[dst] = fpu_number(acc - fpu_number(lhs * val)),
			0x1E => self.facc = fpu_number(acc + fpu_number(lhs * val)),
			0x1F => self.facc = fpu_number(acc - fpu_number(lhs * val)),
			// CVT.W.S truncates and saturates by the sign, which `as` does for every number.
			0x24 => self.fpr[dst] = f32::from_bits((lhs as i32).cast_unsigned()),
			// MAX.S and MIN.S order the bit patterns as sign and magnitude, so -0 is below +0.
			0x28 => {
				self.fpr[dst] = if lhs.total_cmp(&val).is_ge() {
					lhs
				} else {
					val
				}
			}
			0x29 => {
				self.fpr[dst] = if lhs.total_cmp(&val).is_le() {
					lhs
				} else {
					val
				}
			}
			0x30 => self.set_fpu_cond(false),
			0x32 => self.set_fpu_cond(lhs.partial_cmp(&val) == Some(Ordering::Equal)),
			0x34 => self.set_fpu_cond(lhs < val),
			0x36 => self.set_fpu_cond(lhs <= val),
			_ => self.note_gap(Gap::Fpu, (u32::from(fmt) << 8) | u32::from(funct)),
		}
	}

	fn set_fpu_cond(&mut self, cond: bool) {
		if cond {
			self.fcr31 |= 1 << 23;
		} else {
			self.fcr31 &= !(1 << 23);
		}
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	fn execute_mmi(&mut self, funct: u8, sub: u8, rd: u8, rs: u8, rt: u8) {
		if self.execute_mmi_wide(funct, sub, rd, rs, rt) {
			return;
		}
		match funct {
			0x00 | 0x01 | 0x10..=0x13 | 0x18..=0x1B | 0x20 | 0x21 | 0x04 => {
				self.execute_mmi_scalar(funct, rd, rs, rt);
			}
			0x08 => self.execute_mmi0(sub, rd, rs, rt),
			0x28 => self.execute_mmi1(sub, rd, rs, rt),
			0x09 => self.execute_mmi2(sub, rd, rs, rt),
			0x29 => self.execute_mmi3(sub, rd, rs, rt),
			0x34 | 0x36 | 0x37 | 0x3C | 0x3E | 0x3F => {
				self.execute_mmi_shift(funct, sub, rd, rt);
			}
			_ => self.note_mmi_gap(funct, sub),
		}
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	fn execute_mmi_scalar(&mut self, funct: u8, rd: u8, rs: u8, rt: u8) {
		match funct {
			0x00 => {
				// MADD
				let cur = i64::from(self.lo as i32) | (i64::from(self.hi as i32) << 32);
				let prod = cur.wrapping_add(
					i64::from(self.gpr_u32(rs) as i32) * i64::from(self.gpr_u32(rt) as i32),
				);
				self.lo = i64::from(prod as i32) as u64;
				self.hi = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			0x01 => {
				// MADDU
				let cur = u64::from(self.lo as u32) | (u64::from(self.hi as u32) << 32);
				let prod =
					cur.wrapping_add(u64::from(self.gpr_u32(rs)) * u64::from(self.gpr_u32(rt)));
				self.lo = i64::from(prod as i32) as u64;
				self.hi = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			0x04 => {
				// PLZCW: leading sign bits count minus 1 for low and high 32-bit words of rs[63:0]
				let v = self.gpr_u64(rs);
				let count_w = |w: u32| -> u32 {
					let x = if (w & 0x8000_0000) != 0 { !w } else { w };
					x.leading_zeros().saturating_sub(1)
				};
				let lo_c = u64::from(count_w(v as u32));
				let hi_c = u64::from(count_w((v >> 32) as u32));
				self.set_gpr_u64(rd, lo_c | (hi_c << 32));
			}
			0x10 => self.set_gpr_u64(rd, self.hi1), // MFHI1
			0x11 => self.hi1 = self.gpr_u64(rs),    // MTHI1
			0x12 => self.set_gpr_u64(rd, self.lo1), // MFLO1
			0x13 => self.lo1 = self.gpr_u64(rs),    // MTLO1
			0x18 => {
				// MULT1
				let prod = i64::from(self.gpr_u32(rs) as i32) * i64::from(self.gpr_u32(rt) as i32);
				self.lo1 = i64::from(prod as i32) as u64;
				self.hi1 = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			0x19 => {
				// MULTU1
				let prod = u64::from(self.gpr_u32(rs)) * u64::from(self.gpr_u32(rt));
				self.lo1 = i64::from(prod as i32) as u64;
				self.hi1 = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			0x1A => {
				// DIV1
				let (q, r) = signed_divide(self.gpr_u32(rs) as i32, self.gpr_u32(rt) as i32);
				self.lo1 = i64::from(q.cast_signed()) as u64;
				self.hi1 = i64::from(r.cast_signed()) as u64;
			}
			0x1B => {
				// DIVU1
				let (q, r) = unsigned_divide(self.gpr_u32(rs), self.gpr_u32(rt));
				self.lo1 = i64::from(q.cast_signed()) as u64;
				self.hi1 = i64::from(r.cast_signed()) as u64;
			}
			0x20 => {
				// MADD1
				let cur = i64::from(self.lo1 as i32) | (i64::from(self.hi1 as i32) << 32);
				let prod = cur.wrapping_add(
					i64::from(self.gpr_u32(rs) as i32) * i64::from(self.gpr_u32(rt) as i32),
				);
				self.lo1 = i64::from(prod as i32) as u64;
				self.hi1 = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			0x21 => {
				// MADDU1
				let cur = u64::from(self.lo1 as u32) | (u64::from(self.hi1 as u32) << 32);
				let prod =
					cur.wrapping_add(u64::from(self.gpr_u32(rs)) * u64::from(self.gpr_u32(rt)));
				self.lo1 = i64::from(prod as i32) as u64;
				self.hi1 = i64::from((prod >> 32) as i32) as u64;
				if rd != 0 {
					self.set_gpr_u32(rd, prod as u32);
				}
			}
			_ => {}
		}
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	fn execute_mmi0(&mut self, sub: u8, rd: u8, rs: u8, rt: u8) {
		let a = self.gpr[usize::from(rs & 31)];
		let b = self.gpr[usize::from(rt & 31)];
		let res = match sub {
			0x00 => map_u32x4(a, b, u32::wrapping_add), // PADDW
			0x01 => map_u32x4(a, b, u32::wrapping_sub), // PSUBW
			0x02 => map_u32x4(
				a,
				b,
				|x, y| if (x as i32) > (y as i32) { u32::MAX } else { 0 },
			), // PCGTW
			0x03 => map_u32x4(a, b, |x, y| (x as i32).max(y as i32) as u32), // PMAXW
			0x04 => map_u16x8(a, b, u16::wrapping_add), // PADDH
			0x05 => map_u16x8(a, b, u16::wrapping_sub), // PSUBH
			0x06 => map_u16x8(
				a,
				b,
				|x, y| if (x as i16) > (y as i16) { u16::MAX } else { 0 },
			), // PCGTH
			0x07 => map_u16x8(a, b, |x, y| (x as i16).max(y as i16) as u16), // PMAXH
			0x08 => map_u8x16(a, b, u8::wrapping_add),  // PADDB
			0x09 => map_u8x16(a, b, u8::wrapping_sub),  // PSUBB
			0x0A => map_u8x16(a, b, |x, y| if (x as i8) > (y as i8) { 0xFF } else { 0 }), // PCGTB
			0x10 => map_u32x4(a, b, |x, y| (x as i32).saturating_add(y as i32) as u32), // PADDSW
			0x11 => map_u32x4(a, b, |x, y| (x as i32).saturating_sub(y as i32) as u32), // PSUBSW
			0x12 => {
				// PEXTLW: interleave low 2 words of rt (even) and rs (odd)
				let w0 = b as u32;
				let w1 = a as u32;
				let w2 = (b >> 32) as u32;
				let w3 = (a >> 32) as u32;
				u128::from(w0)
					| (u128::from(w1) << 32)
					| (u128::from(w2) << 64)
					| (u128::from(w3) << 96)
			}
			0x13 => {
				// PPACW: pack even words of rt then rs
				let w0 = b as u32;
				let w1 = (b >> 64) as u32;
				let w2 = a as u32;
				let w3 = (a >> 64) as u32;
				u128::from(w0)
					| (u128::from(w1) << 32)
					| (u128::from(w2) << 64)
					| (u128::from(w3) << 96)
			}
			0x14 => map_u16x8(a, b, |x, y| (x as i16).saturating_add(y as i16) as u16), // PADDSH
			0x15 => map_u16x8(a, b, |x, y| (x as i16).saturating_sub(y as i16) as u16), // PSUBSH
			0x16 => interleave_u16(b, a, 0),                                            // PEXTLH
			0x17 => pack_even_u16(b, a),                                                // PPACH
			0x18 => map_u8x16(a, b, |x, y| (x as i8).saturating_add(y as i8) as u8),    // PADDSB
			0x19 => map_u8x16(a, b, |x, y| (x as i8).saturating_sub(y as i8) as u8),    // PSUBSB
			0x1A => interleave_u8(b, a, 0),                                             // PEXTLB
			0x1B => pack_even_u8(b, a),                                                 // PPACB
			0x1E => pext5(b),                                                           // PEXT5
			0x1F => ppac5(b),                                                           // PPAC5
			_ => return self.note_mmi_gap(0x08, sub),
		};
		self.set_gpr_u128(rd, res);
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	fn execute_mmi1(&mut self, sub: u8, rd: u8, rs: u8, rt: u8) {
		let a = self.gpr[usize::from(rs & 31)];
		let b = self.gpr[usize::from(rt & 31)];
		let res = match sub {
			0x01 => map_u32x4(b, 0, |x, _| (x as i32).saturating_abs() as u32), // PABSW
			0x02 => map_u32x4(a, b, |x, y| if x == y { u32::MAX } else { 0 }),  // PCEQW
			0x03 => map_u32x4(a, b, |x, y| (x as i32).min(y as i32) as u32),    // PMINW
			0x05 => map_u16x8(b, 0, |x, _| (x as i16).saturating_abs() as u16), // PABSH
			0x06 => map_u16x8(a, b, |x, y| if x == y { u16::MAX } else { 0 }),  // PCEQH
			0x07 => map_u16x8(a, b, |x, y| (x as i16).min(y as i16) as u16),    // PMINH
			0x0A => map_u8x16(a, b, |x, y| if x == y { 0xFF } else { 0 }),      // PCEQB
			0x10 => map_u32x4(a, b, u32::saturating_add),                       // PADDUW
			0x11 => map_u32x4(a, b, u32::saturating_sub),                       // PSUBUW
			0x12 => {
				// PEXTUW: interleave high 2 words of rt (even) and rs (odd)
				let w0 = (b >> 64) as u32;
				let w1 = (a >> 64) as u32;
				let w2 = (b >> 96) as u32;
				let w3 = (a >> 96) as u32;
				u128::from(w0)
					| (u128::from(w1) << 32)
					| (u128::from(w2) << 64)
					| (u128::from(w3) << 96)
			}
			0x14 => map_u16x8(a, b, u16::saturating_add), // PADDUH
			0x15 => map_u16x8(a, b, u16::saturating_sub), // PSUBUH
			0x16 => interleave_u16(b, a, 64),             // PEXTUH
			0x18 => map_u8x16(a, b, u8::saturating_add),  // PADDUB
			0x19 => map_u8x16(a, b, u8::saturating_sub),  // PSUBUB
			0x1A => interleave_u8(b, a, 64),              // PEXTUB
			0x1B => {
				// QFSRV: concatenate (rs << 128) | rt and shift right by sa*8 bits
				let bits = (self.sa & 0x0F) * 8;
				if bits == 0 {
					b
				} else {
					(b >> bits) | (a << (128 - bits))
				}
			}
			_ => return self.note_mmi_gap(0x28, sub),
		};
		self.set_gpr_u128(rd, res);
	}

	fn execute_mmi2(&mut self, sub: u8, rd: u8, rs: u8, rt: u8) {
		let a = self.gpr[usize::from(rs & 31)];
		let b = self.gpr[usize::from(rt & 31)];
		match sub {
			0x08 => self.set_gpr_u128(rd, (u128::from(self.hi1) << 64) | u128::from(self.hi)), // PMFHI
			0x09 => self.set_gpr_u128(rd, (u128::from(self.lo1) << 64) | u128::from(self.lo)), // PMFLO
			0x0A => self.set_gpr_u128(rd, interleave_u16(b, a >> 64, 0)), // PINTH
			0x0E => {
				// PCPYLD: rd = (rs[63:0] << 64) | rt[63:0]
				let res = (u128::from(self.gpr_u64(rs)) << 64) | u128::from(self.gpr_u64(rt));
				self.set_gpr_u128(rd, res);
			}
			0x12 => self.set_gpr_u128(rd, a & b), // PAND
			0x13 => self.set_gpr_u128(rd, a ^ b), // PXOR
			_ => self.note_mmi_gap(0x09, sub),
		}
	}

	#[allow(clippy::cast_possible_truncation)]
	fn execute_mmi3(&mut self, sub: u8, rd: u8, rs: u8, rt: u8) {
		let a = self.gpr[usize::from(rs & 31)];
		let b = self.gpr[usize::from(rt & 31)];
		match sub {
			0x08 => {
				// PMTHI
				self.hi = a as u64;
				self.hi1 = (a >> 64) as u64;
			}
			0x09 => {
				// PMTLO
				self.lo = a as u64;
				self.lo1 = (a >> 64) as u64;
			}
			0x0A => {
				// PINTEH: interleave even halfwords of rt (0,2,4,6) and rs (0,2,4,6)
				let mut out = 0u128;
				for i in 0..4u32 {
					let h_t = ((b >> (i * 32)) & 0xFFFF) as u16;
					let h_s = ((a >> (i * 32)) & 0xFFFF) as u16;
					out |= u128::from(h_t) << (i * 32);
					out |= u128::from(h_s) << (i * 32 + 16);
				}
				self.set_gpr_u128(rd, out);
			}
			0x0E => {
				// PCPYUD: rd = (rt[127:64] << 64) | rs[127:64]
				let res = ((b >> 64) << 64) | (a >> 64);
				self.set_gpr_u128(rd, res);
			}
			0x12 => self.set_gpr_u128(rd, a | b),    // POR
			0x13 => self.set_gpr_u128(rd, !(a | b)), // PNOR
			0x1B => {
				// PCPYH: replicate rt[15:0] x4 in low 64 bits and rt[79:64] x4 in high 64 bits
				let lo_h = b & 0xFFFF;
				let hi_h = (b >> 64) & 0xFFFF;
				let lo64 = lo_h | (lo_h << 16) | (lo_h << 32) | (lo_h << 48);
				let hi64 = hi_h | (hi_h << 16) | (hi_h << 32) | (hi_h << 48);
				self.set_gpr_u128(rd, lo64 | (hi64 << 64));
			}
			_ => self.note_mmi_gap(0x29, sub),
		}
	}

	#[allow(clippy::cast_sign_loss, clippy::cast_possible_wrap)]
	fn execute_mmi_shift(&mut self, funct: u8, sa: u8, rd: u8, rt: u8) {
		let b = self.gpr[usize::from(rt & 31)];
		let sh16 = u32::from(sa & 0x0F);
		let sh32 = u32::from(sa & 0x1F);
		let res = match funct {
			0x34 => map_u16x8(b, 0, |x, _| x.wrapping_shl(sh16)), // PSLLH
			0x36 => map_u16x8(b, 0, |x, _| x.wrapping_shr(sh16)), // PSRLH
			0x37 => map_u16x8(b, 0, |x, _| (x as i16).wrapping_shr(sh16) as u16), // PSRAH
			0x3C => map_u32x4(b, 0, |x, _| x.wrapping_shl(sh32)), // PSLLW
			0x3E => map_u32x4(b, 0, |x, _| x.wrapping_shr(sh32)), // PSRLW
			0x3F => map_u32x4(b, 0, |x, _| (x as i32).wrapping_shr(sh32) as u32), // PSRAW
			_ => return self.note_mmi_gap(funct, sa),
		};
		self.set_gpr_u128(rd, res);
	}

	#[allow(clippy::cast_possible_truncation)]
	fn execute_cop2(&mut self, raw: u32) {
		let rs = ((raw >> 21) & 0x1F) as u8;
		let rt = ((raw >> 16) & 0x1F) as u8;
		let rd = ((raw >> 11) & 0x1F) as u8;
		match rs {
			0x01 => {
				// QMFC2: GPR[rt] = VF[rd]
				let v = self.vu0.vf[usize::from(rd)];
				let q = u128::from(v[0].to_bits())
					| (u128::from(v[1].to_bits()) << 32)
					| (u128::from(v[2].to_bits()) << 64)
					| (u128::from(v[3].to_bits()) << 96);
				self.set_gpr_u128(rt, q);
			}
			0x02 => {
				// CFC2: integer registers 0..16, then the control registers.
				let value = match rd {
					0..=15 => u32::from(self.vu0.vi[usize::from(rd)]),
					16 => u32::from(self.vu0.status_flags),
					17 => u32::from(self.vu0.mac_flags),
					18 => self.vu0.clip_flags,
					20 => self.vu0.r_reg,
					21 => self.vu0.i_reg.to_bits(),
					22 => self.vu0.q.to_bits(),
					26 => u32::from(self.vu0.pc),
					27 => u32::from(self.vu0.cmsar),
					// FBRST, VPU-STAT (both units idle) and CMSAR1
					_ => 0,
				};
				self.set_gpr_u32(rt, value);
			}
			0x05 => {
				// QMTC2: VF[rd] = GPR[rt]
				let idx = usize::from(rd);
				if idx != 0 {
					let q = self.gpr[usize::from(rt & 31)];
					self.vu0.vf[idx] = [
						f32::from_bits(q as u32),
						f32::from_bits((q >> 32) as u32),
						f32::from_bits((q >> 64) as u32),
						f32::from_bits((q >> 96) as u32),
					];
				}
			}
			0x06 => {
				// CTC2
				let value = self.gpr_u32(rt);
				match rd {
					1..=15 => self.vu0.vi[usize::from(rd)] = value as u16,
					16 => {
						self.vu0.status_flags =
							(self.vu0.status_flags & 0x003F) | (value as u16 & 0x0FC0);
					}
					18 => self.vu0.clip_flags = value & 0x00FF_FFFF,
					20 => self.vu0.r_reg = value & 0x007F_FFFF,
					21 => self.vu0.i_reg = f32::from_bits(value),
					22 => self.vu0.q = f32::from_bits(value),
					// CMSAR0: where `VCALLMSR` starts.
					27 => self.vu0.cmsar = value as u16,
					// Writing CMSAR1 starts a VU1 microprogram.
					31 => self
						.vu1
						.run_microprogram(value as u16, &mut self.gs, 16_384),
					// The other registers are read-only, or `FBRST`, which has nothing to stop:
					// a microprogram finishes when it is started.
					_ => {}
				}
			}
			// `CO` set: macro-mode arithmetic
			0x10..=0x1F => self.vu0.execute_macro(raw, &mut self.gs),
			_ => self.note_gap(Gap::Cop2, (u32::from(rs) << 8) | u32::from(rd)),
		}
	}

	fn exec_delay_slot(&mut self, slot_pc: u32) {
		let word = self.fetch(slot_pc);
		let instr = self.decoded.decode(slot_pc, word);
		self.cycles = self.cycles.saturating_add(1);
		self.executed_instructions += 1;
		// A branch here has no defined result on the hardware. Following it would nest once per
		// word and exhaust the host's stack in memory filled with branch words.
		if instr.has_delay_slot() {
			return;
		}
		let _ = self.execute_one(instr, slot_pc, slot_pc.wrapping_add(4));
	}

	#[allow(clippy::cast_sign_loss, reason = "signed MIPS branch offset in words")]
	fn branch(&mut self, next_pc: u32, offset: i16, taken: bool, likely: bool) -> StepOutcome {
		if taken {
			let dest = next_pc.wrapping_add((i32::from(offset) << 2) as u32);
			self.exec_delay_slot(next_pc);
			self.pc = dest;
		} else if likely {
			self.pc = next_pc.wrapping_add(4);
		} else {
			self.exec_delay_slot(next_pc);
			self.pc = next_pc.wrapping_add(4);
		}
		StepOutcome::Continue
	}
}

/// The opcode of an encoding in bits 11..6 and the field that selects the operation below it:
/// the function field, or `rt` for `REGIMM`.
const fn instruction_selector(word: u32) -> u32 {
	let opcode = word >> 26;
	let selector = if opcode == 1 {
		(word >> 16) & 0x1F
	} else {
		word & 0x3F
	};
	(opcode << 6) | selector
}

/// `value` as the EE FPU holds it: an exponent of all ones is the largest finite magnitude and
/// a denormal is zero, both keeping the sign.
#[inline]
fn fpu_number(value: f32) -> f32 {
	const EXPONENT: u32 = 0x7F80_0000;
	let bits = value.to_bits();
	match bits & EXPONENT {
		0 => f32::from_bits(bits & 0x8000_0000),
		EXPONENT => signed_max(bits),
		_ => value,
	}
}

/// The largest finite value with the sign of `bits`.
#[inline]
fn signed_max(bits: u32) -> f32 {
	f32::from_bits((bits & 0x8000_0000) | 0x7F7F_FFFF)
}

#[allow(clippy::cast_possible_truncation)]
fn map_u32x4(a: u128, b: u128, f: impl Fn(u32, u32) -> u32) -> u128 {
	let mut res = 0u128;
	for i in 0..4u32 {
		let sh = i * 32;
		res |= u128::from(f((a >> sh) as u32, (b >> sh) as u32)) << sh;
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn map_u16x8(a: u128, b: u128, f: impl Fn(u16, u16) -> u16) -> u128 {
	let mut res = 0u128;
	for i in 0..8u32 {
		let sh = i * 16;
		res |= u128::from(f((a >> sh) as u16, (b >> sh) as u16)) << sh;
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn map_u8x16(a: u128, b: u128, f: impl Fn(u8, u8) -> u8) -> u128 {
	let mut res = 0u128;
	for i in 0..16u32 {
		let sh = i * 8;
		res |= u128::from(f((a >> sh) as u8, (b >> sh) as u8)) << sh;
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn interleave_u16(even: u128, odd: u128, base_shift: u32) -> u128 {
	let mut res = 0u128;
	for i in 0..4u32 {
		let e = ((even >> (base_shift + i * 16)) & 0xFFFF) as u16;
		let o = ((odd >> (base_shift + i * 16)) & 0xFFFF) as u16;
		res |= u128::from(e) << (i * 32);
		res |= u128::from(o) << (i * 32 + 16);
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn pack_even_u16(low_src: u128, high_src: u128) -> u128 {
	let mut res = 0u128;
	for i in 0..4u32 {
		let l = ((low_src >> (i * 32)) & 0xFFFF) as u16;
		let h = ((high_src >> (i * 32)) & 0xFFFF) as u16;
		res |= u128::from(l) << (i * 16);
		res |= u128::from(h) << (64 + i * 16);
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn interleave_u8(even: u128, odd: u128, base_shift: u32) -> u128 {
	let mut res = 0u128;
	for i in 0..8u32 {
		let e = ((even >> (base_shift + i * 8)) & 0xFF) as u8;
		let o = ((odd >> (base_shift + i * 8)) & 0xFF) as u8;
		res |= u128::from(e) << (i * 16);
		res |= u128::from(o) << (i * 16 + 8);
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn pack_even_u8(low_src: u128, high_src: u128) -> u128 {
	let mut res = 0u128;
	for i in 0..8u32 {
		let l = ((low_src >> (i * 16)) & 0xFF) as u8;
		let h = ((high_src >> (i * 16)) & 0xFF) as u8;
		res |= u128::from(l) << (i * 8);
		res |= u128::from(h) << (64 + i * 8);
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn pext5(rt: u128) -> u128 {
	let mut res = 0u128;
	for i in 0..4u32 {
		let px = ((rt >> (i * 32)) & 0xFFFF) as u32;
		let red = (px & 0x1F) << 3;
		let green = ((px >> 5) & 0x1F) << 11;
		let blue = ((px >> 10) & 0x1F) << 19;
		let alpha = ((px >> 15) & 1) << 31;
		res |= u128::from(red | green | blue | alpha) << (i * 32);
	}
	res
}

#[allow(clippy::cast_possible_truncation)]
fn ppac5(rt: u128) -> u128 {
	let mut res = 0u128;
	for i in 0..4u32 {
		let px = (rt >> (i * 32)) as u32;
		let red = (px >> 3) & 0x1F;
		let green = ((px >> 11) & 0x1F) << 5;
		let blue = ((px >> 19) & 0x1F) << 10;
		let alpha = ((px >> 31) & 1) << 15;
		res |= u128::from(red | green | blue | alpha) << (i * 32);
	}
	res
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ee_executes_addiu_sq_lq_and_syscall_exit() {
		let mut ee = EeState::new();
		let base = 0x0010_0000u32;
		// ADDIU $t0, $zero, 42
		ee.write_u32(base, 0x2408_002A);
		// ADDIU $v1, $zero, 4 (Exit syscall)
		ee.write_u32(base + 4, 0x2403_0004);
		// SYSCALL
		ee.write_u32(base + 8, 0x0000_000C);
		ee.pc = base;

		assert_eq!(ee.step(), StepOutcome::Continue);
		assert_eq!(ee.gpr_u32(8), 42);
		assert_eq!(ee.step(), StepOutcome::Continue);
		assert_eq!(ee.step(), StepOutcome::Halt);
	}

	#[test]
	fn the_instruction_fetch_reads_what_a_data_load_reads() {
		let mut ee = EeState::new();
		ee.write_u32(0x0010_0000, 0x1234_5678);
		ee.write_u32(0x01FF_FFFC, 0x9ABC_DEF0);
		ee.write_u32(0x7000_0010, 0x0BAD_F00D);
		ee.write_u32(0x1100_0008, 0xCAFE_BABE); // VU0 micro memory
		ee.intc_stat = 4; // INTC_STAT
		for addr in [
			0x0010_0000, // RAM and its mirrors
			0x2010_0000,
			0x8010_0000,
			0xA010_0000,
			0x01FF_FFFC, // last word of RAM, and one that crosses its end
			0x01FF_FFFE,
			0x7000_0010,
			0x1100_0008,
			0x1000_F000,
			0x0400_0000, // nothing mapped
		] {
			assert_eq!(ee.fetch(addr), ee.read_u32(addr), "0x{addr:08X}");
		}
		assert_eq!(ee.fetch(0xA010_0000), 0x1234_5678);
		assert_eq!(ee.fetch(0x1100_0008), 0xCAFE_BABE);
	}

	#[test]
	fn whatever_is_not_implemented_is_counted() {
		let mut ee = EeState::new();
		ee.events.next_event = u64::MAX;
		let base = 0x0010_0000;
		let program = [
			0x7400_0000,               // opcode 0x1D does not exist
			0x2403_005B,               // addiu v1, zero, 0x5B
			0x0000_000C,               // syscall
			0x4600_0008,               // FPU single format, function 0x08
			0x3C08_1000,               // lui t0, 0x1000
			0x8D09_2080,               // lw t1, 0x2080(t0) (unmapped MMIO)
			0xA109_2080,               // sb t1, 0x2080(t0)
			0x7000_0028 | (0x0C << 6), // MMI1, sub-operation 0x0C
		];
		for (address, word) in (base..).step_by(4).zip(program) {
			ee.write_u32(address, word);
		}
		ee.pc = base;
		for _ in program {
			ee.step();
		}
		let gaps = ee.gaps();
		assert_eq!(gaps.count(Gap::Instruction, 0x1D << 6), 1);
		assert_eq!(gaps.count(Gap::Syscall, 0x5B), 1);
		assert_eq!(gaps.count(Gap::Fpu, (16 << 8) | 0x08), 1);
		assert_eq!(gaps.count(Gap::Read, 0x1000_2080), 1);
		assert_eq!(gaps.count(Gap::Write, 0x1000_2080), 1);
		assert_eq!(gaps.count(Gap::Mmi, (0x28 << 8) | 0x0C), 1);
	}

	#[test]
	fn vcallmsr_starts_at_the_address_in_cmsar0() {
		let mut ee = EeState::new();
		ee.events.next_event = u64::MAX;
		// VU0 micro memory: at instruction 4, `IADDIU vi2, vi0, 5` ending the program.
		ee.write_u32(0x1100_0020, (0x08 << 25) | (2 << 16) | 5);
		ee.write_u32(0x1100_0024, 0x4000_02FF);
		ee.write_u32(0x1100_0028, 0x8000_033C);
		ee.write_u32(0x1100_002C, 0x0000_02FF);
		let base = 0x0010_0000;
		let program = [
			0x2408_0004,                          // addiu t0, zero, 4
			0x48C0_0000 | (8 << 16) | (27 << 11), // ctc2 t0, CMSAR0
			0x4A00_0039,                          // vcallmsr
			0x4840_0000 | (9 << 16) | (27 << 11), // cfc2 t1, CMSAR0
		];
		for (address, word) in (base..).step_by(4).zip(program) {
			ee.write_u32(address, word);
		}
		ee.pc = base;
		for _ in program {
			ee.step();
		}
		assert_eq!(ee.vu0.vi[2], 5);
		assert_eq!(ee.gpr_u32(9), 4);
	}

	#[test]
	fn bytes_of_vector_unit_memory_and_registers_are_reachable() {
		let mut ee = EeState::new();
		ee.write_u32(0x1100_4000, 0x4433_2211);
		ee.write_u8(0x1100_4001, 0xAB);
		ee.write_u16(0x1100_4002, 0xCDEF);
		assert_eq!(ee.read_u32(0x1100_4000), 0xCDEF_AB11);
		assert_eq!(ee.read_u8(0x1100_4003), 0xCD);
		assert_eq!(ee.read_u16(0x1100_4000), 0xAB11);
		ee.intc_stat = 0x0000_0204;
		assert_eq!(
			(ee.read_u8(0x1000_F000), ee.read_u8(0x1000_F001)),
			(0x04, 0x02)
		);
		assert!(ee.gaps().is_empty(), "{}", ee.gaps());
	}

	/// Runs `program` from a fixed address with no event pending.
	fn run(ee: &mut EeState, program: &[u32]) {
		ee.events.next_event = u64::MAX;
		let base = 0x0010_0000;
		for (address, word) in (base..).step_by(4).zip(program) {
			ee.write_u32(address, *word);
		}
		ee.pc = base;
		for _ in program {
			ee.step();
		}
	}

	#[test]
	fn word_and_doubleword_writes_keep_the_upper_half_of_a_register() {
		const UPPER: u128 = 0x1111_2222_3333_4444 << 64;
		let mut ee = EeState::new();
		for register in 8..13 {
			ee.set_gpr_u128(register, UPPER | 0x5555);
		}
		ee.write_u32(0x0020_0000, 0x8000_0001);
		run(
			&mut ee,
			&[
				0x2408_FFFF, // addiu t0, zero, -1
				0x3C09_0020, // lui t1, 0x20
				0x8D2A_0000, // lw t2, 0(t1)
				0x0000_582D, // daddu t3, zero, zero
				0x992C_0001, // lwr t4, 1(t1)
			],
		);
		assert_eq!(ee.gpr[8], UPPER | 0xFFFF_FFFF_FFFF_FFFF);
		assert_eq!(ee.gpr[9], UPPER | 0x0020_0000);
		assert_eq!(ee.gpr[10], UPPER | 0xFFFF_FFFF_8000_0001);
		assert_eq!(ee.gpr[11], UPPER);
		// Only the three low bytes come from memory.
		assert_eq!(ee.gpr[12], UPPER | 0x0080_0000);
	}

	#[test]
	fn division_by_zero_and_overflow_give_the_ee_results() {
		// (opcode word, dividend, divisor) -> (lo, hi)
		let cases: [(u32, u32, u32, u64, u64); 7] = [
			(0x0085_001A, 7, 0, u64::MAX, 7),
			(
				0x0085_001A,
				(-7i32).cast_unsigned(),
				0,
				1,
				(-7i64).cast_unsigned(),
			),
			(0x0085_001B, 7, 0, u64::MAX, 7),
			(0x0085_001A, 0x8000_0000, u32::MAX, 0xFFFF_FFFF_8000_0000, 0),
			(0x7085_001A, 7, 0, u64::MAX, 7), // div1
			(0x7085_001B, 0x8000_0000, 0, u64::MAX, 0xFFFF_FFFF_8000_0000),
			(0x0085_001B, 9, 4, 2, 1),
		];
		for (word, a, b, lo, hi) in cases {
			let mut ee = EeState::new();
			ee.set_gpr_u32(4, a);
			ee.set_gpr_u32(5, b);
			run(&mut ee, &[word]);
			let got = if word >> 26 == 0 {
				(ee.lo, ee.hi)
			} else {
				(ee.lo1, ee.hi1)
			};
			assert_eq!(got, (lo, hi), "{word:08X} {a:08X} / {b:08X}");
		}
	}

	#[test]
	fn eret_leaves_the_error_level_first_and_skips_nothing_else() {
		let mut ee = EeState::new();
		ee.cop0[12] |= STATUS_ERL | STATUS_EXL;
		ee.cop0[30] = 0x0010_0100; // ErrorEPC
		ee.cop0[14] = 0x0010_0200; // EPC
		ee.write_u32(0x0010_0000, ERET);
		ee.write_u32(0x0010_0004, 0x2408_0001); // addiu t0, zero, 1: no delay slot
		ee.write_u32(0x0010_0100, ERET);
		ee.events.next_event = u64::MAX;
		ee.pc = 0x0010_0000;
		ee.step();
		assert_eq!((ee.pc, ee.cop0[12] & STATUS_ERL), (0x0010_0100, 0));
		assert_ne!(ee.cop0[12] & STATUS_EXL, 0);
		assert!(!ee.interrupts_enabled());
		ee.step();
		assert_eq!((ee.pc, ee.cop0[12] & STATUS_EXL), (0x0010_0200, 0));
		assert!(ee.interrupts_enabled());
		assert_eq!(ee.gpr_u32(8), 0);
	}

	#[test]
	fn a_poll_at_the_error_level_sees_the_vertical_blank_its_handler_would_take() {
		let mut ee = EeState::new();
		// The handler for VBLANK_S exists and its cause is enabled.
		ee.kernel.intc_handlers.push(IntcHandler {
			id: 1,
			cause: 2,
			func: 0x0011_0000,
			arg: 0,
			gp: 0,
		});
		ee.write_u32(0x1000_F010, 1 << 2);
		assert_eq!(ee.read_u32(0x1000_F010), 1 << 2);
		ee.cop0[12] |= STATUS_ERL;
		// lui v1, 0x1000; ori v1, v1, 0xF000; loop: lw v0, 0(v1); andi v0, v0, 4;
		// beq v0, zero, loop; nop; break
		let program = [
			0x3C03_1000,
			0x3463_F000,
			0x8C62_0000,
			0x3042_0004,
			0x1040_FFFD,
			0,
			0x0000_000D,
		];
		for (address, word) in (0x0010_0000..).step_by(4).zip(program) {
			ee.write_u32(address, word);
		}
		ee.pc = 0x0010_0000;
		while ee.gs.frames_presented < 2 {
			if ee.step() == StepOutcome::Halt {
				break;
			}
		}
		assert_eq!(
			ee.gs.frames_presented, 1,
			"the poll ended at the first blank"
		);
		assert_eq!(ee.kernel.intc_irqs_fired, 0);
	}

	#[test]
	fn the_fpu_has_no_infinities_nans_or_denormals() {
		const MAX: u32 = 0x7F7F_FFFF;
		const MIN: u32 = 0xFF7F_FFFF;
		// (funct, fs, ft, ACC, result)
		let cases: [(u8, u32, u32, u32, u32); 14] = [
			(0x00, MAX, MAX, 0, MAX),                 // ADD.S overflows
			(0x00, 0x7F80_0000, 0x3F80_0000, 0, MAX), // an infinity pattern is just big
			(0x02, 0xFFC0_0000, 0x3F80_0000, 0, MIN), // so is a NaN pattern
			(0x02, 0x0000_0001, 0x4F00_0000, 0, 0),   // a denormal is zero
			(0x1C, MAX, 0x4000_0000, MIN, 0),         // MADD.S clamps the product first
			(0x16, 0xBF80_0000, 0, 0, MIN),           // RSQRT.S by zero
			(0x04, 0, 0x8000_0000, 0, 0x8000_0000),   // SQRT.S of -0
			(0x24, 0x7FC0_0000, 0, 0, 0x7FFF_FFFF),   // CVT.W.S saturates
			(0x24, 0xFFC0_0000, 0, 0, 0x8000_0000),
			(0x24, 0x3FC0_0000, 0, 0, 1),           // and truncates
			(0x28, 0x8000_0000, 0, 0, 0),           // MAX.S: -0 below +0
			(0x29, 0, 0x8000_0000, 0, 0x8000_0000), // MIN.S
			(0x07, 0x7FC0_0000, 0, 0, 0xFFC0_0000), // NEG.S copies bits
			(0x03, 0xBF80_0000, 0, 0, MIN),         // DIV.S by zero
		];
		for (funct, fs, ft, acc, expected) in cases {
			let mut ee = EeState::new();
			ee.fpr[1] = f32::from_bits(fs);
			ee.fpr[2] = f32::from_bits(ft);
			ee.facc = f32::from_bits(acc);
			ee.execute_fpu(16, funct, 3, 1, 2);
			let got = ee.fpr[3].to_bits();
			assert_eq!(got, expected, "funct {funct:02X}: {fs:08X}, {ft:08X}");
		}
		let mut ee = EeState::new();
		ee.fpr[1] = f32::from_bits(0x7FC0_0000);
		ee.fpr[2] = f32::from_bits(MAX);
		ee.execute_fpu(16, 0x32, 0, 1, 2);
		assert_ne!(ee.fcr31 & (1 << 23), 0, "both are the largest value");
	}

	#[test]
	fn get_cop0_reads_what_mfc0_reads_and_cache_calls_are_answered() {
		let mut ee = EeState::new();
		ee.cop0[14] = 0x0010_0040; // EPC
		ee.cycles = 1234;
		assert_eq!(kernel_call(&mut ee, 0x63, [14, 0]), 0x0010_0040);
		let count = kernel_call(&mut ee, 0x67, [9, 0]);
		assert!((1234..1240).contains(&count), "{count}");
		for number in [0x61, 0x62, 0x64, 0x66, 0x68, 0x6A] {
			assert_eq!(kernel_call(&mut ee, number, [0, 0]), 0);
		}
		assert_eq!(ee.read_u64(0x1200_1000) >> 32, 0);
		assert_eq!(ee.read_u32(0x1000_3C00), 0);
		assert!(ee.gaps().is_empty(), "{}", ee.gaps());
	}

	#[test]
	fn bc0_branches_on_the_completion_of_the_channels_d_pcr_selects() {
		// (opcode rt field, D_STAT, taken, delay slot runs); D_PCR selects channels 1 and 2.
		let cases = [
			(0u32, 0b010, true, true), // bc0f while channel 2 is still busy
			(0, 0b110, false, true),
			(1, 0b110, true, true), // bc0t once both are done
			(1, 0b010, false, true),
			(2, 0b110, false, false), // bc0fl not taken skips its slot
			(3, 0b010, false, false), // bc0tl
		];
		for (rt, status, taken, slot) in cases {
			let mut ee = EeState::new();
			ee.dmac.d_pcr = 0b110;
			ee.dmac.d_stat = status;
			ee.events.next_event = u64::MAX;
			// bc0x +4; addiu t0, zero, 1
			ee.write_u32(0x0010_0000, 0x4100_0004 | (rt << 16));
			ee.write_u32(0x0010_0004, 0x2408_0001);
			ee.pc = 0x0010_0000;
			ee.step();
			let next = if taken { 0x0010_0014 } else { 0x0010_0008 };
			assert_eq!(
				(ee.pc, ee.gpr_u32(8)),
				(next, u32::from(slot)),
				"rt {rt}, D_STAT {status:03b}"
			);
		}
	}

	#[test]
	fn a_vifcode_with_the_i_bit_interrupts_with_its_code_readable() {
		let mut ee = EeState::new();
		ee.kernel.intc_handlers.push(IntcHandler {
			id: 1,
			cause: 5,
			func: 0x0011_0000,
			arg: 0,
			gp: 0,
		});
		ee.kernel.intc_enabled_mask = 1 << 5;
		// lui t0, 0x1000; lw t1, 0x3C80(t0); lui t2, 0x20; sw t1, 0(t2); jr ra; nop
		let handler = [
			0x3C08_1000,
			0x8D09_3C80,
			0x3C0A_0020,
			0xAD49_0000,
			0x03E0_0008,
			0,
		];
		for (address, word) in (0x0011_0000..).step_by(4).zip(handler) {
			ee.write_u32(address, word);
		}
		ee.write_u32(0x0010_0000, 0x1000_FFFF); // beq zero, zero, -1
		ee.pc = 0x0010_0000;
		// VIF1 FIFO: `NOP` with the `i` bit stalls VIF1, holding back the following `MARK`.
		ee.write_u32(0x1000_5000, 0x8000_0000);
		ee.write_u32(0x1000_5000, 0x0700_1234);
		for _ in 0..1024 {
			ee.step();
		}
		assert_eq!(ee.kernel.intc_irqs_fired, 1);
		assert_eq!(ee.read_u32(0x0020_0000), 0x8000_0000);
		assert_eq!(ee.read_u32(0x1000_3C30), 0);
		// Writing `FBRST.STC` releases the stall and executes the buffered `MARK`.
		ee.write_u32(0x1000_3C10, 0x08);
		assert_eq!(ee.read_u32(0x1000_3C30), 0x1234);
	}

	#[test]
	fn a_dma_flag_cleared_right_after_the_kick_appears_when_the_transfer_ends() {
		let mut ee = EeState::new();
		ee.cop0[12] &= !STATUS_EIE; // the wait runs with interrupts off
		// lui t0, 0x1001; ori t1, zero, 0x101; sw t1, -0x7000(t0) (D1_CHCR: start);
		// ori t1, zero, 2; sw t1, -0x1FF0(t0) (D_STAT: clear CIS1);
		// sw t1, -0x1FE0(t0) (D_PCR: channel 1); loop: bc0f loop; nop; break
		let program = [
			0x3C08_1001,
			0x3409_0101,
			0xAD09_9000,
			0x3409_0002,
			0xAD09_E010,
			0xAD09_E020,
			0x4100_FFFF,
			0x0000_0000,
			0x0000_000D,
		];
		for (address, word) in (0x0010_0000..).step_by(4).zip(program) {
			ee.write_u32(address, word);
		}
		ee.pc = 0x0010_0000;
		let mut halted = false;
		for _ in 0..4096 {
			halted |= ee.step() == StepOutcome::Halt;
			if halted {
				break;
			}
		}
		assert!(halted, "the flag never came, pc 0x{:08X}", ee.pc);
		assert!(ee.cycles >= 512, "the flag came at once: {}", ee.cycles);
		assert_eq!(ee.read_u32(0x1000_9000) & 0x100, 0, "STR is clear");

		// The VIF0 channel completes too.
		ee.write_u32(0x1000_8000, 0x101);
		assert_eq!(ee.read_u32(0x1000_8000) & 0x100, 0);
	}

	#[test]
	fn a_due_event_is_processed_before_the_instruction_that_follows_it() {
		let mut ee = EeState::new();
		let base = 0x0010_0000u32;
		ee.write_u32(base, 0x2408_002A); // addiu t0, zero, 42
		ee.pc = base;
		assert_eq!(ee.events.next_event, 0);
		assert_eq!(ee.step(), StepOutcome::Continue);
		assert!(ee.events.next_event > 0, "events were processed");
		assert_eq!((ee.gpr_u32(8), ee.pc, ee.cycles), (42, base + 4, 1));
	}

	#[test]
	fn an_idle_cpu_jumps_to_the_next_event_without_executing() {
		let mut ee = EeState::new();
		ee.pc = 0x0010_0000;
		ee.kernel.idle = true;
		ee.events.next_event = 1000;
		assert_eq!(ee.step(), StepOutcome::Continue);
		assert_eq!((ee.cycles, ee.executed_instructions), (1000, 0));
		assert_eq!(ee.pc, 0x0010_0000);
	}

	#[test]
	fn reaching_the_end_of_a_thread_executes_nothing() {
		let mut ee = EeState::new();
		ee.events.next_event = 1000;
		ee.pc = EXIT_SENTINEL;
		ee.write_u32(EXIT_SENTINEL, 0x2408_002A);
		assert_eq!(ee.step(), StepOutcome::Continue);
		assert_eq!((ee.gpr_u32(8), ee.executed_instructions), (0, 0));
	}

	#[test]
	fn mmio_status_registers_report_timers_sif_and_gs_csr() {
		let mut ee = EeState::new();
		// A timer only counts once `CUE` is set.
		ee.cycles = 0x0123;
		assert_eq!(ee.read_u32(0x1000_0000), 0);
		ee.write_u32(0x1000_0010, 0x0080);
		ee.cycles += 200;
		assert_eq!(ee.read_u32(0x1000_0000), 100);
		assert_eq!(ee.read_u32(0x1000_F230), 0x0006_0000);
		// CSR reports revision and ID; VSINT appears with a vertical blank and clears on write-1.
		assert_eq!(ee.read_u32(0x1200_1000), 0x551B_4000);
		ee.tick_vsync();
		assert_ne!(ee.read_u32(0x1200_1000) & 0x0008, 0);
		ee.write_u32(0x1200_1000, 0x0008);
		assert_eq!(ee.read_u32(0x1200_1000) & 0x0008, 0);
	}

	#[test]
	fn scratchpad_words_do_not_alias_the_timer_registers() {
		let mut ee = EeState::new();
		ee.write_u32(0x7000_0000, 0x1234_5678);
		ee.write_u32(0x7000_0010, 0x9ABC_DEF0);
		assert_eq!(ee.read_u32(0x7000_0000), 0x1234_5678);
		assert_eq!(ee.read_u32(0x7000_0010), 0x9ABC_DEF0);
		assert_eq!(ee.timer_mode[0], 0);
	}

	#[test]
	fn blocking_wait_hands_the_cpu_to_the_woken_thread_by_priority() {
		let mut ee = EeState::new();
		let syscall = |ee: &mut EeState, number: u32, a0: u32| {
			ee.set_gpr_u32(3, number);
			ee.set_gpr_u32(4, a0);
			ee.write_u32(0x0010_0000, 0x0000_000C);
			ee.pc = 0x0010_0000;
			ee.step();
			ee.gpr_u32(2)
		};
		// Semaphore with no tokens.
		ee.write_u32(0x0010_0304, 1);
		let sid = syscall(&mut ee, 0x40, 0x0010_0300);
		// A more urgent thread (priority 10) starting preempts main at once.
		ee.write_u32(0x0010_0404, 0x0020_0000); // entry
		ee.write_u32(0x0010_0408, 0x0030_0000); // stack
		ee.write_u32(0x0010_040C, 0x1000); // stack size
		ee.write_u32(0x0010_0414, 10); // priority
		let tid = syscall(&mut ee, 0x20, 0x0010_0400);
		syscall(&mut ee, 0x22, tid);
		assert_eq!(ee.pc, 0x0020_0000);
		assert_eq!(ee.kernel.current_thread, 2);
		// It blocks on the semaphore, main resumes and signals, and it runs again.
		syscall(&mut ee, 0x44, sid);
		assert_eq!(ee.kernel.current_thread, 1);
		syscall(&mut ee, 0x42, sid);
		assert_eq!(ee.kernel.current_thread, 2);
		assert_eq!(ee.gpr_u32(2), sid);
	}

	#[test]
	fn thread_status_carries_the_stack_and_interrupts_start_enabled() {
		let mut ee = EeState::new();
		assert_eq!(
			ee.cop0[12] & (STATUS_IE | STATUS_EIE),
			STATUS_IE | STATUS_EIE
		);
		let syscall = |ee: &mut EeState, number: u32, a0: u32, a1: u32| {
			ee.set_gpr_u32(3, number);
			ee.set_gpr_u32(4, a0);
			ee.set_gpr_u32(5, a1);
			ee.write_u32(0x0010_0000, 0x0000_000C);
			ee.pc = 0x0010_0000;
			ee.step();
			ee.gpr_u32(2)
		};
		ee.write_u32(0x0010_0408, 0x0030_0000); // stack
		ee.write_u32(0x0010_040C, 0x1000); // stack size
		ee.write_u32(0x0010_0410, 0x0050_0000); // gp
		let tid = syscall(&mut ee, 0x20, 0x0010_0400, 0);
		assert_eq!(syscall(&mut ee, 0x30, tid, 0x0010_0500), 0x10, "dormant");
		assert_eq!(ee.read_u32(0x0010_0508), 0x0030_0000);
		assert_eq!(ee.read_u32(0x0010_050C), 0x1000);
		assert_eq!(ee.read_u32(0x0010_0510), 0x0050_0000);
	}

	#[test]
	fn a_branch_in_a_delay_slot_does_not_run_the_slot_after_it() {
		let base = 0x0010_0000;
		// Three branches in a row, as in memory filled with one word: `j` and `bc2f`.
		for word in [0x0804_0010, 0x4900_000F] {
			let mut ee = EeState::new();
			ee.events.next_event = 1000;
			for slot in 0..3 {
				ee.write_u32(base + slot * 4, word);
			}
			ee.pc = base;
			ee.step();
			assert_eq!((ee.pc, ee.executed_instructions), (base + 0x40, 2));
		}
	}

	/// Runs one syscall from a fixed address and returns `$v0`.
	fn kernel_call(ee: &mut EeState, number: u32, args: [u32; 2]) -> u32 {
		ee.set_gpr_u32(3, number);
		ee.set_gpr_u32(4, args[0]);
		ee.set_gpr_u32(5, args[1]);
		ee.write_u32(0x0010_0000, 0x0000_000C);
		ee.pc = 0x0010_0000;
		ee.step();
		ee.gpr_u32(2)
	}

	#[test]
	fn kernel_objects_are_limited_and_deleted_ones_make_room() {
		let mut ee = EeState::new();
		// Main is the first thread; the program fills the rest of the table.
		for _ in 1..MAX_THREADS {
			assert_ne!(kernel_call(&mut ee, 0x20, [0x0010_0400, 0]), u32::MAX);
		}
		assert_eq!(kernel_call(&mut ee, 0x20, [0x0010_0400, 0]), u32::MAX);
		for _ in 0..MAX_SEMAPHORES {
			assert_ne!(kernel_call(&mut ee, 0x40, [0x0010_0300, 0]), u32::MAX);
		}
		assert_eq!(kernel_call(&mut ee, 0x40, [0x0010_0300, 0]), u32::MAX);
		for add_handler in [0x10, 0x12] {
			for _ in 0..MAX_HANDLERS {
				let id = kernel_call(&mut ee, add_handler, [2, 0x0011_0000]);
				assert_ne!(id, u32::MAX);
			}
			let id = kernel_call(&mut ee, add_handler, [2, 0x0011_0000]);
			assert_eq!(id, u32::MAX);
		}

		// `ExitDeleteThread` of a started thread gives its place back.
		ee.write_u32(0x0010_0400 + 4, 0x0012_0000);
		kernel_call(&mut ee, 0x21, [2, 0]);
		let tid = kernel_call(&mut ee, 0x20, [0x0010_0400, 0]);
		kernel_call(&mut ee, 0x22, [tid, 0]);
		assert_eq!(ee.kernel.current_thread, tid.cast_signed());
		kernel_call(&mut ee, 0x24, [0, 0]);
		assert_eq!(ee.kernel.current_thread, 1);
		assert_ne!(kernel_call(&mut ee, 0x20, [0x0010_0400, 0]), u32::MAX);
	}

	#[test]
	fn signalling_a_full_semaphore_keeps_its_count() {
		let mut ee = EeState::new();
		ee.write_u32(0x0010_0304, i32::MAX.cast_unsigned()); // max_count
		ee.write_u32(0x0010_0308, i32::MAX.cast_unsigned()); // init_count
		let sid = kernel_call(&mut ee, 0x40, [0x0010_0300, 0]);
		assert_eq!(kernel_call(&mut ee, 0x42, [sid, 0]), sid);
		assert_eq!(ee.kernel.semas[&sid.cast_signed()].count, i32::MAX);
	}

	#[test]
	fn unaligned_lwl_lwr_and_mul_div_fpu_execute_accurately() {
		let mut ee = EeState::new();
		// Store bytes [0x11, 0x22, 0x33, 0x44] at unaligned address 0x0010_0001
		ee.write_u8(0x0010_0001, 0x11);
		ee.write_u8(0x0010_0002, 0x22);
		ee.write_u8(0x0010_0003, 0x33);
		ee.write_u8(0x0010_0004, 0x44);
		ee.set_gpr_u32(4, 0x0010_0001);
		ee.execute_unaligned_mem(Instr::Lwl {
			rt: 8,
			rs: 4,
			offset: 3,
		});
		ee.execute_unaligned_mem(Instr::Lwr {
			rt: 8,
			rs: 4,
			offset: 0,
		});
		assert_eq!(ee.gpr_u32(8), 0x4433_2211);

		// Multiply and divide
		ee.set_gpr_u32(5, 7);
		ee.set_gpr_u32(6, 6);
		ee.execute_mul_div(Instr::Mult {
			rd: 9,
			rs: 5,
			rt: 6,
		});
		assert_eq!(ee.gpr_u32(9), 42);
		ee.set_gpr_u32(5, 43);
		ee.execute_mul_div(Instr::Div { rs: 5, rt: 6 });
		assert_eq!(ee.lo, 7);
		assert_eq!(ee.hi, 1);

		// FPU ADD.S + C.LT.S
		ee.fpr[1] = 2.5;
		ee.fpr[2] = 3.5;
		ee.execute_fpu(16, 0x00, 3, 1, 2);
		assert!((ee.fpr[3] - 6.0).abs() < 1e-6);
		ee.execute_fpu(16, 0x34, 0, 1, 2);
		assert_ne!(ee.fcr31 & (1 << 23), 0);

		// SetVSyncFlag is one-shot: flag = 1 and the CSR value at the blank.
		ee.kernel.vsync_end_ptr = 0x0010_0100;
		ee.kernel.vsync_count_ptr = 0x0010_0108;
		ee.tick_vsync();
		ee.tick_vsync();
		assert_eq!(ee.read_u32(0x0010_0100), 1);
		assert_ne!(ee.read_u32(0x0010_0108) & 0x0008, 0);
	}

	#[test]
	fn mmi3_por_pcpyud_pcpyh_ucab_mirror_and_sema_return_sid() {
		let mut ee = EeState::new();
		// UCAB mirror 0x3010_0000 maps to main RAM 0x0010_0000
		ee.write_u32(0x3010_0000, 0xCAFE_BABE);
		assert_eq!(ee.read_u32(0x0010_0000), 0xCAFE_BABE);

		// MMI3 POR (funct=0x29, sub=0x12) preserves all 128 bits
		ee.set_gpr_u128(4, 0x1122_3344_5566_7788_99AA_BBCC_DDEE_FF00);
		ee.execute_mmi(0x29, 0x12, 5, 4, 0);
		assert_eq!(ee.gpr[5], 0x1122_3344_5566_7788_99AA_BBCC_DDEE_FF00);

		// MMI3 PCPYH (funct=0x29, sub=0x1B) replicates low halfword of each 64-bit lane
		ee.set_gpr_u128(6, (0x0000_0000_0000_BEEFu128 << 64) | 0x0000_0000_0000_1234);
		ee.execute_mmi(0x29, 0x1B, 7, 0, 6);
		assert_eq!(ee.gpr[7], 0xBEEF_BEEF_BEEF_BEEF_1234_1234_1234_1234);

		// CreateSema + WaitSema returns positive sema_id (not 0!)
		ee.write_u32(0x0010_0204, 4); // max_count = 4
		ee.write_u32(0x0010_0208, 1); // init_count = 1
		ee.set_gpr_u32(3, 0x40); // CreateSema
		ee.set_gpr_u32(4, 0x0010_0200);
		let mut k = std::mem::take(&mut ee.kernel);
		k.handle_syscall(&mut ee);
		let sid = ee.gpr_u32(2);
		assert!(sid >= 1);
		ee.set_gpr_u32(3, 0x44); // WaitSema
		ee.set_gpr_u32(4, sid);
		k.handle_syscall(&mut ee);
		assert_eq!(ee.gpr_u32(2), sid, "WaitSema must return sid on PS2 EE ABI");
		ee.kernel = k;
	}

	#[test]
	fn sd_write_to_gs_imr_unmasks_gs_finish_and_signal_interrupts() {
		let mut ee = EeState::new();
		let gif_ad = |reg: u128, val: u128| -> Vec<u8> {
			let tag = 1u128 | (1 << 15) | (1 << 60) | (0x0E << 64);
			[tag, val | (reg << 64)]
				.iter()
				.flat_map(|qw| qw.to_le_bytes())
				.collect()
		};
		// GS_IMR starts with all events masked (0xFF00).
		assert_eq!(ee.kernel.gs_imr, 0xFF00);
		// 64-bit `sd` write to GS_IMR (0x1200_1010) unmasking FINISH (bit 9) and SIGNAL (bit 8).
		ee.write_u64(0x1200_1010, 0xFC00);
		assert_eq!(ee.kernel.gs_imr, 0xFC00);
		// Send a GIF A+D FINISH (0x61) write and run events: INTC 0 (GS) must be raised.
		ee.gs.feed_path3(&gif_ad(0x61, 0));
		ee.process_events();
		assert_ne!(
			ee.intc_stat & 1,
			0,
			"GS FINISH must raise INTC 0 after 64-bit GS_IMR unmask"
		);

		// Unmasking an already-raised CSR event via 64-bit write also raises INTC 0.
		ee.intc_stat = 0;
		ee.write_u64(0x1200_1010, 0xFF00);
		ee.gs.feed_path3(&gif_ad(0x60, 1)); // sets CSR.SIGNAL (bit 0) while masked
		ee.process_events();
		assert_eq!(ee.intc_stat & 1, 0, "masked SIGNAL must not raise INTC 0");
		ee.write_u64(0x1200_1010, 0xFE00); // unmask SIGNAL (bit 8)
		assert_ne!(
			ee.intc_stat & 1,
			0,
			"unmasking pending CSR.SIGNAL must raise INTC 0"
		);
	}

	#[test]
	fn setup_thread_populates_crt0_args_from_boot_arg() {
		let mut ee = EeState::new();
		ee.kernel.boot_arg = Some("cdrom0:\\SLUS_200.00;1".to_owned());
		let args_ptr = 0x0010_1000u32;
		ee.set_gpr_u32(3, 0x3C); // SetupThread
		ee.set_gpr_u32(4, 0x0020_0000); // gp
		ee.set_gpr_u32(5, 0x01F0_0000); // stack
		ee.set_gpr_u32(6, 0x0010_0000); // stack_size
		ee.set_gpr_u32(7, args_ptr); // args
		let mut k = std::mem::take(&mut ee.kernel);
		k.handle_syscall(&mut ee);
		ee.kernel = k;

		assert_eq!(ee.read_u32(args_ptr), 1, "argc must be 1");
		let argv0 = ee.read_u32(args_ptr + 4);
		assert_eq!(argv0, args_ptr + 68, "argv[0] must point to payload");
		assert_eq!(ee.read_u32(args_ptr + 8), 0, "argv[1] must be NULL");
		let mut got = Vec::new();
		for i in 0..32 {
			let b = ee.read_u8(argv0 + i);
			if b == 0 {
				break;
			}
			got.push(b);
		}
		assert_eq!(got, b"cdrom0:\\SLUS_200.00;1");
	}
}
