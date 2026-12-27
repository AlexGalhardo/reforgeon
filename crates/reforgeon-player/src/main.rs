//! The game window. The launcher copies this program under a game's name and writes the
//! manifest it reads at start, so building a game needs no compiler.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![expect(
	clippy::unreadable_literal,
	reason = "colours are written as RRGGBB, the way the design tokens give them"
)]

mod audio;
mod gamepad;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use gpui_kit::{
	App, AppContext, Bounds, Context, FocusHandle, FontWeight, Image, ImageFormat, ImageSource,
	InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, ObjectFit, ParentElement, Render,
	SharedString, StatefulInteractiveElement, Styled, StyledImage, TitlebarOptions, Window,
	WindowBounds, WindowOptions, div, img, px, rgb, rgba, size,
};
use reforgeon_input::{
	DS2_CIRCLE, DS2_CROSS, DS2_DOWN, DS2_L1, DS2_L2, DS2_LEFT, DS2_R1, DS2_R2, DS2_RIGHT,
	DS2_SELECT, DS2_SQUARE, DS2_START, DS2_TRIANGLE, DS2_UP,
};
use reforgeon_ps2::{
	AspectPreset, EeState, FrameRun, GameManifest, IssueCategory, IssueRecorder, IssueSeverity,
	PerfMonitor, Ps2Machine, RecompError, RuntimeIssue, compute_viewport, install_panic_hook,
	open_disc_and_boot_elf, resolve_issues_dir,
};

use crate::audio::{AudioOutput, FieldClock};
use crate::gamepad::{Controllers, with_keyboard};

static GAME: OnceLock<GameManifest> = OnceLock::new();

fn game_title() -> &'static str {
	GAME.get().map_or("REFORGEON", |game| game.title.as_str())
}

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

/// Guest time is counted in EE cycles; each host frame spends at most this long emulating, so a
/// slow scene slows the guest down without freezing the window.
const FRAME_BUDGET: Duration = Duration::from_millis(15);

/// Time between two attempts to open a sound device after one was lost or missing.
const SOUND_RETRY: Duration = Duration::from_secs(2);

struct LiveCounters {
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
}

impl Default for LiveCounters {
	fn default() -> Self {
		Self {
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
		}
	}
}

fn key_to_ds2_button(key: &str) -> u16 {
	match key {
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
	}
}

#[derive(Clone)]
struct RuntimeSnapshot {
	phase: String,
	loading_pct: u32,
	error: Option<String>,
	pad_label: String,
}

impl Default for RuntimeSnapshot {
	fn default() -> Self {
		Self {
			phase: format!("Loading {}...", game_title()),
			loading_pct: 12,
			error: None,
			pad_label: "Keyboard / Controller Ready".to_owned(),
		}
	}
}

struct LaunchOptions {
	iso_path: PathBuf,
	aspect: AspectPreset,
	fps_target: u32,
	scale: u32,
	start_fullscreen: bool,
	show_fps: bool,
	smoke_seconds: Option<f32>,
	report_json: Option<PathBuf>,
}

/// Reads the arguments that follow the program name; `disc` is the image the manifest names.
/// A path need not be Unicode, so the arguments stay in the form the system gives them.
fn parse_launch_options(disc: PathBuf, args: &[OsString]) -> LaunchOptions {
	let mut opts = LaunchOptions {
		iso_path: disc,
		aspect: AspectPreset::R16x9,
		fps_target: 60,
		scale: 1,
		start_fullscreen: false,
		show_fps: false,
		smoke_seconds: None,
		report_json: None,
	};
	let text = |index: usize| args[index].to_str().unwrap_or_default();
	let mut i = 0;
	while i < args.len() {
		match text(i) {
			"--disc" if i + 1 < args.len() => {
				opts.iso_path = PathBuf::from(&args[i + 1]);
				i += 2;
			}
			"--aspect" if i + 1 < args.len() => {
				opts.aspect = match text(i + 1) {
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
				};
				i += 2;
			}
			"--fps" if i + 1 < args.len() => {
				if let Ok(v) = text(i + 1).parse::<u32>() {
					opts.fps_target = v;
				}
				i += 2;
			}
			"--fullscreen" => {
				opts.start_fullscreen = true;
				i += 1;
			}
			"--show-fps" => {
				opts.show_fps = true;
				i += 1;
			}
			"--smoke-seconds" if i + 1 < args.len() => {
				if let Ok(v) = text(i + 1).parse::<f32>() {
					opts.smoke_seconds = Some(v.clamp(0.5, 60.0));
				}
				i += 2;
			}
			"--report-json" if i + 1 < args.len() => {
				opts.report_json = Some(PathBuf::from(&args[i + 1]));
				i += 2;
			}
			_ => i += 1,
		}
	}
	if let Ok(s) = std::env::var("PS2_SCALE")
		&& let Ok(v) = s.parse::<u32>()
	{
		opts.scale = v.clamp(1, 4);
	}
	opts
}

/// What the window says when the game cannot start. The usual cause is a disc image that was
/// moved after the build, which only the user can put right.
fn load_failure(disc: &Path, error: &RecompError) -> String {
	if disc.as_os_str().is_empty() {
		return "The settings file next to this program is missing or damaged. Build the game again."
			.to_owned();
	}
	if disc.is_file() {
		return format!("{} could not be loaded: {error}", disc.display());
	}
	format!(
		"The disc image is no longer at {}. Put it back, or build the game again.",
		disc.display()
	)
}

/// One line for the overlay: the controller in use, and what keeps the host from giving one or
/// from playing sound.
fn host_status(
	controllers: &Result<Controllers, String>,
	sound: &Result<AudioOutput, cpal::Error>,
) -> String {
	let pad = match controllers {
		Ok(controllers) => controllers
			.first_name()
			.map_or_else(|| "Keyboard".to_owned(), |name| format!("P1: {name}")),
		Err(error) => format!("Keyboard (controllers unavailable: {error})"),
	};
	match sound {
		Ok(_) => pad,
		Err(error) => format!("{pad} | No sound: {error}"),
	}
}

struct GameWindow {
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
}

fn write_smoke_report_and_exit(
	counters: &LiveCounters,
	runtime: &Mutex<RuntimeSnapshot>,
	report_json: Option<&PathBuf>,
	measured_fps: f32,
) -> ! {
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
	let (error, host) = runtime.lock().map_or_else(
		|_| (None, String::new()),
		|g| (g.error.clone(), g.pad_label.clone()),
	);
	let escape = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
	let err_json = match &error {
		Some(e) => format!("\"{}\"", escape(e)),
		None => "null".to_owned(),
	};
	let json = format!(
		"{{\"title\":\"{}\",\"ready\":{},\"error\":{},\"entry_pc\":{},\"current_pc\":{},\"steps_executed\":{},\"syscalls_handled\":{},\"frames_rendered\":{},\"window_frames\":{},\"gs_prims\":{},\"vram_uploads\":{},\"sif_rpcs\":{},\"measured_fps\":{:.2},\"host\":\"{}\"}}",
		escape(game_title()),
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
		measured_fps,
		escape(&host)
	);
	if let Some(path) = report_json {
		let _ = std::fs::write(path, json);
	}
	let ok =
		ready && error.is_none() && frames_rendered > 0 && steps_executed > 0 && window_frames > 0;
	std::process::exit(i32::from(!ok));
}

impl GameWindow {
	#[expect(
		clippy::too_many_lines,
		reason = "window set-up and the emulation thread share the same handles"
	)]
	fn new(opts: LaunchOptions, recorder: IssueRecorder, cx: &mut Context<Self>) -> Self {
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

		if let Some(limit_s) = opts.smoke_seconds {
			let watched_counters = Arc::clone(&counters);
			let watched_runtime = Arc::clone(&runtime);
			let finished = Arc::clone(&smoke_finished);
			let report = opts.report_json.clone();
			thread::spawn(move || {
				thread::sleep(Duration::from_secs_f32(limit_s + 1.0));
				if !finished.swap(true, Ordering::SeqCst) {
					write_smoke_report_and_exit(
						&watched_counters,
						&watched_runtime,
						report.as_ref(),
						60.0,
					);
				}
			});
		}

		thread::spawn(move || {
			if let Ok(mut g) = rt_worker.lock() {
				g.loading_pct = 38;
				g.phase = format!("Mounting {}...", game_title());
			}

			let mut machine = Ps2Machine::new();
			match open_disc_and_boot_elf(&iso) {
				Ok((disc, elf)) => {
					if let Ok(mut g) = rt_worker.lock() {
						g.loading_pct = 74;
						g.phase = format!("Loading {} into EE RAM...", game_title());
					}
					machine.attach_disc(disc);
					machine.ee.load_elf(&elf);
					cnt_worker.entry_pc.store(elf.entry, Ordering::Relaxed);
					cnt_worker
						.current_pc
						.store(machine.ee.pc, Ordering::Relaxed);
					cnt_worker.ready.store(true, Ordering::Release);
					if let Ok(mut g) = rt_worker.lock() {
						g.loading_pct = 100;
						g.phase = format!("Executing {}", game_title());
					}
				}
				Err(err) => {
					let issue = RuntimeIssue::new(
						IssueSeverity::Critical,
						IssueCategory::LoadError,
						game_title(),
						"Failed to mount ISO or load boot ELF",
						err.to_string(),
					);
					let _ = rec_worker.record(&issue);
					cnt_worker.ready.store(true, Ordering::Release);
					if let Ok(mut g) = rt_worker.lock() {
						g.error = Some(err.to_string());
						g.loading_pct = 100;
						g.phase = load_failure(&iso, &err);
					}
				}
			}

			let mut controllers = Controllers::open();
			let mut sound = AudioOutput::open();
			let mut sound_opened = Instant::now();
			let mut sound_clock = FieldClock::default();
			let mut status = String::new();
			let mut next_tick = Instant::now();
			loop {
				let pads = controllers
					.as_mut()
					.map_or([None; gamepad::PORTS], Controllers::poll);
				let keys = cnt_worker.pad_buttons.load(Ordering::Relaxed);
				machine.update_controller(0, with_keyboard(pads[0].unwrap_or_default(), keys));
				for (port, pad) in pads.into_iter().enumerate().skip(1) {
					// A controller that left must not keep its last buttons held.
					if pad.is_some() || machine.pads.connected[port] {
						machine.update_controller(port, pad.unwrap_or_default());
					}
				}
				machine.sync_pad_buffers();
				let sound_missing = sound.as_ref().map_or(true, AudioOutput::is_lost);
				if sound_missing && sound_opened.elapsed() >= SOUND_RETRY {
					sound = AudioOutput::open();
					sound_opened = Instant::now();
				}
				let now_status = host_status(&controllers, &sound);
				if now_status != status {
					if let Ok(mut g) = rt_worker.lock() {
						g.pad_label.clone_from(&now_status);
					}
					status = now_status;
				}
				let (frame, executed) =
					machine.run_frame(Instant::now() + FRAME_BUDGET, EeState::step);
				if frame == FrameRun::Halted {
					let issue = RuntimeIssue::new(
						IssueSeverity::Critical,
						IssueCategory::Crash,
						game_title(),
						"Guest program stopped",
						format!("Exit or BREAK at PC 0x{:08X}", machine.ee.pc),
					);
					let _ = rec_worker.record(&issue);
				}
				if frame == FrameRun::Presented {
					let frames = sound_clock.frames(machine.ee.frame_duration());
					let mixed = machine.spu2.mix_frames(frames);
					if let Ok(output) = &sound {
						output.push(&mixed);
					}
				}
				if machine.ee.gs.has_visual_output() && machine.ee.gs.dirty {
					machine.ee.gs.scanout_vram();
					let bmp = machine.ee.gs.encode_display_bmp();
					let img = Arc::new(Image::from_bytes(ImageFormat::Bmp, bmp));
					if let Ok(mut slot) = frame_worker.lock() {
						*slot = Some(img);
					}
				}
				cnt_worker
					.current_pc
					.store(machine.ee.pc, Ordering::Relaxed);
				cnt_worker
					.steps_executed
					.fetch_add(executed, Ordering::Relaxed);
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
					machine
						.ee
						.sif
						.rpc_binds
						.saturating_add(machine.ee.sif.rpc_calls),
					Ordering::Relaxed,
				);
				if frame == FrameRun::Halted {
					break;
				}
				// Pace at the guest's field rate without busy-spinning a CPU core.
				next_tick += machine.ee.frame_duration();
				let now = Instant::now();
				if next_tick > now {
					let rem = next_tick.duration_since(now);
					if rem > Duration::from_millis(1) {
						thread::sleep(rem.saturating_sub(Duration::from_millis(1)));
					} else {
						thread::yield_now();
					}
				} else {
					next_tick = now;
				}
			}
		});

		let fps_target = opts.fps_target;
		let now = Instant::now();
		Self {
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
		}
	}
}

impl Render for GameWindow {
	#[expect(
		clippy::too_many_lines,
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "one screen of overlays; window sizes are small positive numbers"
	)]
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		// Schedule the next VSync-driven frame via GPUI's native D3D11 frame pacer.
		window.request_animation_frame();
		let now = Instant::now();
		let raw_dt = now.duration_since(self.last_frame).as_secs_f32().max(0.001);
		self.last_frame = now;
		let win_frames = self.counters.window_frames.fetch_add(1, Ordering::Relaxed) + 1;
		let is_active = window.is_window_active();
		if raw_dt > 1.0 {
			// Resumed after OS pause, minimize, or modal titlebar drag; avoid polluting EMA FPS.
			self.frame_ms = 16.67;
			self.perf_monitor.reset_streak();
		} else {
			self.frame_ms = raw_dt * 1000.0;
			let inst_fps = (1.0 / raw_dt).clamp(1.0, 240.0);
			self.measured_fps = self.measured_fps * 0.85 + inst_fps * 0.15;
		}

		if !self.focus.is_focused(window) {
			window.focus(&self.focus, cx);
		}
		if self.fullscreen_requested {
			self.fullscreen_requested = false;
			if !window.is_fullscreen() {
				window.toggle_fullscreen();
			}
		}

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
		if !is_active {
			// Windows DWM intentionally throttles unfocused D3D11 windows to 25-33 Hz.
			self.perf_monitor.reset_streak();
		} else if ready
			&& win_frames > 30
			&& frames_rendered > 15
			&& let Some(issue) = self.perf_monitor.observe_frame(
				game_title(),
				self.measured_fps,
				self.frame_ms,
				current_pc,
				steps_executed,
			) {
			let _ = self.recorder.record(&issue);
		}
		if let Some(limit_s) = self.smoke_seconds
			&& self.started_at.elapsed().as_secs_f32() >= limit_s
			&& !self.smoke_finished.swap(true, Ordering::SeqCst)
		{
			write_smoke_report_and_exit(
				&self.counters,
				&self.runtime,
				self.report_json.as_ref(),
				self.measured_fps,
			);
		}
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
			.on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
				let bit = key_to_ds2_button(ev.keystroke.key.as_str());
				if bit != 0 {
					this.counters.pad_buttons.fetch_or(bit, Ordering::Relaxed);
				}
				match ev.keystroke.key.as_str() {
					"f1" => {
						this.show_fps = !this.show_fps;
						cx.notify();
					}
					"f10" => {
						this.show_hud = !this.show_hud;
						cx.notify();
					}
					"f11" => {
						window.toggle_fullscreen();
						cx.notify();
					}
					"escape"
						if this.show_hud => {
							this.show_hud = false;
							cx.notify();
						}
					_ => {}
				}
			}))
			.on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, _| {
				let bit = key_to_ds2_button(ev.keystroke.key.as_str());
				if bit != 0 {
					this.counters.pad_buttons.fetch_and(!bit, Ordering::Relaxed);
				}
			}))
			.child(if let Some(frame_img) = live_gs_img {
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
			} else {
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
							.child(game_title()),
					)
					.child(
						div()
							.w_full()
							.px(px(24.0))
							.text_center()
							.text_size(px(14.0))
							.text_color(rgb(0xFF9955))
							.child(snap.phase.clone()),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(rgb(0xB9B6B0))
							.child(format!(
								"PC: 0x{current_pc:08X}  •  Steps: {steps_executed}  •  Syscalls: {syscalls_handled}  •  SIF RPCs: {sif_rpcs}"
							)),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(rgb(0x82807C))
							.child(format!(
								"DMA GIF: {dma_gif}  •  VIF1: {dma_vif1}  •  VU1 Kick: {vu1_xgkick}  •  GIF QWs: {gif_qwords}  •  GS Prims: {gs_prims}  •  VRAM: {vram_uploads}"
							)),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(rgb(0x82807C))
							.child(format!(
								"{}  •  {}  •  {:.0}x{:.0}  •  F1 FPS  •  F10 HUD  •  F11 Fullscreen",
								pad_text,
								self.aspect.name(),
								vp.width,
								vp.height
							)),
					)
			});

		if self.show_fps {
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
							.child(format!("{:.1} FPS", self.measured_fps)),
					)
					.child(
						div()
							.text_size(px(11.0))
							.text_color(rgb(0xB9B6B0))
							.child(format!(
								"{:.1} ms  •  {}  •  {}x",
								self.frame_ms,
								self.aspect.name(),
								self.scale
							)),
					),
			);
		}

		if self.show_hud {
			let mut aspect_row = div().flex().flex_row().flex_wrap().gap(px(6.0));
			for preset in ASPECT_PRESETS {
				let active = preset == self.aspect;
				aspect_row = aspect_row.child(
					div()
						.id(SharedString::from(format!("hud-aspect-{}", preset.name())))
						.px(px(10.0))
						.py(px(5.0))
						.rounded(px(8.0))
						.cursor_pointer()
						.bg(if active { rgb(0xFF6A1A) } else { rgb(0x1C202B) })
						.text_size(px(11.0))
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(if active { rgb(0x180A02) } else { rgb(0xF4F2EE) })
						.on_click(cx.listener(move |this, _, _, cx| {
							this.aspect = preset;
							cx.notify();
						}))
						.child(preset.name()),
				);
			}

			let mut scale_row = div().flex().flex_row().gap(px(6.0));
			for sc in [1u32, 2, 3, 4] {
				let active = sc == self.scale;
				scale_row = scale_row.child(
					div()
						.id(SharedString::from(format!("hud-scale-{sc}")))
						.px(px(12.0))
						.py(px(5.0))
						.rounded(px(8.0))
						.cursor_pointer()
						.bg(if active { rgb(0xFF6A1A) } else { rgb(0x1C202B) })
						.text_size(px(11.0))
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(if active { rgb(0x180A02) } else { rgb(0xF4F2EE) })
						.on_click(cx.listener(move |this, _, _, cx| {
							this.scale = sc;
							cx.notify();
						}))
						.child(format!("{sc}x")),
				);
			}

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
									.child(format!("{} — Technical HUD", game_title())),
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
									.on_click(cx.listener(|this, _, _, cx| {
										this.show_hud = false;
										cx.notify();
									}))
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
									.on_click(cx.listener(|this, _, _, cx| {
										this.show_fps = !this.show_fps;
										cx.notify();
									}))
									.child(if self.show_fps { "F1 FPS: ON" } else { "F1 FPS: OFF" }),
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
									.on_click(cx.listener(|_, _, window, cx| {
										window.toggle_fullscreen();
										cx.notify();
									}))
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
								"PC: 0x{current_pc:08X} • Steps: {steps_executed} • Sys: {syscalls_handled} • GIF: {dma_gif} • VIF1: {dma_vif1} • VU1: {vu1_xgkick} • GS: {gs_prims} • SIF: {sif_rpcs}"
							)),
					),
			);
		}

		root
	}
}

fn main() {
	let executable = std::env::current_exe().unwrap_or_default();
	if let Some(manifest) = GameManifest::load(&executable) {
		let _ = GAME.set(manifest);
	}
	let issues_dir = match executable.parent() {
		Some(folder) if std::env::var_os("REFORGEON_ISSUES_DIR").is_none() => {
			folder.join("runtime-issues")
		}
		_ => resolve_issues_dir(None),
	};
	let recorder = IssueRecorder::new(issues_dir);
	install_panic_hook(recorder.clone(), game_title().to_owned());

	let disc = GAME.get().map_or_default(|game| game.disc_path.clone());
	let args: Vec<OsString> = std::env::args_os().skip(1).collect();
	let opts = parse_launch_options(disc, &args);
	let app = gpui_kit::application();
	app.run(move |cx: &mut App| {
		let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
		let rec = recorder.clone();
		cx.open_window(
			WindowOptions {
				window_bounds: Some(WindowBounds::Windowed(bounds)),
				window_min_size: Some(size(px(640.0), px(480.0))),
				titlebar: Some(TitlebarOptions {
					title: Some(SharedString::from(game_title())),
					..Default::default()
				}),
				..Default::default()
			},
			move |_, cx| cx.new(move |cx| GameWindow::new(opts, rec, cx)),
		)
		.detach();
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	fn parse(args: &[&str]) -> LaunchOptions {
		let args: Vec<OsString> = args.iter().map(OsString::from).collect();
		parse_launch_options(PathBuf::from("from-manifest.iso"), &args)
	}

	#[test]
	fn the_frame_rate_shows_only_when_the_launcher_asks_for_it() {
		assert!(!parse(&["--window", "--fps", "50"]).show_fps);
		assert!(parse(&["--show-fps"]).show_fps);
	}

	#[test]
	fn a_game_that_cannot_start_says_what_to_do() {
		let error = |path: &str| {
			let path = Path::new(path);
			let Err(error) = open_disc_and_boot_elf(path) else {
				panic!("{} is not a disc", path.display());
			};
			load_failure(path, &error)
		};
		assert!(error("").contains("Build the game again"));
		assert!(error("moved.iso").contains("no longer at moved.iso"));
		assert!(error("Cargo.toml").starts_with("Cargo.toml could not be loaded: "));
	}

	#[test]
	fn the_disc_of_the_manifest_is_used_unless_one_is_given() {
		assert_eq!(parse(&[]).iso_path, PathBuf::from("from-manifest.iso"));
		let given = parse(&["--disc", "other.iso", "--fullscreen"]);
		assert_eq!(given.iso_path, PathBuf::from("other.iso"));
		assert!(given.start_fullscreen);
	}
}
