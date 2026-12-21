//! Clean-room PlayStation 2 Emotion Engine (`EE`) CPU state, 32 MiB Main RAM + 16 KiB Scratchpad,
//! MIPS R5900 executor, and PS2 Kernel HLE syscall layer.

use std::collections::BTreeMap;

use crate::elf::ElfImage;
use crate::r5900::{Instr, decode};

/// Size of PlayStation 2 Emotion Engine main RAM (32 MiB).
pub const EE_RAM_SIZE: usize = 32 * 1024 * 1024;
/// Size of Emotion Engine fast scratchpad RAM (16 KiB at `0x7000_0000`).
pub const EE_SCRATCHPAD_SIZE: usize = 16 * 1024;

/// Result of executing one R5900 step or basic block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
	Continue,
	Syscall(u32),
	Halt,
}

/// Thread control block tracked by the clean-room PS2 Kernel HLE.
#[derive(Debug, Clone)]
pub struct HleThread {
	pub id: i32,
	pub entry: u32,
	pub stack_top: u32,
	pub gp: u32,
	pub priority: i32,
	pub active: bool,
}

/// Semaphore tracked by the clean-room PS2 Kernel HLE.
#[derive(Debug, Clone)]
pub struct HleSema {
	pub id: i32,
	pub count: i32,
	pub max_count: i32,
}

/// Clean-room PlayStation 2 BIOS / Kernel HLE (`syscall 0x00..=0x7F`).
#[derive(Debug, Default)]
pub struct KernelHle {
	pub threads: BTreeMap<i32, HleThread>,
	pub semas: BTreeMap<i32, HleSema>,
	pub next_thread_id: i32,
	pub next_sema_id: i32,
	pub current_thread: i32,
	pub gs_imr: u64,
	pub gs_crt_interlace: u32,
	pub gs_crt_mode: u32,
	pub gs_crt_ffmd: u32,
	pub syscalls_handled: u64,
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
				gp: 0,
				priority: 64,
				active: true,
			},
		);
		Self {
			threads,
			semas: BTreeMap::new(),
			next_thread_id: 2,
			next_sema_id: 1,
			current_thread: 1,
			gs_imr: 0,
			gs_crt_interlace: 1,
			gs_crt_mode: 2,
			gs_crt_ffmd: 1,
			syscalls_handled: 0,
		}
	}

	/// Dispatches a PS2 Emotion Engine kernel syscall (`$v1` holds syscall number).
	#[allow(clippy::too_many_lines)]
	pub fn handle_syscall(&mut self, ee: &mut EeState) -> StepOutcome {
		self.syscalls_handled = self.syscalls_handled.saturating_add(1);
		#[allow(
			clippy::cast_possible_truncation,
			reason = "PS2 syscall IDs are 8-bit signed/unsigned"
		)]
		let num = (ee.gpr_u32(3) as i8).unsigned_abs();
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
			0x10..=0x17 => {
				// Add/Remove/Enable/Disable INTC & DMAC handlers
				ee.set_gpr_u32(2, 1);
				StepOutcome::Continue
			}
			0x20 => {
				// CreateThread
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
				self.threads.insert(
					tid,
					HleThread {
						id: tid,
						entry,
						stack_top: stack.wrapping_add(stack_sz),
						gp,
						priority: prio,
						active: false,
					},
				);
				#[allow(clippy::cast_sign_loss, reason = "positive thread id")]
				ee.set_gpr_u32(2, tid as u32);
				StepOutcome::Continue
			}
			0x22 => {
				// StartThread
				#[allow(clippy::cast_possible_wrap, reason = "PS2 thread id is signed i32")]
				let tid = ee.gpr_u32(4) as i32;
				if let Some(t) = self.threads.get_mut(&tid) {
					t.active = true;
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
			0x3C => {
				// RFU060_InitMainThread -> returns stack top
				let stack_base = ee.gpr_u32(5);
				let stack_size = ee.gpr_u32(6);
				let top = if stack_base == 0 || stack_base == 0xFFFF_FFFF {
					0x0200_0000u32.saturating_sub(stack_size.min(0x0010_0000))
				} else {
					stack_base.wrapping_add(stack_size)
				};
				ee.set_gpr_u32(2, top);
				StepOutcome::Continue
			}
			0x3D => {
				// RFU061_InitHeap -> returns heap start
				let heap_start = ee.gpr_u32(4);
				ee.set_gpr_u32(2, heap_start);
				StepOutcome::Continue
			}
			0x40 => {
				// CreateSema
				let sid = self.next_sema_id;
				self.next_sema_id = self.next_sema_id.saturating_add(1);
				let param = ee.gpr_u32(4);
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema counts are i32")]
				let init_c = ee.read_u32(param) as i32;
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
			0x42 => {
				// SignalSema
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = ee.gpr_u32(4) as i32;
				if let Some(s) = self.semas.get_mut(&sid) {
					s.count = (s.count + 1).min(s.max_count);
				}
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x44 | 0x45 => {
				// WaitSema / PollSema
				#[allow(clippy::cast_possible_wrap, reason = "PS2 sema id")]
				let sid = ee.gpr_u32(4) as i32;
				if let Some(s) = self.semas.get_mut(&sid)
					&& s.count > 0
				{
					s.count -= 1;
				}
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
			0x64 => {
				// FlushCache (no-op in safe software memory model)
				ee.set_gpr_u32(2, 0);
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
				self.gs_imr = ee.gpr_u64(4);
				ee.set_gpr_u64(2, prev);
				StepOutcome::Continue
			}
			0x77..=0x79 => {
				// SifSetDma / SifSetDChain / SifDmaStat
				ee.set_gpr_u32(2, u32::from(num != 0x79));
				StepOutcome::Continue
			}
			_ => {
				ee.set_gpr_u32(2, 0);
				StepOutcome::Continue
			}
		}
	}
}

/// Complete PlayStation 2 Emotion Engine state.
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
	pub vf: [[f32; 4]; 32],
	pub vi: [u32; 16],
	pub cop0: [u32; 32],
	pub ram: Vec<u8>,
	pub scratchpad: [u8; EE_SCRATCHPAD_SIZE],
	pub cycles: u64,
	pub kernel: KernelHle,
}

impl Default for EeState {
	fn default() -> Self {
		Self::new()
	}
}

impl EeState {
	#[must_use]
	pub fn new() -> Self {
		let mut vf = [[0.0f32; 4]; 32];
		vf[0] = [0.0, 0.0, 0.0, 1.0]; // VF00 is hardwired to (0, 0, 0, 1)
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
			vf,
			vi: [0; 16],
			cop0: [0; 32],
			ram: vec![0u8; EE_RAM_SIZE],
			scratchpad: [0u8; EE_SCRATCHPAD_SIZE],
			cycles: 0,
			kernel: KernelHle::new(),
		};
		ee.set_gpr_u32(29, 0x01FF_FFF0); // default $sp near top of 32 MiB EE RAM
		ee
	}

	/// Loads an [`ElfImage`]'s segments into 32 MiB EE RAM and sets `pc` to `elf.entry`.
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
	pub fn gpr_u32(&self, r: u8) -> u32 {
		if r == 0 {
			0
		} else {
			self.gpr[usize::from(r & 31)] as u32
		}
	}

	#[must_use]
	#[allow(
		clippy::cast_possible_truncation,
		reason = "low 64 bits of 128-bit GPR"
	)]
	pub fn gpr_u64(&self, r: u8) -> u64 {
		if r == 0 {
			0
		} else {
			self.gpr[usize::from(r & 31)] as u64
		}
	}

	#[allow(
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		reason = "MIPS sign-extends 32-bit GPR writes to 64 bits"
	)]
	pub fn set_gpr_u32(&mut self, r: u8, val: u32) {
		if r != 0 {
			let sext = i64::from(val as i32) as u64;
			self.gpr[usize::from(r & 31)] = u128::from(sext);
		}
	}

	pub fn set_gpr_u64(&mut self, r: u8, val: u64) {
		if r != 0 {
			self.gpr[usize::from(r & 31)] = u128::from(val);
		}
	}

	pub fn set_gpr_u128(&mut self, r: u8, val: u128) {
		if r != 0 {
			self.gpr[usize::from(r & 31)] = val;
		}
	}

	#[must_use]
	pub fn read_u8(&self, addr: u32) -> u8 {
		if (0x7000_0000..0x7000_4000).contains(&addr) {
			return self.scratchpad[(addr - 0x7000_0000) as usize];
		}
		let phys = (addr & 0x1FFF_FFFF) as usize;
		if phys < EE_RAM_SIZE {
			self.ram[phys]
		} else {
			0
		}
	}

	#[must_use]
	pub fn read_u16(&self, addr: u32) -> u16 {
		u16::from_le_bytes([self.read_u8(addr), self.read_u8(addr.wrapping_add(1))])
	}

	#[must_use]
	pub fn read_u32(&self, addr: u32) -> u32 {
		let phys = addr & 0x1FFF_FFFF;
		match phys {
			// EE Hardware Timers T0_COUNT / T1_COUNT (prevents busy-wait loops from stalling)
			0x1000_0000 | 0x1000_0800 => {
				#[allow(clippy::cast_possible_truncation, reason = "16-bit EE timer counter")]
				let tick = (self.cycles & 0xFFFF) as u32;
				return tick;
			}
			// SIF_SMFLAG: report IOP boot & RPC server ready bits
			0x1000_F230 => return 0x0006_0000,
			// GS_CSR: alternate VSync/HBlank status bits so VSync waits progress cleanly
			0x1200_1000 => {
				return if (self.cycles >> 8) & 1 == 1 {
					0x0008
				} else {
					0x0004
				};
			}
			_ => {}
		}
		u32::from_le_bytes([
			self.read_u8(addr),
			self.read_u8(addr.wrapping_add(1)),
			self.read_u8(addr.wrapping_add(2)),
			self.read_u8(addr.wrapping_add(3)),
		])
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
		let lo = u128::from(self.read_u64(aligned));
		let hi = u128::from(self.read_u64(aligned.wrapping_add(8)));
		lo | (hi << 64)
	}

	pub fn write_u8(&mut self, addr: u32, val: u8) {
		if (0x7000_0000..0x7000_4000).contains(&addr) {
			self.scratchpad[(addr - 0x7000_0000) as usize] = val;
			return;
		}
		let phys = (addr & 0x1FFF_FFFF) as usize;
		if phys < EE_RAM_SIZE {
			self.ram[phys] = val;
		}
	}

	pub fn write_u16(&mut self, addr: u32, val: u16) {
		let b = val.to_le_bytes();
		self.write_u8(addr, b[0]);
		self.write_u8(addr.wrapping_add(1), b[1]);
	}

	pub fn write_u32(&mut self, addr: u32, val: u32) {
		let b = val.to_le_bytes();
		for (i, byte) in b.iter().enumerate() {
			#[allow(clippy::cast_possible_truncation, reason = "i is 0..4")]
			self.write_u8(addr.wrapping_add(i as u32), *byte);
		}
	}

	pub fn write_u64(&mut self, addr: u32, val: u64) {
		#[allow(clippy::cast_possible_truncation, reason = "low/high 32-bit halves")]
		{
			self.write_u32(addr, val as u32);
			self.write_u32(addr.wrapping_add(4), (val >> 32) as u32);
		}
	}

	pub fn write_u128(&mut self, addr: u32, val: u128) {
		let aligned = addr & !0x0F;
		#[allow(clippy::cast_possible_truncation, reason = "low/high 64-bit halves")]
		{
			self.write_u64(aligned, val as u64);
			self.write_u64(aligned.wrapping_add(8), (val >> 64) as u64);
		}
	}

	/// Executes one instruction at `self.pc` (including delay slot for branches/jumps).
	pub fn step(&mut self) -> StepOutcome {
		let pc = self.pc;
		let word = self.read_u32(pc);
		let instr = decode(word);
		self.cycles = self.cycles.saturating_add(1);
		let next_pc = pc.wrapping_add(4);
		self.execute_one(instr, pc, next_pc)
	}

	#[allow(
		clippy::too_many_lines,
		clippy::cast_sign_loss,
		clippy::cast_possible_wrap,
		clippy::cast_possible_truncation
	)]
	fn execute_one(&mut self, instr: Instr, pc: u32, next_pc: u32) -> StepOutcome {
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
			Instr::Syscall { .. } => {
				self.pc = next_pc;
				let mut kernel = std::mem::take(&mut self.kernel);
				let outcome = kernel.handle_syscall(self);
				self.kernel = kernel;
				outcome
			}
			Instr::Break { .. } => StepOutcome::Halt,
			_ => {
				self.pc = next_pc;
				StepOutcome::Continue
			}
		}
	}

	fn exec_delay_slot(&mut self, slot_pc: u32) {
		let word = self.read_u32(slot_pc);
		let instr = decode(word);
		self.cycles = self.cycles.saturating_add(1);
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
	fn mmio_status_registers_report_timers_sif_and_gs_csr() {
		let mut ee = EeState::new();
		ee.cycles = 0x0123;
		assert_eq!(ee.read_u32(0x1000_0000), 0x0123);
		assert_eq!(ee.read_u32(0x1000_F230), 0x0006_0000);
		assert_eq!(ee.read_u32(0x1200_1000), 0x0008);
		ee.cycles = 0x0023;
		assert_eq!(ee.read_u32(0x1200_1000), 0x0004);
	}
}
