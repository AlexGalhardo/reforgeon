//! `GS` pixel pipeline: which pixels a primitive covers, how its attributes vary across them and
//! what each pixel does to local memory.
//!
//! The `GS` samples at integer window positions of 12.4 coordinates. A pixel on an edge belongs to
//! the primitive only when the edge is a left or a top one, so two primitives that share an edge
//! never draw a pixel twice.
//!
//! All register state is resolved into a [`State`] once per primitive. A primitive is then walked
//! in horizontal spans, and a span in chunks of 64 pixels that pass through one stage at a time.

use crate::gs::GS_VRAM_SIZE;
use crate::vram::{Buffer, PixelFormat, Row};

/// Words of local memory.
const WORDS: usize = GS_VRAM_SIZE / 4;
/// Local memory seen as words. The fixed length lets a masked index skip the bounds check.
pub(crate) type Memory = [[u8; 4]; WORDS];
/// Pixels that pass through the pipeline together: one bit each in a `u64` mask.
const CHUNK: usize = 64;
/// Added to interpolated texel and colour values, so that rounding error does not drop a value
/// that is exact on the hardware's fixed point to the step below.
const BIAS: f64 = 1.0 / 1024.0;

/// A vertex as the rasteriser needs it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Vertex {
	/// Window position in sixteenths of a pixel.
	pub(crate) x: i32,
	pub(crate) y: i32,
	pub(crate) z: u32,
	/// Texel position of the `UV` register.
	pub(crate) u: f32,
	pub(crate) v: f32,
	pub(crate) s: f32,
	pub(crate) t: f32,
	pub(crate) q: f32,
	/// Red, green, blue and alpha, red in the low byte.
	pub(crate) rgba: u32,
	/// Fog coefficient: how much of the pixel colour survives the fog.
	pub(crate) fog: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DepthFunc {
	Always,
	Gequal,
	Greater,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Depth {
	pub(crate) buffer: Buffer,
	pub(crate) func: DepthFunc,
	pub(crate) write: bool,
}

/// What a pixel that fails the alpha test still updates (`TEST.AFAIL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlphaFail {
	Keep,
	FrameOnly,
	DepthOnly,
	RgbOnly,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AlphaTest {
	/// `TEST.ATST`.
	pub(crate) method: u8,
	pub(crate) reference: u8,
	pub(crate) fail: AlphaFail,
}

/// How a texel coordinate outside the texture is brought back into it (`CLAMP.WMS` / `WMT`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Wrap {
	/// Size minus one of a power-of-two size.
	Repeat(u32),
	Clamp(i32),
	/// `MINU` / `MAXU` as limits.
	RegionClamp(i32, i32),
	/// `MINU` as the mask of the bits that repeat and `MAXU` as the bits set over them.
	RegionRepeat(u32, u32),
}

impl Wrap {
	#[inline]
	fn apply(self, coord: i32) -> u32 {
		match self {
			Self::Repeat(mask) => coord.cast_unsigned() & mask,
			Self::Clamp(max) => coord.clamp(0, max).cast_unsigned(),
			// The guest may put the lower limit above the upper one, which `clamp` rejects.
			Self::RegionClamp(low, high) => coord.max(low).min(high).cast_unsigned(),
			Self::RegionRepeat(mask, set) => (coord.cast_unsigned() & mask) | set,
		}
	}
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Texture {
	pub(crate) buffer: Buffer,
	/// Size in texels.
	pub(crate) width: u32,
	pub(crate) height: u32,
	pub(crate) wrap_u: Wrap,
	pub(crate) wrap_v: Wrap,
	/// `TEX0.TFX`.
	pub(crate) function: u8,
	/// `TEX0.TCC`: the texture supplies alpha.
	pub(crate) has_alpha: bool,
	/// `TEXA`.
	pub(crate) texa: u64,
	/// The filter `TEX1` selects: four texels around the position instead of the one under it.
	pub(crate) bilinear: bool,
}

/// Everything about a primitive that does not change from pixel to pixel.
#[derive(Debug, Clone, Copy)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is an independent register bit"
)]
pub(crate) struct State {
	pub(crate) frame: Buffer,
	/// `SCISSOR` as `(x0, y0, x1, y1)`, all inside.
	pub(crate) scissor: (i32, i32, i32, i32),
	pub(crate) depth: Option<Depth>,
	pub(crate) alpha_test: Option<AlphaTest>,
	/// The `ALPHA` register when `PRIM.ABE` asks for blending.
	pub(crate) blend: Option<u64>,
	/// `PABE`: only pixels whose source alpha has its top bit set are blended.
	pub(crate) per_pixel_blend: bool,
	/// `COLCLAMP`: blended channels saturate instead of wrapping.
	pub(crate) clamp_colour: bool,
	/// `FRAME.FBMSK`: bits of the pixel that drawing leaves alone.
	pub(crate) mask: u32,
	/// `FBA`: the alpha bit that written pixels get on top of their own.
	pub(crate) alpha_bit: u32,
	/// `TEST.DATE`: the destination alpha bit, in the top bit, that a pixel needs to be drawn.
	pub(crate) destination_alpha: Option<u32>,
	/// `DIMX` when `DTHE` dithers a 16-bit frame buffer.
	pub(crate) dither: Option<u64>,
	/// `FOGCOL` when `PRIM.FGE` fogs the primitive.
	pub(crate) fog: Option<u32>,
	pub(crate) texture: Option<Texture>,
	pub(crate) gouraud: bool,
	/// `PRIM.FST` clear: texel positions are `S / Q` and `T / Q` of the texture size.
	pub(crate) perspective: bool,
}

/// Local memory and the palette of the current primitive.
#[derive(Debug)]
pub(crate) struct Canvas<'a> {
	pub(crate) memory: &'a mut Memory,
	pub(crate) palette: &'a [u32; 256],
}

/// An attribute that is linear along a row.
#[derive(Debug, Clone, Copy, Default)]
struct Linear {
	base: f64,
	step: f64,
}

impl Linear {
	const fn constant(value: f64) -> Self {
		Self {
			base: value,
			step: 0.0,
		}
	}

	#[inline]
	fn at(self, x: i32) -> f64 {
		self.base + self.step * f64::from(x)
	}
}

#[derive(Debug, Clone, Copy)]
enum Colour {
	Flat(u32),
	Smooth([Linear; 4]),
}

/// Texel position along a row.
#[derive(Debug, Clone, Copy)]
enum TexCoords {
	/// Already in texels.
	Affine { u: Linear, v: Linear },
	/// `S`, `T` and `Q`, to divide at each pixel and scale by the texture size.
	Perspective { s: Linear, t: Linear, q: Linear },
}

#[derive(Debug, Clone, Copy)]
struct RowAttrs {
	z: Linear,
	colour: Colour,
	coords: TexCoords,
	fog: Linear,
}

/// Largest value the depth buffer format holds.
const fn depth_max(psm: PixelFormat) -> u32 {
	match psm {
		PixelFormat::Psmz24 | PixelFormat::Psmct24 => 0x00FF_FFFF,
		PixelFormat::Psmz16
		| PixelFormat::Psmz16s
		| PixelFormat::Psmct16
		| PixelFormat::Psmct16s => 0xFFFF,
		_ => u32::MAX,
	}
}

#[inline]
fn word(memory: &Memory, nibble: usize) -> u32 {
	u32::from_le_bytes(memory[(nibble >> 3) & (WORDS - 1)])
}

#[inline]
fn set_word(memory: &mut Memory, nibble: usize, value: u32) {
	memory[(nibble >> 3) & (WORDS - 1)] = value.to_le_bytes();
}

#[inline]
fn half(memory: &Memory, nibble: usize) -> u32 {
	(word(memory, nibble) >> ((nibble & 4) * 4)) & 0xFFFF
}

#[inline]
#[allow(clippy::cast_possible_truncation, reason = "one halfword of the value")]
fn set_half(memory: &mut Memory, nibble: usize, value: u32) {
	let at = (nibble >> 2) & 1;
	let [low, high] = (value as u16).to_le_bytes();
	let slot = &mut memory[(nibble >> 3) & (WORDS - 1)];
	slot[at * 2] = low;
	slot[at * 2 + 1] = high;
}

#[inline]
fn byte(memory: &Memory, nibble: usize) -> u32 {
	u32::from(memory[(nibble >> 3) & (WORDS - 1)][(nibble >> 1) & 3])
}

/// A 16-bit pixel as `RGBA` words, with the alpha bit read as 0 or 0x80.
#[inline]
pub(crate) const fn expand16(raw: u32) -> u32 {
	((raw & 0x1F) << 3)
		| ((raw & 0x3E0) << 6)
		| ((raw & 0x7C00) << 9)
		| if raw & 0x8000 != 0 { 0x8000_0000 } else { 0 }
}

/// The 16-bit pixel of an `RGBA` word: the top five bits of each colour and the top alpha bit.
#[inline]
pub(crate) const fn pack16(rgba: u32) -> u32 {
	((rgba >> 3) & 0x1F) | ((rgba >> 6) & 0x3E0) | ((rgba >> 9) & 0x7C00) | ((rgba >> 16) & 0x8000)
}

/// Alpha that `TEXA` gives a 24-bit or 16-bit texel: `TA0`, or `TA1` for a 16-bit texel with its
/// alpha bit set. With `AEM`, a black texel without that bit is transparent.
#[inline]
#[allow(clippy::cast_possible_truncation, reason = "8-bit fields")]
pub(crate) const fn expand_alpha(rgba: u32, texa: u64) -> u32 {
	let alpha = if rgba & 0x8000_0000 != 0 {
		(texa >> 32) as u8
	} else if (texa >> 15) & 1 != 0 && rgba.trailing_zeros() >= 24 {
		0
	} else {
		texa as u8
	};
	(rgba & 0x00FF_FFFF) | ((alpha as u32) << 24)
}

/// How a frame buffer format reads and writes a pixel as an `RGBA` word.
trait Frame {
	fn load(memory: &Memory, nibble: usize) -> u32;
	/// Stores `rgba`, keeping the bits of the pixel that are set in `keep`.
	fn store(memory: &mut Memory, nibble: usize, rgba: u32, keep: u32);
}

struct Frame32;
struct Frame24;
struct Frame16;

impl Frame for Frame32 {
	#[inline]
	fn load(memory: &Memory, nibble: usize) -> u32 {
		word(memory, nibble)
	}

	#[inline]
	fn store(memory: &mut Memory, nibble: usize, rgba: u32, keep: u32) {
		let value = if keep == 0 {
			rgba
		} else {
			(rgba & !keep) | (word(memory, nibble) & keep)
		};
		set_word(memory, nibble, value);
	}
}

impl Frame for Frame24 {
	/// A 24-bit pixel reads with the alpha 0x80 that blending uses as its destination alpha.
	#[inline]
	fn load(memory: &Memory, nibble: usize) -> u32 {
		(word(memory, nibble) & 0x00FF_FFFF) | 0x8000_0000
	}

	#[inline]
	fn store(memory: &mut Memory, nibble: usize, rgba: u32, keep: u32) {
		Frame32::store(memory, nibble, rgba, keep | 0xFF00_0000);
	}
}

impl Frame for Frame16 {
	#[inline]
	fn load(memory: &Memory, nibble: usize) -> u32 {
		expand16(half(memory, nibble))
	}

	#[inline]
	fn store(memory: &mut Memory, nibble: usize, rgba: u32, keep: u32) {
		let keep = pack16(keep);
		let value = if keep == 0 {
			pack16(rgba)
		} else {
			(pack16(rgba) & !keep) | (half(memory, nibble) & keep)
		};
		set_half(memory, nibble, value);
	}
}

/// How a texture format reads a texel as an `RGBA` word.
trait Texel {
	fn fetch(canvas: &Canvas<'_>, nibble: usize, texa: u64) -> u32;
}

macro_rules! texel {
	($name:ident, |$canvas:ident, $nibble:ident, $texa:ident| $body:expr) => {
		struct $name;
		impl Texel for $name {
			#[inline]
			fn fetch($canvas: &Canvas<'_>, $nibble: usize, $texa: u64) -> u32 {
				$body
			}
		}
	};
}

texel!(Direct32, |c, n, _texa| word(c.memory, n));
texel!(Direct24, |c, n, texa| expand_alpha(
	word(c.memory, n) & 0x00FF_FFFF,
	texa
));
texel!(Direct16, |c, n, texa| expand_alpha(
	expand16(half(c.memory, n)),
	texa
));
texel!(Index8, |c, n, _texa| c.palette
	[byte(c.memory, n) as usize & 0xFF]);
texel!(Index4, |c, n, _texa| c.palette
	[(byte(c.memory, n) >> ((n & 1) * 4)) as usize & 0x0F]);
texel!(Index8H, |c, n, _texa| c.palette
	[(word(c.memory, n) >> 24) as usize & 0xFF]);
texel!(Index4Hl, |c, n, _texa| c.palette
	[(word(c.memory, n) >> 24) as usize & 0x0F]);
texel!(Index4Hh, |c, n, _texa| c.palette
	[(word(c.memory, n) >> 28) as usize & 0x0F]);

/// `floor` as an integer. `f64::floor` is a library call on the baseline `x86-64` target.
#[inline]
#[allow(
	clippy::cast_possible_truncation,
	reason = "the cast saturates, and every value of the result is handled by the wrap modes"
)]
fn floor_i32(value: f64) -> i32 {
	let truncated = value as i32;
	if f64::from(truncated) > value {
		truncated.wrapping_sub(1)
	} else {
		truncated
	}
}

#[inline]
fn texel_position(coords: &TexCoords, texture: &Texture, x: i32) -> (f64, f64) {
	match *coords {
		TexCoords::Affine { u, v } => (u.at(x), v.at(x)),
		TexCoords::Perspective { s, t, q } => {
			let q = q.at(x);
			(
				s.at(x) / q * f64::from(texture.width),
				t.at(x) / q * f64::from(texture.height),
			)
		}
	}
}

/// The two columns or rows that a bilinear sample mixes and the weight of the second, in
/// sixteenths. Texel centres sit half a texel from the integer positions.
#[inline]
fn filter_axis(wrap: Wrap, position: f64) -> (u32, u32, u32) {
	let fixed = floor_i32((position + BIAS) * 16.0 - 8.0);
	let low = fixed >> 4;
	(
		wrap.apply(low),
		wrap.apply(low.wrapping_add(1)),
		(fixed & 15).cast_unsigned(),
	)
}

/// Mixes four texels with 4-bit weights, two channels per multiplication.
#[inline]
pub(crate) fn mix_texels(texels: [u32; 4], right: u32, down: u32) -> u32 {
	let weights = [
		(16 - right) * (16 - down),
		right * (16 - down),
		(16 - right) * down,
		right * down,
	];
	// The weights add up to 256, so a channel stays below 16 bits.
	let (mut even, mut odd) = (0, 0);
	for (texel, weight) in texels.into_iter().zip(weights) {
		even += (texel & 0x00FF_00FF) * weight;
		odd += ((texel >> 8) & 0x00FF_00FF) * weight;
	}
	((even >> 8) & 0x00FF_00FF) | (odd & 0xFF00_FF00)
}

/// Fetches the texel of every live pixel of a chunk that starts at `x`.
fn sample<T: Texel, const BILINEAR: bool>(
	canvas: &Canvas<'_>,
	texture: &Texture,
	coords: &TexCoords,
	x: i32,
	live: u64,
	out: &mut [u32; CHUNK],
) {
	let rows_at = |v: f64| -> (Row, Row, u32) {
		if BILINEAR {
			let (top, bottom, down) = filter_axis(texture.wrap_v, v);
			(texture.buffer.row(top), texture.buffer.row(bottom), down)
		} else {
			let row = texture
				.buffer
				.row(texture.wrap_v.apply(floor_i32(v + BIAS)));
			(row, row, 0)
		}
	};
	// A sprite keeps its rows of texels for the whole span.
	let fixed_rows = match *coords {
		TexCoords::Affine { v, .. } if v.step == 0.0 => Some(rows_at(v.base)),
		_ => None,
	};
	let mut remaining = live;
	while remaining != 0 {
		let index = remaining.trailing_zeros() as usize & (CHUNK - 1);
		remaining &= remaining - 1;
		#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
		let (u, v) = texel_position(coords, texture, x + index as i32);
		let (top, bottom, down) = match fixed_rows {
			Some(rows) => rows,
			None => rows_at(v),
		};
		let fetch = |row: Row, column: u32| T::fetch(canvas, row.nibble(column), texture.texa);
		out[index] = if BILINEAR {
			let (left, right, across) = filter_axis(texture.wrap_u, u);
			let texels = [
				fetch(top, left),
				fetch(top, right),
				fetch(bottom, left),
				fetch(bottom, right),
			];
			mix_texels(texels, across, down)
		} else {
			fetch(top, texture.wrap_u.apply(floor_i32(u + BIAS)))
		};
	}
}

/// Combines a texel with the vertex colour as `TFX` asks.
#[inline]
pub(crate) fn texture_function(texel: u32, colour: u32, function: u8, has_alpha: bool) -> u32 {
	let [tr, tg, tb, ta] = texel.to_le_bytes().map(u32::from);
	let [vr, vg, vb, va] = colour.to_le_bytes().map(u32::from);
	let modulate = |t: u32, v: u32| ((t * v) >> 7).min(255);
	let (red, green, blue, alpha) = match function {
		// Modulate
		0 => (
			modulate(tr, vr),
			modulate(tg, vg),
			modulate(tb, vb),
			if has_alpha { modulate(ta, va) } else { va },
		),
		// Decal
		1 => (tr, tg, tb, if has_alpha { ta } else { va }),
		// Highlight and highlight 2, which differ in the alpha of an `RGBA` texture
		highlight => (
			(modulate(tr, vr) + va).min(255),
			(modulate(tg, vg) + va).min(255),
			(modulate(tb, vb) + va).min(255),
			match (has_alpha, highlight) {
				(false, _) => va,
				(true, 2) => (ta + va).min(255),
				(true, _) => ta,
			},
		),
	};
	red | (green << 8) | (blue << 16) | (alpha << 24)
}

pub(crate) const fn passes_alpha_test(alpha: u8, method: u8, reference: u8) -> bool {
	match method {
		0 => false,
		1 => true,
		2 => alpha < reference,
		3 => alpha <= reference,
		4 => alpha == reference,
		5 => alpha >= reference,
		6 => alpha > reference,
		_ => alpha != reference,
	}
}

/// `((A - B) * C >> 7) + D` on each colour channel, as `ALPHA` selects, saturated with `clamp`
/// and truncated to eight bits without it. The alpha of the result is the source alpha.
#[inline]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn blend(source: u32, destination: u32, alpha: u64, clamp: bool) -> u32 {
	let factor = match (alpha >> 4) & 3 {
		0 => (source >> 24).cast_signed(),
		1 => (destination >> 24).cast_signed(),
		_ => ((alpha >> 32) & 0xFF) as i32,
	};
	let pick = |select: u64, shift: u32| match select & 3 {
		0 => ((source >> shift) & 0xFF).cast_signed(),
		1 => ((destination >> shift) & 0xFF).cast_signed(),
		_ => 0,
	};
	let channel = |shift: u32| {
		let a = pick(alpha, shift);
		let b = pick(alpha >> 2, shift);
		let d = pick(alpha >> 6, shift);
		let value = (((a - b) * factor) >> 7) + d;
		if clamp {
			value.clamp(0, 255) as u32
		} else {
			value.cast_unsigned() & 0xFF
		}
	};
	channel(0) | (channel(8) << 8) | (channel(16) << 16) | (source & 0xFF00_0000)
}

/// Adds the `DIMX` entry of pixel `(x, y)`, three signed bits, to each colour channel.
#[inline]
pub(crate) fn dithered(rgba: u32, matrix: u64, x: i32, y: i32) -> u32 {
	let entry = (y & 3) * 4 + (x & 3);
	let raw = (matrix >> (entry * 4)) & 7;
	#[allow(clippy::cast_possible_truncation, reason = "three bits")]
	let offset = if raw >= 4 { raw as i32 - 8 } else { raw as i32 };
	let [red, green, blue, alpha] = rgba.to_le_bytes();
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "clamped to a byte"
	)]
	let add = |channel: u8| (i32::from(channel) + offset).clamp(0, 255) as u8;
	u32::from_le_bytes([add(red), add(green), add(blue), alpha])
}

/// `(F * C + (0xFF - F) * FOGCOL) >> 8` on each colour channel.
#[inline]
pub(crate) fn fogged(rgba: u32, fog_colour: u32, fog: u8) -> u32 {
	let [red, green, blue, alpha] = rgba.to_le_bytes();
	let [fog_red, fog_green, fog_blue, _] = fog_colour.to_le_bytes();
	let mix = |colour: u8, fog_channel: u8| {
		let sum =
			u32::from(fog) * u32::from(colour) + u32::from(255 - fog) * u32::from(fog_channel);
		sum.to_le_bytes()[1]
	};
	u32::from_le_bytes([
		mix(red, fog_red),
		mix(green, fog_green),
		mix(blue, fog_blue),
		alpha,
	])
}

/// `ALPHA` selecting `(Cs - Cd) * As + Cd`, the usual transparency.
const SOURCE_OVER: u64 = 0x44;

/// [`blend`] with `ALPHA` [`SOURCE_OVER`] and `COLCLAMP`, without the selections.
#[inline]
pub(crate) fn blend_source_over(source: u32, destination: u32) -> u32 {
	let factor = (source >> 24).cast_signed();
	let channel = |shift: u32| {
		let s = ((source >> shift) & 0xFF).cast_signed();
		let d = ((destination >> shift) & 0xFF).cast_signed();
		((((s - d) * factor) >> 7) + d)
			.clamp(0, 255)
			.cast_unsigned()
	};
	channel(0) | (channel(8) << 8) | (channel(16) << 16) | (source & 0xFF00_0000)
}

/// Bits of a chunk that each later stage applies to.
#[derive(Debug, Clone, Copy)]
struct Writes {
	colour: u64,
	depth: u64,
	/// Pixels whose destination alpha stays.
	keep_alpha: u64,
}

/// Calls `body` for each pixel of a chunk whose bit is set in `live`, one of `count`. A chunk with
/// nothing dropped is a plain loop.
#[inline]
fn for_each_live(live: u64, count: usize, mut body: impl FnMut(usize)) {
	if live == u64::MAX >> (CHUNK - count) {
		for index in 0..count.min(CHUNK) {
			body(index);
		}
	} else {
		let mut remaining = live;
		while remaining != 0 {
			body(remaining.trailing_zeros() as usize & (CHUNK - 1));
			remaining &= remaining - 1;
		}
	}
}

/// Where the pixels of one chunk sit in local memory.
type Addresses = [u32; CHUNK];

/// Runs the depth test on a chunk, leaving in `z` the depth of each pixel.
#[allow(clippy::too_many_arguments, reason = "one stage of the inner loop")]
fn depth_test(
	memory: &Memory,
	depth: &Depth,
	at: &Addresses,
	x: i32,
	(count, live): (usize, u64),
	z_of: Linear,
	z: &mut [u32; CHUNK],
) -> u64 {
	let max = depth_max(depth.buffer.psm);
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "the cast saturates"
	)]
	let value = |column: i32| ((z_of.at(column) + BIAS) as u32).min(max);
	if z_of.step == 0.0 {
		*z = [value(x); CHUNK];
	} else {
		for (column, slot) in (x..).zip(z.iter_mut().take(count)) {
			*slot = value(column);
		}
	}
	if depth.func == DepthFunc::Always {
		return live;
	}
	// `GREATER` is `GEQUAL` against one more, computed without overflow.
	let above = u64::from(depth.func == DepthFunc::Greater);
	let mut passed = 0;
	let halves = max == 0xFFFF;
	for_each_live(live, count, |index| {
		let nibble = at[index] as usize;
		let old = if halves {
			half(memory, nibble)
		} else {
			word(memory, nibble) & max
		};
		passed |= u64::from(u64::from(z[index]) >= u64::from(old) + above) << index;
	});
	passed
}

fn depth_write(
	memory: &mut Memory,
	depth: &Depth,
	at: &Addresses,
	(count, mask): (usize, u64),
	z: &[u32; CHUNK],
) {
	match depth_max(depth.buffer.psm) {
		0xFFFF => for_each_live(mask, count, |index| {
			set_half(memory, at[index] as usize, z[index]);
		}),
		0x00FF_FFFF => for_each_live(mask, count, |index| {
			Frame24::store(memory, at[index] as usize, z[index], 0);
		}),
		_ => for_each_live(mask, count, |index| {
			set_word(memory, at[index] as usize, z[index]);
		}),
	}
}

/// Blends and stores the colours of a chunk.
fn store_colours<F: Frame>(
	memory: &mut Memory,
	state: &State,
	at: &Addresses,
	(x, y): (i32, i32),
	count: usize,
	writes: Writes,
	colours: &mut [u32; CHUNK],
) {
	let live = writes.colour;
	if let Some(alpha) = state.blend {
		let mut destinations = [0; CHUNK];
		for_each_live(live, count, |index| {
			destinations[index] = F::load(memory, at[index] as usize);
		});
		blend_chunk(colours, &destinations, count, alpha, state);
	}
	if let Some(matrix) = state.dither {
		for (column, colour) in (x..).zip(colours.iter_mut().take(count)) {
			*colour = dithered(*colour, matrix, column, y);
		}
	}
	if writes.keep_alpha == 0 {
		let keep = state.mask;
		for_each_live(live, count, |index| {
			F::store(
				memory,
				at[index] as usize,
				colours[index] | state.alpha_bit,
				keep,
			);
		});
	} else {
		for_each_live(live, count, |index| {
			let kept = ((writes.keep_alpha >> index) & 1) as u32 * 0xFF00_0000;
			F::store(
				memory,
				at[index] as usize,
				colours[index] | state.alpha_bit,
				state.mask | kept,
			);
		});
	}
}

/// Blends a chunk of source colours over their destinations.
fn blend_chunk(
	colours: &mut [u32; CHUNK],
	destinations: &[u32; CHUNK],
	count: usize,
	alpha: u64,
	state: &State,
) {
	let pairs = colours.iter_mut().zip(destinations).take(count);
	if state.per_pixel_blend {
		for (colour, &destination) in pairs {
			if *colour & 0x8000_0000 != 0 {
				*colour = blend(*colour, destination, alpha, state.clamp_colour);
			}
		}
	} else if alpha & 0xFF == SOURCE_OVER && state.clamp_colour {
		for (colour, &destination) in pairs {
			*colour = blend_source_over(*colour, destination);
		}
	} else {
		for (colour, &destination) in pairs {
			*colour = blend(*colour, destination, alpha, state.clamp_colour);
		}
	}
}

/// Drops the pixels of a chunk whose destination alpha bit is not the wanted one.
fn destination_test<F: Frame>(
	memory: &Memory,
	at: &Addresses,
	(count, live): (usize, u64),
	wanted: u32,
) -> u64 {
	let mut passed = 0;
	for_each_live(live, count, |index| {
		let pass = F::load(memory, at[index] as usize) & 0x8000_0000 == wanted;
		passed |= u64::from(pass) << index;
	});
	passed
}

/// Whether the frame buffer holds 16-bit pixels.
pub(crate) const fn is_16_bit(psm: PixelFormat) -> bool {
	matches!(
		psm,
		PixelFormat::Psmct16 | PixelFormat::Psmct16s | PixelFormat::Psmz16 | PixelFormat::Psmz16s
	)
}

/// Draws the pixels `x0..x1` of row `y`.
fn span(canvas: &mut Canvas<'_>, state: &State, y: i32, x0: i32, x1: i32, attrs: &RowAttrs) {
	let frame_row = state.frame.row(y.cast_unsigned());
	let depth = state
		.depth
		.map(|depth| (depth, depth.buffer.row(y.cast_unsigned())));
	let mut frame_at = [0; CHUNK];
	let mut depth_at = [0; CHUNK];
	let mut z = [0; CHUNK];
	let mut x = x0;
	while x < x1 {
		#[allow(clippy::cast_sign_loss, reason = "x < x1")]
		let count = ((x1 - x) as usize).min(CHUNK);
		let mut live = u64::MAX >> (CHUNK - count);
		frame_row.nibbles(x.cast_unsigned(), &mut frame_at[..count]);
		if let Some(wanted) = state.destination_alpha {
			live = if is_16_bit(state.frame.psm) {
				destination_test::<Frame16>(canvas.memory, &frame_at, (count, live), wanted)
			} else {
				destination_test::<Frame32>(canvas.memory, &frame_at, (count, live), wanted)
			};
		}
		if let Some((depth, row)) = &depth {
			row.nibbles(x.cast_unsigned(), &mut depth_at[..count]);
			live = depth_test(
				canvas.memory,
				depth,
				&depth_at,
				x,
				(count, live),
				attrs.z,
				&mut z,
			);
		}
		if live != 0 {
			let writes = shade(canvas, state, (x, y), count, live, attrs, &frame_at);
			if let Some((depth, _)) = &depth
				&& depth.write
			{
				depth_write(canvas.memory, depth, &depth_at, (count, writes.depth), &z);
			}
		}
		#[allow(
			clippy::cast_possible_truncation,
			clippy::cast_possible_wrap,
			reason = "at most 64"
		)]
		{
			x += count as i32;
		}
	}
}

type Sampler = fn(&Canvas<'_>, &Texture, &TexCoords, i32, u64, &mut [u32; CHUNK]);

/// The sampling loop of a texture format and filter.
fn sampler<const BILINEAR: bool>(psm: PixelFormat) -> Sampler {
	match psm {
		PixelFormat::Psmct32 | PixelFormat::Psmz32 => sample::<Direct32, BILINEAR>,
		PixelFormat::Psmct24 | PixelFormat::Psmz24 => sample::<Direct24, BILINEAR>,
		PixelFormat::Psmct16
		| PixelFormat::Psmct16s
		| PixelFormat::Psmz16
		| PixelFormat::Psmz16s => sample::<Direct16, BILINEAR>,
		PixelFormat::Psmt8 => sample::<Index8, BILINEAR>,
		PixelFormat::Psmt4 => sample::<Index4, BILINEAR>,
		PixelFormat::Psmt8h => sample::<Index8H, BILINEAR>,
		PixelFormat::Psmt4hl => sample::<Index4Hl, BILINEAR>,
		PixelFormat::Psmt4hh => sample::<Index4Hh, BILINEAR>,
	}
}

/// Colours, textures, alpha-tests and writes the live pixels of a chunk, and says where depth
/// goes.
fn shade(
	canvas: &mut Canvas<'_>,
	state: &State,
	(x, y): (i32, i32),
	count: usize,
	live: u64,
	attrs: &RowAttrs,
	frame_at: &Addresses,
) -> Writes {
	let mut colours = [0; CHUNK];
	match &attrs.colour {
		Colour::Flat(rgba) => colours = [*rgba; CHUNK],
		Colour::Smooth(channels) => {
			for (column, colour) in (x..).zip(colours.iter_mut().take(count)) {
				#[allow(
					clippy::cast_possible_truncation,
					clippy::cast_sign_loss,
					reason = "the cast saturates"
				)]
				let channel = |linear: Linear| (linear.at(column) + BIAS) as u8;
				*colour = u32::from_le_bytes([
					channel(channels[0]),
					channel(channels[1]),
					channel(channels[2]),
					channel(channels[3]),
				]);
			}
		}
	}

	if let Some(texture) = &state.texture {
		let mut texels = [0; CHUNK];
		let sampler = if texture.bilinear {
			sampler::<true>(texture.buffer.psm)
		} else {
			sampler::<false>(texture.buffer.psm)
		};
		sampler(canvas, texture, &attrs.coords, x, live, &mut texels);
		// Modulating by 0x80 leaves a channel as it is, the usual case of 2D drawing.
		let neutral = texture.function == 0
			&& matches!(attrs.colour, Colour::Flat(rgba) if rgba & 0x00FF_FFFF == 0x0080_8080);
		if let Colour::Flat(rgba) = attrs.colour
			&& neutral
			&& (!texture.has_alpha || rgba >> 24 == 0x80)
		{
			// Without `TCC` the alpha is the vertex's.
			let (keep, add) = if texture.has_alpha {
				(u32::MAX, 0)
			} else {
				(0x00FF_FFFF, rgba & 0xFF00_0000)
			};
			for (colour, texel) in colours.iter_mut().zip(texels) {
				*colour = (texel & keep) | add;
			}
		} else {
			for (colour, texel) in colours.iter_mut().zip(texels).take(count) {
				*colour = texture_function(texel, *colour, texture.function, texture.has_alpha);
			}
		}
	}

	if let Some(fog_colour) = state.fog {
		for (column, colour) in (x..).zip(colours.iter_mut().take(count)) {
			#[allow(
				clippy::cast_possible_truncation,
				clippy::cast_sign_loss,
				reason = "the cast saturates"
			)]
			let fog = (attrs.fog.at(column) + BIAS) as u8;
			*colour = fogged(*colour, fog_colour, fog);
		}
	}

	let mut writes = Writes {
		colour: live,
		depth: live,
		keep_alpha: 0,
	};
	if let Some(test) = state.alpha_test {
		let mut failed = 0;
		for (index, colour) in colours.iter().enumerate().take(count) {
			let passes = passes_alpha_test(colour.to_le_bytes()[3], test.method, test.reference);
			failed |= u64::from(!passes) << index;
		}
		failed &= live;
		match test.fail {
			AlphaFail::Keep => {
				writes.colour &= !failed;
				writes.depth &= !failed;
			}
			AlphaFail::FrameOnly => writes.depth &= !failed,
			AlphaFail::DepthOnly => writes.colour &= !failed,
			// Keeps destination alpha in `PSMCT32` and is `FB_ONLY` otherwise.
			AlphaFail::RgbOnly => {
				writes.depth &= !failed;
				if state.frame.psm == PixelFormat::Psmct32 {
					writes.keep_alpha = failed;
				}
			}
		}
	}

	let (at, memory) = ((x, y), &mut *canvas.memory);
	match state.frame.psm {
		PixelFormat::Psmct24 | PixelFormat::Psmz24 => {
			store_colours::<Frame24>(memory, state, frame_at, at, count, writes, &mut colours);
		}
		psm if is_16_bit(psm) => {
			store_colours::<Frame16>(memory, state, frame_at, at, count, writes, &mut colours);
		}
		_ => store_colours::<Frame32>(memory, state, frame_at, at, count, writes, &mut colours),
	}
	writes
}

/// First pixel at or after a position in sixteenths.
const fn ceil16(position: i32) -> i32 {
	position.saturating_add(15) >> 4
}

/// The attributes of a sprite: linear between its two corners, everything else from the second.
struct Sprite {
	v0: Vertex,
	v1: Vertex,
	perspective: bool,
	size: (f64, f64),
}

impl Sprite {
	fn new(state: &State, v0: Vertex, v1: Vertex) -> Self {
		let size = state.texture.map_or((0.0, 0.0), |texture| {
			(f64::from(texture.width), f64::from(texture.height))
		});
		Self {
			v0,
			v1,
			perspective: state.perspective,
			size,
		}
	}

	/// Texel coordinates of the two corners. A sprite takes `Q` from its second vertex.
	fn corners(&self) -> ((f64, f64), (f64, f64)) {
		if self.perspective {
			let q = f64::from(self.v1.q);
			let scale = |vertex: &Vertex| {
				(
					f64::from(vertex.s) / q * self.size.0,
					f64::from(vertex.t) / q * self.size.1,
				)
			};
			(scale(&self.v0), scale(&self.v1))
		} else {
			let pick = |vertex: &Vertex| (f64::from(vertex.u), f64::from(vertex.v));
			(pick(&self.v0), pick(&self.v1))
		}
	}

	/// Pixel rows of the sprite before the scissor, as a half-open range.
	fn rows(&self) -> (i32, i32) {
		(
			ceil16(self.v0.y.min(self.v1.y)),
			ceil16(self.v0.y.max(self.v1.y)),
		)
	}

	fn columns(&self) -> (i32, i32) {
		(
			ceil16(self.v0.x.min(self.v1.x)),
			ceil16(self.v0.x.max(self.v1.x)),
		)
	}

	fn row(&self, y: i32) -> RowAttrs {
		let ((u0, v0), (u1, v1)) = self.corners();
		let dx = f64::from(self.v1.x.wrapping_sub(self.v0.x));
		let dy = f64::from(self.v1.y.wrapping_sub(self.v0.y));
		let u_step = (u1 - u0) / dx;
		let u = Linear {
			base: u0 - u_step * f64::from(self.v0.x),
			step: u_step * 16.0,
		};
		let v = v0 + (v1 - v0) / dy * f64::from((y * 16).wrapping_sub(self.v0.y));
		RowAttrs {
			z: Linear::constant(f64::from(self.v1.z)),
			colour: Colour::Flat(self.v1.rgba),
			coords: TexCoords::Affine {
				u,
				v: Linear::constant(v),
			},
			fog: Linear::constant(f64::from(self.v1.fog)),
		}
	}
}

/// Draws a sprite: the rectangle between two corners, the far edges excluded.
pub(crate) fn sprite(canvas: &mut Canvas<'_>, state: &State, v0: Vertex, v1: Vertex) {
	let shape = Sprite::new(state, v0, v1);
	let (sx0, sy0, sx1, sy1) = state.scissor;
	let (x0, x1) = shape.columns();
	let (y0, y1) = shape.rows();
	let (x0, x1) = (x0.max(sx0), x1.min(sx1 + 1));
	if x0 >= x1 {
		return;
	}
	for y in y0.max(sy0)..y1.min(sy1 + 1) {
		span(canvas, state, y, x0, x1, &shape.row(y));
	}
}

/// An attribute that is affine over a triangle.
#[derive(Debug, Clone, Copy, Default)]
struct Plane {
	origin: f64,
	/// Change per sixteenth of a pixel.
	dx: f64,
	dy: f64,
}

/// The setup of a triangle: its edges and the planes of its attributes.
struct Triangle {
	/// Vertices in the order that makes the edge function positive inside.
	corners: [(i64, i64); 3],
	z: Plane,
	colour: [Plane; 4],
	fog: Plane,
	flat: u32,
	gouraud: bool,
	perspective: bool,
	/// `U`, `V` or `S`, `T`, then `Q`.
	coords: [Plane; 3],
}

impl Triangle {
	/// `None` for a triangle without area.
	fn new(state: &State, v0: Vertex, v1: Vertex, v2: Vertex) -> Option<Self> {
		let point = |v: &Vertex| (i64::from(v.x), i64::from(v.y));
		let (p0, p1, p2) = (point(&v0), point(&v1), point(&v2));
		let area = (p1.0 - p0.0) * (p2.1 - p0.1) - (p1.1 - p0.1) * (p2.0 - p0.0);
		if area == 0 {
			return None;
		}
		#[allow(
			clippy::cast_precision_loss,
			reason = "17-bit coordinate differences and their products are exact"
		)]
		let plane = |a0: f64, a1: f64, a2: f64| {
			let (d1, d2) = (a1 - a0, a2 - a0);
			Plane {
				origin: a0,
				dx: (d1 * (p2.1 - p0.1) as f64 - d2 * (p1.1 - p0.1) as f64) / area as f64,
				dy: (d2 * (p1.0 - p0.0) as f64 - d1 * (p2.0 - p0.0) as f64) / area as f64,
			}
		};
		let channel = |shift: u32| {
			let of = |v: &Vertex| f64::from((v.rgba >> shift) & 0xFF);
			plane(of(&v0), of(&v1), of(&v2))
		};
		let attribute = |of: fn(&Vertex) -> f32| {
			plane(f64::from(of(&v0)), f64::from(of(&v1)), f64::from(of(&v2)))
		};
		// With one `Q` for all three vertices the division is the same everywhere.
		#[allow(
			clippy::float_cmp,
			reason = "only identical values take the short path"
		)]
		let perspective = state.perspective && !(v0.q == v1.q && v1.q == v2.q);
		let coords = match (state.texture, state.perspective) {
			(Some(texture), true) if !perspective => {
				let q = f64::from(v0.q);
				let scaled = |of: fn(&Vertex) -> f32, size: u32| {
					let value = |v: &Vertex| f64::from(of(v)) / q * f64::from(size);
					plane(value(&v0), value(&v1), value(&v2))
				};
				[
					scaled(|v| v.s, texture.width),
					scaled(|v| v.t, texture.height),
					Plane::default(),
				]
			}
			(_, true) => [attribute(|v| v.s), attribute(|v| v.t), attribute(|v| v.q)],
			(_, false) => [attribute(|v| v.u), attribute(|v| v.v), Plane::default()],
		};
		Some(Self {
			corners: if area > 0 { [p0, p1, p2] } else { [p0, p2, p1] },
			z: plane(f64::from(v0.z), f64::from(v1.z), f64::from(v2.z)),
			colour: [channel(0), channel(8), channel(16), channel(24)],
			fog: plane(f64::from(v0.fog), f64::from(v1.fog), f64::from(v2.fog)),
			flat: v2.rgba,
			// Equal vertex colours interpolate to themselves.
			gouraud: state.gouraud && !(v0.rgba == v1.rgba && v1.rgba == v2.rgba),
			perspective,
			coords,
		})
	}

	/// Pixel rows that the triangle can cover, inclusive.
	fn rows(&self) -> (i32, i32) {
		let ys = self.corners.map(|(_, y)| y);
		let low = ys.into_iter().min().unwrap_or(0);
		let high = ys.into_iter().max().unwrap_or(0);
		#[allow(clippy::cast_possible_truncation, reason = "17-bit window coordinates")]
		(ceil16(low as i32), (high >> 4) as i32)
	}

	/// Pixel columns of row `y` inside the triangle and inside `low..=high`.
	#[allow(
		clippy::cast_possible_truncation,
		reason = "bounded by the scissor columns"
	)]
	fn columns(&self, y: i32, low: i32, high: i32) -> Option<(i32, i32)> {
		let [a, b, c] = self.corners;
		let row = i64::from(y) * 16;
		let (mut low, mut high) = (i64::from(low), i64::from(high));
		for (from, to) in [(a, b), (b, c), (c, a)] {
			let (dx, dy) = (to.0 - from.0, to.1 - from.1);
			// The edge function at pixel column `x` is `at_zero - 16 * dy * x`.
			let at_zero = dx * (row - from.1) + dy * from.0;
			// Left and top edges own the pixels they cross.
			let owns = dy < 0 || (dy == 0 && dx > 0);
			let least = i64::from(!owns);
			match dy.signum() {
				1 => high = high.min((at_zero - least).div_euclid(16 * dy)),
				-1 => low = low.max(-(at_zero - least).div_euclid(-16 * dy)),
				_ if at_zero < least => return None,
				_ => {}
			}
		}
		(low <= high).then_some((low as i32, high as i32))
	}

	fn row(&self, y: i32) -> RowAttrs {
		let (x0, y0) = self.corners[0];
		// Which vertex the planes start from: the first as submitted, which both windings keep.
		#[allow(
			clippy::cast_precision_loss,
			reason = "17-bit window coordinates are exact"
		)]
		let (x0, down) = (x0 as f64, (i64::from(y) * 16 - y0) as f64);
		let line = |plane: Plane| Linear {
			base: plane.origin + plane.dy * down - plane.dx * x0,
			step: plane.dx * 16.0,
		};
		let [c0, c1, c2] = self.coords;
		RowAttrs {
			fog: line(self.fog),
			z: line(self.z),
			colour: if self.gouraud {
				Colour::Smooth(self.colour.map(line))
			} else {
				Colour::Flat(self.flat)
			},
			coords: if self.perspective {
				TexCoords::Perspective {
					s: line(c0),
					t: line(c1),
					q: line(c2),
				}
			} else {
				TexCoords::Affine {
					u: line(c0),
					v: line(c1),
				}
			},
		}
	}
}

pub(crate) fn triangle(canvas: &mut Canvas<'_>, state: &State, v0: Vertex, v1: Vertex, v2: Vertex) {
	let Some(shape) = Triangle::new(state, v0, v1, v2) else {
		return;
	};
	let (sx0, sy0, sx1, sy1) = state.scissor;
	let xs = [v0.x, v1.x, v2.x];
	let left = ceil16(xs.into_iter().min().unwrap_or(0)).max(sx0);
	let right = (xs.into_iter().max().unwrap_or(0) >> 4).min(sx1);
	let (top, bottom) = shape.rows();
	for y in top.max(sy0)..=bottom.min(sy1) {
		if let Some((x0, x1)) = shape.columns(y, left, right) {
			span(canvas, state, y, x0, x1 + 1, &shape.row(y));
		}
	}
}

/// Draws the single pixel `(x, y)` with the attributes of `vertex`.
fn pixel(canvas: &mut Canvas<'_>, state: &State, x: i32, y: i32, vertex: &Vertex) {
	let (sx0, sy0, sx1, sy1) = state.scissor;
	if x < sx0 || x > sx1 || y < sy0 || y > sy1 {
		return;
	}
	let (u, v) = match state.texture {
		Some(texture) if state.perspective => {
			let q = f64::from(vertex.q);
			(
				f64::from(vertex.s) / q * f64::from(texture.width),
				f64::from(vertex.t) / q * f64::from(texture.height),
			)
		}
		_ => (f64::from(vertex.u), f64::from(vertex.v)),
	};
	let attrs = RowAttrs {
		z: Linear::constant(f64::from(vertex.z)),
		colour: Colour::Flat(vertex.rgba),
		coords: TexCoords::Affine {
			u: Linear::constant(u),
			v: Linear::constant(v),
		},
		fog: Linear::constant(f64::from(vertex.fog)),
	};
	span(canvas, state, y, x, x + 1, &attrs);
}

/// The pixel nearest to a position in sixteenths.
const fn nearest_pixel(position: i32) -> i32 {
	position.saturating_add(8) >> 4
}

pub(crate) fn point(canvas: &mut Canvas<'_>, state: &State, v: Vertex) {
	pixel(canvas, state, nearest_pixel(v.x), nearest_pixel(v.y), &v);
}

/// Draws a line by stepping one pixel along its longer axis.
pub(crate) fn line(canvas: &mut Canvas<'_>, state: &State, v0: Vertex, v1: Vertex) {
	let (dx, dy) = (
		f64::from(v1.x.wrapping_sub(v0.x)),
		f64::from(v1.y.wrapping_sub(v0.y)),
	);
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "clamped to 1..=2048"
	)]
	let steps = (dx.abs().max(dy.abs()) / 16.0).clamp(1.0, 2048.0).ceil() as u32;
	for step in 0..=steps {
		let part = f64::from(step) / f64::from(steps);
		let mix = |a: f32, b: f32| {
			#[allow(clippy::cast_possible_truncation, reason = "between two f32 values")]
			let value = (f64::from(a) + (f64::from(b) - f64::from(a)) * part) as f32;
			value
		};
		let channel = |shift: u32| {
			let (a, b) = ((v0.rgba >> shift) & 0xFF, (v1.rgba >> shift) & 0xFF);
			#[allow(
				clippy::cast_possible_truncation,
				clippy::cast_sign_loss,
				reason = "between two bytes"
			)]
			let value = (f64::from(a) + (f64::from(b) - f64::from(a)) * part + 0.5) as u8;
			value
		};
		#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
		let z = (f64::from(v0.z) + (f64::from(v1.z) - f64::from(v0.z)) * part + 0.5) as u32;
		// Flat shading takes the colour of the last vertex.
		let rgba = if state.gouraud {
			u32::from_le_bytes([channel(0), channel(8), channel(16), channel(24)])
		} else {
			v1.rgba
		};
		let vertex = Vertex {
			x: 0,
			y: 0,
			z,
			u: mix(v0.u, v1.u),
			v: mix(v0.v, v1.v),
			s: mix(v0.s, v1.s),
			t: mix(v0.t, v1.t),
			q: mix(v0.q, v1.q),
			rgba,
			fog: {
				let (a, b) = (f64::from(v0.fog), f64::from(v1.fog));
				#[allow(
					clippy::cast_possible_truncation,
					clippy::cast_sign_loss,
					reason = "between two bytes"
				)]
				let value = (a + (b - a) * part + 0.5) as u8;
				value
			},
		};
		let x = floor_i32((f64::from(v0.x) + dx * part + 8.0) / 16.0);
		let y = floor_i32((f64::from(v0.y) + dy * part + 8.0) / 16.0);
		pixel(canvas, state, x, y, &vertex);
	}
}

#[cfg(test)]
mod tests;
