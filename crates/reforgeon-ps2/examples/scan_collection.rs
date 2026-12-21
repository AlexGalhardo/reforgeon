//! Batch test harness: validates `reforgeon-disc` + `reforgeon-ps2` across a local folder of PS2
//! disc images (read-only) and prints aggregate metadata-only diagnostics (decode coverage,
//! discovered R5900 functions, and clean error handling on non-PS2 discs).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use reforgeon_disc::{DiscImage, DiscLimits};
use reforgeon_ps2::{ElfImage, Instr, decode, discover_functions};

fn collect_images(dir: &Path, out: &mut Vec<PathBuf>) {
	let Ok(entries) = fs::read_dir(dir) else {
		return;
	};
	for entry in entries.flatten() {
		let path = entry.path();
		if path.is_dir() {
			collect_images(&path, out);
		} else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
			let low = ext.to_ascii_lowercase();
			if matches!(low.as_str(), "iso" | "chd") {
				out.push(path);
			}
		}
	}
}

struct ScanMetrics {
	game_id: String,
	region: String,
	decoded: usize,
	total: usize,
	functions: usize,
}

fn scan_disc(path: &Path) -> Result<ScanMetrics, String> {
	let disc = DiscImage::open(path, &DiscLimits::default()).map_err(|e| format!("open: {e}"))?;
	let id = disc.identify().map_err(|e| format!("identify: {e}"))?;
	let elf_bytes = disc
		.read_file(&id.boot_executable.name, 64 * 1024 * 1024)
		.map_err(|e| format!("read boot ELF: {e}"))?;
	let elf = ElfImage::parse(&elf_bytes).map_err(|e| format!("elf: {e}"))?;
	let mut total = 0usize;
	let mut decoded = 0usize;
	for (_pc, word) in elf.executable_words() {
		total += 1;
		if !matches!(decode(word), Instr::Unknown { .. }) {
			decoded += 1;
		}
	}
	let functions = discover_functions(&elf).len();
	Ok(ScanMetrics {
		game_id: id.game_id.as_str().to_owned(),
		region: format!("{:?}", id.region),
		decoded,
		total,
		functions,
	})
}

fn decode_pct(decoded: usize, total: usize) -> f64 {
	#[expect(
		clippy::cast_precision_loss,
		reason = "display-only decode coverage percentage"
	)]
	if total > 0 {
		(decoded as f64 / total as f64) * 100.0
	} else {
		0.0
	}
}

fn main() {
	let Some(root) = env::args().nth(1) else {
		eprintln!("Usage: cargo run -p reforgeon-ps2 --example scan_collection -- <folder>");
		std::process::exit(2);
	};
	let mut files = Vec::new();
	collect_images(Path::new(&root), &mut files);
	files.sort();

	let mut ok_count = 0usize;
	let mut rejected_count = 0usize;
	let mut total_instr = 0usize;
	let mut total_decoded = 0usize;
	let mut total_funcs = 0usize;

	println!("| # | Format | Status | Game ID | Region | R5900 Decoded | Functions | Time |");
	println!("| --- | --- | --- | --- | --- | --- | --- | --- |");

	for (idx, path) in files.iter().enumerate() {
		let start = Instant::now();
		let ext = path
			.extension()
			.and_then(|e| e.to_str())
			.unwrap_or("?")
			.to_ascii_uppercase();
		let label = path
			.file_name()
			.and_then(|s| s.to_str())
			.unwrap_or("unknown");

		let res = scan_disc(path);
		let ms = start.elapsed().as_millis();
		match res {
			Ok(m) => {
				ok_count += 1;
				total_instr += m.total;
				total_decoded += m.decoded;
				total_funcs += m.functions;
				let pct = decode_pct(m.decoded, m.total);
				println!(
					"| {} | {} | OK | {} | {} | {}/{} ({:.2}%) | {} | {} ms | ({})",
					idx + 1,
					ext,
					m.game_id,
					m.region,
					m.decoded,
					m.total,
					pct,
					m.functions,
					ms,
					label
				);
			}
			Err(err) => {
				rejected_count += 1;
				println!(
					"| {} | {} | ERR | - | - | {} | - | {} ms | ({})",
					idx + 1,
					ext,
					err.replace('|', "/"),
					ms,
					label
				);
			}
		}
	}

	let overall_pct = decode_pct(total_decoded, total_instr);
	println!(
		"\nSUMMARY: scanned={} ps2_ok={} rejected={} total_functions={} r5900_decoded={}/{} ({:.2}%)",
		files.len(),
		ok_count,
		rejected_count,
		total_funcs,
		total_decoded,
		total_instr,
		overall_pct
	);
}
