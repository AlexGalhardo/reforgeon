//! PlayStation 2 `DualShock 2` state representation, radial deadzone filtering, and
//! circular-to-square analog stick projection.

use serde::{Deserialize, Serialize};

// Active-high logical PS2 DualShock 2 button bit positions (inverted on the SIO2 wire).
pub const DS2_SELECT: u16 = 1 << 0;
pub const DS2_L3: u16 = 1 << 1;
pub const DS2_R3: u16 = 1 << 2;
pub const DS2_START: u16 = 1 << 3;
pub const DS2_UP: u16 = 1 << 4;
pub const DS2_RIGHT: u16 = 1 << 5;
pub const DS2_DOWN: u16 = 1 << 6;
pub const DS2_LEFT: u16 = 1 << 7;
pub const DS2_L2: u16 = 1 << 8;
pub const DS2_R2: u16 = 1 << 9;
pub const DS2_L1: u16 = 1 << 10;
pub const DS2_R1: u16 = 1 << 11;
pub const DS2_TRIANGLE: u16 = 1 << 12;
pub const DS2_CIRCLE: u16 = 1 << 13;
pub const DS2_CROSS: u16 = 1 << 14;
pub const DS2_SQUARE: u16 = 1 << 15;

/// Normalized controller snapshot produced by any native backend (`DualShock 4`, `DualSense`, `Xbox`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadState {
	/// Active-high PS2 button bitmask (`DS2_*` constants).
	pub buttons: u16,
	/// Left analog stick X (`0x00` left, `0x80` center, `0xFF` right).
	pub lx: u8,
	/// Left analog stick Y (`0x00` up, `0x80` center, `0xFF` down).
	pub ly: u8,
	/// Right analog stick X (`0x00` left, `0x80` center, `0xFF` right).
	pub rx: u8,
	/// Right analog stick Y (`0x00` up, `0x80` center, `0xFF` down).
	pub ry: u8,
	/// Analog L2 trigger pressure (`0..=255`).
	pub l2_analog: u8,
	/// Analog R2 trigger pressure (`0..=255`).
	pub r2_analog: u8,
	/// PlayStation Guide / Xbox button (toggles the Reforgeon `F10` Technical HUD).
	pub guide: bool,
	/// `DualShock 4` / `DualSense` touchpad click.
	pub touchpad: bool,
}

impl Default for PadState {
	fn default() -> Self {
		Self {
			buttons: 0,
			lx: 0x80,
			ly: 0x80,
			rx: 0x80,
			ry: 0x80,
			l2_analog: 0,
			r2_analog: 0,
			guide: false,
			touchpad: false,
		}
	}
}

impl PadState {
	/// True when the player pressed the Guide button or held Select + Start to open the `F10` HUD.
	#[must_use]
	pub const fn wants_hud_toggle(self) -> bool {
		self.guide || (self.buttons & (DS2_SELECT | DS2_START)) == (DS2_SELECT | DS2_START)
	}

	/// Converts this normalized controller snapshot to PlayStation 2 `DualShock 2` wire state.
	#[must_use]
	pub const fn to_dualshock2(self) -> DualShock2State {
		DualShock2State {
			buttons_active_low: !self.buttons,
			rx: self.rx,
			ry: self.ry,
			lx: self.lx,
			ly: self.ly,
			l2_pressure: self.l2_analog,
			r2_pressure: self.r2_analog,
		}
	}
}

/// Wire-ready PlayStation 2 `DualShock 2` poll response consumed by `PADMAN` / `SIO2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualShock2State {
	/// Active-low 16-bit button mask (`0` = pressed, `1` = released, matching real PS2 hardware).
	pub buttons_active_low: u16,
	pub rx: u8,
	pub ry: u8,
	pub lx: u8,
	pub ly: u8,
	pub l2_pressure: u8,
	pub r2_pressure: u8,
}

impl Default for DualShock2State {
	fn default() -> Self {
		PadState::default().to_dualshock2()
	}
}

impl DualShock2State {
	/// Serializes the standard 6-byte analog mode (`0x73`) payload for `SIO2` pad read command `0x42`.
	#[must_use]
	pub const fn to_analog_packet(self) -> [u8; 6] {
		let [lo, hi] = self.buttons_active_low.to_le_bytes();
		[lo, hi, self.rx, self.ry, self.lx, self.ly]
	}
}

/// Rumble + lightbar output request driven by the PS2 runtime back to the physical controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RumbleCommand {
	/// Small high-frequency right motor (`0` off, `255` full).
	pub small_motor: u8,
	/// Large low-frequency left motor (`0..=255`).
	pub large_motor: u8,
	/// RGB lightbar color for `DualShock 4` / `DualSense` (Reforgeon molten fire orange default).
	pub lightbar_rgb: [u8; 3],
}

impl Default for RumbleCommand {
	fn default() -> Self {
		Self {
			small_motor: 0,
			large_motor: 0,
			// Reforgeon fire orange (#FF6A1A)
			lightbar_rgb: [0xFF, 0x6A, 0x1A],
		}
	}
}

/// Four-port controller state bank (Port 1..4 with multitap support).
#[derive(Debug, Clone, Default)]
pub struct PadBank {
	pub ports: [PadState; 4],
	pub connected: [bool; 4],
	pub rumble: [RumbleCommand; 4],
}

impl PadBank {
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	pub fn set_port(&mut self, port: usize, state: PadState) {
		if let Some(slot) = self.ports.get_mut(port) {
			*slot = state;
			if let Some(flag) = self.connected.get_mut(port) {
				*flag = true;
			}
		}
	}

	#[must_use]
	pub fn dualshock2(&self, port: usize) -> DualShock2State {
		self.ports
			.get(port)
			.copied()
			.unwrap_or_default()
			.to_dualshock2()
	}
}

/// Applies radial deadzone and projects a modern circular thumbstick gate (`-1.0..=1.0`) onto the
/// square coordinate gate (`0x00..=0xFF`, center `0x80`) expected by PlayStation 2 games.
#[must_use]
pub fn map_stick_circle_to_square(nx: f64, ny: f64, deadzone: f64) -> (u8, u8) {
	let mag = nx.hypot(ny);
	if mag <= deadzone || !mag.is_finite() {
		return (0x80, 0x80);
	}
	let scaled = ((mag - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0);
	let ux = nx / mag;
	let uy = ny / mag;
	// Radial disk-to-square projection so full diagonal deflection reaches PS2's square corners (0x00 / 0xFF).
	let max_axis = ux.abs().max(uy.abs()).max(1e-6);
	let sx = ((ux / max_axis) * scaled).clamp(-1.0, 1.0);
	let sy = ((uy / max_axis) * scaled).clamp(-1.0, 1.0);
	(to_ps2_axis(sx), to_ps2_axis(sy))
}

#[allow(
	clippy::cast_possible_truncation,
	clippy::cast_sign_loss,
	reason = "clamped strictly into 0.0..=255.0"
)]
fn to_ps2_axis(v: f64) -> u8 {
	// The centre is 0x80, so there are 128 steps below it and 127 above.
	let reach = if v < 0.0 { 128.0 } else { 127.0 };
	(v.clamp(-1.0, 1.0) * reach + 128.0).round() as u8
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_stick_at_its_limit_reaches_both_ends_of_the_guest_range() {
		assert_eq!(map_stick_circle_to_square(-1.0, -1.0, 0.0), (0x00, 0x00));
		assert_eq!(map_stick_circle_to_square(1.0, 1.0, 0.0), (0xFF, 0xFF));
		assert_eq!(map_stick_circle_to_square(0.0, 0.0, 0.0), (0x80, 0x80));
	}

	#[test]
	fn deadzone_centers_stick_and_full_deflection_reaches_extremes() {
		assert_eq!(map_stick_circle_to_square(0.05, -0.04, 0.12), (0x80, 0x80));
		let (lx, ly) = map_stick_circle_to_square(-1.0, 0.0, 0.10);
		assert!(lx <= 2 && (126..=130).contains(&ly));
		let (rx, ry) = map_stick_circle_to_square(1.0, 1.0, 0.10);
		assert!(rx >= 230 && ry >= 230);
	}

	#[test]
	fn dualshock2_wire_encoding_is_active_low() {
		let state = PadState {
			buttons: DS2_CROSS | DS2_START,
			lx: 0x10,
			ly: 0xF0,
			rx: 0x80,
			ry: 0x80,
			..PadState::default()
		};
		let pkt = state.to_dualshock2().to_analog_packet();
		let mask = u16::from_le_bytes([pkt[0], pkt[1]]);
		assert_eq!(mask, !(DS2_CROSS | DS2_START));
		assert_eq!([pkt[2], pkt[3], pkt[4], pkt[5]], [0x80, 0x80, 0x10, 0xF0]);
	}
}
