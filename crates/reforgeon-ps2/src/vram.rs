//! Layout of `GS` local memory: which bits hold a pixel of a buffer.
//!
//! Memory is split into 8 KiB pages of 32 blocks of 256 bytes, and a block into four columns of
//! 64 bytes. Each format orders the blocks of its page and the pixels of a column differently, so
//! data written in one format and read in another (a `PSMT4` texture uploaded as `PSMCT32`, a
//! palette cut out of that upload) only comes out right with the hardware order. Every order is a
//! permutation of coordinate bits and is written here as one.

use crate::gs::GS_VRAM_SIZE;

const NIBBLES_PER_BLOCK: u32 = 512;
const NIBBLES_PER_COLUMN: u32 = 128;
const NIBBLES_PER_PAGE: usize = 16_384;
const NIBBLES_PER_VRAM: usize = GS_VRAM_SIZE * 2;
/// The depth formats keep the column layout of their colour counterpart and exchange these bits of
/// the block number inside a page.
const DEPTH_BLOCK_SWAP: u32 = 0x18;

/// `GS` pixel / texel storage format (`PSM*` codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PixelFormat {
	#[default]
	Psmct32,
	Psmct24,
	Psmct16,
	Psmct16s,
	Psmt8,
	Psmt4,
	/// 8-bit index in bits 24..32 of a `PSMCT32` word.
	Psmt8h,
	/// 4-bit index in bits 24..28 of a `PSMCT32` word.
	Psmt4hl,
	/// 4-bit index in bits 28..32 of a `PSMCT32` word.
	Psmt4hh,
	/// 32-bit depth, also usable as a frame or texture format.
	Psmz32,
	/// 24-bit depth in the low bits of a word.
	Psmz24,
	Psmz16,
	Psmz16s,
}

impl PixelFormat {
	pub(crate) const fn from_code(code: u32) -> Self {
		match code & 0x3F {
			0x01 => Self::Psmct24,
			0x02 => Self::Psmct16,
			0x0A => Self::Psmct16s,
			0x13 => Self::Psmt8,
			0x14 => Self::Psmt4,
			0x1B => Self::Psmt8h,
			0x24 => Self::Psmt4hl,
			0x2C => Self::Psmt4hh,
			0x30 => Self::Psmz32,
			0x31 => Self::Psmz24,
			0x32 => Self::Psmz16,
			0x3A => Self::Psmz16s,
			_ => Self::Psmct32,
		}
	}

	/// Width and height of one page in pixels, as powers of two.
	const fn page_shift(self) -> (u32, u32) {
		match self {
			Self::Psmct16 | Self::Psmct16s | Self::Psmz16 | Self::Psmz16s => (6, 6),
			Self::Psmt8 => (7, 6),
			Self::Psmt4 => (7, 7),
			Self::Psmct32
			| Self::Psmct24
			| Self::Psmt8h
			| Self::Psmt4hl
			| Self::Psmt4hh
			| Self::Psmz32
			| Self::Psmz24 => (6, 5),
		}
	}

	fn page_offsets(self) -> &'static [u16] {
		match self {
			Self::Psmct16 => &CT16_PAGE,
			Self::Psmct16s => &CT16S_PAGE,
			Self::Psmt8 => &T8_PAGE,
			Self::Psmt4 => &T4_PAGE,
			Self::Psmct32 | Self::Psmct24 | Self::Psmt8h | Self::Psmt4hl | Self::Psmt4hh => {
				&WIDE_PAGE
			}
			Self::Psmz32 | Self::Psmz24 => &Z_WIDE_PAGE,
			Self::Psmz16 => &Z16_PAGE,
			Self::Psmz16s => &Z16S_PAGE,
		}
	}

	/// Position of pixel `(px, py)` of a page from the start of the page, in nibbles.
	const fn offset_in_page(self, px: u32, py: u32) -> u16 {
		let (block, within) = match self {
			Self::Psmct32
			| Self::Psmct24
			| Self::Psmt8h
			| Self::Psmt4hl
			| Self::Psmt4hh
			| Self::Psmz32
			| Self::Psmz24 => {
				let block = wide_page_block(px / 8, py / 8);
				let block = if matches!(self, Self::Psmz32 | Self::Psmz24) {
					block ^ DEPTH_BLOCK_SWAP
				} else {
					block
				};
				(
					block,
					(py % 8 / 2) * NIBBLES_PER_COLUMN + column_word(px, py) * 8,
				)
			}
			Self::Psmct16 | Self::Psmct16s | Self::Psmz16 | Self::Psmz16s => {
				let block = match self {
					Self::Psmct16 => tall_page_block(px / 16, py / 8),
					Self::Psmct16s => ct16s_page_block(px / 16, py / 8),
					Self::Psmz16 => tall_page_block(px / 16, py / 8) ^ DEPTH_BLOCK_SWAP,
					_ => ct16s_page_block(px / 16, py / 8) ^ DEPTH_BLOCK_SWAP,
				};
				let halfword = ((px >> 3) & 1)
					| ((px & 1) << 1)
					| ((py & 1) << 2)
					| ((px & 2) << 2)
					| ((px & 4) << 2);
				(block, (py % 8 / 2) * NIBBLES_PER_COLUMN + halfword * 4)
			}
			Self::Psmt8 => {
				let byte = ((py >> 1) & 1) | (((px >> 3) & 1) << 1);
				(
					wide_page_block(px / 16, py / 16),
					(py % 16 / 4) * NIBBLES_PER_COLUMN + indexed_column_word(px, py) * 8 + byte * 2,
				)
			}
			Self::Psmt4 => {
				let nibble = ((py >> 1) & 1) | (((px >> 3) & 3) << 1);
				(
					tall_page_block(px / 32, py / 16),
					(py % 16 / 4) * NIBBLES_PER_COLUMN + indexed_column_word(px, py) * 8 + nibble,
				)
			}
		};
		#[expect(clippy::cast_possible_truncation, reason = "a page has 16384 nibbles")]
		{
			(block * NIBBLES_PER_BLOCK + within) as u16
		}
	}
}

/// Nibble position of every pixel of a page, row by row, computed once at compile time.
const fn page_table<const PIXELS: usize>(psm: PixelFormat) -> [u16; PIXELS] {
	let (across, _) = psm.page_shift();
	let mut table = [0; PIXELS];
	let mut index = 0;
	while index < PIXELS {
		#[expect(
			clippy::cast_possible_truncation,
			reason = "a page has at most 16384 pixels"
		)]
		let at = index as u32;
		table[index] = psm.offset_in_page(at & ((1 << across) - 1), at >> across);
		index += 1;
	}
	table
}

static WIDE_PAGE: [u16; 64 * 32] = page_table(PixelFormat::Psmct32);
static CT16_PAGE: [u16; 64 * 64] = page_table(PixelFormat::Psmct16);
static CT16S_PAGE: [u16; 64 * 64] = page_table(PixelFormat::Psmct16s);
static T8_PAGE: [u16; 128 * 64] = page_table(PixelFormat::Psmt8);
static T4_PAGE: [u16; 128 * 128] = page_table(PixelFormat::Psmt4);
static Z_WIDE_PAGE: [u16; 64 * 32] = page_table(PixelFormat::Psmz32);
static Z16_PAGE: [u16; 64 * 64] = page_table(PixelFormat::Psmz16);
static Z16S_PAGE: [u16; 64 * 64] = page_table(PixelFormat::Psmz16s);

/// Block number inside a page of 8x4 blocks (32-bit and 8-bit formats).
const fn wide_page_block(column: u32, row: u32) -> u32 {
	(column & 1) | ((row & 1) << 1) | ((column & 2) << 1) | ((row & 2) << 2) | ((column & 4) << 2)
}

/// Block number inside a page of 4x8 blocks (`PSMCT16` and `PSMT4`).
const fn tall_page_block(column: u32, row: u32) -> u32 {
	(row & 1) | ((column & 1) << 1) | ((row & 2) << 1) | ((column & 2) << 2) | ((row & 4) << 2)
}

/// Block number inside a `PSMCT16S` page.
const fn ct16s_page_block(column: u32, row: u32) -> u32 {
	(row & 1) | ((column & 1) << 1) | (row & 4) | ((row & 2) << 2) | ((column & 2) << 3)
}

/// Word of the pixel inside its 8x2 `PSMCT32` column.
const fn column_word(x: u32, y: u32) -> u32 {
	(x & 1) | ((y & 1) << 1) | ((x & 6) << 1)
}

/// Word of a `PSMT8` / `PSMT4` texel inside its column: the two halves of the 8-word rows change
/// places on the lower two texel rows of even columns and on the upper two of odd columns.
const fn indexed_column_word(x: u32, y: u32) -> u32 {
	let swap = ((y >> 1) ^ (y >> 2)) & 1;
	column_word((x & 7) ^ (swap << 2), y)
}

/// A rectangle of pixels in local memory, as `FRAME`, `TEX0` or `BITBLTBUF` describe it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Buffer {
	/// First block, the unit of `TBP0`, `CBP` and `DBP`; `FBP` counts 32 of them.
	pub(crate) block: u32,
	/// Buffer width in units of 64 pixels.
	pub(crate) width: u32,
	pub(crate) psm: PixelFormat,
}

/// One row of a [`Buffer`] with the page and block arithmetic of the row already done, for loops
/// that walk along it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
	/// Nibble address of the first page of the row.
	base: usize,
	/// Nibble offset inside a page of each pixel of this row.
	offsets: &'static [u16],
	/// Page width in pixels, as a power of two.
	across: u32,
}

impl Row {
	/// The nibble positions of the pixels `x..x + out.len()`, one page segment at a time.
	#[inline]
	pub(crate) fn nibbles(&self, x: u32, out: &mut [u32]) {
		let mut x = x as usize;
		let mut out = out;
		while !out.is_empty() {
			let start = x & (self.offsets.len() - 1);
			let take = (self.offsets.len() - start).min(out.len());
			let page = x >> self.across;
			let base = self.base.wrapping_add(page.wrapping_mul(NIBBLES_PER_PAGE));
			let (now, rest) = out.split_at_mut(take);
			for (nibble, &offset) in now.iter_mut().zip(&self.offsets[start..start + take]) {
				#[expect(
					clippy::cast_possible_truncation,
					reason = "local memory has 2^23 nibbles"
				)]
				{
					*nibble =
						(base.wrapping_add(usize::from(offset)) & (NIBBLES_PER_VRAM - 1)) as u32;
				}
			}
			out = rest;
			x = x.wrapping_add(take);
		}
	}

	/// Position of pixel `x` from the start of local memory, in nibbles.
	#[inline]
	pub(crate) fn nibble(&self, x: u32) -> usize {
		let in_page = x as usize & (self.offsets.len() - 1);
		let page = (x >> self.across) as usize;
		(self
			.base
			.wrapping_add(page.wrapping_mul(NIBBLES_PER_PAGE))
			.wrapping_add(usize::from(self.offsets[in_page])))
			& (NIBBLES_PER_VRAM - 1)
	}
}

impl Buffer {
	/// Row `y` of the buffer. Coordinates wrap at 2048, as the 11-bit registers do.
	#[inline]
	pub(crate) fn row(self, y: u32) -> Row {
		let (across, down) = self.psm.page_shift();
		let y = y & 0x7FF;
		let pages_per_row = ((self.width * 64) >> across).max(1);
		let page = (y >> down).wrapping_mul(pages_per_row);
		let start = ((y & ((1 << down) - 1)) << across) as usize;
		let offsets = &self.psm.page_offsets()[start..start + (1 << across)];
		Row {
			base: (self.block as usize)
				.wrapping_mul(NIBBLES_PER_BLOCK as usize)
				.wrapping_add((page as usize).wrapping_mul(NIBBLES_PER_PAGE)),
			offsets,
			across,
		}
	}

	/// Position of pixel `(x, y)` from the start of local memory, in nibbles. Addresses wrap at
	/// the end of memory.
	fn nibble_address(self, x: u32, y: u32) -> usize {
		self.row(y).nibble(x)
	}

	/// The stored value of pixel `(x, y)`: 32, 16, 8 or 4 bits depending on the format.
	/// `memory` is the whole local memory, [`GS_VRAM_SIZE`] bytes.
	pub(crate) fn read(self, memory: &[u8], x: u32, y: u32) -> u32 {
		let nibble = self.nibble_address(x, y);
		let at = nibble / 2;
		let byte = |offset: usize| u32::from(memory.get(at + offset).copied().unwrap_or(0));
		let word = || {
			memory
				.get(at..)
				.and_then(<[u8]>::first_chunk)
				.map_or(0, |&bytes| u32::from_le_bytes(bytes))
		};
		match self.psm {
			PixelFormat::Psmct32 | PixelFormat::Psmz32 => word(),
			PixelFormat::Psmct24 | PixelFormat::Psmz24 => word() & 0x00FF_FFFF,
			PixelFormat::Psmct16
			| PixelFormat::Psmct16s
			| PixelFormat::Psmz16
			| PixelFormat::Psmz16s => byte(0) | (byte(1) << 8),
			PixelFormat::Psmt8 => byte(0),
			PixelFormat::Psmt4 => (byte(0) >> ((nibble & 1) * 4)) & 0x0F,
			PixelFormat::Psmt8h => byte(3),
			PixelFormat::Psmt4hl => byte(3) & 0x0F,
			PixelFormat::Psmt4hh => byte(3) >> 4,
		}
	}

	/// Stores `value` at pixel `(x, y)`, leaving the bits of the word that the format does not own.
	pub(crate) fn write(self, memory: &mut [u8], x: u32, y: u32, value: u32) {
		let nibble = self.nibble_address(x, y);
		let at = nibble / 2;
		let [low, second, ..] = value.to_le_bytes();
		// Where the bits of a sub-byte format sit: byte offset and shift.
		let (offset, shift) = match self.psm {
			PixelFormat::Psmct32 | PixelFormat::Psmz32 => {
				if let Some(word) = memory.get_mut(at..).and_then(<[u8]>::first_chunk_mut) {
					*word = value.to_le_bytes();
				}
				return;
			}
			PixelFormat::Psmct24 | PixelFormat::Psmz24 => {
				// A 24-bit pixel leaves the top byte to the `PSMT8H` / `PSMT4H*` formats.
				if let Some(rgb) = memory.get_mut(at..).and_then(<[u8]>::first_chunk_mut::<3>) {
					rgb.copy_from_slice(&value.to_le_bytes()[..3]);
				}
				return;
			}
			PixelFormat::Psmct16
			| PixelFormat::Psmct16s
			| PixelFormat::Psmz16
			| PixelFormat::Psmz16s => {
				if let Some(half) = memory.get_mut(at..at + 2) {
					half.copy_from_slice(&[low, second]);
				}
				return;
			}
			PixelFormat::Psmt8 | PixelFormat::Psmt8h => {
				let offset = if self.psm == PixelFormat::Psmt8 { 0 } else { 3 };
				if let Some(slot) = memory.get_mut(at + offset) {
					*slot = low;
				}
				return;
			}
			PixelFormat::Psmt4 => (0, (nibble & 1) * 4),
			PixelFormat::Psmt4hl => (3, 0),
			PixelFormat::Psmt4hh => (3, 4),
		};
		if let Some(slot) = memory.get_mut(at + offset) {
			*slot = (*slot & !(0x0F << shift)) | ((low & 0x0F) << shift);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn byte_of(psm: PixelFormat, x: u32, y: u32) -> usize {
		Buffer {
			block: 0,
			width: 2,
			psm,
		}
		.nibble_address(x, y)
			/ 2
	}

	#[test]
	fn every_format_maps_the_pixels_of_a_page_onto_the_whole_page() {
		for (psm, nibbles) in [
			(PixelFormat::Psmct32, 8),
			(PixelFormat::Psmct16, 4),
			(PixelFormat::Psmct16s, 4),
			(PixelFormat::Psmt8, 2),
			(PixelFormat::Psmt4, 1),
			(PixelFormat::Psmz32, 8),
			(PixelFormat::Psmz16, 4),
			(PixelFormat::Psmz16s, 4),
		] {
			let (across, down) = psm.page_shift();
			let buffer = Buffer {
				block: 0,
				width: 2,
				psm,
			};
			let mut used = vec![false; NIBBLES_PER_PAGE];
			for y in 0..1 << down {
				for x in 0..1 << across {
					let at = buffer.nibble_address(x, y);
					assert_eq!(at % nibbles, 0, "{psm:?} ({x},{y})");
					assert!(!used[at], "{psm:?} ({x},{y}) shares nibble {at}");
					used[at..at + nibbles].fill(true);
				}
			}
			assert!(used.iter().all(|&taken| taken), "{psm:?} leaves holes");
		}
	}

	#[test]
	fn pixels_sit_in_the_blocks_and_columns_of_their_format() {
		use PixelFormat::{Psmct16, Psmct16s, Psmct32, Psmt4, Psmt8};
		// 32-bit: 8x8 blocks ordered 0 1 4 5 / 2 3 6 7, columns of 8x2 words.
		assert_eq!(byte_of(Psmct32, 2, 0), 16);
		assert_eq!(byte_of(Psmct32, 0, 1), 8);
		assert_eq!(byte_of(Psmct32, 8, 0), 256);
		assert_eq!(byte_of(Psmct32, 0, 8), 2 * 256);
		assert_eq!(byte_of(Psmct32, 16, 0), 4 * 256);
		assert_eq!(byte_of(Psmct32, 64, 0), 8192);
		assert_eq!(byte_of(Psmct32, 0, 32), 2 * 8192);
		// 16-bit: 16x8 blocks, the two halves of a row interleaved inside a word.
		assert_eq!(byte_of(Psmct16, 8, 0), 2);
		assert_eq!(byte_of(Psmct16, 16, 0), 2 * 256);
		assert_eq!(byte_of(Psmct16, 0, 8), 256);
		assert_eq!(byte_of(Psmct16, 32, 0), 8 * 256);
		assert_eq!(byte_of(Psmct16s, 32, 0), 16 * 256);
		// Indexed: the third texel row of a column starts in the fifth word.
		assert_eq!(byte_of(Psmt8, 0, 2), 33);
		assert_eq!(byte_of(Psmt8, 8, 0), 2);
		assert_eq!(byte_of(Psmt8, 0, 4), 64 + 32);
		assert_eq!(byte_of(Psmt4, 0, 2), 32);
		assert_eq!(byte_of(Psmt4, 32, 0), 2 * 256);
	}

	#[test]
	fn depth_formats_exchange_the_block_halves_of_their_colour_format() {
		use PixelFormat::{Psmz16, Psmz16s, Psmz32};
		// Block 0 of a `PSMCT32` page is block 24 of a `PSMZ32` page: 6 KiB further.
		assert_eq!(byte_of(Psmz32, 0, 0), 24 * 256);
		assert_eq!(byte_of(Psmz32, 32, 0), 8 * 256);
		assert_eq!(byte_of(Psmz32, 0, 16), 16 * 256);
		assert_eq!(byte_of(Psmz32, 2, 0), 24 * 256 + 16);
		assert_eq!(byte_of(Psmz16, 0, 0), 24 * 256);
		assert_eq!(byte_of(Psmz16, 32, 0), 16 * 256);
		assert_eq!(byte_of(Psmz16s, 0, 0), 24 * 256);
		assert_eq!(byte_of(Psmz16s, 32, 0), 8 * 256);
		assert_eq!(PixelFormat::from_code(0x31), PixelFormat::Psmz24);
	}

	#[test]
	fn the_high_formats_share_a_word_with_24_bit_colour() {
		let mut memory = vec![0u8; GS_VRAM_SIZE];
		let at = |psm| Buffer {
			block: 0,
			width: 1,
			psm,
		};
		at(PixelFormat::Psmct32).write(&mut memory, 3, 1, 0x0012_3456);
		at(PixelFormat::Psmt4hl).write(&mut memory, 3, 1, 0x7);
		at(PixelFormat::Psmt4hh).write(&mut memory, 3, 1, 0xA);
		assert_eq!(at(PixelFormat::Psmct32).read(&memory, 3, 1), 0xA712_3456);
		assert_eq!(at(PixelFormat::Psmt8h).read(&memory, 3, 1), 0xA7);
		assert_eq!(at(PixelFormat::Psmt4hl).read(&memory, 3, 1), 0x7);
		assert_eq!(at(PixelFormat::Psmt4hh).read(&memory, 3, 1), 0xA);
	}
}
