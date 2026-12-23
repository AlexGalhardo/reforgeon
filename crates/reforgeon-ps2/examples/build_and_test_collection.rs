//! Full end-to-end build & live binary execution harness for a local folder of PS2 disc images.
//!
//! For every valid PS2 disc (`.iso` / `.chd`), this tool:
//! 1. Runs `recompile_iso_native` with `compile_binary: true` to build a real standalone `.exe`.
//! 2. Launches the compiled `.exe` in real window mode with `--smoke-seconds 2.0 --report-json`.
//! 3. Verifies exit code `0`, `ready == true`, `error == null`, non-zero EE steps & GS frames,
//!    and smooth D3D11 GPUI window rendering with zero runtime crashes.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use reforgeon_disc::{DiscImage, DiscLimits};
use reforgeon_ps2::{NativeRecompConfig, recompile_iso_native};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct SmokeReport {
	ready: bool,
	error: Option<String>,
	entry_pc: u32,
	current_pc: u32,
	steps_executed: u64,
	syscalls_handled: u64,
	frames_rendered: u64,
	window_frames: u64,
	gs_prims: u64,
	vram_uploads: u64,
	sif_rpcs: u64,
	measured_fps: f32,
}

fn collect_images(dir: &Path, out: &mut Vec<PathBuf>) {
	let Ok(entries) = fs::read_dir(dir) else {
		return;
	};
	for entry in entries.flatten() {
		let path = entry.path();
		if path.is_dir() {
			collect_images(&path, out);
		} else if let Some(ext) = path.extension().and_then(|e| e.to_str())
			&& matches!(ext.to_ascii_lowercase().as_str(), "iso" | "chd")
		{
			out.push(path);
		}
	}
}

fn slug_from_path(path: &Path) -> String {
	let stem = path
		.file_stem()
		.and_then(|s| s.to_str())
		.unwrap_or("ps2-game");
	let mut out = String::new();
	for c in stem.chars() {
		if c.is_ascii_alphanumeric() {
			out.push(c.to_ascii_lowercase());
		} else if !out.ends_with('-') && !out.is_empty() {
			out.push('-');
		}
	}
	out.trim_matches('-').to_owned()
}

fn title_from_path(path: &Path) -> String {
	let stem = path
		.file_stem()
		.and_then(|s| s.to_str())
		.unwrap_or("PS2 Game");
	let stripped = stem.split('(').next().unwrap_or(stem).trim();
	if stripped.is_empty() {
		stem.to_owned()
	} else {
		stripped.to_owned()
	}
}

fn is_ps2_disc(path: &Path) -> Result<String, String> {
	let disc = DiscImage::open(path, &DiscLimits::default()).map_err(|e| e.to_string())?;
	let id = disc.identify().map_err(|e| e.to_string())?;
	Ok(id.game_id.as_str().to_owned())
}

fn build_and_run_one(
	iso_path: &Path,
	out_root: &Path,
	crates_root: &Path,
	smoke_secs: &str,
) -> Result<(String, u64, SmokeReport, f64, f64), String> {
	let title = title_from_path(iso_path);
	let slug = slug_from_path(iso_path);
	let out_dir = out_root.join(&slug);
	fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir: {e}"))?;

	let build_start = Instant::now();
	let cfg = NativeRecompConfig {
		iso_path: iso_path.to_path_buf(),
		output_dir: out_dir.clone(),
		game_title: title.clone(),
		runtime_crate_dir: crates_root.join("reforgeon-ps2"),
		input_crate_dir: crates_root.join("reforgeon-input"),
		compile_binary: true,
	};
	let report = recompile_iso_native(&cfg, |_| {}).map_err(|e| format!("build: {e}"))?;
	let build_secs = build_start.elapsed().as_secs_f64();

	let exe_path = report
		.executable_path
		.ok_or_else(|| "executable_path missing after compile".to_owned())?;
	let exe_bytes = fs::metadata(&exe_path)
		.map_err(|e| format!("exe metadata: {e}"))?
		.len();

	let smoke_json = out_dir.join("smoke-report.json");
	let _ = fs::remove_file(&smoke_json);

	let run_start = Instant::now();
	let status = Command::new(&exe_path)
		.current_dir(&out_dir)
		.arg("--disc")
		.arg(iso_path)
		.arg("--smoke-seconds")
		.arg(smoke_secs)
		.arg("--report-json")
		.arg(&smoke_json)
		.status()
		.map_err(|e| format!("spawn exe: {e}"))?;
	let run_secs = run_start.elapsed().as_secs_f64();

	let raw = fs::read_to_string(&smoke_json)
		.map_err(|e| format!("smoke report missing (exit {:?}): {e}", status.code()))?;
	let smoke: SmokeReport =
		serde_json::from_str(&raw).map_err(|e| format!("parse smoke report: {e}"))?;
	if !status.success() || !smoke.ready || smoke.error.is_some() {
		return Err(format!(
			"exe failed (exit={:?}, ready={}, err={:?})",
			status.code(),
			smoke.ready,
			smoke.error
		));
	}
	if smoke.steps_executed == 0 || smoke.frames_rendered == 0 || smoke.window_frames == 0 {
		return Err(format!(
			"zero activity (steps={}, gs_frames={}, win_frames={})",
			smoke.steps_executed, smoke.frames_rendered, smoke.window_frames
		));
	}
	Ok((report.game_id, exe_bytes, smoke, build_secs, run_secs))
}

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	if args.is_empty() {
		eprintln!(
			"Usage: cargo run --release -p reforgeon-ps2 --example build_and_test_collection -- <folder> [extra.iso ...]"
		);
		std::process::exit(2);
	}
	let mut files = Vec::new();
	for arg in &args {
		let p = PathBuf::from(arg);
		if p.is_dir() {
			collect_images(&p, &mut files);
		} else if p.is_file() {
			files.push(p);
		}
	}
	files.sort();

	let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
	let crates_root = cwd.join("crates");
	let out_root = cwd.join("out").join("collection");
	let smoke_secs = env::var("REFORGEON_SMOKE_SECS").unwrap_or_else(|_| "2.0".to_owned());

	println!(
		"| # | Game ID | Status | Exe MB | Build | Run | Entry -> PC | Steps | Syscalls | GS / Win Frames | SIF RPC | GS Prims / VRAM | FPS |"
	);
	println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");

	let mut ps2_pass = 0usize;
	let mut ps2_fail = 0usize;
	let mut skipped_non_ps2 = 0usize;

	for (idx, path) in files.iter().enumerate() {
		let label = path
			.file_name()
			.and_then(|s| s.to_str())
			.unwrap_or("unknown");
		if let Err(reason) = is_ps2_disc(path) {
			skipped_non_ps2 += 1;
			println!(
				"| {} | - | SKIP (non-PS2) | - | - | - | {} | - | - | - | - | ({})",
				idx + 1,
				reason.replace('|', "/"),
				label
			);
			continue;
		}
		match build_and_run_one(path, &out_root, &crates_root, &smoke_secs) {
			Ok((gid, exe_bytes, smoke, build_secs, run_secs)) => {
				ps2_pass += 1;
				#[expect(clippy::cast_precision_loss, reason = "display-only MiB")]
				let mb = exe_bytes as f64 / 1_048_576.0;
				// A clean run only proves the executable works; DRAWS also needs GS output.
				let status = if smoke.gs_prims > 0 || smoke.vram_uploads > 0 {
					"DRAWS"
				} else {
					"NO IMAGE"
				};
				println!(
					"| {} | {} | {status} | {:.2} | {:.1}s | {:.1}s | 0x{:08X} -> 0x{:08X} | {} | {} | {} / {} | {} | {} / {} | {:.1} | ({})",
					idx + 1,
					gid,
					mb,
					build_secs,
					run_secs,
					smoke.entry_pc,
					smoke.current_pc,
					smoke.steps_executed,
					smoke.syscalls_handled,
					smoke.frames_rendered,
					smoke.window_frames,
					smoke.sif_rpcs,
					smoke.gs_prims,
					smoke.vram_uploads,
					smoke.measured_fps,
					label
				);
			}
			Err(err) => {
				ps2_fail += 1;
				println!(
					"| {} | ? | FAIL | - | - | - | {} | - | - | - | - | ({})",
					idx + 1,
					err.replace('|', "/"),
					label
				);
			}
		}
	}

	println!(
		"\nSUMMARY: total_files={} ps2_pass={} ps2_fail={} skipped_non_ps2={}",
		files.len(),
		ps2_pass,
		ps2_fail,
		skipped_non_ps2
	);
	if ps2_fail > 0 {
		std::process::exit(1);
	}
}
