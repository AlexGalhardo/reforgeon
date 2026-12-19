//! Clean-room native Rust controller support for `PlayStation` 4 (`DualShock 4`),
//! `PlayStation` 5 (`DualSense` / `DualSense Edge`), and Xbox (`Xbox 360` / `Xbox One` / `Xbox Series`)
//! controllers, mapped cleanly to `PlayStation` 2 `DualShock 2` ports 1..=4.

#![expect(
	clippy::doc_markdown,
	reason = "brand names such as PlayStation and PnP in prose"
)]

pub mod devices;
pub mod hid;
pub mod ps2_pad;

pub use devices::{
	ConnectedController, ControllerKind, PromptStyle, classify_usb_id, discover_connected,
};
pub use hid::{
	build_ds4_output_report, build_dualsense_usb_output_report, build_xinput_vibration,
	parse_ds4_bt_report, parse_ds4_usb_report, parse_dualsense_bt_report,
	parse_dualsense_usb_report, parse_xinput_gamepad,
};
pub use ps2_pad::{
	DS2_CIRCLE, DS2_CROSS, DS2_DOWN, DS2_L1, DS2_L2, DS2_L3, DS2_LEFT, DS2_R1, DS2_R2, DS2_R3,
	DS2_RIGHT, DS2_SELECT, DS2_SQUARE, DS2_START, DS2_TRIANGLE, DS2_UP, DualShock2State, PadBank,
	PadState, RumbleCommand, map_stick_circle_to_square,
};
