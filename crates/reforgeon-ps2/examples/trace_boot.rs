//! Metadata-only boot tracer for clean-room `reforgeon-ps2` development.
//!
//! Runs a PS2 disc image through `Ps2Machine` for N instructions (default: `1_000_000`) and prints
//! aggregate hardware telemetry (entry PC, final PC, syscall ID histogram, hot-loop state, and
//! DMAC/GIF/GS/SIF counters) so hardware bottlenecks can be resolved systematically.

use std::collections::{BTreeMap, VecDeque};
use std::env;
use std::path::Path;

use reforgeon_ps2::{Instr, Ps2Machine, StepOutcome, decode, open_disc_and_boot_elf};

#[allow(clippy::too_many_lines)]
fn trace_one(iso_path: &Path, budget: u64) {
	let label = iso_path
		.file_name()
		.and_then(|s| s.to_str())
		.unwrap_or("unknown");
	let (disc, elf) = match open_disc_and_boot_elf(iso_path) {
		Ok(pair) => pair,
		Err(err) => {
			println!("{label}: ERROR {err}");
			return;
		}
	};
	let mut machine = Ps2Machine::new();
	machine.attach_disc(disc);
	machine.ee.load_elf(&elf);

	let mut hot_pcs: BTreeMap<u32, u64> = BTreeMap::new();
	let mut syscalls: BTreeMap<u32, (u64, u32, u32)> = BTreeMap::new();
	let mut unimpl_ops: BTreeMap<String, u64> = BTreeMap::new();
	let mut steps = 0u64;
	let mut halted = false;
	let mut bad_pc_info: Option<String> = None;
	let mut last_pc = machine.ee.pc;
	let mut last_syscall = 0u32;
	// Last guest calls as `(site, target, a0, a1, a2)`, with consecutive repeats folded.
	let mut calls: VecDeque<(u32, u32, u32, u32, u32)> = VecDeque::new();
	// Last syscalls as `(number, a0, a1, ra)`.
	let mut recent_syscalls: VecDeque<(u32, u32, u32, u32)> = VecDeque::new();
	for i in 0..budget {
		let pc = machine.ee.pc;
		if bad_pc_info.is_none() && (!(0x0001_0000..0x0200_0000).contains(&pc) || (pc & 3) != 0) {
			bad_pc_info = Some(format!(
				"BAD_PC=0x{pc:08X} from prev_pc=0x{last_pc:08X} ({:?}) ra=0x{:08X} sp=0x{:08X} v0=0x{:08X} last_sys=0x{last_syscall:02X} step={i}",
				decode(machine.ee.read_u32(last_pc)),
				machine.ee.gpr_u32(31),
				machine.ee.gpr_u32(29),
				machine.ee.gpr_u32(2),
			));
		}
		if i % 64 == 0 {
			*hot_pcs.entry(pc).or_insert(0) += 1;
		}
		let decoded = decode(machine.ee.read_u32(pc));
		match decoded {
			Instr::Syscall { .. } => {
				let v1 = machine.ee.gpr_u32(3);
				last_syscall = v1;
				let a0 = machine.ee.gpr_u32(4);
				let a1 = machine.ee.gpr_u32(5);
				recent_syscalls.push_back((v1, a0, a1, machine.ee.gpr_u32(31)));
				if recent_syscalls.len() > 24 {
					recent_syscalls.pop_front();
				}
				syscalls
					.entry(v1)
					.and_modify(|e| {
						e.0 += 1;
						e.1 = a0;
						e.2 = a1;
					})
					.or_insert((1, a0, a1));
			}
			Instr::Unknown { raw } => {
				let key = format!("UNK(op=0x{:02X},fn=0x{:02X})", raw >> 26, raw & 0x3F);
				*unimpl_ops.entry(key).or_insert(0) += 1;
			}
			_ => {}
		}
		let target = match decoded {
			Instr::Jal { target } => Some((pc & 0xF000_0000) | (target << 2)),
			Instr::Jalr { rs, .. } => Some(machine.ee.gpr_u32(rs)),
			_ => None,
		};
		if let Some(target) = target
			&& !calls
				.iter()
				.rev()
				.take(6)
				.any(|c| c.0 == pc && c.1 == target)
		{
			calls.push_back((
				pc,
				target,
				machine.ee.gpr_u32(4),
				machine.ee.gpr_u32(5),
				machine.ee.gpr_u32(6),
			));
			if calls.len() > 24 {
				calls.pop_front();
			}
		}
		last_pc = pc;
		steps += 1;
		if machine.ee.step() == StepOutcome::Halt {
			halted = true;
			break;
		}
	}

	let sys_list: Vec<String> = syscalls
		.into_iter()
		.map(|(id, (cnt, a0, a1))| format!("0x{id:02X}({cnt}x,a0=0x{a0:X},a1=0x{a1:X})"))
		.collect();

	let sids: Vec<String> = machine
		.ee
		.sif
		.seen_sids
		.iter()
		.map(|s| format!("0x{s:08X}"))
		.collect();

	let mut top: Vec<(u32, u64)> = hot_pcs.into_iter().collect();
	top.sort_by_key(|a| std::cmp::Reverse(a.1));
	top.truncate(4);
	let hot_desc: Vec<String> = top
		.into_iter()
		.map(|(pc, cnt)| format!("0x{pc:08X}({cnt}x:{:?})", decode(machine.ee.read_u32(pc))))
		.collect();

	let thread_desc: Vec<String> = machine
		.ee
		.kernel
		.threads
		.values()
		.map(|t| {
			format!(
				"T{}(pri={},act={},slp={},sem={:?},pc=0x{:08X})",
				t.id, t.priority, t.active, t.sleeping, t.waiting_sema, t.pc
			)
		})
		.collect();

	let cids: Vec<String> = machine
		.ee
		.sif
		.seen_cids
		.iter()
		.map(|c| format!("0x{c:08X}"))
		.collect();

	let mut unimpl_vec: Vec<(String, u64)> = unimpl_ops.into_iter().collect();
	unimpl_vec.sort_by_key(|a| std::cmp::Reverse(a.1));
	unimpl_vec.truncate(8);
	let unimpl_desc: Vec<String> = unimpl_vec
		.into_iter()
		.map(|(k, v)| format!("{k}={v}"))
		.collect();

	let rpcs: Vec<String> = machine
		.ee
		.sif
		.rpc_trace
		.iter()
		.map(|(sid, num, slen, rsz)| format!("0x{sid:08X}#{num}(s={slen},r={rsz})"))
		.collect();

	println!(
		"{label}\n  entry=0x{:08X} pc=0x{:08X} steps={steps} halt={halted} v0=0x{:08X} v1=0x{:08X} a0=0x{:08X} ra=0x{:08X}{}\n  dma_gif={} dma_vif1={} dma_sif={} vu1_kick={} gif_qw={} gs_prims={} vram={} bgcolor=0x{:06X} sif_rpc={} disc_reads={} intc_irq={} dmac_irq={} cids=[{}] sids=[{}]\n  rpcs=[{}]\n  unimpl=[{}]\n  threads=[{}]\n  hot=[{}]\n  syscalls=[{}]",
		elf.entry,
		machine.ee.pc,
		machine.ee.gpr_u32(2),
		machine.ee.gpr_u32(3),
		machine.ee.gpr_u32(4),
		machine.ee.gpr_u32(31),
		bad_pc_info
			.as_deref()
			.map_or_else(String::new, |s| format!("\n  {s}")),
		machine.ee.dmac.gif_transfers,
		machine.ee.dmac.vif1_transfers,
		machine.ee.dmac.sif_transfers,
		machine.ee.vu1.xgkick_count,
		machine.ee.gs.gif_qwords,
		machine.ee.gs.primitives_drawn,
		machine.ee.gs.vram_uploads,
		machine.ee.gs.bgcolor & 0x00FF_FFFF,
		machine.ee.sif.rpc_binds + machine.ee.sif.rpc_calls,
		machine.ee.sif.disc_reads,
		machine.ee.kernel.intc_irqs_fired,
		machine.ee.kernel.dmac_irqs_fired,
		cids.join(","),
		sids.join(","),
		rpcs.join(", "),
		unimpl_desc.join(", "),
		thread_desc.join(", "),
		hot_desc.join(", "),
		sys_list.join(", ")
	);
	println!(
		"  frames={} cur_thread={} idle={} cycles={} intc_stat=0x{:X} intc_en=0x{:X} dmac_en=0x{:X} vu0_instr={} vu1_instr={}",
		machine.ee.gs.frames_presented,
		machine.ee.kernel.current_thread,
		machine.ee.kernel.idle,
		machine.ee.cycles,
		machine.ee.intc_stat,
		machine.ee.kernel.intc_enabled_mask,
		machine.ee.kernel.dmac_enabled_mask,
		machine.ee.vu0.instructions_executed,
		machine.ee.vu1.instructions_executed,
	);
	if env::var_os("REFORGEON_TRACE_CALLS").is_some() {
		for (site, target, a0, a1, a2) in calls {
			println!("    call 0x{site:08X} -> 0x{target:08X} (0x{a0:X}, 0x{a1:X}, 0x{a2:X})");
		}
		for (number, a0, a1, ra) in recent_syscalls {
			println!("    syscall 0x{number:02X} (0x{a0:X}, 0x{a1:X}) ra=0x{ra:08X}");
		}
	}
}

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	if args.is_empty() {
		eprintln!("Usage: cargo run --release -p reforgeon-ps2 --example trace_boot -- <iso>...");
		std::process::exit(2);
	}
	let budget: u64 = env::var("REFORGEON_TRACE_STEPS")
		.ok()
		.and_then(|v| v.parse().ok())
		.unwrap_or(1_000_000);
	for arg in &args {
		trace_one(Path::new(arg), budget);
	}
}
