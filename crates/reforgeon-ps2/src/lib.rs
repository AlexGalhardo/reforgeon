//! Clean-room native Rust `PlayStation` 2 static recompiler and runtime engine.
//!
//! Zero third-party C++ or copyleft code: implements ELF32 MIPS loading, MIPS R5900 (MIPS-III,
//! MMI 128-bit SIMD, COP0, COP1 FPU, COP2 VU0) decoding, static CFG function discovery and Rust
//! code lifting, EE/Kernel/DMAC/GS/SIF/IOP HLE runtime, 60 FPS pacing, 10 desktop monitor aspect
//! ratios, and `F1` / `F10` / `F11` overlays natively in safe Rust.

#![expect(
	clippy::doc_markdown,
	reason = "console and hardware brand names in prose"
)]

pub mod ee;
pub mod elf;
pub mod hw;
pub mod r5900;
pub mod recompiler;
pub mod telemetry;
pub mod video;

pub use ee::{EeState, KernelHle, StepOutcome};
pub use elf::{ElfError, ElfImage, ElfSegment};
pub use hw::{GsState, Ps2Machine};
pub use r5900::{Instr, decode};
pub use recompiler::{
	NativeRecompConfig, NativeRecompReport, RecompError, RecompStageEvent, discover_functions,
	load_boot_elf_from_iso, recompile_iso_native,
};
pub use telemetry::{
	IssueCategory, IssueRecorder, IssueSeverity, PerfMonitor, RuntimeIssue, install_panic_hook,
	resolve_issues_dir,
};
pub use video::{
	AspectPreset, HudOverlay, ViewportRect, compute_viewport, render_fps_hud, render_tech_hud,
};
