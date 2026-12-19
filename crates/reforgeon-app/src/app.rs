//! Native GPU-accelerated desktop launcher for REFORGEON built with GPUI Kit (`gpui-kit.com`).
//! Implements the approved `FigCraft` molten fire-orange design (Dark & Light modes).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::Root;
use gpui_kit::{
	App, AppContext, Bounds, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
	PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled, TitlebarOptions,
	Window, WindowBounds, WindowOptions, div, px, size,
};
use reforgeon_core::Core;
use reforgeon_core::input::{ConnectedController, discover_connected};

use crate::forge::{
	ActiveForgeJob, ForgeJobSnapshot, ForgeJobState, ForgedGame, IdentifiedDisc, LauncherConfig,
	STAGE_LABELS, StageProgress, find_workspace_crates_root, format_bytes, format_elapsed,
	identify_disc_sync, launch_forged_game, load_config, load_forged_library,
	open_folder_in_explorer, save_config, save_forged_library, start_background_forge,
};
use crate::theme::{AspectRatioPreset, ForgePalette, ThemeMode};

/// Top-level workspace sections shown in the left navigation rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
	Forge,
	Library,
	Jobs,
	Settings,
}

/// Filter tabs inside the Library screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LibraryFilter {
	All,
	Ps2,
	Ready,
}

/// Asynchronous disc identification state.
#[derive(Debug, Clone)]
enum IdentifyState {
	Idle,
	Scanning(PathBuf),
	Ready(IdentifiedDisc),
	Error(String),
}

/// Main GPUI Kit view for the REFORGEON desktop launcher.
pub struct ReforgeonApp {
	core: Arc<Core>,
	data_dir: PathBuf,
	crates_root: Option<PathBuf>,
	config: LauncherConfig,
	active_tab: NavTab,
	library_filter: LibraryFilter,
	library: Vec<ForgedGame>,
	selected_game_idx: usize,
	identify_state: Arc<Mutex<IdentifyState>>,
	controllers: Arc<Mutex<Vec<ConnectedController>>>,
	output_dir: Option<PathBuf>,
	active_job: Option<ActiveForgeJob>,
	banner_notice: Option<(String, bool)>,
}

impl ReforgeonApp {
	#[must_use]
	pub fn new(core: Arc<Core>, data_dir: PathBuf, cx: &mut Context<Self>) -> Self {
		let crates_root = find_workspace_crates_root();
		let config = load_config(&data_dir);
		let mut library = load_forged_library(&data_dir);
		auto_discover_existing_build(&data_dir, &mut library);
		let output_dir = config.last_output_dir.clone();
		let controllers = Arc::new(Mutex::new(Vec::new()));
		spawn_controller_scan(Arc::clone(&controllers));

		// Periodic lightweight UI tick (250 ms) to refresh elapsed build timers, background logs,
		// controller hot-plug results, and async disc identification without blocking the GPU thread.
		cx.spawn(async move |this, cx| {
			loop {
				cx.background_executor()
					.timer(Duration::from_millis(250))
					.await;
				let keep_going = this.update(cx, |view, cx| {
					view.sync_background_state();
					cx.notify();
				});
				if keep_going.is_err() {
					break;
				}
			}
		})
		.detach();

		Self {
			core,
			data_dir,
			crates_root,
			config,
			active_tab: NavTab::Forge,
			library_filter: LibraryFilter::All,
			library,
			selected_game_idx: 0,
			identify_state: Arc::new(Mutex::new(IdentifyState::Idle)),
			controllers,
			output_dir,
			active_job: None,
			banner_notice: None,
		}
	}

	fn sync_background_state(&mut self) {
		if let Some(job) = &self.active_job
			&& let Some(snap) = job.read()
			&& snap.state == ForgeJobState::Succeeded
		{
			let fresh = load_forged_library(&self.data_dir);
			if fresh.len() != self.library.len() || fresh != self.library {
				self.library = fresh;
			}
		}
	}

	fn set_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
		if self.config.theme != mode {
			self.config.theme = mode;
			save_config(&self.data_dir, &self.config);
			cx.notify();
		}
	}

	fn pick_iso_file(&mut self, cx: &mut Context<Self>) {
		let rx = cx.prompt_for_paths(PathPromptOptions {
			files: true,
			directories: false,
			multiple: false,
			prompt: Some(SharedString::from(
				"Select PlayStation 2 Disc Image (.iso / .chd)",
			)),
		});
		let core = Arc::clone(&self.core);
		let slot = Arc::clone(&self.identify_state);

		cx.spawn(async move |this, cx| {
			if let Ok(Ok(Some(paths))) = rx.await
				&& let Some(iso_path) = paths.into_iter().next()
			{
				if let Ok(mut g) = slot.lock() {
					*g = IdentifyState::Scanning(iso_path.clone());
				}
				let _ = this.update(cx, |view, cx| {
					view.banner_notice = None;
					cx.notify();
				});
				let iso_for_thread = iso_path.clone();
				let slot_done = Arc::clone(&slot);
				std::thread::spawn(move || {
					let next = match identify_disc_sync(&core, &iso_for_thread) {
						Ok(disc) => IdentifyState::Ready(disc),
						Err(msg) => IdentifyState::Error(msg),
					};
					if let Ok(mut g) = slot_done.lock() {
						*g = next;
					}
				});
			}
		})
		.detach();
	}

	fn pick_output_folder(cx: &mut Context<Self>) {
		let rx = cx.prompt_for_paths(PathPromptOptions {
			files: false,
			directories: true,
			multiple: false,
			prompt: Some(SharedString::from(
				"Choose destination folder for native Windows 11 executable",
			)),
		});
		cx.spawn(async move |this, cx| {
			if let Ok(Ok(Some(paths))) = rx.await
				&& let Some(dir) = paths.into_iter().next()
			{
				let _ = this.update(cx, |view, cx| {
					view.output_dir = Some(dir.clone());
					view.config.last_output_dir = Some(dir);
					save_config(&view.data_dir, &view.config);
					view.banner_notice = None;
					cx.notify();
				});
			}
		})
		.detach();
	}

	fn start_forge(&mut self, cx: &mut Context<Self>) {
		let Some(IdentifyState::Ready(disc)) = self.identify_state.lock().ok().map(|g| g.clone())
		else {
			self.banner_notice = Some((
				"Select and verify a PS2 .iso disc image first.".to_owned(),
				true,
			));
			cx.notify();
			return;
		};
		let Some(out_dir) = self.output_dir.clone() else {
			self.banner_notice = Some((
				"Choose an output folder where the native executable will be saved.".to_owned(),
				true,
			));
			cx.notify();
			return;
		};
		let Some(crates_root) = self.crates_root.clone() else {
			self.banner_notice = Some((
				"Native Rust PS2 workspace crates (crates/reforgeon-ps2) not found.".to_owned(),
				true,
			));
			cx.notify();
			return;
		};
		let job = start_background_forge(disc, out_dir, crates_root, self.data_dir.clone());
		self.active_job = Some(job);
		self.active_tab = NavTab::Jobs;
		self.banner_notice = None;
		cx.notify();
	}

	fn current_identify(&self) -> IdentifyState {
		self.identify_state
			.lock()
			.map_or(IdentifyState::Idle, |g| g.clone())
	}

	fn current_job_snapshot(&self) -> Option<ForgeJobSnapshot> {
		self.active_job.as_ref().and_then(ActiveForgeJob::read)
	}

	#[allow(clippy::too_many_lines)]
	fn render_topbar(&self, p: &ForgePalette, cx: &mut Context<Self>) -> impl IntoElement {
		let is_dark = self.config.theme.is_dark();
		let pads = self
			.controllers
			.lock()
			.map_or_else(|_| Vec::new(), |g| g.clone());
		let pad_label = pads.first().map_or_else(
			|| "PS4 / PS5 / Xbox Ready".to_owned(),
			|c| format!("P1: {}", c.kind.short_badge()),
		);
		let pad_dot = if pads.is_empty() {
			p.text_muted
		} else {
			p.accent_primary
		};
		let status_text = "Native Rust PS2 Engine";
		let status_dot = p.status_ok;

		div()
			.h(px(56.0))
			.w_full()
			.px(px(20.0))
			.flex()
			.flex_row()
			.items_center()
			.justify_between()
			.bg(p.bg_rail)
			.border_b_1()
			.border_color(p.border_subtle)
			.child(
				div()
					.flex()
					.flex_row()
					.items_center()
					.gap(px(14.0))
					.child(
						div()
							.flex()
							.flex_row()
							.items_center()
							.gap(px(8.0))
							.child(
								div()
									.w(px(26.0))
									.h(px(26.0))
									.rounded(px(7.0))
									.bg(p.accent_primary)
									.flex()
									.items_center()
									.justify_center()
									.text_size(px(13.0))
									.font_weight(FontWeight::EXTRA_BOLD)
									.text_color(p.accent_on)
									.child("R"),
							)
							.child(
								div()
									.text_size(px(15.0))
									.font_weight(FontWeight::EXTRA_BOLD)
									.text_color(p.text_primary)
									.child("REFORGEON"),
							),
					)
					.child(div().w(px(1.0)).h(px(20.0)).bg(p.border_subtle))
					.child(
						div()
							.px(px(11.0))
							.py(px(4.0))
							.rounded(px(999.0))
							.bg(p.accent_soft)
							.border_1()
							.border_color(p.accent_border)
							.text_size(px(11.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.accent_text)
							.child("PS2  •  Windows 11"),
					),
			)
			.child(
				div()
					.flex()
					.flex_row()
					.items_center()
					.gap(px(12.0))
					.child(
						div()
							.px(px(12.0))
							.py(px(6.0))
							.rounded(px(999.0))
							.bg(p.bg_surface)
							.border_1()
							.border_color(p.border_subtle)
							.flex()
							.flex_row()
							.items_center()
							.gap(px(8.0))
							.child(div().w(px(8.0)).h(px(8.0)).rounded(px(999.0)).bg(pad_dot))
							.child(
								div()
									.text_size(px(12.0))
									.font_weight(FontWeight::MEDIUM)
									.text_color(p.text_secondary)
									.child(pad_label),
							),
					)
					.child(
						div()
							.px(px(12.0))
							.py(px(6.0))
							.rounded(px(999.0))
							.bg(p.bg_surface)
							.border_1()
							.border_color(p.border_subtle)
							.flex()
							.flex_row()
							.items_center()
							.gap(px(8.0))
							.child(
								div()
									.w(px(8.0))
									.h(px(8.0))
									.rounded(px(999.0))
									.bg(status_dot),
							)
							.child(
								div()
									.text_size(px(12.0))
									.font_weight(FontWeight::MEDIUM)
									.text_color(p.text_secondary)
									.child(status_text),
							),
					)
					.child(
						// Light / Dark theme toggle pill
						div()
							.p(px(3.0))
							.rounded(px(999.0))
							.bg(p.toggle_bg)
							.border_1()
							.border_color(p.border_subtle)
							.flex()
							.flex_row()
							.items_center()
							.gap(px(4.0))
							.child(
								div()
									.id("theme-light-btn")
									.px(px(12.0))
									.py(px(5.0))
									.rounded(px(999.0))
									.cursor_pointer()
									.bg(if is_dark {
										p.toggle_bg
									} else {
										p.accent_primary
									})
									.text_size(px(12.0))
									.font_weight(if is_dark {
										FontWeight::MEDIUM
									} else {
										FontWeight::SEMIBOLD
									})
									.text_color(if is_dark { p.text_muted } else { p.accent_on })
									.on_click(cx.listener(|this, _, _, cx| {
										this.set_theme(ThemeMode::Light, cx);
									}))
									.child("Light"),
							)
							.child(
								div()
									.id("theme-dark-btn")
									.px(px(12.0))
									.py(px(5.0))
									.rounded(px(999.0))
									.cursor_pointer()
									.bg(if is_dark {
										p.accent_primary
									} else {
										p.toggle_bg
									})
									.text_size(px(12.0))
									.font_weight(if is_dark {
										FontWeight::SEMIBOLD
									} else {
										FontWeight::MEDIUM
									})
									.text_color(if is_dark { p.accent_on } else { p.text_muted })
									.on_click(cx.listener(|this, _, _, cx| {
										this.set_theme(ThemeMode::Dark, cx);
									}))
									.child("Dark"),
							),
					),
			)
	}

	#[allow(clippy::too_many_lines)]
	fn render_sidebar(&self, p: &ForgePalette, cx: &mut Context<Self>) -> impl IntoElement {
		let job_running = self
			.current_job_snapshot()
			.is_some_and(|j| j.state == ForgeJobState::Running);
		let lib_badge = if self.library.is_empty() {
			None
		} else {
			Some(self.library.len().to_string())
		};
		let job_badge = if job_running {
			Some("1".to_owned())
		} else {
			None
		};

		let nav_row =
			|id: &'static str,
			 tab: NavTab,
			 label: &'static str,
			 badge: Option<String>,
			 cx: &mut Context<Self>| {
				let active = self.active_tab == tab;
				let mut row =
					div()
						.id(id)
						.w_full()
						.px(px(12.0))
						.py(px(10.0))
						.rounded(px(10.0))
						.cursor_pointer()
						.flex()
						.flex_row()
						.items_center()
						.justify_between()
						.bg(if active { p.accent_soft } else { p.bg_rail })
						.border_1()
						.border_color(if active { p.accent_border } else { p.bg_rail })
						.on_click(cx.listener(move |this, _, _, cx| {
							this.active_tab = tab;
							cx.notify();
						}))
						.child(
							div()
								.flex()
								.flex_row()
								.items_center()
								.gap(px(10.0))
								.child(div().w(px(4.0)).h(px(18.0)).rounded(px(999.0)).bg(
									if active {
										p.accent_primary
									} else {
										p.border_strong
									},
								))
								.child(
									div()
										.text_size(px(14.0))
										.font_weight(if active {
											FontWeight::SEMIBOLD
										} else {
											FontWeight::MEDIUM
										})
										.text_color(if active {
											p.accent_text
										} else {
											p.text_secondary
										})
										.child(label),
								),
						);
				if let Some(b) = badge {
					row = row.child(
						div()
							.px(px(8.0))
							.py(px(2.0))
							.rounded(px(999.0))
							.bg(if active {
								p.accent_primary
							} else {
								p.bg_elevated
							})
							.text_size(px(11.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(if active { p.accent_on } else { p.text_muted })
							.child(b),
					);
				}
				row
			};

		div()
			.w(px(232.0))
			.h_full()
			.px(px(14.0))
			.py(px(20.0))
			.bg(p.bg_rail)
			.border_r_1()
			.border_color(p.border_subtle)
			.flex()
			.flex_col()
			.justify_between()
			.child(
				div()
					.flex()
					.flex_col()
					.gap(px(6.0))
					.child(
						div()
							.px(px(6.0))
							.pb(px(6.0))
							.text_size(px(11.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_muted)
							.child("WORKSPACE"),
					)
					.child(nav_row("nav-forge", NavTab::Forge, "Forge", None, cx))
					.child(nav_row(
						"nav-library",
						NavTab::Library,
						"Library",
						lib_badge,
						cx,
					))
					.child(nav_row("nav-jobs", NavTab::Jobs, "Jobs", job_badge, cx))
					.child(nav_row(
						"nav-settings",
						NavTab::Settings,
						"Settings",
						None,
						cx,
					)),
			)
			.child(
				div()
					.p(px(14.0))
					.rounded(px(12.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.border_subtle)
					.flex()
					.flex_col()
					.gap(px(10.0))
					.child(
						div()
							.text_size(px(10.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_muted)
							.child("IN-GAME HOTKEYS"),
					)
					.child(hotkey_row(p, "F1", "FPS Counter"))
					.child(hotkey_row(p, "F10", "Tech HUD Menu"))
					.child(hotkey_row(p, "F11", "Fullscreen")),
			)
	}

	#[allow(clippy::too_many_lines)]
	fn render_forge_screen(&self, p: &ForgePalette, cx: &mut Context<Self>) -> impl IntoElement {
		let id_state = self.current_identify();
		let disc_ready = matches!(id_state, IdentifyState::Ready(_));
		let folder_ready = self.output_dir.is_some();
		let can_start = disc_ready && folder_ready;

		let step1_state = 1 + i32::from(disc_ready);
		let step2_state = if folder_ready {
			2
		} else {
			i32::from(disc_ready)
		};
		let step3_state = i32::from(can_start);

		let mut container = div()
			.w(px(860.0))
			.flex()
			.flex_col()
			.gap(px(22.0))
			.child(
				div()
					.flex()
					.flex_col()
					.gap(px(8.0))
					.child(
						div()
							.self_start()
							.px(px(11.0))
							.py(px(4.0))
							.rounded(px(999.0))
							.bg(p.accent_soft)
							.border_1()
							.border_color(p.accent_border)
							.text_size(px(11.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.accent_text)
							.child(if can_start {
								"READY TO FORGE  •  PLAYSTATION 2 -> WINDOWS 11"
							} else {
								"MOLTEN STATIC RECOMPILER  •  PS2 -> WINDOWS 11"
							}),
					)
					.child(
						div()
							.text_size(px(28.0))
							.font_weight(FontWeight::BOLD)
							.text_color(p.text_primary)
							.child(if can_start {
								"Ready to recompile"
							} else {
								"Forge a native PC executable"
							}),
					)
					.child(
						div()
							.text_size(px(14.0))
							.text_color(p.text_secondary)
							.child(if can_start {
								"Disc verified and output destination selected. Click Start to run static recompilation in the background."
							} else {
								"Select a PlayStation 2 disc image, choose where to save the native binary, and click Start to recompile in the background."
							}),
					),
			)
			.child(
				// 3-step horizontal forge stepper
				div()
					.w_full()
					.flex()
					.flex_row()
					.items_center()
					.gap(px(14.0))
					.child(step_pill(p, "1", "Upload ISO", step1_state))
					.child(div().flex_1().h(px(2.0)).bg(if disc_ready {
						p.accent_primary
					} else {
						p.border_subtle
					}))
					.child(step_pill(p, "2", "Output Folder", step2_state))
					.child(div().flex_1().h(px(2.0)).bg(if can_start {
						p.accent_primary
					} else {
						p.border_subtle
					}))
					.child(step_pill(p, "3", "Forge Native", step3_state)),
			);

		if let Some((msg, is_err)) = &self.banner_notice {
			container = container.child(
				div()
					.w_full()
					.px(px(16.0))
					.py(px(12.0))
					.rounded(px(12.0))
					.bg(if *is_err {
						p.status_err_soft
					} else {
						p.status_ok_soft
					})
					.border_1()
					.border_color(if *is_err { p.status_err } else { p.status_ok })
					.text_size(px(13.0))
					.font_weight(FontWeight::MEDIUM)
					.text_color(if *is_err { p.status_err } else { p.status_ok })
					.child(msg.clone()),
			);
		}

		// Step 1 Card: Select / Identified ISO
		let step1_card = match &id_state {
			IdentifyState::Ready(disc) => div()
				.w_full()
				.p(px(22.0))
				.rounded(px(16.0))
				.bg(p.bg_surface)
				.border_1()
				.border_color(p.accent_border)
				.flex()
				.flex_col()
				.gap(px(14.0))
				.child(
					div()
						.w_full()
						.flex()
						.flex_row()
						.items_center()
						.justify_between()
						.child(
							div()
								.flex()
								.flex_row()
								.items_center()
								.gap(px(16.0))
								.child(
									div()
										.w(px(58.0))
										.h(px(58.0))
										.rounded(px(14.0))
										.bg(p.accent_soft)
										.border_1()
										.border_color(p.accent_primary)
										.flex()
										.flex_col()
										.items_center()
										.justify_center()
										.child(
											div()
												.text_size(px(15.0))
												.font_weight(FontWeight::BOLD)
												.text_color(p.accent_text)
												.child("PS2"),
										)
										.child(
											div()
												.text_size(px(10.0))
												.font_weight(FontWeight::SEMIBOLD)
												.text_color(p.text_muted)
												.child(disc.format.to_uppercase()),
										),
								)
								.child(
									div()
										.flex()
										.flex_col()
										.gap(px(4.0))
										.child(
											div()
												.flex()
												.flex_row()
												.items_center()
												.gap(px(10.0))
												.child(
													div()
														.text_size(px(18.0))
														.font_weight(FontWeight::BOLD)
														.text_color(p.text_primary)
														.child(disc.title.clone()),
												)
												.child(
													div()
														.px(px(10.0))
														.py(px(3.0))
														.rounded(px(999.0))
														.bg(p.status_ok_soft)
														.text_size(px(11.0))
														.font_weight(FontWeight::SEMIBOLD)
														.text_color(p.status_ok)
														.child("Verified ISO"),
												),
										)
										.child(
											div()
												.text_size(px(12.0))
												.text_color(p.text_secondary)
												.child(format!(
													"{}   •   {}   •   {} ({})",
													disc.path.display(),
													format_bytes(disc.image_size_bytes),
													disc.game_id,
													disc.region
												)),
										),
								),
						)
						.child(
							div()
								.id("change-iso-btn")
								.px(px(14.0))
								.h(px(38.0))
								.rounded(px(10.0))
								.bg(p.bg_elevated)
								.border_1()
								.border_color(p.border_strong)
								.cursor_pointer()
								.flex()
								.items_center()
								.justify_center()
								.text_size(px(13.0))
								.font_weight(FontWeight::SEMIBOLD)
								.text_color(p.text_primary)
								.on_click(cx.listener(|this, _, _, cx| this.pick_iso_file(cx)))
								.child("Change ISO"),
						),
				)
				.child(
					div()
						.w_full()
						.flex()
						.flex_row()
						.gap(px(10.0))
						.child(meta_chip(
							p,
							"Main ELF",
							format!(
								"{} ({})",
								disc.boot_file,
								format_bytes(disc.boot_size_bytes)
							),
						))
						.child(meta_chip(
							p,
							"Architecture",
							"MIPS R5900 + VU0/VU1".to_owned(),
						))
						.child(meta_chip(
							p,
							"Video Standard",
							format!("{} • 60 FPS target", disc.video_mode),
						)),
				),
			other => {
				let (headline, subline) = match other {
					IdentifyState::Scanning(path) => (
						format!("Identifying {}...", path.display()),
						"Reading ISO 9660 SYSTEM.CNF and hashing disc image...".to_owned(),
					),
					IdentifyState::Error(err) => {
						("Disc could not be verified".to_owned(), err.clone())
					}
					IdentifyState::Idle | IdentifyState::Ready(_) => (
						"Select your PlayStation 2 .iso file".to_owned(),
						"Read-only — your original disc image is never modified".to_owned(),
					),
				};

				div()
					.w_full()
					.p(px(22.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.border_subtle)
					.flex()
					.flex_col()
					.gap(px(14.0))
					.child(
						div()
							.w_full()
							.flex()
							.flex_row()
							.items_center()
							.justify_between()
							.child(
								div()
									.text_size(px(16.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child("1. Select PS2 Disc Image"),
							)
							.child(
								div()
									.text_size(px(12.0))
									.text_color(p.text_muted)
									.child("Supported: .iso  .chd"),
							),
					)
					.child(
						div()
							.id("browse-iso-dropzone")
							.w_full()
							.py(px(30.0))
							.px(px(24.0))
							.rounded(px(14.0))
							.bg(p.bg_sunken)
							.border_2()
							.border_color(p.accent_primary)
							.cursor_pointer()
							.flex()
							.flex_col()
							.items_center()
							.justify_center()
							.gap(px(10.0))
							.on_click(cx.listener(|this, _, _, cx| this.pick_iso_file(cx)))
							.child(
								div()
									.w(px(50.0))
									.h(px(50.0))
									.rounded(px(14.0))
									.bg(p.accent_soft)
									.border_1()
									.border_color(p.accent_border)
									.flex()
									.items_center()
									.justify_center()
									.text_size(px(14.0))
									.font_weight(FontWeight::BOLD)
									.text_color(p.accent_text)
									.child("ISO"),
							)
							.child(
								div()
									.text_size(px(16.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child(headline),
							)
							.child(
								div()
									.text_size(px(13.0))
									.text_color(p.text_muted)
									.child(subline),
							)
							.child(
								div()
									.mt(px(4.0))
									.px(px(18.0))
									.h(px(40.0))
									.rounded(px(10.0))
									.bg(p.bg_elevated)
									.border_1()
									.border_color(p.border_strong)
									.flex()
									.items_center()
									.justify_center()
									.text_size(px(13.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child("Browse ISO File..."),
							),
					)
			}
		};

		// Step 2 Card: Output Folder
		let folder_display = self.output_dir.as_ref().map_or_else(
			|| "Choose destination folder on your PC...".to_owned(),
			|d| d.display().to_string(),
		);
		let step2_card = div()
			.w_full()
			.p(px(22.0))
			.rounded(px(16.0))
			.bg(p.bg_surface)
			.border_1()
			.border_color(p.border_subtle)
			.flex()
			.flex_col()
			.gap(px(12.0))
			.child(
				div()
					.w_full()
					.flex()
					.flex_row()
					.items_center()
					.justify_between()
					.child(
						div()
							.text_size(px(16.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_primary)
							.child("2. Output Folder for Native Executable"),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(if folder_ready {
								p.status_ok
							} else {
								p.text_muted
							})
							.child(if folder_ready {
								"Destination ready (Windows 11 x64 .exe)"
							} else {
								"Windows 11 x64 (.exe)"
							}),
					),
			)
			.child(
				div()
					.w_full()
					.flex()
					.flex_row()
					.items_center()
					.gap(px(12.0))
					.child(
						div()
							.flex_1()
							.h(px(44.0))
							.px(px(14.0))
							.rounded(px(10.0))
							.bg(p.bg_sunken)
							.border_1()
							.border_color(if folder_ready {
								p.border_strong
							} else {
								p.border_subtle
							})
							.flex()
							.items_center()
							.text_size(px(13.0))
							.text_color(if folder_ready {
								p.text_primary
							} else {
								p.text_muted
							})
							.child(folder_display),
					)
					.child(
						div()
							.id("select-output-folder-btn")
							.px(px(18.0))
							.h(px(44.0))
							.rounded(px(10.0))
							.bg(p.bg_elevated)
							.border_1()
							.border_color(p.border_strong)
							.cursor_pointer()
							.flex()
							.items_center()
							.justify_center()
							.text_size(px(13.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_primary)
							.on_click(cx.listener(|_this, _, _, cx| Self::pick_output_folder(cx)))
							.child(if folder_ready {
								"Change Folder"
							} else {
								"Select Folder"
							}),
					),
			);

		// Step 3 Card: Start Forge Action Bar
		let step3_card = div()
			.w_full()
			.px(px(24.0))
			.py(px(18.0))
			.rounded(px(16.0))
			.bg(if can_start {
				p.accent_soft
			} else {
				p.bg_surface
			})
			.border_2()
			.border_color(if can_start {
				p.accent_primary
			} else {
				p.border_subtle
			})
			.flex()
			.flex_row()
			.items_center()
			.justify_between()
			.gap(px(16.0))
			.child(
				div()
					.flex()
					.flex_col()
					.gap(px(4.0))
					.child(
						div()
							.text_size(px(15.0))
							.font_weight(FontWeight::BOLD)
							.text_color(p.text_primary)
							.child("Native Windows 11 Build Profile"),
					)
					.child(
						div()
							.text_size(px(12.0))
							.font_weight(FontWeight::MEDIUM)
							.text_color(if can_start {
								p.accent_text
							} else {
								p.text_secondary
							})
							.child(format!(
								"{} FPS pacing  •  10 desktop aspect ratios ({})  •  F10 Tech HUD  •  F11 Fullscreen  •  F1 FPS",
								if self.config.fps_target == 0 {
									"Unlimited".to_owned()
								} else {
									self.config.fps_target.to_string()
								},
								self.config.aspect.cli_word()
							)),
					),
			)
			.child(
				div()
					.id("start-forge-btn")
					.px(px(36.0))
					.h(px(46.0))
					.rounded(px(10.0))
					.cursor_pointer()
					.bg(if can_start {
						p.accent_primary
					} else {
						p.bg_elevated
					})
					.border_1()
					.border_color(if can_start {
						p.accent_primary
					} else {
						p.border_subtle
					})
					.flex()
					.items_center()
					.justify_center()
					.text_size(px(14.0))
					.font_weight(FontWeight::BOLD)
					.text_color(if can_start { p.accent_on } else { p.text_muted })
					.on_click(cx.listener(|this, _, _, cx| this.start_forge(cx)))
					.child(if can_start {
						"Start"
					} else {
						"Start Recompilation"
					}),
			);

		container
			.child(step1_card)
			.child(step2_card)
			.child(step3_card)
	}

	#[allow(clippy::too_many_lines)]
	fn render_jobs_screen(&self, p: &ForgePalette, cx: &mut Context<Self>) -> impl IntoElement {
		let Some(job) = self.current_job_snapshot() else {
			return div()
				.w(px(860.0))
				.p(px(36.0))
				.rounded(px(16.0))
				.bg(p.bg_surface)
				.border_1()
				.border_color(p.border_subtle)
				.flex()
				.flex_col()
				.items_center()
				.gap(px(12.0))
				.child(
					div()
						.text_size(px(20.0))
						.font_weight(FontWeight::BOLD)
						.text_color(p.text_primary)
						.child("No active background jobs"),
				)
				.child(
					div()
						.text_size(px(14.0))
						.text_color(p.text_secondary)
						.child(
							"Go to Forge, select a PS2 .iso disc image and output folder, then click Start.",
						),
				)
				.child(
					div()
						.id("jobs-go-forge-btn")
						.mt(px(6.0))
						.px(px(20.0))
						.h(px(42.0))
						.rounded(px(10.0))
						.bg(p.accent_primary)
						.cursor_pointer()
						.flex()
						.items_center()
						.justify_center()
						.text_size(px(14.0))
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(p.accent_on)
						.on_click(cx.listener(|this, _, _, cx| {
							this.active_tab = NavTab::Forge;
							cx.notify();
						}))
						.child("Open Forge"),
				);
		};

		let elapsed = job
			.finished_elapsed
			.unwrap_or_else(|| job.started_at.elapsed());
		let done_count = job
			.stages
			.iter()
			.filter(|s| **s == StageProgress::Done)
			.count();
		#[allow(clippy::cast_precision_loss, reason = "small stage count 0..=6")]
		let fill_px = (done_count as f32 / 6.0) * 812.0;

		let status_pill = match job.state {
			ForgeJobState::Running => format!(
				"FORGING IN BACKGROUND  •  STAGE {} OF 6",
				job.current_stage + 1
			),
			ForgeJobState::Succeeded => "FORGE COMPLETE  •  NATIVE BINARY READY".to_owned(),
			ForgeJobState::Failed => "FORGE FAILED".to_owned(),
			ForgeJobState::Cancelled => "FORGE CANCELLED".to_owned(),
		};

		let mut stage_list = div().w_full().flex().flex_col().gap(px(8.0));
		for (idx, label) in STAGE_LABELS.iter().enumerate() {
			let st = job.stages[idx];
			let dot_c = match st {
				StageProgress::Done => p.status_ok,
				StageProgress::Running => p.accent_primary,
				StageProgress::Failed => p.status_err,
				StageProgress::Pending => p.border_strong,
			};
			let time_lbl = match (st, job.stage_durations[idx]) {
				(_, Some(d)) => format_elapsed(d),
				(StageProgress::Running, None) => "Running...".to_owned(),
				(StageProgress::Failed, None) => "Failed".to_owned(),
				_ => "Pending".to_owned(),
			};
			stage_list = stage_list.child(
				div()
					.w_full()
					.px(px(14.0))
					.py(px(10.0))
					.rounded(px(10.0))
					.bg(if st == StageProgress::Running {
						p.accent_soft
					} else {
						p.bg_sunken
					})
					.border_1()
					.border_color(if st == StageProgress::Running {
						p.accent_border
					} else {
						p.border_subtle
					})
					.flex()
					.flex_row()
					.items_center()
					.justify_between()
					.child(
						div()
							.flex()
							.flex_row()
							.items_center()
							.gap(px(10.0))
							.child(div().w(px(8.0)).h(px(8.0)).rounded(px(999.0)).bg(dot_c))
							.child(
								div()
									.text_size(px(13.0))
									.font_weight(if st == StageProgress::Running {
										FontWeight::SEMIBOLD
									} else {
										FontWeight::MEDIUM
									})
									.text_color(if st == StageProgress::Pending {
										p.text_muted
									} else {
										p.text_primary
									})
									.child(*label),
							),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(if st == StageProgress::Running {
								p.accent_text
							} else {
								p.text_muted
							})
							.child(time_lbl),
					),
			);
		}

		let mut log_box = div()
			.w_full()
			.p(px(16.0))
			.rounded(px(14.0))
			.bg(p.bg_sunken)
			.border_1()
			.border_color(p.border_subtle)
			.flex()
			.flex_col()
			.gap(px(5.0))
			.child(
				div()
					.text_size(px(11.0))
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(p.text_muted)
					.child("LIVE ENGINE OUTPUT"),
			);
		let tail_start = job.logs.len().saturating_sub(8);
		for line in &job.logs[tail_start..] {
			log_box = log_box.child(
				div()
					.text_size(px(12.0))
					.text_color(p.text_secondary)
					.child(line.clone()),
			);
		}

		let right_action = if job.state == ForgeJobState::Running {
			div()
				.id("cancel-forge-btn")
				.px(px(18.0))
				.h(px(42.0))
				.rounded(px(10.0))
				.bg(p.status_err_soft)
				.border_1()
				.border_color(p.status_err)
				.cursor_pointer()
				.flex()
				.items_center()
				.justify_center()
				.text_size(px(13.0))
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(p.status_err)
				.on_click(cx.listener(|this, _, _, cx| {
					if let Some(j) = &this.active_job {
						j.cancel();
					}
					cx.notify();
				}))
				.child("Cancel")
		} else if job.state == ForgeJobState::Succeeded {
			div()
				.id("jobs-open-library-btn")
				.px(px(18.0))
				.h(px(42.0))
				.rounded(px(10.0))
				.bg(p.accent_primary)
				.cursor_pointer()
				.flex()
				.items_center()
				.justify_center()
				.text_size(px(13.0))
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(p.accent_on)
				.on_click(cx.listener(|this, _, _, cx| {
					this.active_tab = NavTab::Library;
					cx.notify();
				}))
				.child("Open in Library")
		} else {
			div()
				.id("jobs-back-forge-btn")
				.px(px(18.0))
				.h(px(42.0))
				.rounded(px(10.0))
				.bg(p.bg_elevated)
				.border_1()
				.border_color(p.border_strong)
				.cursor_pointer()
				.flex()
				.items_center()
				.justify_center()
				.text_size(px(13.0))
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(p.text_primary)
				.on_click(cx.listener(|this, _, _, cx| {
					this.active_tab = NavTab::Forge;
					cx.notify();
				}))
				.child("Back to Forge")
		};

		div()
			.w(px(860.0))
			.flex()
			.flex_col()
			.gap(px(20.0))
			.child(
				div()
					.w_full()
					.flex()
					.flex_row()
					.items_center()
					.justify_between()
					.child(
						div()
							.flex()
							.flex_col()
							.gap(px(6.0))
							.child(
								div()
									.self_start()
									.px(px(11.0))
									.py(px(4.0))
									.rounded(px(999.0))
									.bg(p.accent_soft)
									.border_1()
									.border_color(p.accent_border)
									.text_size(px(11.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.accent_text)
									.child(status_pill),
							)
							.child(
								div()
									.text_size(px(26.0))
									.font_weight(FontWeight::BOLD)
									.text_color(p.text_primary)
									.child(format!("Forging {}", job.title)),
							)
							.child(
								div()
									.text_size(px(12.0))
									.text_color(p.text_muted)
									.child(format!("Output: {}", job.output_dir.display())),
							),
					)
					.child(
						div()
							.flex()
							.flex_row()
							.items_center()
							.gap(px(12.0))
							.child(
								div()
									.px(px(14.0))
									.py(px(8.0))
									.rounded(px(10.0))
									.bg(p.bg_surface)
									.border_1()
									.border_color(p.border_subtle)
									.flex()
									.flex_col()
									.items_end()
									.child(
										div()
											.text_size(px(10.0))
											.font_weight(FontWeight::SEMIBOLD)
											.text_color(p.text_muted)
											.child("ELAPSED"),
									)
									.child(
										div()
											.text_size(px(18.0))
											.font_weight(FontWeight::BOLD)
											.text_color(p.accent_text)
											.child(format_elapsed(elapsed)),
									),
							)
							.child(right_action),
					),
			)
			.child(
				div()
					.w_full()
					.p(px(22.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.accent_border)
					.flex()
					.flex_col()
					.gap(px(14.0))
					.child(
						div()
							.w_full()
							.flex()
							.flex_row()
							.items_center()
							.justify_between()
							.child(
								div()
									.text_size(px(13.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child(job.stage_detail.clone()),
							)
							.child(
								div()
									.text_size(px(13.0))
									.font_weight(FontWeight::BOLD)
									.text_color(p.accent_text)
									.child(format!("Stage {} / 6", job.current_stage + 1)),
							),
					)
					.child(
						div()
							.w_full()
							.h(px(10.0))
							.rounded(px(999.0))
							.bg(p.bg_sunken)
							.overflow_hidden()
							.child(
								div()
									.w(px(fill_px.max(40.0)))
									.h(px(10.0))
									.rounded(px(999.0))
									.bg(p.accent_primary),
							),
					)
					.child(stage_list),
			)
			.child(log_box)
	}

	#[allow(clippy::too_many_lines)]
	fn render_library_screen(&self, p: &ForgePalette, cx: &mut Context<Self>) -> impl IntoElement {
		let total = self.library.len();
		let ready_count = self.library.iter().filter(|g| g.exe_path.is_file()).count();

		let filter_pill =
			|id: &'static str, f: LibraryFilter, label: String, cx: &mut Context<Self>| {
				let act = self.library_filter == f;
				div()
					.id(id)
					.px(px(14.0))
					.py(px(6.0))
					.rounded(px(999.0))
					.cursor_pointer()
					.bg(if act { p.accent_primary } else { p.bg_surface })
					.border_1()
					.border_color(if act {
						p.accent_primary
					} else {
						p.border_subtle
					})
					.text_size(px(12.0))
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(if act { p.accent_on } else { p.text_secondary })
					.on_click(cx.listener(move |this, _, _, cx| {
						this.library_filter = f;
						cx.notify();
					}))
					.child(label)
			};

		let mut grid = div().w_full().flex().flex_row().flex_wrap().gap(px(18.0));
		for (idx, game) in self.library.iter().enumerate() {
			let ready = game.exe_path.is_file();
			if self.library_filter == LibraryFilter::Ready && !ready {
				continue;
			}
			let selected = idx == self.selected_game_idx;
			let game_for_play = game.clone();
			let folder_for_open = game.output_dir.clone();

			grid = grid.child(
				div()
					.id(("game-card", idx))
					.w(px(330.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_2()
					.border_color(if selected {
						p.accent_border
					} else {
						p.border_subtle
					})
					.overflow_hidden()
					.flex()
					.flex_col()
					.on_click(cx.listener(move |this, _, _, cx| {
						this.selected_game_idx = idx;
						cx.notify();
					}))
					.child(
						div()
							.w_full()
							.h(px(164.0))
							.p(px(18.0))
							.bg(p.cover_tint)
							.flex()
							.flex_col()
							.justify_between()
							.child(
								div()
									.w_full()
									.flex()
									.flex_row()
									.items_center()
									.justify_between()
									.child(
										div()
											.px(px(9.0))
											.py(px(3.0))
											.rounded(px(999.0))
											.bg(p.bg_surface)
											.border_1()
											.border_color(p.border_subtle)
											.text_size(px(11.0))
											.font_weight(FontWeight::SEMIBOLD)
											.text_color(p.text_primary)
											.child("PS2"),
									)
									.child(
										div()
											.px(px(9.0))
											.py(px(3.0))
											.rounded(px(999.0))
											.bg(if ready {
												p.status_ok_soft
											} else {
												p.status_warn_soft
											})
											.text_size(px(11.0))
											.font_weight(FontWeight::SEMIBOLD)
											.text_color(if ready {
												p.status_ok
											} else {
												p.status_warn
											})
											.child(if ready {
												"Ready to Play"
											} else {
												"Binary Missing"
											}),
									),
							)
							.child(
								div()
									.flex()
									.flex_col()
									.gap(px(2.0))
									.child(
										div()
											.text_size(px(11.0))
											.font_weight(FontWeight::SEMIBOLD)
											.text_color(p.accent_text)
											.child(game.game_id.clone()),
									)
									.child(
										div()
											.text_size(px(19.0))
											.font_weight(FontWeight::BOLD)
											.text_color(p.text_primary)
											.child(game.title.clone()),
									),
							),
					)
					.child(
						div()
							.p(px(18.0))
							.flex()
							.flex_col()
							.gap(px(12.0))
							.child(
								div()
									.text_size(px(13.0))
									.font_weight(FontWeight::MEDIUM)
									.text_color(p.text_secondary)
									.child(format!(
										"{} FPS  •  {}  •  {}",
										if self.config.fps_target == 0 {
											"Uncapped".to_owned()
										} else {
											self.config.fps_target.to_string()
										},
										self.config.aspect.cli_word(),
										game.region
									)),
							)
							.child(
								div()
									.text_size(px(11.0))
									.text_color(p.text_muted)
									.child(game.output_dir.display().to_string()),
							)
							.child(
								div()
									.w_full()
									.flex()
									.flex_row()
									.gap(px(10.0))
									.child(
										div()
											.id(("play-game-btn", idx))
											.flex_1()
											.h(px(40.0))
											.rounded(px(10.0))
											.bg(p.accent_primary)
											.cursor_pointer()
											.flex()
											.items_center()
											.justify_center()
											.text_size(px(14.0))
											.font_weight(FontWeight::SEMIBOLD)
											.text_color(p.accent_on)
											.on_click(cx.listener(move |this, _, _, cx| {
												match launch_forged_game(
													&game_for_play,
													&this.config,
												) {
													Ok(()) => {
														this.banner_notice = Some((
															format!(
																"Launched {} natively (F10 = HUD, F11 = Fullscreen, F1 = FPS)",
																game_for_play.title
															),
															false,
														));
													}
													Err(err) => {
														this.banner_notice = Some((err, true));
													}
												}
												cx.notify();
											}))
											.child("Play"),
									)
									.child(
										div()
											.id(("open-folder-btn", idx))
											.px(px(14.0))
											.h(px(40.0))
											.rounded(px(10.0))
											.bg(p.bg_elevated)
											.border_1()
											.border_color(p.border_strong)
											.cursor_pointer()
											.flex()
											.items_center()
											.justify_center()
											.text_size(px(13.0))
											.font_weight(FontWeight::SEMIBOLD)
											.text_color(p.text_primary)
											.on_click(cx.listener(move |_, _, _, _| {
												open_folder_in_explorer(&folder_for_open);
											}))
											.child("Folder"),
									),
							),
					),
			);
		}

		let mut page = div()
			.w_full()
			.flex()
			.flex_col()
			.gap(px(20.0))
			.child(
				div()
					.w_full()
					.flex()
					.flex_row()
					.items_center()
					.justify_between()
					.child(
						div()
							.flex()
							.flex_col()
							.gap(px(4.0))
							.child(
								div()
									.text_size(px(28.0))
									.font_weight(FontWeight::BOLD)
									.text_color(p.text_primary)
									.child("Library"),
							)
							.child(
								div()
									.text_size(px(14.0))
									.text_color(p.text_secondary)
									.child(
										"Native Windows 11 executables forged from your PlayStation 2 discs",
									),
							),
					)
					.child(
						div()
							.id("lib-forge-new-btn")
							.px(px(18.0))
							.h(px(42.0))
							.rounded(px(10.0))
							.bg(p.accent_primary)
							.cursor_pointer()
							.flex()
							.items_center()
							.justify_center()
							.text_size(px(13.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.accent_on)
							.on_click(cx.listener(|this, _, _, cx| {
								this.active_tab = NavTab::Forge;
								cx.notify();
							}))
							.child("+ Forge New ISO"),
					),
			)
			.child(
				div()
					.flex()
					.flex_row()
					.gap(px(8.0))
					.child(filter_pill(
						"f-all",
						LibraryFilter::All,
						format!("All ({total})"),
						cx,
					))
					.child(filter_pill(
						"f-ps2",
						LibraryFilter::Ps2,
						format!("PlayStation 2 ({total})"),
						cx,
					))
					.child(filter_pill(
						"f-ready",
						LibraryFilter::Ready,
						format!("Ready to Play ({ready_count})"),
						cx,
					)),
			);

		if let Some((msg, is_err)) = &self.banner_notice {
			page = page.child(
				div()
					.w_full()
					.px(px(16.0))
					.py(px(12.0))
					.rounded(px(12.0))
					.bg(if *is_err {
						p.status_err_soft
					} else {
						p.status_ok_soft
					})
					.border_1()
					.border_color(if *is_err { p.status_err } else { p.status_ok })
					.text_size(px(13.0))
					.text_color(if *is_err { p.status_err } else { p.status_ok })
					.child(msg.clone()),
			);
		}

		if self.library.is_empty() {
			page = page.child(
				div()
					.w_full()
					.p(px(36.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.border_subtle)
					.flex()
					.flex_col()
					.items_center()
					.gap(px(10.0))
					.child(
						div()
							.text_size(px(18.0))
							.font_weight(FontWeight::BOLD)
							.text_color(p.text_primary)
							.child("No forged games yet"),
					)
					.child(
						div()
							.text_size(px(14.0))
							.text_color(p.text_secondary)
							.child(
								"Click '+ Forge New ISO' to recompile a PlayStation 2 disc image natively for Windows 11.",
							),
					),
			);
		} else {
			page = page.child(grid);
		}

		page.child(
			div()
				.w_full()
				.px(px(22.0))
				.py(px(16.0))
				.rounded(px(14.0))
				.bg(p.bg_surface)
				.border_1()
				.border_color(p.border_subtle)
				.flex()
				.flex_row()
				.items_center()
				.justify_between()
				.child(
					div()
						.flex()
						.flex_col()
						.gap(px(3.0))
						.child(
							div()
								.text_size(px(14.0))
								.font_weight(FontWeight::SEMIBOLD)
								.text_color(p.text_primary)
								.child("Native Runtime Controls"),
						)
						.child(
							div()
								.text_size(px(12.0))
								.text_color(p.text_secondary)
								.child("60 FPS frame pacing • 10 aspect ratios (16:9, 21:9, 32:9, 16:10, 4:3, 5:4, 3:2, 24:10, 32:10, 17:9) • F10 HUD • F11 Fullscreen • F1 FPS"),
						),
				)
				.child(
					div()
						.id("lib-open-settings-btn")
						.px(px(16.0))
						.h(px(38.0))
						.rounded(px(10.0))
						.bg(p.bg_elevated)
						.border_1()
						.border_color(p.border_strong)
						.cursor_pointer()
						.flex()
						.items_center()
						.justify_center()
						.text_size(px(13.0))
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(p.text_primary)
						.on_click(cx.listener(|this, _, _, cx| {
							this.active_tab = NavTab::Settings;
							cx.notify();
						}))
						.child("Open Settings"),
				),
		)
	}

	#[allow(clippy::too_many_lines)]
	fn render_settings_screen(&self, p: &ForgePalette, cx: &mut Context<Self>) -> impl IntoElement {
		let mut aspect_wrap = div().w_full().flex().flex_row().flex_wrap().gap(px(8.0));
		for (i, preset) in AspectRatioPreset::ALL.iter().enumerate() {
			let preset_val = *preset;
			let active = self.config.aspect == preset_val;
			aspect_wrap = aspect_wrap.child(
				div()
					.id(("aspect-btn", i))
					.px(px(12.0))
					.py(px(7.0))
					.rounded(px(8.0))
					.cursor_pointer()
					.bg(if active {
						p.accent_primary
					} else {
						p.bg_sunken
					})
					.border_1()
					.border_color(if active {
						p.accent_primary
					} else {
						p.border_subtle
					})
					.text_size(px(12.0))
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(if active {
						p.accent_on
					} else {
						p.text_secondary
					})
					.on_click(cx.listener(move |this, _, _, cx| {
						this.config.aspect = preset_val;
						save_config(&this.data_dir, &this.config);
						cx.notify();
					}))
					.child(preset_val.label()),
			);
		}

		let mut fps_row = div().flex().flex_row().gap(px(8.0));
		for (i, (val, lbl)) in [
			(60u32, "60 FPS (Default)"),
			(30, "30 FPS"),
			(120, "120 FPS"),
			(0, "Unlimited"),
		]
		.iter()
		.enumerate()
		{
			let target_val = *val;
			let active = self.config.fps_target == target_val;
			fps_row = fps_row.child(
				div()
					.id(("fps-btn", i))
					.px(px(14.0))
					.py(px(8.0))
					.rounded(px(8.0))
					.cursor_pointer()
					.bg(if active {
						p.accent_primary
					} else {
						p.bg_sunken
					})
					.border_1()
					.border_color(if active {
						p.accent_primary
					} else {
						p.border_subtle
					})
					.text_size(px(12.0))
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(if active {
						p.accent_on
					} else {
						p.text_secondary
					})
					.on_click(cx.listener(move |this, _, _, cx| {
						this.config.fps_target = target_val;
						save_config(&this.data_dir, &this.config);
						cx.notify();
					}))
					.child(*lbl),
			);
		}

		let mut scale_row = div().flex().flex_row().gap(px(8.0));
		for (i, (val, lbl)) in [
			(1u32, "1x (480p • 60 FPS)"),
			(2, "2x (720p)"),
			(3, "3x (1080p)"),
			(4, "4x (4K)"),
		]
		.iter()
		.enumerate()
		{
			let scale_val = *val;
			let active = self.config.scale == scale_val;
			scale_row = scale_row.child(
				div()
					.id(("scale-btn", i))
					.px(px(14.0))
					.py(px(8.0))
					.rounded(px(8.0))
					.cursor_pointer()
					.bg(if active {
						p.accent_primary
					} else {
						p.bg_sunken
					})
					.border_1()
					.border_color(if active {
						p.accent_primary
					} else {
						p.border_subtle
					})
					.text_size(px(12.0))
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(if active {
						p.accent_on
					} else {
						p.text_secondary
					})
					.on_click(cx.listener(move |this, _, _, cx| {
						this.config.scale = scale_val;
						save_config(&this.data_dir, &this.config);
						cx.notify();
					}))
					.child(*lbl),
			);
		}

		let mut backend_row = div().flex().flex_row().gap(px(8.0));
		for (i, (val, lbl)) in [("vulkan", "Vulkan (Recommended)"), ("dx12", "Direct3D 12")]
			.iter()
			.enumerate()
		{
			let backend_val = (*val).to_owned();
			let active = self.config.backend == *val;
			backend_row = backend_row.child(
				div()
					.id(("backend-btn", i))
					.px(px(14.0))
					.py(px(8.0))
					.rounded(px(8.0))
					.cursor_pointer()
					.bg(if active {
						p.accent_primary
					} else {
						p.bg_sunken
					})
					.border_1()
					.border_color(if active {
						p.accent_primary
					} else {
						p.border_subtle
					})
					.text_size(px(12.0))
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(if active {
						p.accent_on
					} else {
						p.text_secondary
					})
					.on_click(cx.listener(move |this, _, _, cx| {
						backend_val.clone_into(&mut this.config.backend);
						save_config(&this.data_dir, &this.config);
						cx.notify();
					}))
					.child(*lbl),
			);
		}

		div()
			.w(px(860.0))
			.flex()
			.flex_col()
			.gap(px(18.0))
			.child(
				div()
					.flex()
					.flex_col()
					.gap(px(4.0))
					.child(
						div()
							.text_size(px(28.0))
							.font_weight(FontWeight::BOLD)
							.text_color(p.text_primary)
							.child("Settings"),
					)
					.child(
						div()
							.text_size(px(14.0))
							.text_color(p.text_secondary)
							.child("Default launch options applied to native Windows 11 builds (also adjustable live via F10 HUD)."),
					),
			)
			.child(
				div()
					.w_full()
					.p(px(20.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.border_subtle)
					.flex()
					.flex_col()
					.gap(px(12.0))
					.child(
						div()
							.text_size(px(15.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_primary)
							.child("Desktop Monitor Aspect Ratio (10 Presets + Auto)"),
					)
					.child(aspect_wrap),
			)
			.child(
				div()
					.w_full()
					.p(px(20.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.border_subtle)
					.flex()
					.flex_col()
					.gap(px(16.0))
					.child(
						div()
							.flex()
							.flex_col()
							.gap(px(8.0))
							.child(
								div()
									.text_size(px(14.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child("Frame Rate Pacing"),
							)
							.child(fps_row),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.gap(px(8.0))
							.child(
								div()
									.text_size(px(14.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child("Internal Resolution Scale"),
							)
							.child(scale_row),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.gap(px(8.0))
							.child(
								div()
									.text_size(px(14.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child("GPU Graphics Backend"),
							)
							.child(backend_row),
					),
			)
			.child(
				div()
					.w_full()
					.p(px(20.0))
					.rounded(px(16.0))
					.bg(p.bg_surface)
					.border_1()
					.border_color(p.border_subtle)
					.flex()
					.flex_row()
					.items_center()
					.justify_between()
					.child(
						div()
							.flex()
							.flex_row()
							.gap(px(12.0))
							.child(
								div()
									.id("toggle-fullscreen-cfg")
									.px(px(14.0))
									.py(px(8.0))
									.rounded(px(8.0))
									.cursor_pointer()
									.bg(if self.config.fullscreen {
										p.accent_primary
									} else {
										p.bg_sunken
									})
									.border_1()
									.border_color(if self.config.fullscreen {
										p.accent_primary
									} else {
										p.border_subtle
									})
									.text_size(px(12.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(if self.config.fullscreen {
										p.accent_on
									} else {
										p.text_secondary
									})
									.on_click(cx.listener(|this, _, _, cx| {
										this.config.fullscreen = !this.config.fullscreen;
										save_config(&this.data_dir, &this.config);
										cx.notify();
									}))
									.child(if self.config.fullscreen {
										"Start Fullscreen (F11): ON"
									} else {
										"Start Fullscreen (F11): OFF"
									}),
							)
							.child(
								div()
									.id("toggle-fps-cfg")
									.px(px(14.0))
									.py(px(8.0))
									.rounded(px(8.0))
									.cursor_pointer()
									.bg(if self.config.show_fps {
										p.accent_primary
									} else {
										p.bg_sunken
									})
									.border_1()
									.border_color(if self.config.show_fps {
										p.accent_primary
									} else {
										p.border_subtle
									})
									.text_size(px(12.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(if self.config.show_fps {
										p.accent_on
									} else {
										p.text_secondary
									})
									.on_click(cx.listener(|this, _, _, cx| {
										this.config.show_fps = !this.config.show_fps;
										save_config(&this.data_dir, &this.config);
										cx.notify();
									}))
									.child(if self.config.show_fps {
										"Show FPS Counter (F1): ON"
									} else {
										"Show FPS Counter (F1): OFF"
									}),
							),
					)
					.child(
						div()
							.text_size(px(12.0))
							.text_color(p.text_muted)
							.child(format!("Data: {}", self.data_dir.display())),
					),
			)
			.child(self.render_controllers_card(p, cx))
	}

	fn render_controllers_card(
		&self,
		p: &ForgePalette,
		cx: &mut Context<Self>,
	) -> impl IntoElement {
		let pads = self
			.controllers
			.lock()
			.map_or_else(|_| Vec::new(), |g| g.clone());
		let mut list = div().w_full().flex().flex_col().gap(px(8.0));
		if pads.is_empty() {
			list = list.child(
				div()
					.text_size(px(13.0))
					.text_color(p.text_muted)
					.child("No USB/Bluetooth controller detected yet. Plug in a PS4 DualShock 4, PS5 DualSense, or Xbox controller and click Refresh."),
			);
		} else {
			for pad in &pads {
				list =
					list.child(
						div()
							.w_full()
							.px(px(12.0))
							.py(px(8.0))
							.rounded(px(8.0))
							.bg(p.bg_sunken)
							.border_1()
							.border_color(p.border_subtle)
							.flex()
							.flex_row()
							.items_center()
							.justify_between()
							.child(
								div()
									.text_size(px(13.0))
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(p.text_primary)
									.child(format!(
										"Port {}  •  {} ({})",
										pad.port + 1,
										pad.kind.display_name(),
										pad.name
									)),
							)
							.child(div().text_size(px(11.0)).text_color(p.accent_text).child(
								format!("VID {:04X} : PID {:04X}", pad.vendor_id, pad.product_id),
							)),
					);
			}
		}

		div()
			.w_full()
			.p(px(20.0))
			.rounded(px(16.0))
			.bg(p.bg_surface)
			.border_1()
			.border_color(p.border_subtle)
			.flex()
			.flex_col()
			.gap(px(12.0))
			.child(
				div()
					.w_full()
					.flex()
					.flex_row()
					.items_center()
					.justify_between()
					.child(
						div()
							.text_size(px(15.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_primary)
							.child("Native Controllers (PS4 DualShock 4 • PS5 DualSense • Xbox)"),
					)
					.child(
						div()
							.id("refresh-controllers-btn")
							.px(px(14.0))
							.py(px(6.0))
							.rounded(px(8.0))
							.bg(p.bg_elevated)
							.border_1()
							.border_color(p.border_strong)
							.cursor_pointer()
							.text_size(px(12.0))
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(p.text_primary)
							.on_click(cx.listener(|this, _, _, cx| {
								spawn_controller_scan(Arc::clone(&this.controllers));
								cx.notify();
							}))
							.child("Refresh Controllers"),
					),
			)
			.child(list)
	}
}

fn spawn_controller_scan(slot: Arc<Mutex<Vec<ConnectedController>>>) {
	std::thread::spawn(move || {
		let found = discover_connected();
		if let Ok(mut guard) = slot.lock() {
			*guard = found;
		}
	});
}

impl Render for ReforgeonApp {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let p = ForgePalette::for_mode(self.config.theme);

		let main_content = match self.active_tab {
			NavTab::Forge => div()
				.flex_1()
				.h_full()
				.p(px(36.0))
				.flex()
				.flex_col()
				.items_center()
				.child(self.render_forge_screen(&p, cx)),
			NavTab::Jobs => div()
				.flex_1()
				.h_full()
				.p(px(36.0))
				.flex()
				.flex_col()
				.items_center()
				.child(self.render_jobs_screen(&p, cx)),
			NavTab::Library => div()
				.flex_1()
				.h_full()
				.p(px(36.0))
				.flex()
				.flex_col()
				.items_start()
				.child(self.render_library_screen(&p, cx)),
			NavTab::Settings => div()
				.flex_1()
				.h_full()
				.p(px(36.0))
				.flex()
				.flex_col()
				.items_center()
				.child(self.render_settings_screen(&p, cx)),
		};

		div()
			.size_full()
			.flex()
			.flex_col()
			.bg(p.bg_base)
			.text_color(p.text_primary)
			.child(self.render_topbar(&p, cx))
			.child(
				div()
					.flex_1()
					.w_full()
					.flex()
					.flex_row()
					.child(self.render_sidebar(&p, cx))
					.child(main_content),
			)
	}
}

fn hotkey_row(p: &ForgePalette, key: &'static str, desc: &'static str) -> impl IntoElement {
	div()
		.w_full()
		.flex()
		.flex_row()
		.items_center()
		.justify_between()
		.child(
			div()
				.px(px(7.0))
				.py(px(2.0))
				.rounded(px(5.0))
				.bg(p.bg_elevated)
				.border_1()
				.border_color(p.border_subtle)
				.text_size(px(11.0))
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(p.accent_text)
				.child(key),
		)
		.child(
			div()
				.text_size(px(12.0))
				.text_color(p.text_secondary)
				.child(desc),
		)
}

fn step_pill(
	p: &ForgePalette,
	num: &'static str,
	label: &'static str,
	state: i32,
) -> impl IntoElement {
	let (bg, fg, tc, text) = match state {
		2 => (p.status_ok, p.accent_on, p.text_primary, "OK"),
		1 => (p.accent_primary, p.accent_on, p.text_primary, num),
		_ => (p.bg_elevated, p.text_muted, p.text_muted, num),
	};
	div()
		.flex()
		.flex_row()
		.items_center()
		.gap(px(9.0))
		.child(
			div()
				.w(px(28.0))
				.h(px(28.0))
				.rounded(px(999.0))
				.bg(bg)
				.flex()
				.items_center()
				.justify_center()
				.text_size(px(11.0))
				.font_weight(FontWeight::BOLD)
				.text_color(fg)
				.child(text),
		)
		.child(
			div()
				.text_size(px(13.0))
				.font_weight(if state > 0 {
					FontWeight::SEMIBOLD
				} else {
					FontWeight::MEDIUM
				})
				.text_color(tc)
				.child(label),
		)
}

fn meta_chip(p: &ForgePalette, key: &'static str, val: String) -> impl IntoElement {
	div()
		.flex_1()
		.px(px(14.0))
		.py(px(10.0))
		.rounded(px(10.0))
		.bg(p.bg_sunken)
		.border_1()
		.border_color(p.border_subtle)
		.flex()
		.flex_col()
		.gap(px(2.0))
		.child(
			div()
				.text_size(px(11.0))
				.font_weight(FontWeight::MEDIUM)
				.text_color(p.text_muted)
				.child(key),
		)
		.child(
			div()
				.text_size(px(13.0))
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(p.text_primary)
				.child(val),
		)
}

/// Scans the local `out/` folder (if present) for any previously forged native build manifest
/// (`native-recomp-report.json`) when the launcher library is empty.
fn auto_discover_existing_build(data_dir: &std::path::Path, library: &mut Vec<ForgedGame>) {
	if !library.is_empty() {
		return;
	}
	let Ok(cwd) = std::env::current_dir() else {
		return;
	};
	let out_root = cwd.join("out");
	let Ok(entries) = std::fs::read_dir(&out_root) else {
		return;
	};
	for entry in entries.flatten() {
		let dir = entry.path();
		if !dir.is_dir() {
			continue;
		}
		let report_path = dir.join("native-recomp-report.json");
		let Ok(raw) = std::fs::read_to_string(&report_path) else {
			continue;
		};
		let Ok(report) = serde_json::from_str::<reforgeon_core::ps2::NativeRecompReport>(&raw)
		else {
			continue;
		};
		let Some(exe_path) = report.executable_path.filter(|p| p.is_file()) else {
			continue;
		};
		let title = exe_path
			.file_stem()
			.and_then(|s| s.to_str())
			.unwrap_or(&report.game_id)
			.to_owned();
		let memcard_path = dir.join(format!("{}.ps2", report.game_id.to_ascii_lowercase()));
		library.push(ForgedGame {
			game_id: report.game_id,
			title,
			region: "NTSC-U".to_owned(),
			boot_file: report.boot_file,
			iso_path: PathBuf::new(),
			output_dir: dir,
			exe_path,
			memcard_path,
			size_bytes: 0,
		});
	}
	if !library.is_empty() {
		save_forged_library(data_dir, library);
	}
}

/// Opens the native GPUI Kit window and runs the desktop event loop.
pub fn run_launcher(core: Arc<Core>, data_dir: PathBuf) {
	let app = gpui_kit::application();
	app.run(move |cx: &mut App| {
		gpui_kit::init(cx);
		let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
		cx.open_window(
			WindowOptions {
				window_bounds: Some(WindowBounds::Windowed(bounds)),
				titlebar: Some(TitlebarOptions {
					title: Some(SharedString::from("REFORGEON — Native Console Recompiler")),
					..Default::default()
				}),
				..Default::default()
			},
			move |window, cx| {
				let view = cx.new(|cx| ReforgeonApp::new(Arc::clone(&core), data_dir.clone(), cx));
				cx.new(|cx| Root::new(view, window, cx))
			},
		)
		.detach();
	});
}
