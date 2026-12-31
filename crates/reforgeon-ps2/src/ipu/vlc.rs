//! ISO/IEC 13818-2 (MPEG-2 Video) Variable-Length Code (VLC) tables, inverse scan orders,
//! separable 8×8 IDCT, and ITU-R BT.601 YCbCr-to-RGBA conversion for the PS2 IPU.
//!
//! All tables are standard ISO/IEC 13818-2 Annex B codebooks written from scratch in safe Rust.

#![expect(
	clippy::unreadable_literal,
	reason = "MPEG-2 VLC bitstrings match ISO/IEC 13818-2 Annex B"
)]

/// Zig-zag scan order (`CTRL.AS == 0`), ISO/IEC 13818-2 Figure 7-2.
#[rustfmt::skip]
pub(super) const ZIGZAG_SCAN: [usize; 64] = [
	 0,  1,  8, 16,  9,  2,  3, 10,
	17, 24, 32, 25, 18, 11,  4,  5,
	12, 19, 26, 33, 40, 48, 41, 34,
	27, 20, 13,  6,  7, 14, 21, 28,
	35, 42, 49, 56, 57, 50, 43, 36,
	29, 22, 15, 23, 30, 37, 44, 51,
	58, 59, 52, 45, 38, 31, 39, 46,
	53, 60, 61, 54, 47, 55, 62, 63,
];

/// Alternate scan order (`CTRL.AS == 1`), ISO/IEC 13818-2 Figure 7-3.
#[rustfmt::skip]
pub(super) const ALTERNATE_SCAN: [usize; 64] = [
	 0,  8, 16, 24,  1,  9,  2, 10,
	17, 25, 32, 40, 48, 56, 57, 49,
	41, 33, 26, 18,  3, 11,  4, 12,
	19, 27, 34, 42, 50, 58, 35, 43,
	51, 59, 20, 28,  5, 13,  6, 14,
	21, 29, 36, 44, 52, 60, 37, 45,
	53, 61, 22, 30,  7, 15, 23, 31,
	38, 46, 54, 62, 39, 47, 55, 63,
];

/// Default MPEG-2 intra quantization matrix (ISO/IEC 13818-2 §6.3.11), in raster order.
#[rustfmt::skip]
pub(super) const DEFAULT_INTRA_IQ: [u8; 64] = [
	 8, 16, 19, 22, 26, 27, 29, 34,
	16, 16, 22, 24, 27, 29, 34, 37,
	19, 22, 26, 27, 29, 34, 34, 38,
	22, 22, 26, 27, 29, 34, 37, 40,
	22, 26, 27, 29, 32, 35, 40, 48,
	26, 27, 29, 32, 35, 40, 48, 58,
	26, 27, 29, 34, 38, 46, 56, 69,
	27, 29, 35, 38, 46, 56, 69, 83,
];

/// Non-linear quantizer scale table (`CTRL.QST == 1`), ISO/IEC 13818-2 Table 7-6.
pub(super) const NON_LINEAR_QSCALE: [u8; 32] = [
	0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 44, 48, 52, 56, 64,
	72, 80, 88, 96, 104, 112,
];

/// Macroblock type bitflags returned by PS2 `VDEC` table 1.
pub(super) const MB_INTRA: u16 = 0x01;
pub(super) const MB_PATTERN: u16 = 0x02;
pub(super) const MB_BWD: u16 = 0x04;
pub(super) const MB_FWD: u16 = 0x08;
pub(super) const MB_QUANT: u16 = 0x10;

const MB_I_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b1,
		len: 1,
		value: MB_INTRA.cast_signed(),
	},
	VlcEntry {
		code: 0b01,
		len: 2,
		value: (MB_QUANT | MB_INTRA).cast_signed(),
	},
];

const MB_P_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b1,
		len: 1,
		value: (MB_FWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b01,
		len: 2,
		value: MB_PATTERN.cast_signed(),
	},
	VlcEntry {
		code: 0b001,
		len: 3,
		value: MB_FWD.cast_signed(),
	},
	VlcEntry {
		code: 0b00011,
		len: 5,
		value: MB_INTRA.cast_signed(),
	},
	VlcEntry {
		code: 0b00010,
		len: 5,
		value: (MB_QUANT | MB_FWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b00001,
		len: 5,
		value: (MB_QUANT | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b000001,
		len: 6,
		value: (MB_QUANT | MB_INTRA).cast_signed(),
	},
];

const MB_B_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b10,
		len: 2,
		value: (MB_FWD | MB_BWD).cast_signed(),
	},
	VlcEntry {
		code: 0b11,
		len: 2,
		value: (MB_FWD | MB_BWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b010,
		len: 3,
		value: MB_BWD.cast_signed(),
	},
	VlcEntry {
		code: 0b011,
		len: 3,
		value: (MB_BWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b0010,
		len: 4,
		value: MB_FWD.cast_signed(),
	},
	VlcEntry {
		code: 0b0011,
		len: 4,
		value: (MB_FWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b00011,
		len: 5,
		value: MB_INTRA.cast_signed(),
	},
	VlcEntry {
		code: 0b00010,
		len: 5,
		value: (MB_QUANT | MB_FWD | MB_BWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b000011,
		len: 6,
		value: (MB_QUANT | MB_FWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b000010,
		len: 6,
		value: (MB_QUANT | MB_BWD | MB_PATTERN).cast_signed(),
	},
	VlcEntry {
		code: 0b000001,
		len: 6,
		value: (MB_QUANT | MB_INTRA).cast_signed(),
	},
];

const MB_D_TABLE: &[VlcEntry] = &[VlcEntry {
	code: 0b1,
	len: 1,
	value: MB_INTRA.cast_signed(),
}];

/// One prefix-code entry `(code, bit_len, value)`.
#[derive(Debug, Clone, Copy)]
struct VlcEntry {
	code: u32,
	len: u8,
	value: i16,
}

fn match_vlc(bits: u32, table: &[VlcEntry]) -> Option<(i16, u8)> {
	for &e in table {
		let shift = 32 - u32::from(e.len);
		if (bits >> shift) == e.code {
			return Some((e.value, e.len));
		}
	}
	None
}

/// ISO/IEC 13818-2 Table B.1: Macroblock Address Increment.
/// `value = 1..=33`, `34 = stuffing` (MPEG-1), `35 = escape`.
const MBAI_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b1,
		len: 1,
		value: 1,
	},
	VlcEntry {
		code: 0b011,
		len: 3,
		value: 2,
	},
	VlcEntry {
		code: 0b010,
		len: 3,
		value: 3,
	},
	VlcEntry {
		code: 0b0011,
		len: 4,
		value: 4,
	},
	VlcEntry {
		code: 0b0010,
		len: 4,
		value: 5,
	},
	VlcEntry {
		code: 0b00011,
		len: 5,
		value: 6,
	},
	VlcEntry {
		code: 0b00010,
		len: 5,
		value: 7,
	},
	VlcEntry {
		code: 0b0000111,
		len: 7,
		value: 8,
	},
	VlcEntry {
		code: 0b0000110,
		len: 7,
		value: 9,
	},
	VlcEntry {
		code: 0b00001011,
		len: 8,
		value: 10,
	},
	VlcEntry {
		code: 0b00001010,
		len: 8,
		value: 11,
	},
	VlcEntry {
		code: 0b00001001,
		len: 8,
		value: 12,
	},
	VlcEntry {
		code: 0b00001000,
		len: 8,
		value: 13,
	},
	VlcEntry {
		code: 0b00000111,
		len: 8,
		value: 14,
	},
	VlcEntry {
		code: 0b00000110,
		len: 8,
		value: 15,
	},
	VlcEntry {
		code: 0b0000010111,
		len: 10,
		value: 16,
	},
	VlcEntry {
		code: 0b0000010110,
		len: 10,
		value: 17,
	},
	VlcEntry {
		code: 0b0000010101,
		len: 10,
		value: 18,
	},
	VlcEntry {
		code: 0b0000010100,
		len: 10,
		value: 19,
	},
	VlcEntry {
		code: 0b0000010011,
		len: 10,
		value: 20,
	},
	VlcEntry {
		code: 0b0000010010,
		len: 10,
		value: 21,
	},
	VlcEntry {
		code: 0b00000100011,
		len: 11,
		value: 22,
	},
	VlcEntry {
		code: 0b00000100010,
		len: 11,
		value: 23,
	},
	VlcEntry {
		code: 0b00000100001,
		len: 11,
		value: 24,
	},
	VlcEntry {
		code: 0b00000100000,
		len: 11,
		value: 25,
	},
	VlcEntry {
		code: 0b00000011111,
		len: 11,
		value: 26,
	},
	VlcEntry {
		code: 0b00000011110,
		len: 11,
		value: 27,
	},
	VlcEntry {
		code: 0b00000011101,
		len: 11,
		value: 28,
	},
	VlcEntry {
		code: 0b00000011100,
		len: 11,
		value: 29,
	},
	VlcEntry {
		code: 0b00000011011,
		len: 11,
		value: 30,
	},
	VlcEntry {
		code: 0b00000011010,
		len: 11,
		value: 31,
	},
	VlcEntry {
		code: 0b00000011001,
		len: 11,
		value: 32,
	},
	VlcEntry {
		code: 0b00000011000,
		len: 11,
		value: 33,
	},
	VlcEntry {
		code: 0b00000001111,
		len: 11,
		value: 34,
	}, // stuffing (MPEG-1)
	VlcEntry {
		code: 0b00000001000,
		len: 11,
		value: 35,
	}, // escape (+33)
];

/// Decodes Macroblock Address Increment (`VDEC` table 0) from top 32 bits.
pub(super) fn decode_mbai(bits: u32, mpeg1: bool) -> Option<(u16, u8)> {
	let (val, len) = match_vlc(bits, MBAI_TABLE)?;
	if val == 34 && !mpeg1 {
		return None;
	}
	#[expect(clippy::cast_sign_loss, reason = "MBAI values are positive 1..=35")]
	Some((val as u16, len))
}

/// ISO/IEC 13818-2 Tables B.2, B.3, B.4: Macroblock Type for I, P, B, D pictures (`VDEC` table 1).
pub(super) fn decode_mb_type(bits: u32, pct: u8) -> Option<(u16, u8)> {
	let table = match pct {
		2 => MB_P_TABLE,
		3 => MB_B_TABLE,
		4 => MB_D_TABLE,
		_ => MB_I_TABLE,
	};
	let (val, len) = match_vlc(bits, table)?;
	#[expect(clippy::cast_sign_loss, reason = "MB type bitmask is non-negative")]
	Some((val as u16, len))
}

/// ISO/IEC 13818-2 Table B.10: Motion Code (`VDEC` table 2).
const MOTION_CODE_MAG: &[VlcEntry] = &[
	VlcEntry {
		code: 0b1,
		len: 1,
		value: 0,
	},
	VlcEntry {
		code: 0b01,
		len: 2,
		value: 1,
	},
	VlcEntry {
		code: 0b001,
		len: 3,
		value: 2,
	},
	VlcEntry {
		code: 0b0001,
		len: 4,
		value: 3,
	},
	VlcEntry {
		code: 0b000011,
		len: 6,
		value: 4,
	},
	VlcEntry {
		code: 0b0000101,
		len: 7,
		value: 5,
	},
	VlcEntry {
		code: 0b0000100,
		len: 7,
		value: 6,
	},
	VlcEntry {
		code: 0b0000011,
		len: 7,
		value: 7,
	},
	VlcEntry {
		code: 0b000001011,
		len: 9,
		value: 8,
	},
	VlcEntry {
		code: 0b000001010,
		len: 9,
		value: 9,
	},
	VlcEntry {
		code: 0b000001001,
		len: 9,
		value: 10,
	},
	VlcEntry {
		code: 0b000001000,
		len: 9,
		value: 11,
	},
	VlcEntry {
		code: 0b000000111,
		len: 9,
		value: 12,
	},
	VlcEntry {
		code: 0b000000110,
		len: 9,
		value: 13,
	},
	VlcEntry {
		code: 0b000000101,
		len: 9,
		value: 14,
	},
	VlcEntry {
		code: 0b000000100,
		len: 9,
		value: 15,
	},
	VlcEntry {
		code: 0b000000011,
		len: 9,
		value: 16,
	},
];

pub(super) fn decode_motion_code(bits: u32) -> Option<(u16, u8)> {
	let (mag, len) = match_vlc(bits, MOTION_CODE_MAG)?;
	if mag == 0 {
		return Some((0, len));
	}
	let sign_bit = (bits >> (31 - u32::from(len))) & 1;
	let signed = if sign_bit != 0 { -mag } else { mag };
	Some((signed.cast_unsigned(), len + 1))
}

/// ISO/IEC 13818-2 Table B.11: DMVector (`VDEC` table 3).
pub(super) fn decode_dmvector(bits: u32) -> (u16, u8) {
	if bits & 0x8000_0000 == 0 {
		(0, 1)
	} else if bits & 0x4000_0000 == 0 {
		(1, 2)
	} else {
		((-1i16).cast_unsigned(), 2)
	}
}

/// ISO/IEC 13818-2 Table B.9: Coded Block Pattern (CBP, 6-bit mask).
const CBP_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b111,
		len: 3,
		value: 60,
	},
	VlcEntry {
		code: 0b1101,
		len: 4,
		value: 4,
	},
	VlcEntry {
		code: 0b1100,
		len: 4,
		value: 8,
	},
	VlcEntry {
		code: 0b1011,
		len: 4,
		value: 16,
	},
	VlcEntry {
		code: 0b1010,
		len: 4,
		value: 32,
	},
	VlcEntry {
		code: 0b10011,
		len: 5,
		value: 12,
	},
	VlcEntry {
		code: 0b10010,
		len: 5,
		value: 48,
	},
	VlcEntry {
		code: 0b10001,
		len: 5,
		value: 20,
	},
	VlcEntry {
		code: 0b10000,
		len: 5,
		value: 40,
	},
	VlcEntry {
		code: 0b01111,
		len: 5,
		value: 28,
	},
	VlcEntry {
		code: 0b01110,
		len: 5,
		value: 44,
	},
	VlcEntry {
		code: 0b01101,
		len: 5,
		value: 52,
	},
	VlcEntry {
		code: 0b01100,
		len: 5,
		value: 56,
	},
	VlcEntry {
		code: 0b01011,
		len: 5,
		value: 1,
	},
	VlcEntry {
		code: 0b01010,
		len: 5,
		value: 61,
	},
	VlcEntry {
		code: 0b01001,
		len: 5,
		value: 2,
	},
	VlcEntry {
		code: 0b01000,
		len: 5,
		value: 62,
	},
	VlcEntry {
		code: 0b001111,
		len: 6,
		value: 24,
	},
	VlcEntry {
		code: 0b001110,
		len: 6,
		value: 36,
	},
	VlcEntry {
		code: 0b001101,
		len: 6,
		value: 3,
	},
	VlcEntry {
		code: 0b001100,
		len: 6,
		value: 63,
	},
	VlcEntry {
		code: 0b0010111,
		len: 7,
		value: 5,
	},
	VlcEntry {
		code: 0b0010110,
		len: 7,
		value: 9,
	},
	VlcEntry {
		code: 0b0010101,
		len: 7,
		value: 17,
	},
	VlcEntry {
		code: 0b0010100,
		len: 7,
		value: 33,
	},
	VlcEntry {
		code: 0b0010011,
		len: 7,
		value: 6,
	},
	VlcEntry {
		code: 0b0010010,
		len: 7,
		value: 10,
	},
	VlcEntry {
		code: 0b0010001,
		len: 7,
		value: 18,
	},
	VlcEntry {
		code: 0b0010000,
		len: 7,
		value: 34,
	},
	VlcEntry {
		code: 0b00011111,
		len: 8,
		value: 7,
	},
	VlcEntry {
		code: 0b00011110,
		len: 8,
		value: 11,
	},
	VlcEntry {
		code: 0b00011101,
		len: 8,
		value: 19,
	},
	VlcEntry {
		code: 0b00011100,
		len: 8,
		value: 35,
	},
	VlcEntry {
		code: 0b00011011,
		len: 8,
		value: 13,
	},
	VlcEntry {
		code: 0b00011010,
		len: 8,
		value: 49,
	},
	VlcEntry {
		code: 0b00011001,
		len: 8,
		value: 21,
	},
	VlcEntry {
		code: 0b00011000,
		len: 8,
		value: 41,
	},
	VlcEntry {
		code: 0b00010111,
		len: 8,
		value: 14,
	},
	VlcEntry {
		code: 0b00010110,
		len: 8,
		value: 50,
	},
	VlcEntry {
		code: 0b00010101,
		len: 8,
		value: 22,
	},
	VlcEntry {
		code: 0b00010100,
		len: 8,
		value: 42,
	},
	VlcEntry {
		code: 0b00010011,
		len: 8,
		value: 15,
	},
	VlcEntry {
		code: 0b00010010,
		len: 8,
		value: 51,
	},
	VlcEntry {
		code: 0b00010001,
		len: 8,
		value: 23,
	},
	VlcEntry {
		code: 0b00010000,
		len: 8,
		value: 43,
	},
	VlcEntry {
		code: 0b00001111,
		len: 8,
		value: 25,
	},
	VlcEntry {
		code: 0b00001110,
		len: 8,
		value: 37,
	},
	VlcEntry {
		code: 0b00001101,
		len: 8,
		value: 26,
	},
	VlcEntry {
		code: 0b00001100,
		len: 8,
		value: 38,
	},
	VlcEntry {
		code: 0b00001011,
		len: 8,
		value: 29,
	},
	VlcEntry {
		code: 0b00001010,
		len: 8,
		value: 45,
	},
	VlcEntry {
		code: 0b00001001,
		len: 8,
		value: 53,
	},
	VlcEntry {
		code: 0b00001000,
		len: 8,
		value: 57,
	},
	VlcEntry {
		code: 0b00000111,
		len: 8,
		value: 30,
	},
	VlcEntry {
		code: 0b00000110,
		len: 8,
		value: 46,
	},
	VlcEntry {
		code: 0b00000101,
		len: 8,
		value: 54,
	},
	VlcEntry {
		code: 0b00000100,
		len: 8,
		value: 58,
	},
	VlcEntry {
		code: 0b000000111,
		len: 9,
		value: 31,
	},
	VlcEntry {
		code: 0b000000110,
		len: 9,
		value: 47,
	},
	VlcEntry {
		code: 0b000000101,
		len: 9,
		value: 55,
	},
	VlcEntry {
		code: 0b000000100,
		len: 9,
		value: 59,
	},
	VlcEntry {
		code: 0b000000011,
		len: 9,
		value: 27,
	},
	VlcEntry {
		code: 0b000000010,
		len: 9,
		value: 39,
	},
	VlcEntry {
		code: 0b000000001,
		len: 9,
		value: 0,
	},
];

pub(super) fn decode_cbp(bits: u32) -> Option<(u8, u8)> {
	let (val, len) = match_vlc(bits, CBP_TABLE)?;
	#[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
	Some((val as u8, len))
}

/// ISO/IEC 13818-2 Table B.12: `dct_dc_size_luminance`.
const DC_LUMA_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b100,
		len: 3,
		value: 0,
	},
	VlcEntry {
		code: 0b00,
		len: 2,
		value: 1,
	},
	VlcEntry {
		code: 0b01,
		len: 2,
		value: 2,
	},
	VlcEntry {
		code: 0b101,
		len: 3,
		value: 3,
	},
	VlcEntry {
		code: 0b110,
		len: 3,
		value: 4,
	},
	VlcEntry {
		code: 0b1110,
		len: 4,
		value: 5,
	},
	VlcEntry {
		code: 0b11110,
		len: 5,
		value: 6,
	},
	VlcEntry {
		code: 0b111110,
		len: 6,
		value: 7,
	},
	VlcEntry {
		code: 0b1111110,
		len: 7,
		value: 8,
	},
	VlcEntry {
		code: 0b11111110,
		len: 8,
		value: 9,
	},
	VlcEntry {
		code: 0b111111110,
		len: 9,
		value: 10,
	},
	VlcEntry {
		code: 0b111111111,
		len: 9,
		value: 11,
	},
];

/// ISO/IEC 13818-2 Table B.13: `dct_dc_size_chrominance`.
const DC_CHROMA_TABLE: &[VlcEntry] = &[
	VlcEntry {
		code: 0b00,
		len: 2,
		value: 0,
	},
	VlcEntry {
		code: 0b01,
		len: 2,
		value: 1,
	},
	VlcEntry {
		code: 0b10,
		len: 2,
		value: 2,
	},
	VlcEntry {
		code: 0b110,
		len: 3,
		value: 3,
	},
	VlcEntry {
		code: 0b1110,
		len: 4,
		value: 4,
	},
	VlcEntry {
		code: 0b11110,
		len: 5,
		value: 5,
	},
	VlcEntry {
		code: 0b111110,
		len: 6,
		value: 6,
	},
	VlcEntry {
		code: 0b1111110,
		len: 7,
		value: 7,
	},
	VlcEntry {
		code: 0b11111110,
		len: 8,
		value: 8,
	},
	VlcEntry {
		code: 0b111111110,
		len: 9,
		value: 9,
	},
	VlcEntry {
		code: 0b1111111110,
		len: 10,
		value: 10,
	},
	VlcEntry {
		code: 0b1111111111,
		len: 10,
		value: 11,
	},
];

/// Decodes an intra DC differential `(diff, total_bits_consumed)`.
pub(super) fn decode_dc_diff(bits: u32, is_chroma: bool) -> Option<(i32, u8)> {
	let table = if is_chroma {
		DC_CHROMA_TABLE
	} else {
		DC_LUMA_TABLE
	};
	let (size_i, len) = match_vlc(bits, table)?;
	#[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
	let size = size_i as u8;
	if size == 0 {
		return Some((0, len));
	}
	let raw = (bits << len) >> (32 - size);
	let half = 1u32 << (size - 1);
	let diff = if raw >= half {
		raw.cast_signed()
	} else {
		raw.cast_signed() - ((1i32 << size) - 1)
	};
	Some((diff, len + size))
}

/// Decoded DCT AC coefficient token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DctToken {
	Eob(u8),
	Escape(u8),
	Coeff { run: u8, level: i16, bits: u8 },
}

#[derive(Debug, Clone, Copy)]
struct DctEntry {
	code: u16,
	len: u8,
	run: u8,
	level: u8,
}

/// ISO/IEC 13818-2 Table B.14 (common DCT coefficients; unsigned, sign bit follows except EOB/ESC).
/// `run == 254` marks EOB, `run == 255` marks Escape.
const DCT_B14: &[DctEntry] = &[
	DctEntry {
		code: 0b10,
		len: 2,
		run: 254,
		level: 0,
	}, // EOB (not first coeff)
	DctEntry {
		code: 0b11,
		len: 2,
		run: 0,
		level: 1,
	},
	DctEntry {
		code: 0b011,
		len: 3,
		run: 1,
		level: 1,
	},
	DctEntry {
		code: 0b0100,
		len: 4,
		run: 0,
		level: 2,
	},
	DctEntry {
		code: 0b0101,
		len: 4,
		run: 2,
		level: 1,
	},
	DctEntry {
		code: 0b00101,
		len: 5,
		run: 0,
		level: 3,
	},
	DctEntry {
		code: 0b00111,
		len: 5,
		run: 3,
		level: 1,
	},
	DctEntry {
		code: 0b00110,
		len: 5,
		run: 4,
		level: 1,
	},
	DctEntry {
		code: 0b000110,
		len: 6,
		run: 1,
		level: 2,
	},
	DctEntry {
		code: 0b000111,
		len: 6,
		run: 5,
		level: 1,
	},
	DctEntry {
		code: 0b000101,
		len: 6,
		run: 6,
		level: 1,
	},
	DctEntry {
		code: 0b000100,
		len: 6,
		run: 7,
		level: 1,
	},
	DctEntry {
		code: 0b000001,
		len: 6,
		run: 255,
		level: 0,
	}, // Escape
	DctEntry {
		code: 0b0000110,
		len: 7,
		run: 0,
		level: 4,
	},
	DctEntry {
		code: 0b0000100,
		len: 7,
		run: 2,
		level: 2,
	},
	DctEntry {
		code: 0b0000111,
		len: 7,
		run: 8,
		level: 1,
	},
	DctEntry {
		code: 0b0000101,
		len: 7,
		run: 9,
		level: 1,
	},
	DctEntry {
		code: 0b00100110,
		len: 8,
		run: 0,
		level: 5,
	},
	DctEntry {
		code: 0b00100001,
		len: 8,
		run: 0,
		level: 6,
	},
	DctEntry {
		code: 0b00100101,
		len: 8,
		run: 1,
		level: 3,
	},
	DctEntry {
		code: 0b00100100,
		len: 8,
		run: 3,
		level: 2,
	},
	DctEntry {
		code: 0b00100111,
		len: 8,
		run: 10,
		level: 1,
	},
	DctEntry {
		code: 0b00100011,
		len: 8,
		run: 11,
		level: 1,
	},
	DctEntry {
		code: 0b00100010,
		len: 8,
		run: 12,
		level: 1,
	},
	DctEntry {
		code: 0b00100000,
		len: 8,
		run: 13,
		level: 1,
	},
	DctEntry {
		code: 0b0000001010,
		len: 10,
		run: 0,
		level: 7,
	},
	DctEntry {
		code: 0b0000001100,
		len: 10,
		run: 1,
		level: 4,
	},
	DctEntry {
		code: 0b0000001011,
		len: 10,
		run: 2,
		level: 3,
	},
	DctEntry {
		code: 0b0000001111,
		len: 10,
		run: 4,
		level: 2,
	},
	DctEntry {
		code: 0b0000001001,
		len: 10,
		run: 5,
		level: 2,
	},
	DctEntry {
		code: 0b0000001110,
		len: 10,
		run: 14,
		level: 1,
	},
	DctEntry {
		code: 0b0000001101,
		len: 10,
		run: 15,
		level: 1,
	},
	DctEntry {
		code: 0b0000001000,
		len: 10,
		run: 16,
		level: 1,
	},
	DctEntry {
		code: 0b000000011101,
		len: 12,
		run: 0,
		level: 8,
	},
	DctEntry {
		code: 0b000000011000,
		len: 12,
		run: 0,
		level: 9,
	},
	DctEntry {
		code: 0b000000010011,
		len: 12,
		run: 0,
		level: 10,
	},
	DctEntry {
		code: 0b000000010000,
		len: 12,
		run: 0,
		level: 11,
	},
	DctEntry {
		code: 0b000000011011,
		len: 12,
		run: 1,
		level: 5,
	},
	DctEntry {
		code: 0b000000010100,
		len: 12,
		run: 2,
		level: 4,
	},
	DctEntry {
		code: 0b000000011100,
		len: 12,
		run: 3,
		level: 3,
	},
	DctEntry {
		code: 0b000000010010,
		len: 12,
		run: 4,
		level: 3,
	},
	DctEntry {
		code: 0b000000011110,
		len: 12,
		run: 6,
		level: 2,
	},
	DctEntry {
		code: 0b000000010101,
		len: 12,
		run: 7,
		level: 2,
	},
	DctEntry {
		code: 0b000000010001,
		len: 12,
		run: 8,
		level: 2,
	},
	DctEntry {
		code: 0b000000011111,
		len: 12,
		run: 17,
		level: 1,
	},
	DctEntry {
		code: 0b000000011010,
		len: 12,
		run: 18,
		level: 1,
	},
	DctEntry {
		code: 0b000000011001,
		len: 12,
		run: 19,
		level: 1,
	},
	DctEntry {
		code: 0b000000010111,
		len: 12,
		run: 20,
		level: 1,
	},
	DctEntry {
		code: 0b000000010110,
		len: 12,
		run: 21,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011010,
		len: 13,
		run: 0,
		level: 12,
	},
	DctEntry {
		code: 0b0000000011001,
		len: 13,
		run: 0,
		level: 13,
	},
	DctEntry {
		code: 0b0000000011000,
		len: 13,
		run: 0,
		level: 14,
	},
	DctEntry {
		code: 0b0000000010111,
		len: 13,
		run: 0,
		level: 15,
	},
	DctEntry {
		code: 0b0000000010110,
		len: 13,
		run: 1,
		level: 6,
	},
	DctEntry {
		code: 0b0000000010101,
		len: 13,
		run: 1,
		level: 7,
	},
	DctEntry {
		code: 0b0000000010100,
		len: 13,
		run: 2,
		level: 5,
	},
	DctEntry {
		code: 0b0000000010011,
		len: 13,
		run: 3,
		level: 4,
	},
	DctEntry {
		code: 0b0000000010010,
		len: 13,
		run: 5,
		level: 3,
	},
	DctEntry {
		code: 0b0000000010001,
		len: 13,
		run: 9,
		level: 2,
	},
	DctEntry {
		code: 0b0000000010000,
		len: 13,
		run: 10,
		level: 2,
	},
	DctEntry {
		code: 0b0000000011111,
		len: 13,
		run: 22,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011110,
		len: 13,
		run: 23,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011101,
		len: 13,
		run: 24,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011100,
		len: 13,
		run: 25,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011011,
		len: 13,
		run: 26,
		level: 1,
	},
	DctEntry {
		code: 0b00000000011111,
		len: 14,
		run: 0,
		level: 16,
	},
	DctEntry {
		code: 0b00000000011110,
		len: 14,
		run: 0,
		level: 17,
	},
	DctEntry {
		code: 0b00000000011101,
		len: 14,
		run: 0,
		level: 18,
	},
	DctEntry {
		code: 0b00000000011100,
		len: 14,
		run: 0,
		level: 19,
	},
	DctEntry {
		code: 0b00000000011011,
		len: 14,
		run: 0,
		level: 20,
	},
	DctEntry {
		code: 0b00000000011010,
		len: 14,
		run: 0,
		level: 21,
	},
	DctEntry {
		code: 0b00000000011001,
		len: 14,
		run: 0,
		level: 22,
	},
	DctEntry {
		code: 0b00000000011000,
		len: 14,
		run: 0,
		level: 23,
	},
	DctEntry {
		code: 0b00000000010111,
		len: 14,
		run: 0,
		level: 24,
	},
	DctEntry {
		code: 0b00000000010110,
		len: 14,
		run: 0,
		level: 25,
	},
	DctEntry {
		code: 0b00000000010101,
		len: 14,
		run: 0,
		level: 26,
	},
	DctEntry {
		code: 0b00000000010100,
		len: 14,
		run: 0,
		level: 27,
	},
	DctEntry {
		code: 0b00000000010011,
		len: 14,
		run: 0,
		level: 28,
	},
	DctEntry {
		code: 0b00000000010010,
		len: 14,
		run: 0,
		level: 29,
	},
	DctEntry {
		code: 0b00000000010001,
		len: 14,
		run: 0,
		level: 30,
	},
	DctEntry {
		code: 0b00000000010000,
		len: 14,
		run: 0,
		level: 31,
	},
	DctEntry {
		code: 0b000000000011000,
		len: 15,
		run: 0,
		level: 32,
	},
	DctEntry {
		code: 0b000000000010111,
		len: 15,
		run: 0,
		level: 33,
	},
	DctEntry {
		code: 0b000000000010110,
		len: 15,
		run: 0,
		level: 34,
	},
	DctEntry {
		code: 0b000000000010101,
		len: 15,
		run: 0,
		level: 35,
	},
	DctEntry {
		code: 0b000000000010100,
		len: 15,
		run: 0,
		level: 36,
	},
	DctEntry {
		code: 0b000000000010011,
		len: 15,
		run: 0,
		level: 37,
	},
	DctEntry {
		code: 0b000000000010010,
		len: 15,
		run: 0,
		level: 38,
	},
	DctEntry {
		code: 0b000000000010001,
		len: 15,
		run: 0,
		level: 39,
	},
	DctEntry {
		code: 0b000000000010000,
		len: 15,
		run: 0,
		level: 40,
	},
	DctEntry {
		code: 0b000000000011111,
		len: 15,
		run: 1,
		level: 8,
	},
	DctEntry {
		code: 0b000000000011110,
		len: 15,
		run: 1,
		level: 9,
	},
	DctEntry {
		code: 0b000000000011101,
		len: 15,
		run: 1,
		level: 10,
	},
	DctEntry {
		code: 0b000000000011100,
		len: 15,
		run: 1,
		level: 11,
	},
	DctEntry {
		code: 0b000000000011011,
		len: 15,
		run: 1,
		level: 12,
	},
	DctEntry {
		code: 0b000000000011010,
		len: 15,
		run: 1,
		level: 13,
	},
	DctEntry {
		code: 0b000000000011001,
		len: 15,
		run: 1,
		level: 14,
	},
	DctEntry {
		code: 0b0000000000010011,
		len: 16,
		run: 1,
		level: 15,
	},
	DctEntry {
		code: 0b0000000000010010,
		len: 16,
		run: 1,
		level: 16,
	},
	DctEntry {
		code: 0b0000000000010001,
		len: 16,
		run: 1,
		level: 17,
	},
	DctEntry {
		code: 0b0000000000010000,
		len: 16,
		run: 1,
		level: 18,
	},
	DctEntry {
		code: 0b0000000000010100,
		len: 16,
		run: 6,
		level: 3,
	},
	DctEntry {
		code: 0b0000000000011010,
		len: 16,
		run: 11,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011001,
		len: 16,
		run: 12,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011000,
		len: 16,
		run: 13,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000010111,
		len: 16,
		run: 14,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000010110,
		len: 16,
		run: 15,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000010101,
		len: 16,
		run: 16,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011111,
		len: 16,
		run: 27,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000011110,
		len: 16,
		run: 28,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000011101,
		len: 16,
		run: 29,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000011100,
		len: 16,
		run: 30,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000011011,
		len: 16,
		run: 31,
		level: 1,
	},
];

/// ISO/IEC 13818-2 Table B.15 (Intra VLC format `CTRL.IVF == 1`).
const DCT_B15: &[DctEntry] = &[
	DctEntry {
		code: 0b10,
		len: 2,
		run: 0,
		level: 1,
	},
	DctEntry {
		code: 0b0110,
		len: 4,
		run: 254,
		level: 0,
	}, // EOB
	DctEntry {
		code: 0b010,
		len: 3,
		run: 1,
		level: 1,
	},
	DctEntry {
		code: 0b110,
		len: 3,
		run: 0,
		level: 2,
	},
	DctEntry {
		code: 0b0111,
		len: 4,
		run: 0,
		level: 3,
	},
	DctEntry {
		code: 0b00101,
		len: 5,
		run: 2,
		level: 1,
	},
	DctEntry {
		code: 0b00111,
		len: 5,
		run: 3,
		level: 1,
	},
	DctEntry {
		code: 0b11100,
		len: 5,
		run: 0,
		level: 4,
	},
	DctEntry {
		code: 0b11101,
		len: 5,
		run: 0,
		level: 5,
	},
	DctEntry {
		code: 0b000110,
		len: 6,
		run: 1,
		level: 2,
	},
	DctEntry {
		code: 0b000111,
		len: 6,
		run: 4,
		level: 1,
	},
	DctEntry {
		code: 0b000101,
		len: 6,
		run: 5,
		level: 1,
	},
	DctEntry {
		code: 0b000100,
		len: 6,
		run: 6,
		level: 1,
	},
	DctEntry {
		code: 0b000001,
		len: 6,
		run: 255,
		level: 0,
	}, // Escape
	DctEntry {
		code: 0b111100,
		len: 6,
		run: 7,
		level: 1,
	},
	DctEntry {
		code: 0b0000100,
		len: 7,
		run: 2,
		level: 2,
	},
	DctEntry {
		code: 0b0000110,
		len: 7,
		run: 0,
		level: 6,
	},
	DctEntry {
		code: 0b0000111,
		len: 7,
		run: 8,
		level: 1,
	},
	DctEntry {
		code: 0b0000101,
		len: 7,
		run: 9,
		level: 1,
	},
	DctEntry {
		code: 0b1111010,
		len: 7,
		run: 0,
		level: 7,
	},
	DctEntry {
		code: 0b1111011,
		len: 7,
		run: 1,
		level: 3,
	},
	DctEntry {
		code: 0b1111100,
		len: 7,
		run: 0,
		level: 8,
	},
	DctEntry {
		code: 0b1111101,
		len: 7,
		run: 0,
		level: 9,
	},
	DctEntry {
		code: 0b1111110,
		len: 7,
		run: 10,
		level: 1,
	},
	DctEntry {
		code: 0b1111111,
		len: 7,
		run: 11,
		level: 1,
	},
	DctEntry {
		code: 0b00100110,
		len: 8,
		run: 0,
		level: 10,
	},
	DctEntry {
		code: 0b00100001,
		len: 8,
		run: 0,
		level: 11,
	},
	DctEntry {
		code: 0b00100101,
		len: 8,
		run: 1,
		level: 4,
	},
	DctEntry {
		code: 0b00100100,
		len: 8,
		run: 3,
		level: 2,
	},
	DctEntry {
		code: 0b00100111,
		len: 8,
		run: 12,
		level: 1,
	},
	DctEntry {
		code: 0b00100011,
		len: 8,
		run: 13,
		level: 1,
	},
	DctEntry {
		code: 0b00100010,
		len: 8,
		run: 14,
		level: 1,
	},
	DctEntry {
		code: 0b00100000,
		len: 8,
		run: 15,
		level: 1,
	},
	DctEntry {
		code: 0b0000001010,
		len: 10,
		run: 0,
		level: 12,
	},
	DctEntry {
		code: 0b0000001100,
		len: 10,
		run: 0,
		level: 13,
	},
	DctEntry {
		code: 0b0000001011,
		len: 10,
		run: 0,
		level: 14,
	},
	DctEntry {
		code: 0b0000001111,
		len: 10,
		run: 1,
		level: 5,
	},
	DctEntry {
		code: 0b0000001001,
		len: 10,
		run: 2,
		level: 3,
	},
	DctEntry {
		code: 0b0000001110,
		len: 10,
		run: 4,
		level: 2,
	},
	DctEntry {
		code: 0b0000001101,
		len: 10,
		run: 5,
		level: 2,
	},
	DctEntry {
		code: 0b0000001000,
		len: 10,
		run: 16,
		level: 1,
	},
	DctEntry {
		code: 0b000000011101,
		len: 12,
		run: 0,
		level: 15,
	},
	DctEntry {
		code: 0b000000011000,
		len: 12,
		run: 1,
		level: 6,
	},
	DctEntry {
		code: 0b000000010011,
		len: 12,
		run: 1,
		level: 7,
	},
	DctEntry {
		code: 0b000000010000,
		len: 12,
		run: 2,
		level: 4,
	},
	DctEntry {
		code: 0b000000011011,
		len: 12,
		run: 3,
		level: 3,
	},
	DctEntry {
		code: 0b000000010100,
		len: 12,
		run: 4,
		level: 3,
	},
	DctEntry {
		code: 0b000000011100,
		len: 12,
		run: 6,
		level: 2,
	},
	DctEntry {
		code: 0b000000010010,
		len: 12,
		run: 7,
		level: 2,
	},
	DctEntry {
		code: 0b000000011110,
		len: 12,
		run: 8,
		level: 2,
	},
	DctEntry {
		code: 0b000000010101,
		len: 12,
		run: 17,
		level: 1,
	},
	DctEntry {
		code: 0b000000010001,
		len: 12,
		run: 18,
		level: 1,
	},
	DctEntry {
		code: 0b000000011111,
		len: 12,
		run: 19,
		level: 1,
	},
	DctEntry {
		code: 0b000000011010,
		len: 12,
		run: 20,
		level: 1,
	},
	DctEntry {
		code: 0b000000011001,
		len: 12,
		run: 21,
		level: 1,
	},
	DctEntry {
		code: 0b000000010111,
		len: 12,
		run: 22,
		level: 1,
	},
	DctEntry {
		code: 0b000000010110,
		len: 12,
		run: 23,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011010,
		len: 13,
		run: 0,
		level: 16,
	},
	DctEntry {
		code: 0b0000000011001,
		len: 13,
		run: 0,
		level: 17,
	},
	DctEntry {
		code: 0b0000000011000,
		len: 13,
		run: 0,
		level: 18,
	},
	DctEntry {
		code: 0b0000000010111,
		len: 13,
		run: 0,
		level: 19,
	},
	DctEntry {
		code: 0b0000000010110,
		len: 13,
		run: 0,
		level: 20,
	},
	DctEntry {
		code: 0b0000000010101,
		len: 13,
		run: 0,
		level: 21,
	},
	DctEntry {
		code: 0b0000000010100,
		len: 13,
		run: 0,
		level: 22,
	},
	DctEntry {
		code: 0b0000000010011,
		len: 13,
		run: 0,
		level: 23,
	},
	DctEntry {
		code: 0b0000000010010,
		len: 13,
		run: 0,
		level: 24,
	},
	DctEntry {
		code: 0b0000000010001,
		len: 13,
		run: 0,
		level: 25,
	},
	DctEntry {
		code: 0b0000000010000,
		len: 13,
		run: 0,
		level: 26,
	},
	DctEntry {
		code: 0b0000000011111,
		len: 13,
		run: 24,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011110,
		len: 13,
		run: 25,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011101,
		len: 13,
		run: 26,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011100,
		len: 13,
		run: 27,
		level: 1,
	},
	DctEntry {
		code: 0b0000000011011,
		len: 13,
		run: 28,
		level: 1,
	},
	DctEntry {
		code: 0b00000000011111,
		len: 14,
		run: 0,
		level: 27,
	},
	DctEntry {
		code: 0b00000000011110,
		len: 14,
		run: 0,
		level: 28,
	},
	DctEntry {
		code: 0b00000000011101,
		len: 14,
		run: 0,
		level: 29,
	},
	DctEntry {
		code: 0b00000000011100,
		len: 14,
		run: 0,
		level: 30,
	},
	DctEntry {
		code: 0b00000000011011,
		len: 14,
		run: 0,
		level: 31,
	},
	DctEntry {
		code: 0b00000000011010,
		len: 14,
		run: 0,
		level: 32,
	},
	DctEntry {
		code: 0b00000000011001,
		len: 14,
		run: 0,
		level: 33,
	},
	DctEntry {
		code: 0b00000000011000,
		len: 14,
		run: 0,
		level: 34,
	},
	DctEntry {
		code: 0b00000000010111,
		len: 14,
		run: 0,
		level: 35,
	},
	DctEntry {
		code: 0b00000000010110,
		len: 14,
		run: 0,
		level: 36,
	},
	DctEntry {
		code: 0b00000000010101,
		len: 14,
		run: 0,
		level: 37,
	},
	DctEntry {
		code: 0b00000000010100,
		len: 14,
		run: 0,
		level: 38,
	},
	DctEntry {
		code: 0b00000000010011,
		len: 14,
		run: 0,
		level: 39,
	},
	DctEntry {
		code: 0b00000000010010,
		len: 14,
		run: 0,
		level: 40,
	},
	DctEntry {
		code: 0b00000000010001,
		len: 14,
		run: 2,
		level: 5,
	},
	DctEntry {
		code: 0b00000000010000,
		len: 14,
		run: 3,
		level: 4,
	},
	DctEntry {
		code: 0b000000000011000,
		len: 15,
		run: 5,
		level: 3,
	},
	DctEntry {
		code: 0b000000000010111,
		len: 15,
		run: 9,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010110,
		len: 15,
		run: 10,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010101,
		len: 15,
		run: 11,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010100,
		len: 15,
		run: 12,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010011,
		len: 15,
		run: 13,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010010,
		len: 15,
		run: 14,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010001,
		len: 15,
		run: 15,
		level: 2,
	},
	DctEntry {
		code: 0b000000000010000,
		len: 15,
		run: 16,
		level: 2,
	},
	DctEntry {
		code: 0b000000000011111,
		len: 15,
		run: 1,
		level: 8,
	},
	DctEntry {
		code: 0b000000000011110,
		len: 15,
		run: 1,
		level: 9,
	},
	DctEntry {
		code: 0b000000000011101,
		len: 15,
		run: 1,
		level: 10,
	},
	DctEntry {
		code: 0b000000000011100,
		len: 15,
		run: 1,
		level: 11,
	},
	DctEntry {
		code: 0b000000000011011,
		len: 15,
		run: 1,
		level: 12,
	},
	DctEntry {
		code: 0b000000000011010,
		len: 15,
		run: 1,
		level: 13,
	},
	DctEntry {
		code: 0b000000000011001,
		len: 15,
		run: 1,
		level: 14,
	},
	DctEntry {
		code: 0b0000000000010011,
		len: 16,
		run: 1,
		level: 15,
	},
	DctEntry {
		code: 0b0000000000010010,
		len: 16,
		run: 1,
		level: 16,
	},
	DctEntry {
		code: 0b0000000000010001,
		len: 16,
		run: 1,
		level: 17,
	},
	DctEntry {
		code: 0b0000000000010000,
		len: 16,
		run: 1,
		level: 18,
	},
	DctEntry {
		code: 0b0000000000010100,
		len: 16,
		run: 6,
		level: 3,
	},
	DctEntry {
		code: 0b0000000000011010,
		len: 16,
		run: 29,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000011001,
		len: 16,
		run: 30,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000011000,
		len: 16,
		run: 31,
		level: 1,
	},
	DctEntry {
		code: 0b0000000000010111,
		len: 16,
		run: 17,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000010110,
		len: 16,
		run: 18,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000010101,
		len: 16,
		run: 19,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011111,
		len: 16,
		run: 20,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011110,
		len: 16,
		run: 21,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011101,
		len: 16,
		run: 22,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011100,
		len: 16,
		run: 23,
		level: 2,
	},
	DctEntry {
		code: 0b0000000000011011,
		len: 16,
		run: 24,
		level: 2,
	},
];

/// Decodes one MPEG-2 DCT coefficient from top 32 bits (`first_non_intra` selects Table B.14
/// first-coefficient rule where `1s` is `(0, ±1)` rather than EOB).
pub(super) fn decode_dct_ac(bits: u32, use_b15: bool, first_non_intra: bool) -> Option<DctToken> {
	if first_non_intra && !use_b15 && bits & 0x8000_0000 != 0 {
		let neg = (bits & 0x4000_0000) != 0;
		return Some(DctToken::Coeff {
			run: 0,
			level: if neg { -1 } else { 1 },
			bits: 2,
		});
	}
	let table = if use_b15 { DCT_B15 } else { DCT_B14 };
	for &e in table {
		let shift = 32 - u32::from(e.len);
		if (bits >> shift) == u32::from(e.code) {
			return Some(match e.run {
				254 => DctToken::Eob(e.len),
				255 => DctToken::Escape(e.len),
				run => {
					let neg = ((bits >> (31 - u32::from(e.len))) & 1) != 0;
					let mag = i16::from(e.level);
					DctToken::Coeff {
						run,
						level: if neg { -mag } else { mag },
						bits: e.len + 1,
					}
				}
			});
		}
	}
	None
}

/// Standard separable 2D 8×8 Inverse Discrete Cosine Transform (IEEE 1180 / ISO 13818-2 Annex A).
pub(super) fn idct_8x8(block: &mut [i16; 64]) {
	const COS: [[f64; 8]; 8] = precompute_idct_cos();
	let mut temp = [0.0f64; 64];
	// 1D IDCT along rows
	for r in 0..8 {
		let row = r * 8;
		for x in 0..8 {
			let mut sum = 0.0;
			for u in 0..8 {
				sum += f64::from(block[row + u]) * COS[u][x];
			}
			temp[row + x] = sum;
		}
	}
	// 1D IDCT along columns
	for c in 0..8 {
		for y in 0..8 {
			let mut sum = 0.0;
			for v in 0..8 {
				sum += temp[v * 8 + c] * COS[v][y];
			}
			#[expect(clippy::cast_possible_truncation, reason = "clamped to i16 range")]
			let sample = sum.round().clamp(-256.0, 255.0) as i16;
			block[y * 8 + c] = sample;
		}
	}
}

/// Precomputes `0.5 * C(k) * cos((2n + 1) * k * pi / 16)` at compile time using a Maclaurin series.
const fn precompute_idct_cos() -> [[f64; 8]; 8] {
	const PI: f64 = std::f64::consts::PI;
	const INV_SQRT2: f64 = std::f64::consts::FRAC_1_SQRT_2;
	let mut table = [[0.0f64; 8]; 8];
	let mut k = 0;
	while k < 8 {
		let scale = if k == 0 { 0.5 * INV_SQRT2 } else { 0.5 };
		let mut n = 0u32;
		while n < 8 {
			#[expect(clippy::cast_possible_truncation, reason = "k and n are < 8")]
			let angle = ((2 * n + 1) * (k as u32)) as f64 * PI / 16.0;
			table[k][n as usize] = scale * const_cos(angle);
			n += 1;
		}
		k += 1;
	}
	table
}

const fn const_cos(mut x: f64) -> f64 {
	const TAU: f64 = std::f64::consts::TAU;
	const PI: f64 = std::f64::consts::PI;
	while x > PI {
		x -= TAU;
	}
	while x < -PI {
		x += TAU;
	}
	let x2 = x * x;
	let mut term = 1.0;
	let mut sum = 1.0;
	let mut i = 1;
	while i <= 12 {
		term = -term * x2 / ((2 * i - 1) * (2 * i)) as f64;
		sum += term;
		i += 1;
	}
	sum
}

/// Converts one YCbCr pixel `(y, cb, cr)` into RGBA32 `[r, g, b, a]` per PS2 EE User's Manual
/// §7.2 (`CSC` / `IDEC` color conversion and `TH0`/`TH1` alpha thresholds).
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn ycbcr_to_rgba32(luma: u8, cb: u8, cr: u8, th0: u16, th1: u16) -> [u8; 4] {
	let y_scaled = (i32::from(luma) - 16) * 298;
	let diff_b = i32::from(cb) - 128;
	let diff_r = i32::from(cr) - 128;
	let red = ((y_scaled + 409 * diff_r + 128) >> 8).clamp(0, 255) as u8;
	let green = ((y_scaled - 100 * diff_b - 208 * diff_r + 128) >> 8).clamp(0, 255) as u8;
	let blue = ((y_scaled + 516 * diff_b + 128) >> 8).clamp(0, 255) as u8;
	let alpha = if red < th0 as u8 && green < th0 as u8 && blue < th0 as u8 {
		0x00
	} else if red < th1 as u8 && green < th1 as u8 && blue < th1 as u8 {
		0x40
	} else {
		0x80
	};
	[red, green, blue, alpha]
}

/// Converts one RGBA32 pixel into PS2 RGBA5551 (`RGB16`).
pub(super) fn rgba32_to_rgba16(rgba: [u8; 4]) -> u16 {
	let r = u16::from(rgba[0] >> 3);
	let g = u16::from(rgba[1] >> 3);
	let b = u16::from(rgba[2] >> 3);
	let a = u16::from(rgba[3] >= 0x40);
	r | (g << 5) | (b << 10) | (a << 15)
}
