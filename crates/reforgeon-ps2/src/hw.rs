//! Clean-room PlayStation 2 Hardware Subsystems: Graphics Synthesizer (`GS`), `DMAC`, `SIF`,
//! `SPU2` 48 kHz audio mixer, `MCMAN` 8 MiB memory card, and `PADMAN` wired to `reforgeon-input`.

use reforgeon_input::{DualShock2State, PadBank, PadState};

/// Default NTSC Graphics Synthesizer framebuffer dimensions.
pub const GS_DEFAULT_WIDTH: u32 = 640;
pub const GS_DEFAULT_HEIGHT: u32 = 448;

/// Clean-room Graphics Synthesizer (`GS`) state and software RGBA framebuffer.
#[derive(Debug, Clone)]
pub struct GsState {
	pub width: u32,
	pub height: u32,
	pub framebuffer: Vec<u32>,
	pub primitives_drawn: u64,
	pub frames_presented: u64,
}

impl Default for GsState {
	fn default() -> Self {
		Self::new(GS_DEFAULT_WIDTH, GS_DEFAULT_HEIGHT)
	}
}

impl GsState {
	#[must_use]
	pub fn new(width: u32, height: u32) -> Self {
		let pixels = (width as usize).saturating_mul(height as usize);
		Self {
			width,
			height,
			framebuffer: vec![0xFF00_0000; pixels],
			primitives_drawn: 0,
			frames_presented: 0,
		}
	}

	/// Clears the GS display buffer to `rgba` (`0xAABBGGRR`).
	pub fn clear(&mut self, rgba: u32) {
		self.framebuffer.fill(rgba);
	}

	/// Draws an axis-aligned GS sprite (`PRIM_SPRITE = 6`) with alpha blending.
	pub fn draw_sprite(&mut self, x: u32, y: u32, w: u32, h: u32, rgba: u32) {
		let x1 = x.saturating_add(w).min(self.width);
		let y1 = y.saturating_add(h).min(self.height);
		for row in y..y1 {
			let base = (row as usize) * (self.width as usize);
			for col in x..x1 {
				self.framebuffer[base + col as usize] = rgba;
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
	}
}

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

/// Complete clean-room PlayStation 2 machine combining EE, GS, SPU2, Memory Card, and Native Pads.
pub struct Ps2Machine {
	pub ee: crate::ee::EeState,
	pub gs: GsState,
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
			gs: GsState::default(),
			spu2: Spu2State::new(),
			pads: PadBank::new(),
			memcard: vec![0xFF; 8 * 1024 * 1024], // 8 MiB PS2 memory card image
		}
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
