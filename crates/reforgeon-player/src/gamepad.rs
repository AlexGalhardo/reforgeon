//! Live controllers of the host, read through `gilrs` and handed to the guest as pad ports.

use gilrs::ev::state::ButtonData;
use gilrs::{Axis, Button, Gamepad, GamepadId, Gilrs};
use reforgeon_input::{
	DS2_CIRCLE, DS2_CROSS, DS2_DOWN, DS2_L1, DS2_L2, DS2_L3, DS2_LEFT, DS2_R1, DS2_R2, DS2_R3,
	DS2_RIGHT, DS2_SELECT, DS2_SQUARE, DS2_START, DS2_TRIANGLE, DS2_UP, PadState,
	map_stick_circle_to_square,
};

pub const PORTS: usize = 4;

const BUTTONS: [(Button, u16); 16] = [
	(Button::South, DS2_CROSS),
	(Button::East, DS2_CIRCLE),
	(Button::West, DS2_SQUARE),
	(Button::North, DS2_TRIANGLE),
	(Button::LeftTrigger, DS2_L1),
	(Button::RightTrigger, DS2_R1),
	(Button::LeftTrigger2, DS2_L2),
	(Button::RightTrigger2, DS2_R2),
	(Button::Select, DS2_SELECT),
	(Button::Start, DS2_START),
	(Button::LeftThumb, DS2_L3),
	(Button::RightThumb, DS2_R3),
	(Button::DPadUp, DS2_UP),
	(Button::DPadRight, DS2_RIGHT),
	(Button::DPadDown, DS2_DOWN),
	(Button::DPadLeft, DS2_LEFT),
];

/// The controllers plugged into the host, each kept on the port it was first given.
pub struct Controllers {
	gilrs: Gilrs,
	ports: [Option<GamepadId>; PORTS],
}

impl Controllers {
	/// Opens the controller service of the system.
	///
	/// # Errors
	///
	/// The text of the system's error when controllers cannot be read here.
	pub fn open() -> Result<Self, String> {
		Ok(Self {
			gilrs: Gilrs::new().map_err(|error| error.to_string())?,
			ports: [None; PORTS],
		})
	}

	/// The current state of every port; `None` where no controller is connected.
	pub fn poll(&mut self) -> [Option<PadState>; PORTS] {
		while self.gilrs.next_event().is_some() {}
		let connected: Vec<GamepadId> = self.gilrs.gamepads().map(|(id, _)| id).collect();
		assign_ports(&mut self.ports, &connected);
		self.ports.map(|port| {
			let pad = self.gilrs.connected_gamepad(port?)?;
			Some(pad_state(&read(&pad)))
		})
	}

	/// Name of the controller on the first port.
	pub fn first_name(&self) -> Option<String> {
		let pad = self.gilrs.connected_gamepad(self.ports[0]?)?;
		Some(pad.name().to_owned())
	}
}

/// Frees the ports of controllers that left and gives new ones the first free port.
fn assign_ports<T: Copy + PartialEq>(ports: &mut [Option<T>; PORTS], connected: &[T]) {
	for port in ports.iter_mut() {
		if port.is_some_and(|id| !connected.contains(&id)) {
			*port = None;
		}
	}
	for &id in connected {
		if ports.contains(&Some(id)) {
			continue;
		}
		if let Some(free) = ports.iter_mut().find(|port| port.is_none()) {
			*free = Some(id);
		}
	}
}

/// What a controller reports: sticks in `-1.0..=1.0` with up positive, triggers in `0.0..=1.0`.
#[derive(Default)]
struct Reading {
	buttons: u16,
	left: (f32, f32),
	right: (f32, f32),
	l2: f32,
	r2: f32,
	guide: bool,
}

fn read(pad: &Gamepad<'_>) -> Reading {
	let trigger = |button| pad.button_data(button).map_or(0.0, ButtonData::value);
	Reading {
		buttons: BUTTONS
			.iter()
			.filter(|(button, _)| pad.is_pressed(*button))
			.fold(0, |held, (_, bit)| held | bit),
		left: (pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY)),
		right: (pad.value(Axis::RightStickX), pad.value(Axis::RightStickY)),
		l2: trigger(Button::LeftTrigger2),
		r2: trigger(Button::RightTrigger2),
		guide: pad.is_pressed(Button::Mode),
	}
}

fn pad_state(reading: &Reading) -> PadState {
	// `gilrs` already applies the dead zone of the device.
	let stick = |(x, y): (f32, f32)| map_stick_circle_to_square(f64::from(x), f64::from(-y), 0.0);
	let (lx, ly) = stick(reading.left);
	let (rx, ry) = stick(reading.right);
	PadState {
		buttons: reading.buttons,
		lx,
		ly,
		rx,
		ry,
		l2_analog: pressure(reading.l2),
		r2_analog: pressure(reading.r2),
		guide: reading.guide,
		touchpad: false,
	}
}

#[expect(
	clippy::cast_possible_truncation,
	clippy::cast_sign_loss,
	reason = "clamped to 0.0..=255.0"
)]
fn pressure(value: f32) -> u8 {
	(value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Adds the keys held on the keyboard to the pad of a port. A key has no travel, so a trigger
/// held by one is fully pressed.
pub fn with_keyboard(mut pad: PadState, keys: u16) -> PadState {
	pad.buttons |= keys;
	if keys & DS2_L2 != 0 {
		pad.l2_analog = u8::MAX;
	}
	if keys & DS2_R2 != 0 {
		pad.r2_analog = u8::MAX;
	}
	pad
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_resting_controller_is_a_centred_pad() {
		assert_eq!(pad_state(&Reading::default()), PadState::default());
	}

	#[test]
	fn pushing_a_stick_up_moves_the_guest_axis_to_zero() {
		let pad = pad_state(&Reading {
			left: (0.0, 1.0),
			right: (1.0, 0.0),
			r2: 0.5,
			..Reading::default()
		});
		assert_eq!((pad.lx, pad.ly), (0x80, 0x00));
		assert_eq!((pad.rx, pad.ry), (0xFF, 0x80));
		assert_eq!((pad.l2_analog, pad.r2_analog), (0, 128));
	}

	#[test]
	fn every_button_of_the_guest_pad_has_one_host_button() {
		let all = BUTTONS.iter().fold(0u16, |bits, (_, bit)| {
			assert_eq!(bits & bit, 0);
			bits | bit
		});
		assert_eq!(all, u16::MAX);
	}

	#[test]
	fn a_controller_keeps_its_port_when_another_one_leaves() {
		let mut ports = [None; PORTS];
		assign_ports(&mut ports, &[7, 8]);
		assert_eq!(ports, [Some(7), Some(8), None, None]);
		assign_ports(&mut ports, &[8]);
		assert_eq!(ports, [None, Some(8), None, None]);
		assign_ports(&mut ports, &[8, 9]);
		assert_eq!(ports, [Some(9), Some(8), None, None]);
	}

	#[test]
	fn more_controllers_than_ports_leaves_the_last_ones_out() {
		let mut ports = [None; PORTS];
		assign_ports(&mut ports, &[1, 2, 3, 4, 5]);
		assert_eq!(ports, [Some(1), Some(2), Some(3), Some(4)]);
	}

	#[test]
	fn the_keyboard_adds_to_a_connected_controller() {
		let held = PadState {
			buttons: DS2_CROSS,
			..PadState::default()
		};
		let pad = with_keyboard(held, DS2_L2 | DS2_UP);
		assert_eq!(pad.buttons, DS2_CROSS | DS2_L2 | DS2_UP);
		assert_eq!((pad.l2_analog, pad.r2_analog), (u8::MAX, 0));
	}
}
