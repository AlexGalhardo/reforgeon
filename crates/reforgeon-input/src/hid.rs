//! Clean-room binary HID report parsers & output report builders for:
//! - PlayStation 4 (`DualShock 4`, USB & Bluetooth)
//! - PlayStation 5 (`DualSense` / `DualSense Edge`, USB & Bluetooth)
//! - Xbox (`Xbox 360`, `Xbox One`, `Xbox Series X|S` `XInput` gamepad state)

use crate::ps2_pad::{
	DS2_CIRCLE, DS2_CROSS, DS2_DOWN, DS2_L1, DS2_L2, DS2_L3, DS2_LEFT, DS2_R1, DS2_R2, DS2_R3,
	DS2_RIGHT, DS2_SELECT, DS2_SQUARE, DS2_START, DS2_TRIANGLE, DS2_UP, PadState,
	map_stick_circle_to_square,
};

const DEFAULT_DEADZONE: f64 = 0.09;

fn hat_to_dpad(hat: u8) -> u16 {
	match hat & 0x0F {
		0 => DS2_UP,
		1 => DS2_UP | DS2_RIGHT,
		2 => DS2_RIGHT,
		3 => DS2_RIGHT | DS2_DOWN,
		4 => DS2_DOWN,
		5 => DS2_DOWN | DS2_LEFT,
		6 => DS2_LEFT,
		7 => DS2_LEFT | DS2_UP,
		_ => 0,
	}
}

fn axis_u8_to_f64(raw: u8) -> f64 {
	(f64::from(raw) - 127.5) / 127.5
}

#[allow(clippy::too_many_arguments, clippy::similar_names)]
fn parse_sony_common(
	lx_raw: u8,
	ly_raw: u8,
	rx_raw: u8,
	ry_raw: u8,
	l2_raw: u8,
	r2_raw: u8,
	btn0: u8,
	btn1: u8,
	btn2: u8,
) -> PadState {
	let mut buttons = hat_to_dpad(btn0 & 0x0F);
	if (btn0 & 0x10) != 0 {
		buttons |= DS2_SQUARE;
	}
	if (btn0 & 0x20) != 0 {
		buttons |= DS2_CROSS;
	}
	if (btn0 & 0x40) != 0 {
		buttons |= DS2_CIRCLE;
	}
	if (btn0 & 0x80) != 0 {
		buttons |= DS2_TRIANGLE;
	}

	if (btn1 & 0x01) != 0 {
		buttons |= DS2_L1;
	}
	if (btn1 & 0x02) != 0 {
		buttons |= DS2_R1;
	}
	if (btn1 & 0x04) != 0 || l2_raw >= 32 {
		buttons |= DS2_L2;
	}
	if (btn1 & 0x08) != 0 || r2_raw >= 32 {
		buttons |= DS2_R2;
	}
	if (btn1 & 0x10) != 0 {
		buttons |= DS2_SELECT; // Share / Create
	}
	if (btn1 & 0x20) != 0 {
		buttons |= DS2_START; // Options
	}
	if (btn1 & 0x40) != 0 {
		buttons |= DS2_L3;
	}
	if (btn1 & 0x80) != 0 {
		buttons |= DS2_R3;
	}

	let (lx, ly) = map_stick_circle_to_square(
		axis_u8_to_f64(lx_raw),
		axis_u8_to_f64(ly_raw),
		DEFAULT_DEADZONE,
	);
	let (rx, ry) = map_stick_circle_to_square(
		axis_u8_to_f64(rx_raw),
		axis_u8_to_f64(ry_raw),
		DEFAULT_DEADZONE,
	);

	PadState {
		buttons,
		lx,
		ly,
		rx,
		ry,
		l2_analog: l2_raw,
		r2_analog: r2_raw,
		guide: (btn2 & 0x01) != 0,
		touchpad: (btn2 & 0x02) != 0,
	}
}

/// Parses a `DualShock 4` USB HID input report (Report ID `0x01`, at least 10 bytes).
#[must_use]
pub fn parse_ds4_usb_report(report: &[u8]) -> Option<PadState> {
	if report.len() < 10 || report[0] != 0x01 {
		return None;
	}
	Some(parse_sony_common(
		report[1], report[2], report[3], report[4], report[8], report[9], report[5], report[6],
		report[7],
	))
}

/// Parses a `DualShock 4` Bluetooth HID input report (Report ID `0x11`, at least 12 bytes).
#[must_use]
pub fn parse_ds4_bt_report(report: &[u8]) -> Option<PadState> {
	if report.len() < 12 || report[0] != 0x11 {
		return None;
	}
	Some(parse_sony_common(
		report[3], report[4], report[5], report[6], report[10], report[11], report[7], report[8],
		report[9],
	))
}

/// Parses a `DualSense` / `DualSense Edge` USB HID input report (Report ID `0x01`, at least 11 bytes).
#[must_use]
pub fn parse_dualsense_usb_report(report: &[u8]) -> Option<PadState> {
	if report.len() < 11 || report[0] != 0x01 {
		return None;
	}
	Some(parse_sony_common(
		report[1], report[2], report[3], report[4], report[5], report[6], report[8], report[9],
		report[10],
	))
}

/// Parses a `DualSense` / `DualSense Edge` Bluetooth HID input report (Report ID `0x31`, at least 12 bytes).
#[must_use]
pub fn parse_dualsense_bt_report(report: &[u8]) -> Option<PadState> {
	if report.len() < 12 || report[0] != 0x31 {
		return None;
	}
	Some(parse_sony_common(
		report[2], report[3], report[4], report[5], report[6], report[7], report[9], report[10],
		report[11],
	))
}

/// Builds a 32-byte `DualShock 4` USB HID output report (`0x05`) setting rumble and LED lightbar.
#[must_use]
pub const fn build_ds4_output_report(
	rumble_small: u8,
	rumble_large: u8,
	lightbar_rgb: [u8; 3],
) -> [u8; 32] {
	let mut out = [0u8; 32];
	out[0] = 0x05; // USB output report ID
	out[1] = 0xFF; // enable rumble + lightbar + flash
	out[4] = rumble_small;
	out[5] = rumble_large;
	out[6] = lightbar_rgb[0];
	out[7] = lightbar_rgb[1];
	out[8] = lightbar_rgb[2];
	out
}

/// Builds a 48-byte `DualSense` USB HID output report (`0x02`) setting haptics/rumble, lightbar,
/// and player LEDs (`1..=4`).
#[must_use]
pub const fn build_dualsense_usb_output_report(
	rumble_small: u8,
	rumble_large: u8,
	lightbar_rgb: [u8; 3],
	player_index: u8,
) -> [u8; 48] {
	let mut out = [0u8; 48];
	out[0] = 0x02; // DualSense USB output report ID
	out[1] = 0x03; // enable rumble emulation (right + left)
	out[2] = 0x14; // enable player LEDs + RGB lightbar
	out[3] = rumble_small;
	out[4] = rumble_large;
	out[44] = match player_index {
		2 => 0x0A, // two inner LEDs
		3 => 0x15, // three LEDs
		4 => 0x1B, // four LEDs
		_ => 0x04, // player 1 center LED
	};
	out[45] = lightbar_rgb[0];
	out[46] = lightbar_rgb[1];
	out[47] = lightbar_rgb[2];
	out
}

/// Parses a standard Windows `XInput` (`XINPUT_GAMEPAD`) snapshot from an Xbox 360 / One / Series controller.
#[must_use]
#[allow(clippy::similar_names)]
pub fn parse_xinput_gamepad(
	w_buttons: u16,
	left_trigger: u8,
	right_trigger: u8,
	thumb_lx: i16,
	thumb_ly: i16,
	thumb_rx: i16,
	thumb_ry: i16,
) -> PadState {
	let mut buttons = 0u16;
	if (w_buttons & 0x0001) != 0 {
		buttons |= DS2_UP;
	}
	if (w_buttons & 0x0002) != 0 {
		buttons |= DS2_DOWN;
	}
	if (w_buttons & 0x0004) != 0 {
		buttons |= DS2_LEFT;
	}
	if (w_buttons & 0x0008) != 0 {
		buttons |= DS2_RIGHT;
	}
	if (w_buttons & 0x0010) != 0 {
		buttons |= DS2_START;
	}
	if (w_buttons & 0x0020) != 0 {
		buttons |= DS2_SELECT;
	}
	if (w_buttons & 0x0040) != 0 {
		buttons |= DS2_L3;
	}
	if (w_buttons & 0x0080) != 0 {
		buttons |= DS2_R3;
	}
	if (w_buttons & 0x0100) != 0 {
		buttons |= DS2_L1;
	}
	if (w_buttons & 0x0200) != 0 {
		buttons |= DS2_R1;
	}
	if (w_buttons & 0x1000) != 0 {
		buttons |= DS2_CROSS; // Xbox A -> PS2 Cross
	}
	if (w_buttons & 0x2000) != 0 {
		buttons |= DS2_CIRCLE; // Xbox B -> PS2 Circle
	}
	if (w_buttons & 0x4000) != 0 {
		buttons |= DS2_SQUARE; // Xbox X -> PS2 Square
	}
	if (w_buttons & 0x8000) != 0 {
		buttons |= DS2_TRIANGLE; // Xbox Y -> PS2 Triangle
	}
	if left_trigger >= 30 {
		buttons |= DS2_L2;
	}
	if right_trigger >= 30 {
		buttons |= DS2_R2;
	}

	let norm_i16 = |v: i16| f64::from(v) / 32767.0;
	// XInput +Y is upward; PS2 +Y is downward -> negate Y.
	let (lx, ly) =
		map_stick_circle_to_square(norm_i16(thumb_lx), -norm_i16(thumb_ly), DEFAULT_DEADZONE);
	let (rx, ry) =
		map_stick_circle_to_square(norm_i16(thumb_rx), -norm_i16(thumb_ry), DEFAULT_DEADZONE);

	PadState {
		buttons,
		lx,
		ly,
		rx,
		ry,
		l2_analog: left_trigger,
		r2_analog: right_trigger,
		guide: (w_buttons & 0x0400) != 0,
		touchpad: false,
	}
}

/// Scales 8-bit PS2 motors to 16-bit `XINPUT_VIBRATION` `(left_large, right_small)` values.
#[must_use]
pub const fn build_xinput_vibration(rumble_small: u8, rumble_large: u8) -> (u16, u16) {
	let left = (rumble_large as u16) * 257;
	let right = (rumble_small as u16) * 257;
	(left, right)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ds4_usb_report_decodes_face_buttons_triggers_and_guide() {
		let mut pkt = [0u8; 64];
		pkt[0] = 0x01;
		pkt[1] = 0x80;
		pkt[2] = 0x80;
		pkt[3] = 0x80;
		pkt[4] = 0x80;
		pkt[5] = 0x20 | 0x02; // Cross + D-pad Right
		pkt[6] = 0x21; // L1 + Options (Start)
		pkt[7] = 0x01; // PS Guide
		pkt[8] = 200; // L2 analog
		pkt[9] = 0;

		let pad = parse_ds4_usb_report(&pkt);
		assert!(pad.is_some());
		if let Some(p) = pad {
			assert_ne!(p.buttons & DS2_CROSS, 0);
			assert_ne!(p.buttons & DS2_RIGHT, 0);
			assert_ne!(p.buttons & DS2_L1, 0);
			assert_ne!(p.buttons & DS2_START, 0);
			assert_ne!(p.buttons & DS2_L2, 0);
			assert_eq!(p.l2_analog, 200);
			assert!(p.guide);
			assert!(p.wants_hud_toggle());
		}
	}

	#[test]
	fn dualsense_usb_report_decodes_adaptive_triggers_and_buttons() {
		let mut pkt = [0u8; 64];
		pkt[0] = 0x01;
		pkt[1] = 0x00; // left stick full left
		pkt[2] = 0x80;
		pkt[3] = 0x80;
		pkt[4] = 0x80;
		pkt[5] = 10; // L2 released
		pkt[6] = 250; // R2 pressed
		pkt[8] = 0x80 | 0x08; // Triangle + neutral hat
		pkt[9] = 0x10; // Create (Select)
		pkt[10] = 0x02; // Touchpad

		let pad = parse_dualsense_usb_report(&pkt);
		assert!(pad.is_some());
		if let Some(p) = pad {
			assert_ne!(p.buttons & DS2_TRIANGLE, 0);
			assert_ne!(p.buttons & DS2_R2, 0);
			assert_ne!(p.buttons & DS2_SELECT, 0);
			assert!(p.touchpad);
			assert!(p.lx <= 4);
		}
	}

	#[test]
	fn xbox_xinput_maps_buttons_and_inverts_y_axis() {
		let pad = parse_xinput_gamepad(0x1000 | 0x0010, 0, 255, 0, 32767, 0, 0);
		assert_ne!(pad.buttons & DS2_CROSS, 0);
		assert_ne!(pad.buttons & DS2_START, 0);
		assert_ne!(pad.buttons & DS2_R2, 0);
		assert!(
			pad.ly <= 4,
			"XInput +Y up must map near PS2 0x00, got {}",
			pad.ly
		);
	}

	#[test]
	fn output_reports_encode_fire_orange_lightbar() {
		let ds4 = build_ds4_output_report(64, 180, [0xFF, 0x6A, 0x1A]);
		assert_eq!(
			[ds4[0], ds4[4], ds4[5], ds4[6], ds4[7], ds4[8]],
			[0x05, 64, 180, 0xFF, 0x6A, 0x1A]
		);

		let ds5 = build_dualsense_usb_output_report(100, 220, [0xFF, 0x6A, 0x1A], 1);
		assert_eq!(
			[ds5[0], ds5[3], ds5[4], ds5[45], ds5[46], ds5[47]],
			[0x02, 100, 220, 0xFF, 0x6A, 0x1A]
		);
		assert_eq!(build_xinput_vibration(255, 128), (128 * 257, 65535));
	}
}
