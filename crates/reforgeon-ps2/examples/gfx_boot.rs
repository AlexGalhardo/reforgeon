//! Metadata-only picture measurement: runs a disc and prints what reached the graphics pipeline and
//! aggregate statistics of the scanned-out frame. No pixel data is written anywhere.
//!
//! Usage: `gfx_boot <disc>...` with `REFORGEON_BENCH_FRAMES` (default 36000) and
//! `REFORGEON_BENCH_SECONDS` (default 30) bounding each title.

use std::collections::BTreeSet;
use std::env;
use std::path::Path;
use std::time::{Duration, Instant};

use reforgeon_ps2::{FrameRun, Ps2Machine, open_disc_and_boot_elf};

/// The frame is sampled this often, in guest frames, and the richest sample is reported.
const SAMPLE_EVERY: u64 = 60;

fn limit(name: &str, default: u64) -> u64 {
	env::var(name)
		.ok()
		.and_then(|v| v.parse().ok())
		.unwrap_or(default)
}

/// `(non-black pixels, distinct colours, bounding box of the non-black pixels)`.
type Picture = (usize, usize, Option<(usize, usize, usize, usize)>);

fn picture(pixels: &[u32], width: usize) -> Picture {
	let mut lit = 0;
	let mut colours = BTreeSet::new();
	let mut bbox: Option<(usize, usize, usize, usize)> = None;
	for (index, pixel) in pixels.iter().enumerate() {
		let colour = pixel & 0x00FF_FFFF;
		colours.insert(colour);
		if colour == 0 {
			continue;
		}
		lit += 1;
		let (x, y) = (index % width, index / width);
		bbox = Some(bbox.map_or((x, y, x, y), |(x0, y0, x1, y1)| {
			(x0.min(x), y0.min(y), x1.max(x), y1.max(y))
		}));
	}
	(lit, colours.len(), bbox)
}

fn measure(path: &Path, frames: u64, seconds: u64) {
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

	let deadline = Instant::now() + Duration::from_secs(seconds);
	let mut presented = 0u64;
	let mut best: Picture = (0, 0, None);
	while presented < frames && Instant::now() < deadline {
		let (run, _) = machine.run_frame(deadline, reforgeon_ps2::EeState::step);
		if run != FrameRun::Presented {
			break;
		}
		presented += 1;
		if presented.is_multiple_of(SAMPLE_EVERY) || presented == frames {
			machine.ee.gs.scanout_vram();
			let sample = picture(&machine.ee.gs.framebuffer, machine.ee.gs.width as usize);
			if (sample.0, sample.1) > (best.0, best.1) {
				best = sample;
			}
		}
	}
	machine.ee.gs.scanout_vram();
	let last = picture(&machine.ee.gs.framebuffer, machine.ee.gs.width as usize);
	let total = machine.ee.gs.framebuffer.len();
	println!(
		"{label}\n  frames={presented} dma_gif={} dma_vif1={} vu1_kick={} gif_qw={} prims={} vram={}\n  lit_best={}/{total} colours_best={} bbox_best={:?}\n  lit_last={}/{total} colours_last={} bbox_last={:?}",
		machine.ee.dmac.gif_transfers,
		machine.ee.dmac.vif1_transfers,
		machine.ee.vu1.xgkick_count,
		machine.ee.gs.gif_qwords,
		machine.ee.gs.primitives_drawn,
		machine.ee.gs.vram_uploads,
		best.0,
		best.1,
		best.2,
		last.0,
		last.1,
		last.2,
	);
}

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	if args.is_empty() {
		eprintln!("Usage: cargo run --release -p reforgeon-ps2 --example gfx_boot -- <disc>...");
		std::process::exit(2);
	}
	let frames = limit("REFORGEON_BENCH_FRAMES", 36_000);
	let seconds = limit("REFORGEON_BENCH_SECONDS", 30);
	for arg in &args {
		measure(Path::new(arg), frames, seconds);
	}
}
