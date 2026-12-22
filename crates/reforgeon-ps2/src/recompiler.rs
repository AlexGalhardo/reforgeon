//! Clean-room 100% Native Rust PlayStation 2 Static Recompiler pipeline.
//!
//! Reads a PlayStation 2 ISO via `reforgeon-disc`, parses the MIPS ELF executable, decodes every
//! R5900 instruction, discovers function boundaries & jump targets, lifts functions into native
//! Rust translation units + dispatch table, and emits & compiles a standalone Windows 11 native
//! executable directly into the user's chosen output folder — with ZERO third-party C++ engine
//! code or external shell scripts.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use reforgeon_disc::{DiscImage, DiscLimits};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::elf::{ElfError, ElfImage};
use crate::r5900::{Instr, decode};

/// Errors produced by the native Rust PS2 static recompiler.
#[derive(Debug, Error)]
pub enum RecompError {
	#[error("disc error: {0}")]
	Disc(String),
	#[error("ELF parse error: {0}")]
	Elf(#[from] ElfError),
	#[error("I/O error ({context}): {source}")]
	Io {
		context: &'static str,
		#[source]
		source: std::io::Error,
	},
	#[error("native Rust compilation failed: {0}")]
	CompileFailed(String),
}

/// Configuration for one native Rust recompilation run.
#[derive(Debug, Clone)]
pub struct NativeRecompConfig {
	pub iso_path: PathBuf,
	pub output_dir: PathBuf,
	pub game_title: String,
	/// Path to the `crates/reforgeon-ps2` crate so the generated native Rust binary links directly.
	pub runtime_crate_dir: PathBuf,
	/// Path to the `crates/reforgeon-input` crate (PS4 DualShock 4, PS5 DualSense, Xbox).
	pub input_crate_dir: PathBuf,
	/// Compile the generated standalone native `.exe` via `cargo build --release`.
	pub compile_binary: bool,
}

/// Progress notification emitted for each of the 6 native recompilation stages.
#[derive(Debug, Clone)]
pub struct RecompStageEvent {
	pub stage_index: usize,
	pub message: String,
}

/// Summary report produced by a native Rust PS2 recompilation run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeRecompReport {
	pub game_id: String,
	pub boot_file: String,
	pub entry_point: u32,
	pub total_instructions: usize,
	pub decoded_instructions: usize,
	pub discovered_functions: usize,
	pub emitted_rust_units: usize,
	pub generated_project_dir: PathBuf,
	pub executable_path: Option<PathBuf>,
}

/// Opens a read-only `PlayStation` 2 disc image and parses its main MIPS boot ELF.
///
/// # Errors
/// Returns [`RecompError`] when the disc image cannot be opened or the boot ELF fails to parse.
pub fn open_disc_and_boot_elf(iso_path: &Path) -> Result<(DiscImage, ElfImage), RecompError> {
	let disc = DiscImage::open(iso_path, &DiscLimits::default())
		.map_err(|e| RecompError::Disc(e.to_string()))?;
	let identity = disc
		.identify()
		.map_err(|e| RecompError::Disc(format!("identify: {e}")))?;
	let boot_file = identity.boot_executable.name;
	let elf_bytes = disc
		.read_file(&boot_file, 64 * 1024 * 1024)
		.map_err(|e| RecompError::Disc(format!("extracting {boot_file}: {e}")))?;
	let elf = ElfImage::parse(&elf_bytes)?;
	Ok((disc, elf))
}

/// Loads and parses the main MIPS ELF directly from a `PlayStation` 2 ISO image (read-only).
///
/// # Errors
/// Returns [`RecompError`] when the disc image cannot be opened or the boot ELF fails to parse.
pub fn load_boot_elf_from_iso(iso_path: &Path) -> Result<ElfImage, RecompError> {
	open_disc_and_boot_elf(iso_path).map(|(_, elf)| elf)
}

/// Discovers function entry points in a parsed PS2 MIPS ELF image using:
/// 1. ELF entry point (`elf.entry`)
/// 2. All `JAL` call targets landing in executable segments
/// 3. Standard MIPS stack-frame prologues (`ADDIU $sp, $sp, -N`)
#[must_use]
pub fn discover_functions(elf: &ElfImage) -> Vec<u32> {
	let mut funcs = BTreeSet::new();
	funcs.insert(elf.entry);

	let exec_ranges: Vec<(u32, u32)> = elf
		.segments
		.iter()
		.filter(|s| s.is_executable())
		.map(|s| (s.vaddr, s.vaddr.saturating_add(s.filesz)))
		.collect();

	let in_exec = |addr: u32| -> bool {
		exec_ranges
			.iter()
			.any(|&(lo, hi)| addr >= lo && addr < hi && addr.trailing_zeros() >= 2)
	};

	for (pc, word) in elf.executable_words() {
		match decode(word) {
			Instr::Jal { target } => {
				let dest = (pc.wrapping_add(4) & 0xF000_0000) | (target << 2);
				if in_exec(dest) {
					funcs.insert(dest);
				}
			}
			Instr::Addiu {
				rt: 29,
				rs: 29,
				imm,
			} if imm < 0 => {
				// Standard MIPS stack allocation prologue: addiu $sp, $sp, -frame_size
				funcs.insert(pc);
			}
			_ => {}
		}
	}

	funcs.into_iter().collect()
}

/// Runs the full 6-stage 100% Native Rust PS2 Static Recompilation pipeline.
///
/// # Errors
/// Returns [`RecompError`] if the ISO is invalid, ELF parsing fails, code emission fails, or
/// `cargo build` fails when `compile_binary` is true.
#[allow(clippy::too_many_lines)]
pub fn recompile_iso_native<F>(
	cfg: &NativeRecompConfig,
	mut on_stage: F,
) -> Result<NativeRecompReport, RecompError>
where
	F: FnMut(RecompStageEvent),
{
	// Stage 1: Mount ISO 9660 via `reforgeon-disc`, parse SYSTEM.CNF, extract boot ELF.
	on_stage(RecompStageEvent {
		stage_index: 0,
		message: format!(
			"[1/6] Mounting ISO 9660 read-only via reforgeon-disc: {}",
			cfg.iso_path.display()
		),
	});
	let disc = DiscImage::open(&cfg.iso_path, &DiscLimits::default())
		.map_err(|e| RecompError::Disc(e.to_string()))?;
	let identity = disc
		.identify()
		.map_err(|e| RecompError::Disc(format!("identify: {e}")))?;
	let boot_file = identity.boot_executable.name.clone();
	let game_id = identity.game_id.as_str().to_owned();
	let elf_bytes = disc
		.read_file(&boot_file, 64 * 1024 * 1024)
		.map_err(|e| RecompError::Disc(format!("extracting {boot_file}: {e}")))?;

	// Stage 2: Parse MIPS ELF32 & decode every R5900 instruction.
	on_stage(RecompStageEvent {
		stage_index: 1,
		message: format!(
			"[2/6] Parsing MIPS ELF {boot_file} ({} bytes) and decoding R5900 instructions...",
			elf_bytes.len()
		),
	});
	let elf = ElfImage::parse(&elf_bytes)?;
	let mut total_instructions = 0usize;
	let mut decoded_instructions = 0usize;
	for (_pc, word) in elf.executable_words() {
		total_instructions += 1;
		if !matches!(decode(word), Instr::Unknown { .. }) {
			decoded_instructions += 1;
		}
	}
	let functions = discover_functions(&elf);

	// Stage 3: Lift discovered R5900 functions into native Rust translation units.
	on_stage(RecompStageEvent {
		stage_index: 2,
		message: format!(
			"[3/6] Discovered {} R5900 functions ({decoded_instructions}/{total_instructions} instructions decoded); lifting to Rust units...",
			functions.len()
		),
	});

	let project_dir = cfg.output_dir.join("native-rust-src");
	let src_dir = project_dir.join("src");
	let units_dir = src_dir.join("units");
	if units_dir.is_dir() {
		let _ = fs::remove_dir_all(&units_dir);
	}
	fs::create_dir_all(&units_dir).map_err(|source| RecompError::Io {
		context: "creating generated Rust source directories",
		source,
	})?;

	let chunk_size = 256usize;
	let unit_count = functions.chunks(chunk_size).len();
	let mut mod_rs =
		String::from("// Auto-generated by REFORGEON Native Rust PS2 Static Recompiler.\n\n");

	for (unit_idx, chunk) in functions.chunks(chunk_size).enumerate() {
		let unit_name = format!("unit_{unit_idx:03}");
		let _ = writeln!(mod_rs, "pub mod {unit_name};");
		let mut unit_src = String::with_capacity(8192);
		unit_src.push_str("use reforgeon_ps2::{EeState, StepOutcome};\n\n");
		for &fn_pc in chunk {
			emit_lifted_function(&mut unit_src, &elf, fn_pc);
		}
		fs::write(units_dir.join(format!("{unit_name}.rs")), unit_src).map_err(|source| {
			RecompError::Io {
				context: "writing lifted Rust unit",
				source,
			}
		})?;
	}

	// Emit dispatch table mapping guest PC -> statically lifted Rust function pointer.
	let _ = writeln!(
		mod_rs,
		"\npub fn lookup(pc: u32) -> Option<fn(&mut reforgeon_ps2::EeState) -> reforgeon_ps2::StepOutcome> {{"
	);
	let _ = writeln!(mod_rs, "\tmatch pc {{");
	for (unit_idx, chunk) in functions.chunks(chunk_size).enumerate() {
		let unit_name = format!("unit_{unit_idx:03}");
		for &fn_pc in chunk {
			let _ = writeln!(
				mod_rs,
				"\t\t0x{fn_pc:08X} => Some({unit_name}::fn_{fn_pc:08X}),"
			);
		}
	}
	let _ = writeln!(mod_rs, "\t\t_ => None,");
	let _ = writeln!(mod_rs, "\t}}");
	let _ = writeln!(mod_rs, "}}");

	fs::write(units_dir.join("mod.rs"), mod_rs).map_err(|source| RecompError::Io {
		context: "writing dispatch module",
		source,
	})?;

	// Stage 4: Emit standalone native Windows 11 Rust crate (Cargo.toml + build.rs + GUI main.rs).
	on_stage(RecompStageEvent {
		stage_index: 3,
		message: format!(
			"[4/6] Emitted {unit_count} Rust translation units; generating standalone native Windows 11 game window..."
		),
	});
	emit_standalone_crate(
		&project_dir,
		&cfg.game_title,
		&cfg.iso_path,
		&cfg.runtime_crate_dir,
		&cfg.input_crate_dir,
	)?;

	// Stage 5: Compile native Windows 11 binary using local Rust `cargo`.
	let mut exe_out = None;
	if cfg.compile_binary {
		on_stage(RecompStageEvent {
			stage_index: 4,
			message: "[5/6] Compiling standalone native Windows 11 Rust binary (cargo build --release)...".to_owned(),
		});
		let has_lock = project_dir.join("Cargo.lock").is_file();
		let shared_target_dir = cfg
			.runtime_crate_dir
			.parent()
			.and_then(Path::parent)
			.map_or_else(
				|| project_dir.join("target"),
				|root| root.join("target").join("native-game-cache"),
			);
		let mut cmd = Command::new("cargo");
		cmd.args(["build", "--release"]);
		if has_lock {
			cmd.arg("--offline");
		}
		cmd.env("CARGO_TARGET_DIR", &shared_target_dir);
		cmd.current_dir(&project_dir);
		#[cfg(windows)]
		{
			use std::os::windows::process::CommandExt;
			const CREATE_NO_WINDOW: u32 = 0x0800_0000;
			cmd.creation_flags(CREATE_NO_WINDOW);
		}
		let status = cmd.output().map_err(|source| RecompError::Io {
			context: "running cargo build --release on generated project",
			source,
		})?;
		if !status.status.success() {
			let err = String::from_utf8_lossy(&status.stderr);
			return Err(RecompError::CompileFailed(
				err.lines()
					.rev()
					.take(16)
					.collect::<Vec<_>>()
					.into_iter()
					.rev()
					.collect::<Vec<_>>()
					.join("\n"),
			));
		}

		// Stage 6: Copy compiled native executable into user's chosen output folder.
		on_stage(RecompStageEvent {
			stage_index: 5,
			message: "[6/6] Packaging native Windows 11 executable and build report into output folder...".to_owned(),
		});
		let bin_name = format!("{}.exe", sanitize_bin_name(&cfg.game_title));
		let built_exe = shared_target_dir
			.join("release")
			.join("reforgeon-native-game.exe");
		let dst_exe = cfg.output_dir.join(&bin_name);
		if built_exe.is_file() {
			fs::copy(&built_exe, &dst_exe).map_err(|source| RecompError::Io {
				context: "copying compiled native executable to output folder",
				source,
			})?;
			exe_out = Some(dst_exe);
		}
	} else {
		on_stage(RecompStageEvent {
			stage_index: 5,
			message: "[6/6] Native Rust source project and report generated.".to_owned(),
		});
	}

	let report = NativeRecompReport {
		game_id,
		boot_file,
		entry_point: elf.entry,
		total_instructions,
		decoded_instructions,
		discovered_functions: functions.len(),
		emitted_rust_units: unit_count,
		generated_project_dir: project_dir,
		executable_path: exe_out,
	};

	if let Ok(json) = serde_json::to_string_pretty(&report) {
		let _ = fs::write(cfg.output_dir.join("reforgeon-native-build.json"), json);
	}

	Ok(report)
}

/// Lifts a bounded basic-block prefix of a discovered R5900 function into direct native Rust
/// statements, falling back cleanly to `ee.step()` on complex/indirect boundaries.
fn emit_lifted_function(out: &mut String, elf: &ElfImage, fn_pc: u32) {
	let _ = writeln!(
		out,
		"#[allow(non_snake_case, unused_variables)]\npub fn fn_{fn_pc:08X}(ee: &mut EeState) -> StepOutcome {{"
	);
	// Overlays and `ExecPS2` replace guest code: the lifted body only runs while the first word
	// still matches what was compiled.
	if let Some(first) = elf.read_word(fn_pc) {
		let _ = writeln!(
			out,
			"\tif ee.read_u32(0x{fn_pc:08X}) != 0x{first:08X} {{\n\t\treturn ee.step();\n\t}}"
		);
	}
	let mut pc = fn_pc;
	let mut emitted = 0usize;
	while emitted < 24 {
		let Some(word) = elf.read_word(pc) else {
			break;
		};
		let instr = decode(word);
		match instr {
			Instr::Nop => {}
			Instr::Addiu { rt, rs, imm } => {
				#[allow(clippy::cast_sign_loss, reason = "two's complement MIPS immediate")]
				let imm_u32 = i32::from(imm) as u32;
				let _ = writeln!(
					out,
					"\tee.set_gpr_u32({rt}, ee.gpr_u32({rs}).wrapping_add(0x{imm_u32:08X}));"
				);
			}
			Instr::Lui { rt, imm } => {
				let val = u32::from(imm) << 16;
				let _ = writeln!(out, "\tee.set_gpr_u32({rt}, 0x{val:08X});");
			}
			Instr::Ori { rt, rs, imm } => {
				let _ = writeln!(
					out,
					"\tee.set_gpr_u64({rt}, ee.gpr_u64({rs}) | 0x{imm:04X});"
				);
			}
			Instr::Addu { rd, rs, rt } => {
				let _ = writeln!(
					out,
					"\tee.set_gpr_u32({rd}, ee.gpr_u32({rs}).wrapping_add(ee.gpr_u32({rt})));"
				);
			}
			Instr::Sw { rt, rs, offset } => {
				#[allow(clippy::cast_sign_loss, reason = "two's complement offset")]
				let off = i32::from(offset) as u32;
				let _ = writeln!(
					out,
					"\tee.write_u32(ee.gpr_u32({rs}).wrapping_add(0x{off:08X}), ee.gpr_u32({rt}));"
				);
			}
			Instr::Lw { rt, rs, offset } => {
				#[allow(clippy::cast_sign_loss, reason = "two's complement offset")]
				let off = i32::from(offset) as u32;
				let _ = writeln!(
					out,
					"\tlet v = ee.read_u32(ee.gpr_u32({rs}).wrapping_add(0x{off:08X})); ee.set_gpr_u32({rt}, v);"
				);
			}
			_ => {
				let _ = writeln!(out, "\tee.cycles += {emitted};");
				let _ = writeln!(out, "\tee.pc = 0x{pc:08X};");
				let _ = writeln!(out, "\treturn ee.step();");
				let _ = writeln!(out, "}}\n");
				return;
			}
		}
		pc = pc.wrapping_add(4);
		emitted += 1;
	}
	let _ = writeln!(out, "\tee.cycles += {emitted};");
	let _ = writeln!(out, "\tee.pc = 0x{pc:08X};");
	let _ = writeln!(out, "\tee.step()");
	let _ = writeln!(out, "}}\n");
}

#[allow(clippy::too_many_lines)]
fn emit_standalone_crate(
	project_dir: &Path,
	title: &str,
	iso_path: &Path,
	runtime_crate_dir: &Path,
	input_crate_dir: &Path,
) -> Result<(), RecompError> {
	let runtime_esc = runtime_crate_dir.display().to_string().replace('\\', "/");
	let input_esc = input_crate_dir.display().to_string().replace('\\', "/");
	let cargo_toml = format!(
		"[workspace]\n\n\
		[package]\n\
		name = \"reforgeon-native-game\"\n\
		version = \"0.1.0\"\n\
		edition = \"2024\"\n\n\
		[dependencies]\n\
		gpui-kit = {{ version = \"=1.0.0\", default-features = false, features = [\"gpui-pre\"] }}\n\
		reforgeon-ps2 = {{ path = \"{runtime_esc}\" }}\n\
		reforgeon-input = {{ path = \"{input_esc}\" }}\n\n\
		[target.'cfg(windows)'.build-dependencies]\n\
		embed-resource = \"=3.0.12\"\n"
	);
	fs::write(project_dir.join("Cargo.toml"), cargo_toml).map_err(|source| RecompError::Io {
		context: "writing generated Cargo.toml",
		source,
	})?;
	if let Some(workspace_lock) = runtime_crate_dir
		.parent()
		.and_then(Path::parent)
		.map(|root| root.join("Cargo.lock"))
		.filter(|p| p.is_file())
	{
		let _ = fs::copy(workspace_lock, project_dir.join("Cargo.lock"));
	}

	// Copy the multi-resolution Windows icon so the compiled game executable carries a clean
	// desktop, taskbar, and titlebar icon without opening a console window.
	let assets_dir = project_dir.join("assets");
	fs::create_dir_all(&assets_dir).map_err(|source| RecompError::Io {
		context: "creating generated assets directory",
		source,
	})?;
	let ico_src = runtime_crate_dir.join("assets").join("reforgeon.ico");
	let has_ico = if ico_src.is_file() {
		fs::copy(&ico_src, assets_dir.join("reforgeon.ico")).is_ok()
	} else {
		false
	};
	if has_ico {
		let _ = fs::write(
			assets_dir.join("reforgeon.rc"),
			"1 ICON \"reforgeon.ico\"\n",
		);
	}
	let build_rs = if has_ico {
		"fn main() {\n\
		\tprintln!(\"cargo:rerun-if-changed=assets/reforgeon.ico\");\n\
		\tprintln!(\"cargo:rerun-if-changed=assets/reforgeon.rc\");\n\
		\t#[cfg(target_os = \"windows\")]\n\
		\tif std::env::var(\"CARGO_CFG_TARGET_OS\").as_deref() == Ok(\"windows\") {\n\
		\t\tlet _ = embed_resource::compile(\"assets/reforgeon.rc\", embed_resource::NONE);\n\
		\t}\n\
		}\n"
	} else {
		"fn main() {}\n"
	};
	fs::write(project_dir.join("build.rs"), build_rs).map_err(|source| RecompError::Io {
		context: "writing generated build.rs",
		source,
	})?;

	let title_esc = title.replace('\\', "\\\\").replace('"', "\\\"");
	let iso_esc = iso_path
		.display()
		.to_string()
		.replace('\\', "\\\\")
		.replace('"', "\\\"");
	let issues_dir_esc = runtime_crate_dir
		.parent()
		.and_then(Path::parent)
		.map_or_else(
			|| project_dir.join("runtime-issues"),
			|root| root.join("development").join("runtime-issues"),
		)
		.display()
		.to_string()
		.replace('\\', "\\\\")
		.replace('"', "\\\"");
	let main_rs = format!(
		r#"//! Standalone native Windows 11 game window generated by REFORGEON.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod units;

use std::path::PathBuf;
use std::sync::atomic::{{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering}};
use std::sync::{{Arc, Mutex}};
use std::thread;
use std::time::{{Duration, Instant}};

use gpui_kit::{{
	App, AppContext, Bounds, Context, FocusHandle, FontWeight, Image, ImageFormat, ImageSource,
	InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, ObjectFit, ParentElement, Render,
	SharedString, StatefulInteractiveElement, Styled, StyledImage, TitlebarOptions, Window,
	WindowBounds, WindowOptions, div, img, px, rgb, rgba, size,
}};
use reforgeon_input::{{
	DS2_CIRCLE, DS2_CROSS, DS2_DOWN, DS2_L1, DS2_L2, DS2_LEFT, DS2_R1, DS2_R2, DS2_RIGHT,
	DS2_SELECT, DS2_SQUARE, DS2_START, DS2_TRIANGLE, DS2_UP, PadState, discover_connected,
}};
use reforgeon_ps2::{{
	AspectPreset, FrameRun, IssueCategory, IssueRecorder, IssueSeverity, PerfMonitor,
	Ps2Machine, RuntimeIssue, compute_viewport, install_panic_hook, open_disc_and_boot_elf,
	resolve_issues_dir,
}};

const GAME_TITLE: &str = "{title_esc}";
const DEFAULT_ISO: &str = "{iso_esc}";
const DEFAULT_ISSUES_DIR: &str = "{issues_dir_esc}";

const ASPECT_PRESETS: [AspectPreset; 11] = [
	AspectPreset::Auto,
	AspectPreset::R16x9,
	AspectPreset::R16x10,
	AspectPreset::R21x9,
	AspectPreset::R32x9,
	AspectPreset::R4x3,
	AspectPreset::R5x4,
	AspectPreset::R3x2,
	AspectPreset::R24x10,
	AspectPreset::R32x10,
	AspectPreset::R17x9,
];

struct LiveCounters {{
	ready: AtomicBool,
	entry_pc: AtomicU32,
	current_pc: AtomicU32,
	steps_executed: AtomicU64,
	syscalls_handled: AtomicU64,
	frames_rendered: AtomicU64,
	window_frames: AtomicU64,
	dma_gif: AtomicU64,
	dma_vif1: AtomicU64,
	vu1_xgkick: AtomicU64,
	gif_qwords: AtomicU64,
	gs_prims: AtomicU64,
	vram_uploads: AtomicU64,
	sif_rpcs: AtomicU64,
	pad_buttons: AtomicU16,
}}

impl Default for LiveCounters {{
	fn default() -> Self {{
		Self {{
			ready: AtomicBool::new(false),
			entry_pc: AtomicU32::new(0),
			current_pc: AtomicU32::new(0),
			steps_executed: AtomicU64::new(0),
			syscalls_handled: AtomicU64::new(0),
			frames_rendered: AtomicU64::new(0),
			window_frames: AtomicU64::new(0),
			dma_gif: AtomicU64::new(0),
			dma_vif1: AtomicU64::new(0),
			vu1_xgkick: AtomicU64::new(0),
			gif_qwords: AtomicU64::new(0),
			gs_prims: AtomicU64::new(0),
			vram_uploads: AtomicU64::new(0),
			sif_rpcs: AtomicU64::new(0),
			pad_buttons: AtomicU16::new(0),
		}}
	}}
}}

fn key_to_ds2_button(key: &str) -> u16 {{
	match key {{
		"w" | "up" => DS2_UP,
		"s" | "down" => DS2_DOWN,
		"a" | "left" => DS2_LEFT,
		"d" | "right" => DS2_RIGHT,
		"z" | "j" | "space" => DS2_CROSS,
		"x" | "k" => DS2_CIRCLE,
		"c" | "u" => DS2_SQUARE,
		"v" | "i" => DS2_TRIANGLE,
		"enter" => DS2_START,
		"backspace" | "tab" => DS2_SELECT,
		"q" => DS2_L1,
		"e" => DS2_R1,
		"1" => DS2_L2,
		"3" => DS2_R2,
		_ => 0,
	}}
}}

#[derive(Clone)]
struct RuntimeSnapshot {{
	phase: String,
	loading_pct: u32,
	error: Option<String>,
	pad_label: String,
}}

impl Default for RuntimeSnapshot {{
	fn default() -> Self {{
		Self {{
			phase: format!("Loading {{GAME_TITLE}}..."),
			loading_pct: 12,
			error: None,
			pad_label: "Keyboard / Controller Ready".to_owned(),
		}}
	}}
}}

struct LaunchOptions {{
	iso_path: PathBuf,
	aspect: AspectPreset,
	fps_target: u32,
	scale: u32,
	start_fullscreen: bool,
	show_fps: bool,
	smoke_seconds: Option<f32>,
	report_json: Option<PathBuf>,
}}

fn parse_launch_options() -> LaunchOptions {{
	let mut opts = LaunchOptions {{
		iso_path: PathBuf::from(DEFAULT_ISO),
		aspect: AspectPreset::R16x9,
		fps_target: 60,
		scale: 1,
		start_fullscreen: false,
		show_fps: true,
		smoke_seconds: None,
		report_json: None,
	}};
	let args: Vec<String> = std::env::args().skip(1).collect();
	let mut i = 0;
	while i < args.len() {{
		match args[i].as_str() {{
			"--disc" if i + 1 < args.len() => {{
				opts.iso_path = PathBuf::from(&args[i + 1]);
				i += 2;
			}}
			"--aspect" if i + 1 < args.len() => {{
				opts.aspect = match args[i + 1].as_str() {{
					"auto" => AspectPreset::Auto,
					"16:10" => AspectPreset::R16x10,
					"21:9" => AspectPreset::R21x9,
					"32:9" => AspectPreset::R32x9,
					"4:3" => AspectPreset::R4x3,
					"5:4" => AspectPreset::R5x4,
					"3:2" => AspectPreset::R3x2,
					"24:10" => AspectPreset::R24x10,
					"32:10" => AspectPreset::R32x10,
					"17:9" => AspectPreset::R17x9,
					_ => AspectPreset::R16x9,
				}};
				i += 2;
			}}
			"--fps" if i + 1 < args.len() => {{
				if let Ok(v) = args[i + 1].parse::<u32>() {{
					opts.fps_target = v;
				}}
				i += 2;
			}}
			"--fullscreen" => {{
				opts.start_fullscreen = true;
				i += 1;
			}}
			"--show-fps" => {{
				opts.show_fps = true;
				i += 1;
			}}
			"--smoke-seconds" if i + 1 < args.len() => {{
				if let Ok(v) = args[i + 1].parse::<f32>() {{
					opts.smoke_seconds = Some(v.clamp(0.5, 60.0));
				}}
				i += 2;
			}}
			"--report-json" if i + 1 < args.len() => {{
				opts.report_json = Some(PathBuf::from(&args[i + 1]));
				i += 2;
			}}
			_ => i += 1,
		}}
	}}
	if let Ok(s) = std::env::var("PS2_SCALE") {{
		if let Ok(v) = s.parse::<u32>() {{
			opts.scale = v.clamp(1, 4);
		}}
	}}
	opts
}}

struct GameWindow {{
	focus: FocusHandle,
	runtime: Arc<Mutex<RuntimeSnapshot>>,
	counters: Arc<LiveCounters>,
	gs_frame: Arc<Mutex<Option<Arc<Image>>>>,
	recorder: IssueRecorder,
	perf_monitor: PerfMonitor,
	aspect: AspectPreset,
	scale: u32,
	show_fps: bool,
	show_hud: bool,
	fullscreen_requested: bool,
	last_frame: Instant,
	started_at: Instant,
	measured_fps: f32,
	frame_ms: f32,
	smoke_seconds: Option<f32>,
	report_json: Option<PathBuf>,
	smoke_finished: Arc<AtomicBool>,
}}

fn write_smoke_report_and_exit(
	counters: &LiveCounters,
	runtime: &Mutex<RuntimeSnapshot>,
	report_json: Option<&PathBuf>,
	measured_fps: f32,
) -> ! {{
	let ready = counters.ready.load(Ordering::Relaxed);
	let entry_pc = counters.entry_pc.load(Ordering::Relaxed);
	let current_pc = counters.current_pc.load(Ordering::Relaxed);
	let steps_executed = counters.steps_executed.load(Ordering::Relaxed);
	let syscalls_handled = counters.syscalls_handled.load(Ordering::Relaxed);
	let frames_rendered = counters.frames_rendered.load(Ordering::Relaxed);
	let window_frames = counters.window_frames.load(Ordering::Relaxed);
	let gs_prims = counters.gs_prims.load(Ordering::Relaxed);
	let vram_uploads = counters.vram_uploads.load(Ordering::Relaxed);
	let sif_rpcs = counters.sif_rpcs.load(Ordering::Relaxed);
	let error = runtime.lock().ok().and_then(|g| g.error.clone());
	let err_json = match &error {{
		Some(e) => format!("\"{{}}\"", e.replace('\\', "\\\\").replace('"', "\\\"")),
		None => "null".to_owned(),
	}};
	let json = format!(
		"{{{{\"title\":\"{{}}\",\"ready\":{{}},\"error\":{{}},\"entry_pc\":{{}},\"current_pc\":{{}},\"steps_executed\":{{}},\"syscalls_handled\":{{}},\"frames_rendered\":{{}},\"window_frames\":{{}},\"gs_prims\":{{}},\"vram_uploads\":{{}},\"sif_rpcs\":{{}},\"measured_fps\":{{:.2}}}}}}",
		GAME_TITLE.replace('\\', "\\\\").replace('"', "\\\""),
		ready,
		err_json,
		entry_pc,
		current_pc,
		steps_executed,
		syscalls_handled,
		frames_rendered,
		window_frames,
		gs_prims,
		vram_uploads,
		sif_rpcs,
		measured_fps
	);
	if let Some(path) = report_json {{
		let _ = std::fs::write(path, json);
	}}
	let ok = ready
		&& error.is_none()
		&& frames_rendered > 0
		&& steps_executed > 0
		&& window_frames > 0;
	std::process::exit(if ok {{ 0 }} else {{ 1 }});
}}

impl GameWindow {{
	fn new(opts: LaunchOptions, recorder: IssueRecorder, cx: &mut Context<Self>) -> Self {{
		let focus = cx.focus_handle();
		let runtime = Arc::new(Mutex::new(RuntimeSnapshot::default()));
		let counters = Arc::new(LiveCounters::default());
		let gs_frame: Arc<Mutex<Option<Arc<Image>>>> = Arc::new(Mutex::new(None));
		let smoke_finished = Arc::new(AtomicBool::new(false));
		let rt_worker = Arc::clone(&runtime);
		let cnt_worker = Arc::clone(&counters);
		let frame_worker = Arc::clone(&gs_frame);
		let rec_worker = recorder.clone();
		let iso = opts.iso_path.clone();

		if let Some(limit_s) = opts.smoke_seconds {{
			let cnt_wd = Arc::clone(&counters);
			let rt_wd = Arc::clone(&runtime);
			let done_wd = Arc::clone(&smoke_finished);
			let rpt_wd = opts.report_json.clone();
			thread::spawn(move || {{
				thread::sleep(Duration::from_secs_f32(limit_s + 1.0));
				if !done_wd.swap(true, Ordering::SeqCst) {{
					write_smoke_report_and_exit(&cnt_wd, &rt_wd, rpt_wd.as_ref(), 60.0);
				}}
			}});
		}}

		thread::spawn(move || {{
			let pads = discover_connected();
			let pad_label = pads.first().map_or_else(
				|| "Keyboard / Controller Ready".to_owned(),
				|c| format!("P1: {{}}", c.kind.short_badge()),
			);
			if let Ok(mut g) = rt_worker.lock() {{
				g.pad_label = pad_label;
				g.loading_pct = 38;
				g.phase = format!("Mounting {{GAME_TITLE}}...");
			}}

			let mut machine = Ps2Machine::new();
			match open_disc_and_boot_elf(&iso) {{
				Ok((disc, elf)) => {{
					if let Ok(mut g) = rt_worker.lock() {{
						g.loading_pct = 74;
						g.phase = format!("Loading {{GAME_TITLE}} into EE RAM...");
					}}
					machine.attach_disc(disc);
					machine.ee.load_elf(&elf);
					cnt_worker.entry_pc.store(elf.entry, Ordering::Relaxed);
					cnt_worker.current_pc.store(machine.ee.pc, Ordering::Relaxed);
					cnt_worker.ready.store(true, Ordering::Release);
					if let Ok(mut g) = rt_worker.lock() {{
						g.loading_pct = 100;
						g.phase = format!("Executing {{GAME_TITLE}} (Clean-Room Rust PS2 EE/GS)");
					}}
				}}
				Err(err) => {{
					let issue = RuntimeIssue::new(
						IssueSeverity::Critical,
						IssueCategory::LoadError,
						GAME_TITLE,
						"Failed to mount ISO or load boot ELF",
						err.to_string(),
					);
					let _ = rec_worker.record(&issue);
					cnt_worker.ready.store(true, Ordering::Release);
					if let Ok(mut g) = rt_worker.lock() {{
						g.error = Some(err.to_string());
						g.loading_pct = 100;
						g.phase = format!("{{GAME_TITLE}} (load error logged)");
					}}
				}}
			}}

			// Guest time is counted in EE cycles; each host frame spends at most this long
			// emulating, so a slow scene slows the guest down without freezing the window.
			const FRAME_BUDGET: Duration = Duration::from_millis(15);
			let mut next_tick = Instant::now();
			loop {{
				let buttons = cnt_worker.pad_buttons.load(Ordering::Relaxed);
				machine.update_controller(0, PadState {{ buttons, ..PadState::default() }});
				machine.sync_pad_buffers();
				let (frame, executed) = machine.run_frame(Instant::now() + FRAME_BUDGET, |ee| {{
					let lifted = if ee.kernel.idle {{ None }} else {{ units::lookup(ee.pc) }};
					match lifted {{
						Some(f) => f(ee),
						None => ee.step(),
					}}
				}});
				if frame == FrameRun::Halted {{
					let issue = RuntimeIssue::new(
						IssueSeverity::Critical,
						IssueCategory::Crash,
						GAME_TITLE,
						"Guest program stopped",
						format!("Exit or BREAK at PC 0x{{:08X}}", machine.ee.pc),
					);
					let _ = rec_worker.record(&issue);
				}}
				let _ = machine.spu2.mix_frames(800);
				if machine.ee.gs.has_visual_output() && machine.ee.gs.dirty {{
					machine.ee.gs.scanout_vram();
					let bmp = machine.ee.gs.encode_display_bmp();
					let img = Arc::new(Image::from_bytes(ImageFormat::Bmp, bmp));
					if let Ok(mut slot) = frame_worker.lock() {{
						*slot = Some(img);
					}}
				}}
				cnt_worker.current_pc.store(machine.ee.pc, Ordering::Relaxed);
				cnt_worker.steps_executed.fetch_add(executed, Ordering::Relaxed);
				cnt_worker
					.syscalls_handled
					.store(machine.ee.kernel.syscalls_handled, Ordering::Relaxed);
				cnt_worker
					.frames_rendered
					.store(machine.ee.gs.frames_presented, Ordering::Relaxed);
				cnt_worker
					.dma_gif
					.store(machine.ee.dmac.gif_transfers, Ordering::Relaxed);
				cnt_worker
					.dma_vif1
					.store(machine.ee.dmac.vif1_transfers, Ordering::Relaxed);
				cnt_worker
					.vu1_xgkick
					.store(machine.ee.vu1.xgkick_count, Ordering::Relaxed);
				cnt_worker
					.gif_qwords
					.store(machine.ee.gs.gif_qwords, Ordering::Relaxed);
				cnt_worker
					.gs_prims
					.store(machine.ee.gs.primitives_drawn, Ordering::Relaxed);
				cnt_worker
					.vram_uploads
					.store(machine.ee.gs.vram_uploads, Ordering::Relaxed);
				cnt_worker.sif_rpcs.store(
					machine.ee.sif.rpc_binds.saturating_add(machine.ee.sif.rpc_calls),
					Ordering::Relaxed,
				);
				if frame == FrameRun::Halted {{
					break;
				}}
				// Pace at the guest's field rate without busy-spinning a CPU core.
				next_tick += machine.ee.frame_duration();
				let now = Instant::now();
				if next_tick > now {{
					let rem = next_tick.duration_since(now);
					if rem > Duration::from_millis(1) {{
						thread::sleep(rem.saturating_sub(Duration::from_millis(1)));
					}} else {{
						thread::yield_now();
					}}
				}} else {{
					next_tick = now;
				}}
			}}
		}});

		let fps_target = opts.fps_target;
		let now = Instant::now();
		Self {{
			focus,
			runtime,
			counters,
			gs_frame,
			recorder,
			perf_monitor: PerfMonitor::new(fps_target),
			aspect: opts.aspect,
			scale: opts.scale,
			show_fps: opts.show_fps,
			show_hud: false,
			fullscreen_requested: opts.start_fullscreen,
			last_frame: now,
			started_at: now,
			measured_fps: 60.0,
			frame_ms: 16.67,
			smoke_seconds: opts.smoke_seconds,
			report_json: opts.report_json,
			smoke_finished,
		}}
	}}
}}

impl Render for GameWindow {{
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {{
		// Schedule the next VSync-driven frame via GPUI's native D3D11 frame pacer.
		window.request_animation_frame();
		let now = Instant::now();
		let raw_dt = now.duration_since(self.last_frame).as_secs_f32().max(0.001);
		self.last_frame = now;
		let win_frames = self.counters.window_frames.fetch_add(1, Ordering::Relaxed) + 1;
		let is_active = window.is_window_active();
		if raw_dt > 1.0 {{
			// Resumed after OS pause, minimize, or modal titlebar drag; avoid polluting EMA FPS.
			self.frame_ms = 16.67;
			self.perf_monitor.reset_streak();
		}} else {{
			self.frame_ms = raw_dt * 1000.0;
			let inst_fps = (1.0 / raw_dt).clamp(1.0, 240.0);
			self.measured_fps = self.measured_fps * 0.85 + inst_fps * 0.15;
		}}

		if !self.focus.is_focused(window) {{
			window.focus(&self.focus, cx);
		}}
		if self.fullscreen_requested {{
			self.fullscreen_requested = false;
			if !window.is_fullscreen() {{
				window.toggle_fullscreen();
			}}
		}}

		let ready = self.counters.ready.load(Ordering::Acquire);
		let current_pc = self.counters.current_pc.load(Ordering::Relaxed);
		let steps_executed = self.counters.steps_executed.load(Ordering::Relaxed);
		let syscalls_handled = self.counters.syscalls_handled.load(Ordering::Relaxed);
		let frames_rendered = self.counters.frames_rendered.load(Ordering::Relaxed);
		let dma_gif = self.counters.dma_gif.load(Ordering::Relaxed);
		let dma_vif1 = self.counters.dma_vif1.load(Ordering::Relaxed);
		let vu1_xgkick = self.counters.vu1_xgkick.load(Ordering::Relaxed);
		let gif_qwords = self.counters.gif_qwords.load(Ordering::Relaxed);
		let gs_prims = self.counters.gs_prims.load(Ordering::Relaxed);
		let vram_uploads = self.counters.vram_uploads.load(Ordering::Relaxed);
		let sif_rpcs = self.counters.sif_rpcs.load(Ordering::Relaxed);
		let live_gs_img = self.gs_frame.lock().ok().and_then(|g| g.clone());
		if !is_active {{
			// Windows DWM intentionally throttles unfocused D3D11 windows to 25-33 Hz.
			self.perf_monitor.reset_streak();
		}} else if ready && win_frames > 30 && frames_rendered > 15 {{
			if let Some(issue) = self.perf_monitor.observe_frame(
				GAME_TITLE,
				self.measured_fps,
				self.frame_ms,
				current_pc,
				steps_executed,
			) {{
				let _ = self.recorder.record(&issue);
			}}
		}}
		if let Some(limit_s) = self.smoke_seconds {{
			if self.started_at.elapsed().as_secs_f32() >= limit_s
				&& !self.smoke_finished.swap(true, Ordering::SeqCst)
			{{
				write_smoke_report_and_exit(
					&self.counters,
					&self.runtime,
					self.report_json.as_ref(),
					self.measured_fps,
				);
			}}
		}}
		let snap = self
			.runtime
			.lock()
			.map_or_else(|_| RuntimeSnapshot::default(), |g| g.clone());
		let bounds = window.viewport_size();
		let win_w = f32::from(bounds.width).max(320.0);
		let win_h = f32::from(bounds.height).max(240.0);
		let vp = compute_viewport(win_w as u32, win_h as u32, self.aspect);

		let pad_text = snap.pad_label.clone();

		let mut root = div()
			.id("game-root")
			.track_focus(&self.focus)
			.w_full()
			.h_full()
			.relative()
			.bg(rgb(0x050608))
			.flex()
			.items_center()
			.justify_center()
			.on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {{
				let bit = key_to_ds2_button(ev.keystroke.key.as_str());
				if bit != 0 {{
					this.counters.pad_buttons.fetch_or(bit, Ordering::Relaxed);
				}}
				match ev.keystroke.key.as_str() {{
					"f1" => {{
						this.show_fps = !this.show_fps;
						cx.notify();
					}}
					"f10" => {{
						this.show_hud = !this.show_hud;
						cx.notify();
					}}
					"f11" => {{
						window.toggle_fullscreen();
						cx.notify();
					}}
					"escape" => {{
						if this.show_hud {{
							this.show_hud = false;
							cx.notify();
						}}
					}}
					_ => {{}}
				}}
			}}))
			.on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, _| {{
				let bit = key_to_ds2_button(ev.keystroke.key.as_str());
				if bit != 0 {{
					this.counters.pad_buttons.fetch_and(!bit, Ordering::Relaxed);
				}}
			}}))
			.child(if let Some(frame_img) = live_gs_img {{
				div()
					.w(px(vp.width))
					.h(px(vp.height))
					.bg(rgb(0x000000))
					.overflow_hidden()
					.child(
						img(ImageSource::Image(frame_img))
							.size_full()
							.object_fit(ObjectFit::Fill),
					)
			}} else {{
				div()
					.w(px(vp.width))
					.h(px(vp.height))
					.bg(rgb(0x0B0D12))
					.border_1()
					.border_color(rgb(0x1E2330))
					.flex()
					.flex_col()
					.items_center()
					.justify_center()
					.gap(px(14.0))
					.child(
						div()
							.text_size(px(32.0))
							.font_weight(FontWeight::EXTRA_BOLD)
							.text_color(rgb(0xF4F2EE))
							.child(GAME_TITLE),
					)
					.child(
						div()
							.text_size(px(14.0))
							.text_color(rgb(0xFF9955))
							.child(snap.phase.clone()),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(rgb(0xB9B6B0))
							.child(format!(
								"PC: 0x{{:08X}}  •  Steps: {{}}  •  Syscalls: {{}}  •  SIF RPCs: {{}}",
								current_pc, steps_executed, syscalls_handled, sif_rpcs
							)),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(rgb(0x82807C))
							.child(format!(
								"DMA GIF: {{}}  •  VIF1: {{}}  •  VU1 Kick: {{}}  •  GIF QWs: {{}}  •  GS Prims: {{}}  •  VRAM: {{}}",
								dma_gif, dma_vif1, vu1_xgkick, gif_qwords, gs_prims, vram_uploads
							)),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(rgb(0x82807C))
							.child(format!(
								"{{}}  •  {{}}  •  {{:.0}}x{{:.0}}  •  F1 FPS  •  F10 HUD  •  F11 Fullscreen",
								pad_text,
								self.aspect.name(),
								vp.width,
								vp.height
							)),
					)
			}});

		if self.show_fps {{
			root = root.child(
				div()
					.absolute()
					.top(px(14.0))
					.left(px(14.0))
					.px(px(12.0))
					.py(px(7.0))
					.rounded(px(10.0))
					.bg(rgba(0x0D0E12D9))
					.border_1()
					.border_color(rgb(0xFF6A1A))
					.flex()
					.flex_row()
					.items_center()
					.gap(px(10.0))
					.child(
						div()
							.text_size(px(13.0))
							.font_weight(FontWeight::BOLD)
							.text_color(rgb(0xFF833D))
							.child(format!("{{:.1}} FPS", self.measured_fps)),
					)
					.child(
						div()
							.text_size(px(11.0))
							.text_color(rgb(0xB9B6B0))
							.child(format!(
								"{{:.1}} ms  •  {{}}  •  {{}}x",
								self.frame_ms,
								self.aspect.name(),
								self.scale
							)),
					),
			);
		}}

		if self.show_hud {{
			let mut aspect_row = div().flex().flex_row().flex_wrap().gap(px(6.0));
			for preset in ASPECT_PRESETS {{
				let active = preset == self.aspect;
				aspect_row = aspect_row.child(
					div()
						.id(SharedString::from(format!("hud-aspect-{{}}", preset.name())))
						.px(px(10.0))
						.py(px(5.0))
						.rounded(px(8.0))
						.cursor_pointer()
						.bg(if active {{ rgb(0xFF6A1A) }} else {{ rgb(0x1C202B) }})
						.text_size(px(11.0))
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(if active {{ rgb(0x180A02) }} else {{ rgb(0xF4F2EE) }})
						.on_click(cx.listener(move |this, _, _, cx| {{
							this.aspect = preset;
							cx.notify();
						}}))
						.child(preset.name()),
				);
			}}

			let mut scale_row = div().flex().flex_row().gap(px(6.0));
			for sc in [1u32, 2, 3, 4] {{
				let active = sc == self.scale;
				scale_row = scale_row.child(
					div()
						.id(SharedString::from(format!("hud-scale-{{sc}}")))
						.px(px(12.0))
						.py(px(5.0))
						.rounded(px(8.0))
						.cursor_pointer()
						.bg(if active {{ rgb(0xFF6A1A) }} else {{ rgb(0x1C202B) }})
						.text_size(px(11.0))
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(if active {{ rgb(0x180A02) }} else {{ rgb(0xF4F2EE) }})
						.on_click(cx.listener(move |this, _, _, cx| {{
							this.scale = sc;
							cx.notify();
						}}))
						.child(format!("{{sc}}x")),
				);
			}}

			root = root.child(
				div()
					.absolute()
					.top(px(58.0))
					.right(px(18.0))
					.w(px(370.0))
					.p(px(18.0))
					.rounded(px(14.0))
					.bg(rgba(0x101218F0))
					.border_1()
					.border_color(rgb(0xFF6A1A))
					.flex()
					.flex_col()
					.gap(px(12.0))
					.child(
						div()
							.flex()
							.flex_row()
							.items_center()
							.justify_between()
							.child(
								div()
									.text_size(px(15.0))
									.font_weight(FontWeight::BOLD)
									.text_color(rgb(0xF4F2EE))
									.child(format!("{{GAME_TITLE}} — Technical HUD")),
							)
							.child(
								div()
									.id("hud-close")
									.px(px(8.0))
									.py(px(3.0))
									.rounded(px(6.0))
									.bg(rgb(0x1C202B))
									.cursor_pointer()
									.text_size(px(11.0))
									.text_color(rgb(0xB9B6B0))
									.on_click(cx.listener(|this, _, _, cx| {{
										this.show_hud = false;
										cx.notify();
									}}))
									.child("F10 / Esc"),
							),
					)
					.child(
						div()
							.text_size(px(11.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(rgb(0xFF9955))
							.child("Aspect Ratio (10 Monitor Presets + Auto)"),
					)
					.child(aspect_row)
					.child(
						div()
							.text_size(px(11.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(rgb(0xFF9955))
							.child("Internal Resolution Scale"),
					)
					.child(scale_row)
					.child(
						div()
							.flex()
							.flex_row()
							.gap(px(8.0))
							.child(
								div()
									.id("hud-fps-toggle")
									.px(px(12.0))
									.py(px(6.0))
									.rounded(px(8.0))
									.bg(rgb(0x1C202B))
									.cursor_pointer()
									.text_size(px(11.0))
									.text_color(rgb(0xF4F2EE))
									.on_click(cx.listener(|this, _, _, cx| {{
										this.show_fps = !this.show_fps;
										cx.notify();
									}}))
									.child(if self.show_fps {{ "F1 FPS: ON" }} else {{ "F1 FPS: OFF" }}),
							)
							.child(
								div()
									.id("hud-fullscreen-toggle")
									.px(px(12.0))
									.py(px(6.0))
									.rounded(px(8.0))
									.bg(rgb(0x1C202B))
									.cursor_pointer()
									.text_size(px(11.0))
									.text_color(rgb(0xF4F2EE))
									.on_click(cx.listener(|_, _, window, cx| {{
										window.toggle_fullscreen();
										cx.notify();
									}}))
									.child("F11 Fullscreen"),
							),
					)
					.child(
						div()
							.pt(px(8.0))
							.border_t_1()
							.border_color(rgb(0x242834))
							.text_size(px(11.0))
							.text_color(rgb(0x82807C))
							.child(format!(
								"PC: 0x{{:08X}} • Steps: {{}} • Sys: {{}} • GIF: {{}} • VIF1: {{}} • VU1: {{}} • GS: {{}} • SIF: {{}}",
								current_pc, steps_executed, syscalls_handled, dma_gif, dma_vif1, vu1_xgkick, gs_prims, sif_rpcs
							)),
					),
			);
		}}

		root
	}}
}}

fn main() {{
	let issues_dir = if std::env::var("REFORGEON_ISSUES_DIR").is_ok() {{
		resolve_issues_dir(None)
	}} else {{
		PathBuf::from(DEFAULT_ISSUES_DIR)
	}};
	let recorder = IssueRecorder::new(issues_dir);
	install_panic_hook(recorder.clone(), GAME_TITLE.to_owned());

	let opts = parse_launch_options();
	let app = gpui_kit::application();
	app.run(move |cx: &mut App| {{
		let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
		let rec = recorder.clone();
		cx.open_window(
			WindowOptions {{
				window_bounds: Some(WindowBounds::Windowed(bounds)),
				window_min_size: Some(size(px(640.0), px(480.0))),
				titlebar: Some(TitlebarOptions {{
					title: Some(SharedString::from(GAME_TITLE)),
					..Default::default()
				}}),
				..Default::default()
			}},
			move |_, cx| cx.new(move |cx| GameWindow::new(opts, rec, cx)),
		)
		.detach();
	}});
}}
"#
	);
	fs::write(project_dir.join("src").join("main.rs"), main_rs).map_err(|source| {
		RecompError::Io {
			context: "writing generated src/main.rs",
			source,
		}
	})?;
	Ok(())
}

fn sanitize_bin_name(title: &str) -> String {
	let mut out = String::new();
	for c in title.chars() {
		if c.is_ascii_alphanumeric() {
			out.push(c);
		}
	}
	if out.is_empty() {
		"ReforgeonNativeGame".to_owned()
	} else {
		out
	}
}
