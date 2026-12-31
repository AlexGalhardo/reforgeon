//! Metadata-only boot tracer for clean-room `reforgeon-ps2` development.
//!
//! Runs a PS2 disc image through `Ps2Machine` for N instructions (default: `1_000_000`) and prints
//! aggregate hardware telemetry (entry PC, final PC, syscall ID histogram, hot-loop state, and
//! DMAC/GIF/GS/SIF counters) so hardware bottlenecks can be resolved systematically.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::env;
use std::path::Path;

use reforgeon_disc::{DiscImage, DiscLimits};
use reforgeon_ps2::iop::irx::IrxImage;
use reforgeon_ps2::{Instr, Ps2Machine, StepOutcome, decode, open_disc_and_boot_elf};

const DECI2_CALL: u32 = 0x7C;
const DECI2_KPUTS: u32 = 0x10;
/// Longest guest string printed: enough to name an error, too short to carry game content.
const SHORT_STRING: u32 = 96;
const MAX_MESSAGES: usize = 24;

/// Printable text at `addr`, cut at its terminator or at [`SHORT_STRING`] bytes.
fn short_string(machine: &Ps2Machine, addr: u32) -> String {
	(0..SHORT_STRING)
		.map(|i| machine.ee.read_u8(addr.wrapping_add(i)))
		.take_while(|&b| b != 0)
		.map(|b| {
			if b.is_ascii_graphic() || b == b' ' {
				char::from(b)
			} else {
				'.'
			}
		})
		.collect()
}

/// Name and imported ordinals of every module the program asked the IOP to load.
fn report_modules(iso_path: &Path, machine: &Ps2Machine) {
	let Ok(disc) = DiscImage::open(iso_path, &DiscLimits::default()) else {
		return;
	};
	for path in &machine.ee.sif.module_loads {
		let bytes = if let Some(address) = path.strip_prefix('@') {
			let at = u32::from_str_radix(address, 16).unwrap_or(0) as usize;
			machine
				.ee
				.sif
				.iop_ram
				.get(at & 0x001F_FFFF..)
				.map(<[u8]>::to_vec)
		} else {
			let file = path.split_once(':').map_or(path.as_str(), |p| p.1);
			let file = file.split(';').next().unwrap_or(file).replace('\\', "/");
			disc.read_file(file.trim_start_matches('/'), 4 * 1024 * 1024)
				.ok()
		};
		match bytes.as_deref().map(IrxImage::parse) {
			Some(Ok(module)) => {
				let imports: Vec<String> = module
					.imports()
					.iter()
					.map(|t| {
						let ordinals: Vec<String> =
							t.stubs.iter().map(|s| s.1.to_string()).collect();
						format!("{}:{}", t.library, ordinals.join("."))
					})
					.collect();
				println!(
					"  module {path} name={} size={} imports={}",
					module.name,
					module.size(),
					imports.join(" ")
				);
			}
			Some(Err(err)) => println!("  module {path} {err}"),
			None => println!("  module {path} not on the disc"),
		}
	}
}

/// The emulated IOP: what runs on it and what it still lacks.
fn report_iop(machine: &Ps2Machine) {
	let iop = &machine.ee.sif.iop;
	let modules = iop.module_names();
	if modules.is_empty() && iop.messages().is_empty() {
		return;
	}
	println!("  iop modules={modules:?}");
	println!("  iop threads={:?}", iop.thread_states());
	for (library, ordinal, module, count) in iop.unimplemented() {
		println!("  iop missing {library}:{ordinal} from {module} ({count}x)");
	}
	for (text, count) in iop.messages() {
		println!("  iop tty({count}x) {text:?}");
	}
	let registers = iop.unknown_registers();
	if !registers.is_empty() {
		println!("  iop unknown registers={registers:08X?}");
	}
	println!(
		"  iop voices_active={} samples={}",
		iop.spu2().voices_active,
		iop.spu2().samples_mixed
	);
}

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
	if env::var_os("REFORGEON_TRACE_IOP").is_some() {
		machine.ee.sif.iop.enable_call_trace();
	}
	if env::var_os("REFORGEON_TRACE_HW").is_some() {
		machine.ee.ipu.trace_events = true;
	}
	machine.attach_disc(disc);
	machine.ee.load_elf(&elf);

	let mut hot_pcs: BTreeMap<u32, u64> = BTreeMap::new();
	let mut syscalls: BTreeMap<u32, (u64, u32, u32)> = BTreeMap::new();
	// Distinct debug messages of the program's libraries with their counts, in first-seen order.
	let mut messages: Vec<(String, u64)> = Vec::new();
	let mut unimpl_ops: BTreeMap<String, u64> = BTreeMap::new();
	let mut steps = 0u64;
	let mut halted = false;
	let mut bad_pc_info: Option<String> = None;
	let mut last_pc = machine.ee.pc;
	let mut last_syscall = 0u32;
	// Last guest calls as `(site, target, a0, a1, a2)`, with consecutive repeats folded.
	let mut calls: VecDeque<(u32, u32, u32, u32, u32)> = VecDeque::new();
	let mut loads: BTreeMap<(u32, u32), u64> = BTreeMap::new();
	let mut commands: BTreeSet<(u32, u32, u32)> = BTreeSet::new();
	// Last syscalls as `(number, a0, a1, ra)`.
	let mut recent_syscalls: VecDeque<(u32, u32, u32, u32)> = VecDeque::new();
	// Read once: the environment is too slow to consult on every instruction.
	let watched = env::var("REFORGEON_TRACE_TARGET")
		.ok()
		.and_then(|a| u32::from_str_radix(&a, 16).ok());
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
				// `Deci2Call(Kputs, &text_pointer)`: what the libraries print when they give up.
				if v1 == DECI2_CALL && a0 == DECI2_KPUTS {
					let text = short_string(&machine, machine.ee.read_u32(a1));
					if let Some(message) = messages.iter_mut().find(|m| m.0 == text) {
						message.1 += 1;
					} else if messages.len() < MAX_MESSAGES {
						messages.push((text, 1));
					}
				}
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
		let load = match decoded {
			Instr::Lw { rs, offset, .. }
			| Instr::Lbu { rs, offset, .. }
			| Instr::Lb { rs, offset, .. }
			| Instr::Lhu { rs, offset, .. }
			| Instr::Lh { rs, offset, .. }
			| Instr::Ld { rs, offset, .. } => Some(
				machine
					.ee
					.gpr_u32(rs)
					.wrapping_add_signed(i32::from(offset)),
			),
			_ => None,
		};
		// Addresses polled at the very end of the run, skipping the current stack frame.
		if let Some(addr) = load
			&& i + 200_000 >= budget
			&& addr.wrapping_sub(machine.ee.gpr_u32(29)) > 0x400
		{
			*loads.entry((pc, addr)).or_insert(0) += 1;
		}
		let target = match decoded {
			Instr::Jal { target } => Some((pc & 0xF000_0000) | (target << 2)),
			Instr::Jalr { rs, .. } => Some(machine.ee.gpr_u32(rs)),
			_ => None,
		};
		// `sceSifAddCmdHandler(cid, handler, data)`-shaped calls.
		if let Some(target) = target
			&& (watched == Some(target)
				|| watched.is_none()
					&& (0x8000_0000..0x8000_0100).contains(&machine.ee.gpr_u32(4))
					&& (0x0001_0000..0x0200_0000).contains(&machine.ee.gpr_u32(5)))
		{
			commands.insert((machine.ee.gpr_u32(4), target, machine.ee.gpr_u32(5)));
		}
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
	for (text, count) in &messages {
		println!("  tty({count}x) {text:?}");
	}
	// Release tags the linked Sony libraries embed, e.g. `PsIIlibkernl3000`.
	let libraries: BTreeSet<String> = (0x0010_0000u32..0x0200_0000)
		.step_by(4)
		.filter(|a| machine.ee.read_u32(*a) == u32::from_le_bytes(*b"PsII"))
		.map(|a| {
			// Tags sit back to back, padded with NULs or dots.
			let text = short_string(&machine, a.wrapping_add(4));
			let tag = text.split("PsII").next().unwrap_or_default();
			tag.chars().take(12).collect::<String>().replace('.', "")
		})
		.filter(|tag| tag.starts_with("lib"))
		.collect();
	if !libraries.is_empty() {
		println!("  libs={libraries:?}");
	}
	if !machine.ee.sif.open_trace.is_empty() {
		println!("  opens={:?}", machine.ee.sif.open_trace);
	}
	if !machine.ee.sif.module_loads.is_empty() {
		report_modules(iso_path, &machine);
	}
	report_iop(&machine);
	// Locate a function pointer in RAM and dump the `{handler, data}` table around it.
	if let Some(needle) = env::var("REFORGEON_TRACE_FINDWORD")
		.ok()
		.and_then(|a| u32::from_str_radix(&a, 16).ok())
	{
		for base in (0x0010_0000u32..0x0200_0000)
			.step_by(4)
			.filter(|a| machine.ee.read_u32(*a) == needle)
			.take(4)
		{
			let around: Vec<String> = (0..48u32)
				.filter_map(|i| {
					let at = base.wrapping_sub(64).wrapping_add(i * 4);
					let word = machine.ee.read_u32(at);
					(word != 0)
						.then(|| format!("{:+}:0x{word:08X}", i64::from(at) - i64::from(base)))
				})
				.collect();
			println!("    found at 0x{base:08X}: {}", around.join(" "));
		}
	}
	// Short strings only, e.g. library version tags.
	if let Ok(list) = env::var("REFORGEON_TRACE_PEEK") {
		for addr in list
			.split(',')
			.filter_map(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok())
		{
			println!(
				"    str [0x{addr:08X}] = {:?}",
				short_string(&machine, addr)
			);
		}
	}
	if env::var_os("REFORGEON_TRACE_HW").is_some() {
		println!(
			"  hw d_ctrl=0x{:08X} d_stat=0x{:08X} d_pcr=0x{:08X} vif1_stat=0x{:08X} vif1_code=0x{:08X} vif1_mark=0x{:04X} vif1_ops=(dir={},unp={},mscal={}) gif_stat=0x{:08X} gs_csr=0x{:08X} gs_imr=0x{:04X}",
			machine.ee.dmac.d_ctrl,
			machine.ee.dmac.d_stat,
			machine.ee.dmac.d_pcr,
			machine.ee.read_u32(0x1000_3C00),
			machine.ee.vif1.code,
			machine.ee.vif1.mark,
			machine.ee.vif1.direct_qwords,
			machine.ee.vif1.unpack_ops,
			machine.ee.vif1.mscal_ops,
			machine.ee.read_u32(0x1000_3020),
			machine.ee.read_u32(0x1200_1000),
			machine.ee.kernel.gs_imr,
		);
		if machine.ee.ipu.commands_run > 0 {
			println!(
				"  ipu cmds={} ops={:?} ecd={} scd={} ctrl=0x{:08X} bp=0x{:08X} cmd=0x{:08X} top=0x{:08X}",
				machine.ee.ipu.commands_run,
				machine.ee.ipu.op_counts,
				machine.ee.ipu.ecd_count,
				machine.ee.ipu.scd_count,
				machine.ee.ipu.read_reg_u32(0x10),
				machine.ee.ipu.read_reg_u32(0x20),
				machine.ee.ipu.read_reg_u32(0x00),
				machine.ee.ipu.read_reg_u32(0x30),
			);
			for entry in &machine.ee.ipu.trace_log {
				println!("    ipu {entry}");
			}
		}
		let iop_cmds = machine.ee.sif.iop.command_ids();
		if !iop_cmds.is_empty() {
			println!("  iop cmds={iop_cmds:08X?}");
		}
		for call in machine.ee.sif.iop.recent_calls() {
			println!("    iop {call}");
		}
		for ch in [0usize, 1, 2, 3, 4, 5, 6, 8, 9] {
			let c = machine.ee.dmac.channels[ch];
			if c.chcr != 0 || c.qwc != 0 || c.tadr != 0 || c.madr != 0 {
				println!(
					"  dma ch{ch}: chcr=0x{:08X} madr=0x{:08X} qwc=0x{:04X} tadr=0x{:08X}",
					c.chcr, c.madr, c.qwc, c.tadr
				);
			}
		}
		let intc_h: Vec<String> = machine
			.ee
			.kernel
			.intc_handlers
			.iter()
			.map(|h| format!("c{}=0x{:08X}", h.cause, h.func))
			.collect();
		let dmac_h: Vec<String> = machine
			.ee
			.kernel
			.dmac_handlers
			.iter()
			.map(|h| format!("ch{}=0x{:08X}", h.channel, h.func))
			.collect();
		println!(
			"  handlers intc=[{}] dmac=[{}]",
			intc_h.join(", "),
			dmac_h.join(", ")
		);
	}
	if env::var_os("REFORGEON_TRACE_CALLS").is_some() {
		let mut polled: Vec<((u32, u32), u64)> = loads.into_iter().collect();
		polled.sort_by_key(|p| std::cmp::Reverse(p.1));
		for ((site, addr), count) in polled.into_iter().take(10) {
			println!(
				"    load 0x{site:08X} <- [0x{addr:08X}] = 0x{:08X} ({count}x)",
				machine.ee.read_u32(addr & !3)
			);
		}
		for (site, target, a0, a1, a2) in calls {
			println!("    call 0x{site:08X} -> 0x{target:08X} (0x{a0:X}, 0x{a1:X}, 0x{a2:X})");
		}
		for (cid, target, handler) in commands {
			println!("    cmd 0x{cid:08X} handler=0x{handler:08X} via 0x{target:08X}");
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
