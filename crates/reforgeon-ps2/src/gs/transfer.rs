//! Image transfers: host to local memory through `HWREG`, and copies inside local memory.

use crate::vram::{Buffer, PixelFormat};

use super::GsState;

/// Transfer coordinates are 11 bits wide and wrap.
const COORDINATE: u32 = 0x7FF;

/// Bits that one pixel of a format takes in a transfer.
const fn transfer_bits(psm: PixelFormat) -> u32 {
	match psm {
		PixelFormat::Psmct32 | PixelFormat::Psmz32 => 32,
		PixelFormat::Psmct24 | PixelFormat::Psmz24 => 24,
		PixelFormat::Psmct16
		| PixelFormat::Psmct16s
		| PixelFormat::Psmz16
		| PixelFormat::Psmz16s => 16,
		PixelFormat::Psmt8 | PixelFormat::Psmt8h => 8,
		PixelFormat::Psmt4 | PixelFormat::Psmt4hl | PixelFormat::Psmt4hh => 4,
	}
}

/// One side of a transfer, from the 16-bit halves of `BITBLTBUF`: block, width and format.
const fn transfer_buffer(half: u64) -> Buffer {
	let width = ((half >> 16) & 0x3F) as u32;
	Buffer {
		block: (half & 0x3FFF) as u32,
		width: if width == 0 { 1 } else { width },
		psm: PixelFormat::from_code(((half >> 24) & 0x3F) as u32),
	}
}

impl GsState {
	/// The width and height of `TRXREG`.
	const fn transfer_size(&self) -> (u32, u32) {
		(
			(self.trxreg & 0xFFF) as u32,
			((self.trxreg >> 32) & 0xFFF) as u32,
		)
	}

	/// Processes a 64-bit host->VRAM transfer write (`HWREG`, `TRXDIR = 0`).
	#[expect(clippy::cast_possible_truncation, reason = "splitting the word")]
	pub(super) fn transfer_hwreg(&mut self, value: u64) {
		if self.trxdir != 0 {
			return;
		}
		let target = transfer_buffer(self.bitbltbuf >> 32);
		let (width, height) = self.transfer_size();
		if width == 0 || height == 0 {
			return;
		}
		let bits = transfer_bits(target.psm);
		if bits == 24 {
			for byte in value.to_le_bytes() {
				// The count stays below 3: a full pixel is written at once.
				self.trx_rest[self.trx_rest_len] = byte;
				self.trx_rest_len += 1;
				if self.trx_rest_len == self.trx_rest.len() {
					self.trx_rest_len = 0;
					let [red, green, blue] = self.trx_rest;
					let pixel = u32::from_le_bytes([red, green, blue, 0]);
					self.put_transfer_pixel(target, pixel);
				}
			}
		} else {
			for shift in (0..64).step_by(bits as usize) {
				self.put_transfer_pixel(target, (value >> shift) as u32);
			}
		}
		self.vram_uploads = self.vram_uploads.saturating_add(1);
		self.dirty = true;
	}

	/// Writes the next pixel of a host transfer; data past the last row is dropped.
	fn put_transfer_pixel(&mut self, target: Buffer, pixel: u32) {
		let (width, height) = self.transfer_size();
		if self.trx_y >= height {
			return;
		}
		let x = (((self.trxpos >> 32) as u32 & COORDINATE) + self.trx_x) & COORDINATE;
		let y = ((self.trxpos >> 48) as u32 & COORDINATE) + self.trx_y;
		target.write(&mut self.vram, x, y, pixel);
		self.trx_x += 1;
		if self.trx_x >= width {
			self.trx_x = 0;
			self.trx_y += 1;
		}
	}

	/// Runs a local-to-local copy (`TRXDIR = 2`), pixel by pixel in the order `TRXPOS.DIR` asks
	/// for, which is what keeps overlapping rectangles intact.
	#[expect(clippy::cast_possible_truncation, reason = "11-bit coordinates")]
	pub(super) fn copy_local(&mut self) {
		let source = transfer_buffer(self.bitbltbuf);
		let target = transfer_buffer(self.bitbltbuf >> 32);
		let (width, height) = self.transfer_size();
		// A side has 11-bit coordinates; a larger one would only repeat itself.
		let (width, height) = (width.min(COORDINATE + 1), height.min(COORDINATE + 1));
		let at = |shift: u32| (self.trxpos >> shift) as u32 & COORDINATE;
		let (source_x, source_y, target_x, target_y) = (at(0), at(16), at(32), at(48));
		let from_bottom = (self.trxpos >> 59) & 1 != 0;
		let from_right = (self.trxpos >> 60) & 1 != 0;
		for row in 0..height {
			let dy = if from_bottom { height - 1 - row } else { row };
			for column in 0..width {
				let dx = if from_right {
					width - 1 - column
				} else {
					column
				};
				let pixel = source.read(&self.vram, (source_x + dx) & COORDINATE, source_y + dy);
				target.write(
					&mut self.vram,
					(target_x + dx) & COORDINATE,
					target_y + dy,
					pixel,
				);
			}
		}
		self.dirty = true;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const ROW: Buffer = Buffer {
		block: 0,
		width: 1,
		psm: PixelFormat::Psmct32,
	};

	/// A memory whose first eight pixels hold their own position plus one.
	fn ramp() -> GsState {
		let mut gs = GsState::new(64, 64);
		for x in 0..8 {
			ROW.write(&mut gs.vram, x, 0, x + 1);
		}
		gs
	}

	/// Copies `width` pixels of row 0 from `from` to `to` in the order `direction`.
	fn copy(gs: &mut GsState, from: u64, to: u64, width: u64, direction: u64) -> Vec<u32> {
		gs.write_internal_reg(0x50, (1 << 16) | (1 << 48));
		gs.write_internal_reg(0x51, from | (to << 32) | (direction << 59));
		gs.write_internal_reg(0x52, width | (1 << 32));
		gs.write_internal_reg(0x53, 2);
		(0..8).map(|x| ROW.read(&gs.vram, x, 0)).collect()
	}

	#[test]
	fn a_local_copy_moves_a_rectangle() {
		assert_eq!(copy(&mut ramp(), 0, 4, 2, 0), [1, 2, 3, 4, 1, 2, 7, 8]);
	}

	#[test]
	fn the_copy_direction_keeps_an_overlapping_rectangle_intact() {
		// Right to left (`DIR = 2`) moves the run one pixel right without smearing it.
		assert_eq!(copy(&mut ramp(), 0, 1, 4, 2), [1, 1, 2, 3, 4, 6, 7, 8]);
		// Left to right reads pixels it has just written.
		assert_eq!(copy(&mut ramp(), 0, 1, 4, 0), [1, 1, 1, 1, 1, 6, 7, 8]);
	}
}
