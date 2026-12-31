//! Clean-room native Rust `PlayStation` 2 static recompiler and runtime engine.
//!
//! Zero third-party C++ or copyleft code: implements ELF32 MIPS loading, MIPS R5900 (MIPS-III,
//! MMI 128-bit SIMD, COP0, COP1 FPU, COP2 VU0) decoding & execution, static CFG function discovery
//! and Rust code lifting, EE/Kernel/DMAC/GIF/GS (4 MiB VRAM + software rasterizer)/SIF/CDVD HLE
//! runtime, 60 FPS pacing, 10 desktop monitor aspect ratios, and `F1` / `F10` / `F11` overlays
//! natively in safe Rust.

#![expect(
	clippy::doc_markdown,
	reason = "console and hardware brand names in prose"
)]

pub mod dmac;
pub mod ee;
pub mod elf;
pub mod events;
pub mod gaps;
pub mod gs;
pub mod hw;
mod icache;
mod idle;
pub mod iop;
pub mod ipu;
mod mmi;
pub mod package;
pub mod r5900;
mod raster;
pub mod recompiler;
mod sched;
pub mod sif;
pub mod spu2;
pub mod telemetry;
pub mod video;
pub mod vif;
mod vram;
pub mod vu;

pub use dmac::DmacState;
pub use ee::{EeState, KernelHle, StepOutcome};
pub use elf::{ElfError, ElfImage, ElfSegment};
pub use events::{EE_CLOCK_HZ, EventState};
pub use gaps::{Gap, Gaps};
pub use gs::{GS_DEFAULT_HEIGHT, GS_DEFAULT_WIDTH, GS_VRAM_SIZE, GsState};
pub use hw::{FrameRun, Ps2Machine, SPU2_RAM_SIZE, SPU2_VOICE_COUNT, Spu2State};
pub use package::{GameManifest, PackageConfig, package_game};
pub use r5900::{Instr, decode};
pub use recompiler::{
	NativeRecompConfig, NativeRecompReport, RecompError, RecompStageEvent, discover_functions,
	load_boot_elf_from_iso, open_disc_and_boot_elf, recompile_iso_native,
};
pub use sif::SifState;
pub use spu2::{AdsrPhase, SPU2_SAMPLE_RATE, Spu2Voice, decode_adpcm_block};
pub use telemetry::{
	IssueCategory, IssueRecorder, IssueSeverity, PerfMonitor, RuntimeIssue, install_panic_hook,
	resolve_issues_dir,
};
pub use video::{
	AspectPreset, HudOverlay, ViewportRect, compute_viewport, render_fps_hud, render_tech_hud,
};
pub use vif::Vif1State;
pub use vu::Vu1State;
