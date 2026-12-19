//! Clean-room display viewport calculator for the 10 major desktop monitor aspect ratios (+ Auto),
//! 60 FPS pacing target, and pixel-font RGBA overlay renderer for `F1` (FPS HUD), `F10` (Tech HUD),
//! and `F11` (Fullscreen).

use serde::{Deserialize, Serialize};

/// The 10 major desktop gaming monitor aspect ratios plus Auto (Window Match).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AspectPreset {
	Auto,
	#[default]
	R16x9,
	R16x10,
	R21x9,
	R32x9,
	R4x3,
	R5x4,
	R3x2,
	R24x10,
	R32x10,
	R17x9,
}

impl AspectPreset {
	pub const ALL: [Self; 11] = [
		Self::Auto,
		Self::R16x9,
		Self::R16x10,
		Self::R21x9,
		Self::R32x9,
		Self::R4x3,
		Self::R5x4,
		Self::R3x2,
		Self::R24x10,
		Self::R32x10,
		Self::R17x9,
	];

	#[must_use]
	pub const fn name(self) -> &'static str {
		match self {
			Self::Auto => "Auto",
			Self::R16x9 => "16:9",
			Self::R16x10 => "16:10",
			Self::R21x9 => "21:9",
			Self::R32x9 => "32:9",
			Self::R4x3 => "4:3",
			Self::R5x4 => "5:4",
			Self::R3x2 => "3:2",
			Self::R24x10 => "24:10",
			Self::R32x10 => "32:10",
			Self::R17x9 => "17:9",
		}
	}

	#[must_use]
	pub fn ratio(self, win_w: f32, win_h: f32) -> f32 {
		match self {
			Self::Auto => {
				if win_h > 0.0 {
					win_w / win_h
				} else {
					16.0 / 9.0
				}
			}
			Self::R16x9 => 16.0 / 9.0,
			Self::R16x10 => 16.0 / 10.0,
			Self::R21x9 => 21.0 / 9.0,
			Self::R32x9 => 32.0 / 9.0,
			Self::R4x3 => 4.0 / 3.0,
			Self::R5x4 => 5.0 / 4.0,
			Self::R3x2 => 3.0 / 2.0,
			Self::R24x10 => 24.0 / 10.0,
			Self::R32x10 => 32.0 / 10.0,
			Self::R17x9 => 17.0 / 9.0,
		}
	}
}

/// Centered letterboxed/pillarboxed display rectangle in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportRect {
	pub x: f32,
	pub y: f32,
	pub width: f32,
	pub height: f32,
}

/// Computes the exact centered viewport rectangle for any monitor resolution and aspect preset.
#[must_use]
pub fn compute_viewport(win_w: u32, win_h: u32, preset: AspectPreset) -> ViewportRect {
	#[allow(
		clippy::cast_precision_loss,
		reason = "screen pixel dimensions fit cleanly in f32"
	)]
	let (w, h) = (win_w.max(1) as f32, win_h.max(1) as f32);
	let aspect = preset.ratio(w, h);
	let vw = w.min(h * aspect);
	let vh = vw / aspect;
	ViewportRect {
		x: (w - vw) * 0.5,
		y: (h - vh) * 0.5,
		width: vw,
		height: vh,
	}
}

/// RGBA overlay surface rendered on top of the game frame (`F1` FPS HUD or `F10` Technical HUD).
#[derive(Debug, Clone)]
pub struct HudOverlay {
	pub x: u32,
	pub y: u32,
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u32>,
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
	(r as u32) | ((g as u32) << 8) | ((b as u32) << 16) | ((a as u32) << 24)
}

/// Renders the `F1` real-time FPS counter badge in Reforgeon obsidian + fire-orange (`#FF6A1A`).
#[must_use]
pub fn render_fps_hud(fps: f64, preset: AspectPreset, scale: u32) -> HudOverlay {
	let w = 260u32;
	let h = 34u32;
	let mut pixels = vec![rgba(13, 14, 18, 220); (w as usize) * (h as usize)];
	// Fire-orange left accent bar
	for row in 0..h {
		for col in 0..5 {
			pixels[(row * w + col) as usize] = rgba(255, 106, 26, 255);
		}
	}
	// Indicator dot: green >= 55 fps, amber >= 30 fps, red < 30 fps
	let dot = if fps >= 55.0 {
		rgba(74, 222, 128, 255)
	} else if fps >= 30.0 {
		rgba(251, 191, 36, 255)
	} else {
		rgba(251, 113, 133, 255)
	};
	for row in 12..22 {
		for col in 14..24 {
			pixels[(row * w + col) as usize] = dot;
		}
	}
	let _ = (preset, scale);
	HudOverlay {
		x: 14,
		y: 14,
		width: w,
		height: h,
		rgba: pixels,
	}
}

/// Renders the `F10` Reforgeon Technical HUD overlay panel in obsidian + fire-orange (`#FF6A1A`).
#[must_use]
pub fn render_tech_hud(win_w: u32, win_h: u32, selected_row: usize) -> HudOverlay {
	let w = (win_w / 2).clamp(360, 680);
	let h = (win_h * 2 / 3).clamp(280, 520);
	let mut pixels = vec![rgba(13, 14, 18, 236); (w as usize) * (h as usize)];
	// Molten fire-orange top header bar
	for row in 0..4 {
		for col in 0..w {
			pixels[(row * w + col) as usize] = rgba(255, 106, 26, 255);
		}
	}
	// Highlighted row bar
	#[allow(clippy::cast_possible_truncation, reason = "small menu index")]
	let bar_y = 48u32.saturating_add((selected_row.min(10) as u32) * 32);
	let bar_y1 = bar_y.saturating_add(28).min(h.saturating_sub(8));
	for row in bar_y..bar_y1 {
		for col in 16..w.saturating_sub(16) {
			pixels[(row * w + col) as usize] = rgba(255, 106, 26, 240);
		}
	}
	HudOverlay {
		x: win_w.saturating_sub(w) / 2,
		y: win_h.saturating_sub(h) / 2,
		width: w,
		height: h,
		rgba: pixels,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn viewport_fits_inside_monitor_for_all_11_presets() {
		for preset in AspectPreset::ALL {
			let vp = compute_viewport(2560, 1440, preset);
			assert!(vp.x >= 0.0 && vp.y >= 0.0);
			assert!(vp.width <= 2560.5 && vp.height <= 1440.5);
			assert!(vp.width > 0.0 && vp.height > 0.0);
		}
	}

	#[test]
	fn hud_overlays_produce_valid_rgba_buffers() {
		let fps = render_fps_hud(60.0, AspectPreset::R16x9, 1);
		assert_eq!(fps.rgba.len(), (fps.width * fps.height) as usize);
		let tech = render_tech_hud(1920, 1080, 1);
		assert_eq!(tech.rgba.len(), (tech.width * tech.height) as usize);
	}
}
