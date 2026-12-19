//! Native USB/Bluetooth/XInput controller classification and Windows PnP discovery for
//! `DualShock 4` (PS4), `DualSense` / `DualSense Edge` (PS5), and Xbox (`360` / `One` / `Series`) controllers.

use std::process::Command;

use serde::{Deserialize, Serialize};

/// Sony Interactive Entertainment USB Vendor ID.
pub const VID_SONY: u16 = 0x054C;
/// Microsoft Corporation USB Vendor ID.
pub const VID_MICROSOFT: u16 = 0x045E;

/// Recognized native controller family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerKind {
	DualShock4,
	DualSense,
	DualSenseEdge,
	Xbox360,
	XboxOne,
	XboxSeries,
	GenericGamepad,
}

/// On-screen button glyph family displayed in the launcher and in-game HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PromptStyle {
	PlayStation,
	Xbox,
}

impl ControllerKind {
	#[must_use]
	pub const fn display_name(self) -> &'static str {
		match self {
			Self::DualShock4 => "PlayStation 4 (DualShock 4)",
			Self::DualSense => "PlayStation 5 (DualSense)",
			Self::DualSenseEdge => "PlayStation 5 (DualSense Edge)",
			Self::Xbox360 => "Xbox 360 Controller",
			Self::XboxOne => "Xbox One Controller",
			Self::XboxSeries => "Xbox Series X|S Controller",
			Self::GenericGamepad => "HID Gamepad",
		}
	}

	#[must_use]
	pub const fn short_badge(self) -> &'static str {
		match self {
			Self::DualShock4 => "PS4 DualShock 4",
			Self::DualSense => "PS5 DualSense",
			Self::DualSenseEdge => "PS5 DualSense Edge",
			Self::Xbox360 => "Xbox 360",
			Self::XboxOne => "Xbox One",
			Self::XboxSeries => "Xbox Series",
			Self::GenericGamepad => "Gamepad",
		}
	}

	#[must_use]
	pub const fn prompt_style(self) -> PromptStyle {
		match self {
			Self::DualShock4 | Self::DualSense | Self::DualSenseEdge => PromptStyle::PlayStation,
			Self::Xbox360 | Self::XboxOne | Self::XboxSeries | Self::GenericGamepad => {
				PromptStyle::Xbox
			}
		}
	}
}

/// One physically connected game controller discovered on the host PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectedController {
	pub port: usize,
	pub kind: ControllerKind,
	pub name: String,
	pub vendor_id: u16,
	pub product_id: u16,
}

/// Classifies a controller from its USB / Bluetooth `(VID, PID)` pair.
#[must_use]
pub const fn classify_usb_id(vid: u16, pid: u16) -> Option<ControllerKind> {
	match (vid, pid) {
		(VID_SONY, 0x05C4 | 0x09CC | 0x0BA0) => Some(ControllerKind::DualShock4),
		(VID_SONY, 0x0CE6) => Some(ControllerKind::DualSense),
		(VID_SONY, 0x0DF2) => Some(ControllerKind::DualSenseEdge),
		(VID_MICROSOFT, 0x028E | 0x028F | 0x02A1 | 0x0719) => Some(ControllerKind::Xbox360),
		(VID_MICROSOFT, 0x02D1 | 0x02DD | 0x02E3 | 0x02EA | 0x02FD | 0x0B00 | 0x0B05) => {
			Some(ControllerKind::XboxOne)
		}
		(VID_MICROSOFT, 0x0B12 | 0x0B13 | 0x0B20 | 0x0B22) => Some(ControllerKind::XboxSeries),
		_ => None,
	}
}

/// Extracts `VID_XXXX` and `PID_YYYY` hex tokens from a Windows HID / PnP `InstanceId` string.
#[must_use]
pub fn parse_vid_pid_from_instance_id(instance_id: &str) -> Option<(u16, u16)> {
	let upper = instance_id.to_ascii_uppercase();
	let vid = extract_hex4(&upper, "VID_")?;
	let pid = extract_hex4(&upper, "PID_")?;
	Some((vid, pid))
}

fn extract_hex4(haystack: &str, prefix: &str) -> Option<u16> {
	let idx = haystack.find(prefix)?;
	let slice = haystack.get(idx + prefix.len()..idx + prefix.len() + 4)?;
	u16::from_str_radix(slice, 16).ok()
}

/// Discovers connected PlayStation 4 (`DualShock 4`), PlayStation 5 (`DualSense`), and Xbox
/// controllers on the host machine using safe OS device queries (zero `unsafe`).
#[must_use]
pub fn discover_connected() -> Vec<ConnectedController> {
	if !cfg!(windows) {
		return Vec::new();
	}
	let script = "Get-PnpDevice -Status OK -Class HIDClass,XboxComposite,XnaComposite -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.InstanceId)|$($_.FriendlyName)\" }";
	let mut cmd = Command::new("powershell");
	cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		cmd.creation_flags(CREATE_NO_WINDOW);
	}
	let Ok(out) = cmd.output() else {
		return Vec::new();
	};
	if !out.status.success() {
		return Vec::new();
	}
	let text = String::from_utf8_lossy(&out.stdout);
	let mut seen_pairs: Vec<(u16, u16)> = Vec::new();
	let mut found = Vec::new();

	for line in text.lines() {
		let Some((instance_id, friendly)) = line.split_once('|') else {
			continue;
		};
		let friendly_trim = friendly.trim();
		let classified = parse_vid_pid_from_instance_id(instance_id)
			.and_then(|(v, p)| classify_usb_id(v, p).map(|k| (v, p, k)))
			.or_else(|| {
				let low = friendly_trim.to_ascii_lowercase();
				if low.contains("dualsense edge") {
					Some((VID_SONY, 0x0DF2, ControllerKind::DualSenseEdge))
				} else if low.contains("dualsense")
					|| low.contains("wireless controller") && low.contains("ps5")
				{
					Some((VID_SONY, 0x0CE6, ControllerKind::DualSense))
				} else if low.contains("dualshock") {
					Some((VID_SONY, 0x09CC, ControllerKind::DualShock4))
				} else if low.contains("xbox 360") {
					Some((VID_MICROSOFT, 0x028E, ControllerKind::Xbox360))
				} else if low.contains("xbox") && low.contains("controller") {
					Some((VID_MICROSOFT, 0x0B12, ControllerKind::XboxSeries))
				} else {
					None
				}
			});

		if let Some((vid, pid, kind)) = classified {
			if seen_pairs.contains(&(vid, pid)) {
				continue;
			}
			seen_pairs.push((vid, pid));
			let port = found.len();
			if port >= 4 {
				break;
			}
			let name = if friendly_trim.is_empty() {
				kind.display_name().to_owned()
			} else {
				friendly_trim.to_owned()
			};
			found.push(ConnectedController {
				port,
				kind,
				name,
				vendor_id: vid,
				product_id: pid,
			});
		}
	}

	found
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn classifies_ps4_ps5_and_xbox_ids_accurately() {
		assert_eq!(
			classify_usb_id(VID_SONY, 0x05C4),
			Some(ControllerKind::DualShock4)
		);
		assert_eq!(
			classify_usb_id(VID_SONY, 0x09CC),
			Some(ControllerKind::DualShock4)
		);
		assert_eq!(
			classify_usb_id(VID_SONY, 0x0CE6),
			Some(ControllerKind::DualSense)
		);
		assert_eq!(
			classify_usb_id(VID_SONY, 0x0DF2),
			Some(ControllerKind::DualSenseEdge)
		);
		assert_eq!(
			classify_usb_id(VID_MICROSOFT, 0x028E),
			Some(ControllerKind::Xbox360)
		);
		assert_eq!(
			classify_usb_id(VID_MICROSOFT, 0x02EA),
			Some(ControllerKind::XboxOne)
		);
		assert_eq!(
			classify_usb_id(VID_MICROSOFT, 0x0B12),
			Some(ControllerKind::XboxSeries)
		);
		assert_eq!(classify_usb_id(0x1234, 0x5678), None);
	}

	#[test]
	fn extracts_vid_pid_from_windows_pnp_instance_id() {
		let id = r"HID\VID_054C&PID_0CE6&MI_03\7&1A2B3C&0&0000";
		assert_eq!(parse_vid_pid_from_instance_id(id), Some((0x054C, 0x0CE6)));
	}
}
