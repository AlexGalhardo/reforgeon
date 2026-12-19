//! Reforgeon Forge design tokens (Dark & Light) matching the approved `FigCraft` design
//! (`design/reforgeon-launcher.figcraft` and `design/01..06.png`) plus desktop aspect ratio presets.

use gpui_kit::{Hsla, rgb};
use serde::{Deserialize, Serialize};

/// Launcher color mode toggled directly from the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
	#[default]
	Dark,
	Light,
}

impl ThemeMode {
	#[must_use]
	pub const fn is_dark(self) -> bool {
		matches!(self, Self::Dark)
	}

	#[must_use]
	pub const fn toggled(self) -> Self {
		match self {
			Self::Dark => Self::Light,
			Self::Light => Self::Dark,
		}
	}
}

/// Complete molten fire-orange palette for the launcher.
#[derive(Debug, Clone, Copy)]
pub struct ForgePalette {
	pub bg_base: Hsla,
	pub bg_rail: Hsla,
	pub bg_surface: Hsla,
	pub bg_elevated: Hsla,
	pub bg_sunken: Hsla,
	pub border_subtle: Hsla,
	pub border_strong: Hsla,
	pub text_primary: Hsla,
	pub text_secondary: Hsla,
	pub text_muted: Hsla,
	pub accent_primary: Hsla,
	pub accent_hover: Hsla,
	pub accent_text: Hsla,
	pub accent_soft: Hsla,
	pub accent_border: Hsla,
	pub accent_on: Hsla,
	pub status_ok: Hsla,
	pub status_ok_soft: Hsla,
	pub status_warn: Hsla,
	pub status_warn_soft: Hsla,
	pub status_err: Hsla,
	pub status_err_soft: Hsla,
	pub toggle_bg: Hsla,
	pub cover_tint: Hsla,
}

impl ForgePalette {
	#[must_use]
	pub fn for_mode(mode: ThemeMode) -> Self {
		match mode {
			ThemeMode::Dark => Self::dark(),
			ThemeMode::Light => Self::light(),
		}
	}

	/// Obsidian Forge dark theme (`#0D0E12` base + `#FF6A1A` molten fire orange).
	#[must_use]
	pub fn dark() -> Self {
		Self {
			bg_base: rgb(0x000D_0E12).into(),
			bg_rail: rgb(0x0009_0A0D).into(),
			bg_surface: rgb(0x0015_1820).into(),
			bg_elevated: rgb(0x001C_202B).into(),
			bg_sunken: rgb(0x0010_1218).into(),
			border_subtle: rgb(0x0024_2834).into(),
			border_strong: rgb(0x003B_4152).into(),
			text_primary: rgb(0x00F4_F2EE).into(),
			text_secondary: rgb(0x00B9_B6B0).into(),
			text_muted: rgb(0x0082_807C).into(),
			accent_primary: rgb(0x00FF_6A1A).into(),
			accent_hover: rgb(0x00FF_833D).into(),
			accent_text: rgb(0x00FF_9955).into(),
			accent_soft: rgb(0x002D_180C).into(),
			accent_border: rgb(0x006E_3314).into(),
			accent_on: rgb(0x0018_0A02).into(),
			status_ok: rgb(0x004A_DE80).into(),
			status_ok_soft: rgb(0x0012_2B1E).into(),
			status_warn: rgb(0x00FB_BF24).into(),
			status_warn_soft: rgb(0x002E_240E).into(),
			status_err: rgb(0x00FB_7185).into(),
			status_err_soft: rgb(0x002E_141A).into(),
			toggle_bg: rgb(0x0015_1820).into(),
			cover_tint: rgb(0x0026_1712).into(),
		}
	}

	/// Clean Anvil light theme (`#F6F7F9` base + `#C84009` molten ember orange).
	#[must_use]
	pub fn light() -> Self {
		Self {
			bg_base: rgb(0x00F6_F7F9).into(),
			bg_rail: rgb(0x00EC_EEF2).into(),
			bg_surface: rgb(0x00FF_FFFF).into(),
			bg_elevated: rgb(0x00F2_F4F7).into(),
			bg_sunken: rgb(0x00F0_F2F5).into(),
			border_subtle: rgb(0x00DC_E0E7).into(),
			border_strong: rgb(0x00AE_B6C4).into(),
			text_primary: rgb(0x0014_161B).into(),
			text_secondary: rgb(0x0045_4A54).into(),
			text_muted: rgb(0x0066_6D7A).into(),
			accent_primary: rgb(0x00C8_4009).into(),
			accent_hover: rgb(0x00A9_3406).into(),
			accent_text: rgb(0x00B9_3C08).into(),
			accent_soft: rgb(0x00FF_E9DC).into(),
			accent_border: rgb(0x00F2_B694).into(),
			accent_on: rgb(0x00FF_FFFF).into(),
			status_ok: rgb(0x0016_794B).into(),
			status_ok_soft: rgb(0x00E3_F7EC).into(),
			status_warn: rgb(0x00A1_6207).into(),
			status_warn_soft: rgb(0x00FE_F5DB).into(),
			status_err: rgb(0x00C9_2A2A).into(),
			status_err_soft: rgb(0x00FC_E8E8).into(),
			toggle_bg: rgb(0x00E4_E7ED).into(),
			cover_tint: rgb(0x00FB_EAE0).into(),
		}
	}
}

/// The 10 major desktop gaming monitor aspect ratios plus Auto (Window Match).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AspectRatioPreset {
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

impl AspectRatioPreset {
	/// All supported presets in UI display order (Auto + 10 desktop monitor ratios).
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

	/// CLI / `PS2_ASPECT` token accepted by the native PS2 runtime.
	#[must_use]
	pub const fn cli_word(self) -> &'static str {
		match self {
			Self::Auto => "auto",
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

	/// Human-readable label shown in the launcher settings.
	#[must_use]
	pub const fn label(self) -> &'static str {
		match self {
			Self::Auto => "Auto (Window)",
			Self::R16x9 => "16:9 (1080p / 1440p / 4K)",
			Self::R16x10 => "16:10 (Gaming Laptop)",
			Self::R21x9 => "21:9 (Ultrawide)",
			Self::R32x9 => "32:9 (Super Ultrawide)",
			Self::R4x3 => "4:3 (Native PS2)",
			Self::R5x4 => "5:4 (Classic 1280x1024)",
			Self::R3x2 => "3:2 (High-DPI 3:2)",
			Self::R24x10 => "24:10 (38\" Ultrawide)",
			Self::R32x10 => "32:10 (Super Wide 10)",
			Self::R17x9 => "17:9 (DCI 4K)",
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn theme_mode_toggles_between_dark_and_light() {
		assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
		assert_eq!(ThemeMode::Light.toggled(), ThemeMode::Dark);
	}

	#[test]
	fn all_ten_desktop_monitor_aspect_ratios_plus_auto_have_unique_cli_words() {
		assert_eq!(AspectRatioPreset::ALL.len(), 11);
		let mut words: Vec<&str> = AspectRatioPreset::ALL
			.iter()
			.map(|p| p.cli_word())
			.collect();
		words.sort_unstable();
		words.dedup();
		assert_eq!(words.len(), 11);
	}
}
