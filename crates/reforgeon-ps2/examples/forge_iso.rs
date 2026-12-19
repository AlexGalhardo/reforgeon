//! CLI runner exercising the 100% Native Rust PS2 Static Recompiler (`reforgeon-ps2`).

use std::path::PathBuf;
use std::process::ExitCode;

use reforgeon_ps2::{NativeRecompConfig, recompile_iso_native};

fn main() -> ExitCode {
	let mut args = std::env::args().skip(1);
	let Some(iso) = args.next() else {
		eprintln!("usage: forge_iso <disc.iso> <output_dir> [--compile]");
		return ExitCode::from(2);
	};
	let Some(out) = args.next() else {
		eprintln!("usage: forge_iso <disc.iso> <output_dir> [--compile]");
		return ExitCode::from(2);
	};
	let compile_binary = args.any(|a| a == "--compile");
	let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
	let crates_dir = manifest_dir
		.parent()
		.map_or_else(|| PathBuf::from("crates"), PathBuf::from);
	let iso_path = PathBuf::from(&iso);
	let title = iso_path
		.file_stem()
		.and_then(|s| s.to_str())
		.unwrap_or("PS2Game")
		.to_owned();

	let cfg = NativeRecompConfig {
		iso_path,
		output_dir: PathBuf::from(out),
		game_title: title,
		runtime_crate_dir: crates_dir.join("reforgeon-ps2"),
		input_crate_dir: crates_dir.join("reforgeon-input"),
		compile_binary,
	};

	match recompile_iso_native(&cfg, |ev| println!("{}", ev.message)) {
		Ok(report) => {
			println!("=== NATIVE RUST PS2 RECOMPILATION REPORT ===");
			println!("Game ID:         {}", report.game_id);
			println!("Boot ELF:        {}", report.boot_file);
			println!("Entry Point:     0x{:08X}", report.entry_point);
			#[allow(clippy::cast_precision_loss, reason = "display percentage")]
			let pct = (report.decoded_instructions as f64
				/ report.total_instructions.max(1) as f64)
				* 100.0;
			println!(
				"R5900 Decoded:   {} / {} instructions ({pct:.2}%)",
				report.decoded_instructions, report.total_instructions
			);
			println!("Functions Found: {}", report.discovered_functions);
			println!("Rust Units:      {}", report.emitted_rust_units);
			println!(
				"Generated Crate: {}",
				report.generated_project_dir.display()
			);
			if let Some(exe) = report.executable_path {
				println!("Native Binary:   {}", exe.display());
			}
			ExitCode::SUCCESS
		}
		Err(err) => {
			eprintln!("recompilation failed: {err}");
			ExitCode::FAILURE
		}
	}
}
