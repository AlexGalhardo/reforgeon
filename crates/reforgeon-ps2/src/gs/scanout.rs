//! The PCRTC: reads the two display circuits out of local memory, merges them and scales the
//! picture they describe to the output size.
//!
//! One deviation from the console is deliberate. Games that show one buffer through both circuits,
//! one line apart, blur it vertically to hide the flicker of an interlaced television. The output
//! here is progressive, so that offset is dropped and the picture stays sharp.

use crate::vram::{Buffer, PixelFormat};

use super::GsState;

/// Where a display circuit sits on the screen and which part of local memory it shows. Horizontal
/// positions count video clock units, vertical ones lines.
#[derive(Debug, Clone, Copy)]
struct Circuit {
	buffer: Buffer,
	/// First pixel of the buffer shown (`DBX`, `DBY`).
	origin: (u32, u32),
	left: u32,
	top: u32,
	width: u32,
	height: u32,
	/// Video clock units per pixel and lines per buffer row.
	magnify: (u32, u32),
}

impl Circuit {
	/// Buffer column at horizontal screen position `x`, if the circuit covers it.
	fn column(&self, x: u32) -> Option<u32> {
		(self.left..self.left + self.width)
			.contains(&x)
			.then(|| self.origin.0 + (x - self.left) / self.magnify.0)
	}

	/// Buffer row at screen line `y`, if the circuit covers it.
	fn row(&self, y: u32) -> Option<u32> {
		(self.top..self.top + self.height)
			.contains(&y)
			.then(|| self.origin.1 + (y - self.top) / self.magnify.1)
	}
}

impl GsState {
	/// The display circuit described by a `DISPFB` and a `DISPLAY` register.
	#[expect(clippy::cast_possible_truncation, reason = "register fields")]
	fn circuit(&self, dispfb: u64, display: u64) -> Circuit {
		let field =
			|value: u64, shift: u32, bits: u32| ((value >> shift) & ((1 << bits) - 1)) as u32;
		let width = field(dispfb, 9, 6);
		let buffer = Buffer {
			block: field(dispfb, 0, 9) * 32,
			width: if width == 0 {
				self.width.div_ceil(64)
			} else {
				width
			},
			psm: PixelFormat::from_code(field(dispfb, 15, 5)),
		};
		let origin = (field(dispfb, 32, 11), field(dispfb, 43, 11));
		// A circuit that was never positioned fills the output, pixel for pixel.
		if display == 0 {
			return Circuit {
				buffer,
				origin,
				left: 0,
				top: 0,
				width: self.width,
				height: self.height,
				magnify: (1, 1),
			};
		}
		// In the interlaced frame mode every field reads all the rows of a half-height buffer.
		let row_lines = if self.smode2 & 3 == 3 { 2 } else { 1 };
		Circuit {
			buffer,
			origin,
			left: field(display, 0, 12),
			top: field(display, 12, 11),
			width: field(display, 32, 12) + 1,
			height: field(display, 44, 11) + 1,
			magnify: (
				field(display, 23, 4) + 1,
				(field(display, 27, 2) + 1) * row_lines,
			),
		}
	}

	/// The circuits that `PMODE` enables. With none enabled, the frame being drawn is shown.
	fn circuits(&self) -> (Option<Circuit>, Option<Circuit>) {
		if self.pmode.trailing_zeros() >= 2 {
			let frame = self.frame_1;
			let dispfb =
				(frame & 0x1FF) | (((frame >> 16) & 0x3F) << 9) | (((frame >> 24) & 0x1F) << 15);
			return (None, Some(self.circuit(dispfb, 0)));
		}
		let mut one = (self.pmode & 1 != 0).then(|| self.circuit(self.dispfb1, self.display1));
		let two = (self.pmode & 2 != 0).then(|| self.circuit(self.dispfb2, self.display2));
		if let (Some(a), Some(b)) = (&one, &two)
			&& self.dispfb1 == self.dispfb2
			&& (a.left, a.width, a.height, a.magnify) == (b.left, b.width, b.height, b.magnify)
			&& a.top.abs_diff(b.top) <= 1
		{
			one = None;
		}
		(one, two)
	}

	/// Scans out the display circuits into `self.framebuffer` (`0xAABBGGRR`), `self.width` by
	/// `self.height` whatever the size the guest displays.
	pub fn scanout_vram(&mut self) {
		let (one, two) = self.circuits();
		let shown = [one, two];
		let bounds = shown.iter().flatten().fold(
			(u32::MAX, u32::MAX, 0, 0),
			|(left, top, right, bottom), c| {
				(
					left.min(c.left),
					top.min(c.top),
					right.max(c.left + c.width),
					bottom.max(c.top + c.height),
				)
			},
		);
		let (left, top, right, bottom) = bounds;
		let background = (self.bgcolor & 0x00FF_FFFF) as u32;
		let (width, height) = (self.width as usize, self.height as usize);
		self.framebuffer
			.resize(width * height, 0xFF00_0000 | background);

		// Screen position of an output position: nearest sample over the displayed rectangle.
		let scale = |at: u32, out: u32, from: u32, to: u32| {
			let size = u64::from(to.saturating_sub(from));
			#[expect(clippy::cast_possible_truncation, reason = "below `to`")]
			let offset = (u64::from(at) * size / u64::from(out.max(1))) as u32;
			from + offset
		};
		let columns: Vec<[Option<u32>; 2]> = (0..self.width)
			.map(|col| {
				let x = scale(col, self.width, left, right);
				shown.map(|circuit| circuit.and_then(|c| c.column(x)))
			})
			.collect();

		let merge = Merge {
			fixed: (self.pmode & (1 << 5) != 0).then_some(((self.pmode >> 8) & 0xFF) as u32),
			over_background: self.pmode & (1 << 7) != 0,
			background,
		};
		for (line, out) in (0..self.height).zip(self.framebuffer.chunks_exact_mut(width.max(1))) {
			let y = scale(line, self.height, top, bottom);
			let rows = shown.map(|circuit| {
				circuit.and_then(|c| c.row(y).map(|row| (c.buffer.psm, c.buffer.row(row))))
			});
			for (pixel, column) in out.iter_mut().zip(&columns) {
				let read = |index: usize| {
					let (psm, row) = rows[index]?;
					let nibble = row.nibble(column[index]?);
					Some(read_pixel(&self.vram, psm, nibble))
				};
				*pixel = 0xFF00_0000 | merge.pixel(read(0), read(1));
			}
		}
		self.dirty = false;
	}

	/// Encodes `self.framebuffer` into an uncompressed top-down 32-bit BGRA Windows BMP
	/// (54-byte header + raw pixels) for zero-dependency presentation in GPUI.
	#[must_use]
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_possible_wrap,
		reason = "bounded register and coordinate values"
	)]
	pub fn encode_display_bmp(&self) -> Vec<u8> {
		let img_w = self.width;
		let img_h = self.height;
		let pixel_bytes = (img_w as usize) * (img_h as usize) * 4;
		let file_size = (54 + pixel_bytes) as u32;
		let mut out = Vec::with_capacity(54 + pixel_bytes);
		out.extend_from_slice(b"BM");
		out.extend_from_slice(&file_size.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());
		out.extend_from_slice(&54u32.to_le_bytes());
		out.extend_from_slice(&40u32.to_le_bytes());
		out.extend_from_slice(&(img_w as i32).to_le_bytes());
		out.extend_from_slice(&(-(img_h as i32)).to_le_bytes());
		out.extend_from_slice(&1u16.to_le_bytes());
		out.extend_from_slice(&32u16.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());
		out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
		out.extend_from_slice(&2835u32.to_le_bytes());
		out.extend_from_slice(&2835u32.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());

		for &px in &self.framebuffer {
			let [red, green, blue, alpha] = px.to_le_bytes();
			out.extend_from_slice(&[blue, green, red, alpha]);
		}
		out
	}
}

/// A displayed pixel as an `RGBA` word, at a nibble address of local memory.
fn read_pixel(memory: &[u8], psm: PixelFormat, nibble: usize) -> u32 {
	let at = nibble / 2;
	let bytes = |count: usize| {
		let mut word = [0; 4];
		if let Some(source) = memory.get(at..at + count) {
			word[..count].copy_from_slice(source);
		}
		u32::from_le_bytes(word)
	};
	match psm {
		PixelFormat::Psmct16 | PixelFormat::Psmct16s => crate::raster::expand16(bytes(2)),
		// A 24-bit pixel has the alpha the circuit merge reads as opaque.
		PixelFormat::Psmct24 => (bytes(4) & 0x00FF_FFFF) | 0x8000_0000,
		_ => bytes(4),
	}
}

/// How the merge circuit combines the two displayed pixels.
#[derive(Debug, Clone, Copy)]
struct Merge {
	/// `ALP` with `MMOD`; otherwise the alpha of circuit 1 weighs it.
	fixed: Option<u32>,
	/// `SLBG`: circuit 1 is blended over `BGCOLOR` instead of over circuit 2.
	over_background: bool,
	background: u32,
}

impl Merge {
	fn pixel(self, one: Option<u32>, two: Option<u32>) -> u32 {
		let base = match two {
			Some(two) if !self.over_background => two,
			_ => self.background,
		};
		let Some(one) = one else {
			return two.unwrap_or(self.background) & 0x00FF_FFFF;
		};
		// An alpha of 0x80 from the circuit counts as one.
		let weight = self.fixed.unwrap_or_else(|| ((one >> 24) * 2).min(255));
		let mix = |shift: u32| {
			let (a, b) = ((one >> shift) & 0xFF, (base >> shift) & 0xFF);
			(a * weight + b * (255 - weight)) / 255
		};
		mix(0) | (mix(8) << 8) | (mix(16) << 16)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A 64x64 output whose buffers hold `value` in columns `x`, rows `y` of the page at `page`.
	fn fill(gs: &mut GsState, page: u32, width: u32, x: (u32, u32), y: (u32, u32), value: u32) {
		let buffer = Buffer {
			block: page * 32,
			width,
			psm: PixelFormat::Psmct32,
		};
		for row in y.0..y.1 {
			for column in x.0..x.1 {
				buffer.write(&mut gs.vram, column, row, value);
			}
		}
	}

	const fn dispfb(page: u64, width: u64, dbx: u64, dby: u64) -> u64 {
		page | (width << 9) | (dbx << 32) | (dby << 43)
	}

	const fn display(dx: u64, dy: u64, magnify: u64, width: u64, height: u64) -> u64 {
		dx | (dy << 12) | ((magnify - 1) << 23) | ((width - 1) << 32) | ((height - 1) << 44)
	}

	fn pixel(gs: &GsState, x: usize, y: usize) -> u32 {
		gs.framebuffer[y * gs.width as usize + x] & 0x00FF_FFFF
	}

	#[test]
	fn a_512_pixel_wide_display_is_scaled_to_the_output_width() {
		let mut gs = GsState::new(64, 64);
		fill(&mut gs, 0, 8, (0, 256), (0, 64), 1);
		fill(&mut gs, 0, 8, (256, 512), (0, 64), 2);
		gs.write_privileged(0x0000, 2);
		gs.write_privileged(0x0090, dispfb(0, 8, 0, 0));
		gs.write_privileged(0x00A0, display(636, 50, 5, 2560, 64));
		gs.scanout_vram();
		assert_eq!((gs.width, gs.height), (64, 64));
		assert_eq!(
			[
				pixel(&gs, 0, 0),
				pixel(&gs, 31, 0),
				pixel(&gs, 32, 0),
				pixel(&gs, 63, 63)
			],
			[1, 1, 2, 2]
		);
	}

	#[test]
	fn dbx_and_dby_move_the_shown_rectangle() {
		let mut gs = GsState::new(64, 64);
		fill(&mut gs, 0, 2, (64, 65), (10, 11), 7);
		gs.write_privileged(0x0000, 1 | (1 << 5) | (0xFF << 8));
		gs.write_privileged(0x0070, dispfb(0, 2, 64, 10));
		gs.scanout_vram();
		assert_eq!((pixel(&gs, 0, 0), pixel(&gs, 1, 0)), (7, 0));
	}

	#[test]
	fn the_merge_circuit_weighs_circuit_one_by_alp() {
		let mut gs = GsState::new(64, 64);
		fill(&mut gs, 0, 1, (0, 1), (0, 1), 200);
		fill(&mut gs, 1, 1, (0, 1), (0, 1), 100);
		gs.write_privileged(0x0070, dispfb(0, 1, 0, 0));
		gs.write_privileged(0x0090, dispfb(1, 1, 0, 0));
		gs.write_privileged(0x0000, 3 | (1 << 5) | (0x80 << 8));
		gs.scanout_vram();
		assert_eq!(pixel(&gs, 0, 0), (200 * 128 + 100 * 127) / 255);
		// `SLBG` blends circuit 1 over the background instead.
		gs.write_privileged(0x00E0, 40);
		gs.write_privileged(0x0000, 3 | (1 << 5) | (1 << 7) | (0x80 << 8));
		gs.scanout_vram();
		assert_eq!(pixel(&gs, 0, 0), (200 * 128 + 40 * 127) / 255);
	}

	#[test]
	fn one_buffer_shown_twice_a_line_apart_stays_sharp() {
		let mut gs = GsState::new(64, 64);
		fill(&mut gs, 0, 1, (0, 64), (0, 1), 250);
		gs.write_privileged(0x0000, 3 | (1 << 5) | (0x80 << 8));
		for offset in [0x0070, 0x0090] {
			gs.write_privileged(offset, dispfb(0, 1, 0, 0));
		}
		gs.write_privileged(0x0080, display(0, 51, 1, 64, 64));
		gs.write_privileged(0x00A0, display(0, 50, 1, 64, 64));
		gs.scanout_vram();
		assert_eq!((pixel(&gs, 0, 0), pixel(&gs, 0, 1)), (250, 0));
	}

	#[test]
	fn the_interlaced_frame_mode_shows_a_half_height_buffer() {
		let mut gs = GsState::new(64, 64);
		fill(&mut gs, 0, 1, (0, 64), (31, 32), 9);
		gs.write_privileged(0x0000, 2);
		gs.write_privileged(0x0020, 3);
		gs.write_privileged(0x0090, dispfb(0, 1, 0, 0));
		gs.write_privileged(0x00A0, display(0, 0, 1, 64, 64));
		gs.scanout_vram();
		assert_eq!(
			(pixel(&gs, 0, 62), pixel(&gs, 0, 63), pixel(&gs, 0, 61)),
			(9, 9, 0)
		);
	}
}
