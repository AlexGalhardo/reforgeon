//! Clean-room PlayStation 2 Machine container wiring `EE` (with `DMAC`, `GS`, `SIF`/`CDVD`),
//! `SPU2` 48 kHz audio mixer, `MCMAN` 8 MiB memory card, and `PADMAN` (`reforgeon-input`).

use reforgeon_disc::DiscImage;
use reforgeon_input::{DualShock2State, PadBank, PadState};

pub use crate::gs::{GS_DEFAULT_HEIGHT, GS_DEFAULT_WIDTH, GsState};

/// Clean-room `SPU2` stereo 48 kHz audio output ring buffer.
#[derive(Debug, Clone, Default)]
pub struct Spu2State {
	pub sample_rate: u32,
	pub pcm_stereo: Vec<i16>,
	pub voices_active: u32,
}

impl Spu2State {
	#[must_use]
	pub fn new() -> Self {
		Self {
			sample_rate: 48_000,
			pcm_stereo: Vec::with_capacity(4096),
			voices_active: 0,
		}
	}

	pub fn push_stereo(&mut self, left: i16, right: i16) {
		if self.pcm_stereo.len() < 48_000 * 2 {
			self.pcm_stereo.push(left);
			self.pcm_stereo.push(right);
		}
	}
}

/// Complete clean-room PlayStation 2 machine combining EE (CPU + DMAC + GS + SIF/CDVD), SPU2,
/// 8 MiB Memory Card, and Native Controllers.
pub struct Ps2Machine {
	pub ee: crate::ee::EeState,
	pub spu2: Spu2State,
	pub pads: PadBank,
	pub memcard: Vec<u8>,
}

impl Default for Ps2Machine {
	fn default() -> Self {
		Self::new()
	}
}

impl Ps2Machine {
	#[must_use]
	pub fn new() -> Self {
		Self {
			ee: crate::ee::EeState::new(),
			spu2: Spu2State::new(),
			pads: PadBank::new(),
			memcard: vec![0xFF; 8 * 1024 * 1024], // 8 MiB PS2 memory card image
		}
	}

	/// Attaches the read-only `PlayStation` 2 disc image to the SIF/CDVD subsystem so guest games
	/// can read files directly from `.iso` / `.chd`.
	pub fn attach_disc(&mut self, disc: DiscImage) {
		self.ee.sif.attach_disc(disc);
	}

	/// Borrows the Graphics Synthesizer (`GS`) state.
	#[must_use]
	pub const fn gs(&self) -> &GsState {
		&self.ee.gs
	}

	/// Mutably borrows the Graphics Synthesizer (`GS`) state.
	pub const fn gs_mut(&mut self) -> &mut GsState {
		&mut self.ee.gs
	}

	/// Updates one controller port (`0..=3`) from `DualShock 4`, `DualSense`, or `Xbox` input.
	pub fn update_controller(&mut self, port: usize, state: PadState) {
		self.pads.set_port(port, state);
	}

	/// Reads the current PlayStation 2 `DualShock 2` wire state for `PADMAN` / `SIO2`.
	#[must_use]
	pub fn read_ps2_pad(&self, port: usize) -> DualShock2State {
		self.pads.dualshock2(port)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use reforgeon_input::{DS2_CROSS, parse_xinput_gamepad};

	#[test]
	fn ps2_machine_routes_xbox_and_ps_controllers_to_dualshock2_ports() {
		let mut machine = Ps2Machine::new();
		let xbox_state = parse_xinput_gamepad(0x1000, 0, 200, 0, 0, 0, 0);
		machine.update_controller(0, xbox_state);
		let ds2 = machine.read_ps2_pad(0);
		assert_eq!(ds2.buttons_active_low & DS2_CROSS, 0);
		assert_eq!(ds2.r2_pressure, 200);
	}
}
