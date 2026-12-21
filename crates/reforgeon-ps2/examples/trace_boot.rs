//! Metadata-only boot tracer for clean-room `reforgeon-ps2` development.
//!
//! Runs a PS2 disc image through `Ps2Machine` for N instructions (default: `1_000_000`) and prints
//! aggregate hardware telemetry (entry PC, final PC, syscall ID histogram, hot-loop state, and
//! DMAC/GIF/GS/SIF counters) so hardware bottlenecks can be resolved systematically.

use std::collections::BTreeMap;
use std::env;
use std::path::Path;

use reforgeon_ps2::{Instr, Ps2Machine, StepOutcome, decode, open_disc_and_boot_elf};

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
	let mut steps = 0u64;
	let mut halted = false;
	for i in 0..budget {
		let pc = machine.ee.pc;
		if i % 64 == 0 {
			*hot_pcs.entry(pc).or_insert(0) += 1;
		}
		if matches!(decode(machine.ee.read_u32(pc)), Instr::Syscall { .. }) {
			let v1 = machine.ee.gpr_u32(3);
			let a0 = machine.ee.gpr_u32(4);
			let a1 = machine.ee.gpr_u32(5);
			syscalls
				.entry(v1)
				.and_modify(|e| {
					e.0 += 1;
					e.1 = a0;
					e.2 = a1;
				})
				.or_insert((1, a0, a1));
		}
		if i > 0 && i % 32_768 == 0 {
			machine.ee.tick_vsync();
		}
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

	println!(
		"{label}\n  entry=0x{:08X} pc=0x{:08X} steps={steps} halt={halted} v0=0x{:08X} v1=0x{:08X} a0=0x{:08X} ra=0x{:08X}\n  dma_gif={} dma_sif={} gif_qw={} gs_prims={} vram={} sif_rpc={} disc_reads={} sids=[{}]\n  hot=[{}]\n  syscalls=[{}]",
		elf.entry,
		machine.ee.pc,
		machine.ee.gpr_u32(2),
		machine.ee.gpr_u32(3),
		machine.ee.gpr_u32(4),
		machine.ee.gpr_u32(31),
		machine.ee.dmac.gif_transfers,
		machine.ee.dmac.sif_transfers,
		machine.ee.gs.gif_qwords,
		machine.ee.gs.primitives_drawn,
		machine.ee.gs.vram_uploads,
		machine.ee.sif.rpc_binds + machine.ee.sif.rpc_calls,
		machine.ee.sif.disc_reads,
		sids.join(","),
		hot_desc.join(", "),
		sys_list.join(", ")
	);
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
