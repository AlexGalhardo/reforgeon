//! Metadata-only throughput and progress measurement: runs a disc for a number of guest frames
//! and prints how fast the runtime went and what reached the hardware.
//!
//! Usage: `bench_boot <disc>... ` with `REFORGEON_BENCH_FRAMES` (default 600) and
//! `REFORGEON_BENCH_SECONDS` (default 60) bounding each title.

use std::env;
use std::path::Path;
use std::time::{Duration, Instant};

use reforgeon_ps2::{FrameRun, Ps2Machine, open_disc_and_boot_elf};

fn limit(name: &str, default: u64) -> u64 {
	env::var(name)
		.ok()
		.and_then(|v| v.parse().ok())
		.unwrap_or(default)
}

fn bench(path: &Path, frames: u64, seconds: u64) {
	let label = path
		.file_name()
		.and_then(|s| s.to_str())
		.unwrap_or("unknown");
	let (disc, elf) = match open_disc_and_boot_elf(path) {
		Ok(pair) => pair,
		Err(err) => {
			println!("{label}: ERROR {err}");
			return;
		}
	};
	let mut machine = Ps2Machine::new();
	machine.attach_disc(disc);
	machine.ee.load_elf(&elf);

	let start = Instant::now();
	let deadline = start + Duration::from_secs(seconds);
	let mut presented = 0u64;
	let mut steps = 0u64;
	let mut halted = false;
	while presented < frames && Instant::now() < deadline {
		let (run, executed) = machine.run_frame(deadline, reforgeon_ps2::EeState::step);
		steps += executed;
		match run {
			FrameRun::Presented => {
				presented += 1;
				// As the player does every frame: titles wait for a controller to report.
				machine.sync_pad_buffers();
			}
			FrameRun::OutOfTime => break,
			FrameRun::Halted => {
				halted = true;
				break;
			}
		}
	}
	let elapsed = start.elapsed().as_secs_f64().max(1e-9);
	let executed_instructions = machine.ee.executed_instructions;
	#[expect(clippy::cast_precision_loss, reason = "display-only rates")]
	let (mips, fps) = (
		executed_instructions as f64 / elapsed / 1e6,
		presented as f64 / elapsed,
	);
	let last_rpc = machine.ee.sif.rpc_trace.last().map_or_else(
		|| "none".to_owned(),
		|(sid, number, _, _)| format!("0x{sid:08X}#{number}"),
	);
	let gaps = machine.ee.gaps();
	let gaps = if gaps.is_empty() {
		"none".to_owned()
	} else {
		gaps.to_string()
	};
	println!(
		"{label}\n  frames={presented} secs={elapsed:.1} fps={fps:.1} instr={executed_instructions} mips={mips:.0} steps={steps} halt={halted} idle={} pc=0x{:08X} last_rpc={last_rpc} rpc={} disc_reads={} gif_qw={} prims={} vram={} vu1={}\n  gaps={gaps}",
		machine.ee.kernel.idle,
		machine.ee.pc,
		machine.ee.sif.rpc_binds + machine.ee.sif.rpc_calls,
		machine.ee.sif.disc_reads,
		machine.ee.gs.gif_qwords,
		machine.ee.gs.primitives_drawn,
		machine.ee.gs.vram_uploads,
		machine.ee.vu1.instructions_executed,
	);
}

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	if args.is_empty() {
		eprintln!("Usage: cargo run --release -p reforgeon-ps2 --example bench_boot -- <disc>...");
		std::process::exit(2);
	}
	let frames = limit("REFORGEON_BENCH_FRAMES", 600);
	let seconds = limit("REFORGEON_BENCH_SECONDS", 60);
	for arg in &args {
		bench(Path::new(arg), frames, seconds);
	}
}
