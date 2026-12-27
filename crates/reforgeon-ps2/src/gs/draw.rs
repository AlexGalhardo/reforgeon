//! Turns the drawing registers into the state of the [`crate::raster`] pipeline and runs it.

use crate::raster::{
	self, AlphaFail, AlphaTest, Canvas, Depth, DepthFunc, Memory, State, Texture, Vertex, Wrap,
	expand_alpha,
};
use crate::vram::{Buffer, PixelFormat};

use super::GsState;

impl GsState {
	/// Resolves the drawing registers of the active context into the state of the pixel pipeline.
	/// `None` when nothing of the primitive can reach memory.
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_possible_wrap,
		reason = "register fields of at most 14 bits"
	)]
	fn draw_state(&self, q: f32) -> Option<State> {
		let attrs = self.active_attrs();
		let second = (attrs >> 9) & 1 != 0;
		let pick = |one: u64, two: u64| if second { two } else { one };
		let frame_reg = pick(self.frame_1, self.frame_2);
		let scissor_reg = pick(self.scissor_1, self.scissor_2);
		let test = pick(self.test_1, self.test_2);
		let zbuf = pick(self.zbuf_1, self.zbuf_2);
		let width = (((frame_reg >> 16) & 0x3F) as u32).max(1);
		let frame = Buffer {
			block: (frame_reg & 0x1FF) as u32 * 32,
			width,
			psm: PixelFormat::from_code(((frame_reg >> 24) & 0x3F) as u32),
		};
		let scissor = (
			(scissor_reg & 0x7FF) as i32,
			((scissor_reg >> 32) & 0x7FF) as i32,
			((scissor_reg >> 16) & 0x7FF) as i32,
			((scissor_reg >> 48) & 0x7FF) as i32,
		);

		// `ZTE = 0` neither tests nor writes depth.
		let mut depth = None;
		if (test >> 16) & 1 != 0 {
			let func = match (test >> 17) & 0x03 {
				0 => return None,
				1 => DepthFunc::Always,
				2 => DepthFunc::Gequal,
				_ => DepthFunc::Greater,
			};
			let write = (zbuf >> 32) & 1 == 0;
			if write || func != DepthFunc::Always {
				depth = Some(Depth {
					buffer: Buffer {
						block: (zbuf & 0x1FF) as u32 * 32,
						width,
						psm: PixelFormat::from_code(0x30 | ((zbuf >> 24) & 0x0F) as u32),
					},
					func,
					write,
				});
			}
		}

		let alpha_test = (test & 1 != 0 && (test >> 1) & 0x07 != 1).then_some(AlphaTest {
			method: ((test >> 1) & 0x07) as u8,
			reference: ((test >> 4) & 0xFF) as u8,
			fail: match (test >> 12) & 0x03 {
				0 => AlphaFail::Keep,
				1 => AlphaFail::FrameOnly,
				2 => AlphaFail::DepthOnly,
				_ => AlphaFail::RgbOnly,
			},
		});

		let texture = ((attrs >> 4) & 1 != 0).then(|| self.texture_state(second, q));

		// A 24-bit buffer has no destination alpha to test.
		let destination_alpha = ((test >> 14) & 1 != 0
			&& !matches!(frame.psm, PixelFormat::Psmct24 | PixelFormat::Psmz24))
		.then_some(if (test >> 15) & 1 != 0 {
			0x8000_0000
		} else {
			0
		});

		Some(State {
			frame,
			scissor,
			depth,
			alpha_test,
			blend: ((attrs >> 6) & 1 != 0).then(|| pick(self.alpha_1, self.alpha_2)),
			per_pixel_blend: self.pabe & 1 != 0,
			clamp_colour: self.colclamp & 1 != 0,
			mask: (frame_reg >> 32) as u32,
			alpha_bit: (pick(self.fba_1, self.fba_2) as u32 & 1) << 31,
			destination_alpha,
			fog: ((attrs >> 5) & 1 != 0).then_some(self.fogcol as u32),
			dither: (self.dthe & 1 != 0 && raster::is_16_bit(frame.psm)).then_some(self.dimx),
			texture,
			gouraud: (attrs >> 3) & 1 != 0,
			perspective: (attrs >> 8) & 1 == 0,
		})
	}

	/// Fills the palette of an indexed texture from the CLUT buffer.
	fn resolve_palette(&mut self, tex0: u64) {
		let entries = match PixelFormat::from_code(((tex0 >> 20) & 0x3F) as u32) {
			PixelFormat::Psmt8 | PixelFormat::Psmt8h => 256,
			PixelFormat::Psmt4 | PixelFormat::Psmt4hl | PixelFormat::Psmt4hh => 16,
			_ => return,
		};
		let narrow = PixelFormat::from_code(((tex0 >> 51) & 0x0F) as u32) != PixelFormat::Psmct32;
		for index in 0..entries {
			let colour = u32::from_le_bytes(self.clut_colour(tex0, index));
			self.palette[index] = if narrow {
				expand_alpha(colour, self.texa)
			} else {
				colour
			};
		}
	}

	/// Rasterises a point, a line or sprite, or a triangle, given by its one to three vertices.
	pub(super) fn draw(&mut self, vertices: &[Vertex]) {
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
		// The last vertex stands for the primitive where one `Q` is needed.
		let q = vertices.last().map_or(1.0, |v| v.q);
		let q = if (self.active_attrs() >> 8) & 1 != 0 {
			1.0
		} else {
			q
		};
		let Some(state) = self.draw_state(q) else {
			return;
		};
		let kind = self.prim & 0x07;
		if state.texture.is_some() {
			let second = (self.active_attrs() >> 9) & 1 != 0;
			self.resolve_palette(if second { self.tex0_2 } else { self.tex0_1 });
		}
		let Ok(memory) = <&mut Memory>::try_from(self.vram.as_chunks_mut::<4>().0) else {
			return;
		};
		let mut canvas = Canvas {
			memory,
			palette: &self.palette,
		};
		match *vertices {
			[v] => raster::point(&mut canvas, &state, v),
			[v0, v1] if kind == 6 => raster::sprite(&mut canvas, &state, v0, v1),
			[v0, v1] => raster::line(&mut canvas, &state, v0, v1),
			[v0, v1, v2] => raster::triangle(&mut canvas, &state, v0, v1, v2),
			_ => {}
		}
	}

	/// The texture of a textured primitive in the given context.
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_possible_wrap,
		reason = "register fields of at most 14 bits"
	)]
	fn texture_state(&self, second: bool, q: f32) -> Texture {
		let pick = |one: u64, two: u64| if second { two } else { one };
		let tex0 = pick(self.tex0_1, self.tex0_2);
		let clamp = pick(self.clamp_1, self.clamp_2);
		let size_u = 1u32 << ((tex0 >> 26) & 0x0F).min(10);
		let size_v = 1u32 << ((tex0 >> 30) & 0x0F).min(10);
		// `low` and `high` are `MINU` / `MAXU` or `MINV` / `MAXV`.
		let wrap = |mode: u64, size: u32, low: u64, high: u64| {
			let (low, high) = ((low & 0x3FF) as u32, (high & 0x3FF) as u32);
			match mode & 3 {
				0 => Wrap::Repeat(size - 1),
				1 => Wrap::Clamp(size as i32 - 1),
				2 => Wrap::RegionClamp(low as i32, high as i32),
				_ => Wrap::RegionRepeat(low, high),
			}
		};
		Texture {
			buffer: Buffer {
				block: (tex0 & 0x3FFF) as u32,
				width: (((tex0 >> 14) & 0x3F) as u32).max(1),
				psm: PixelFormat::from_code(((tex0 >> 20) & 0x3F) as u32),
			},
			width: size_u,
			height: size_v,
			wrap_u: wrap(clamp, size_u, clamp >> 4, clamp >> 14),
			wrap_v: wrap(clamp >> 2, size_v, clamp >> 24, clamp >> 34),
			function: ((tex0 >> 35) & 0x03) as u8,
			has_alpha: (tex0 >> 34) & 1 != 0,
			texa: self.texa,
			bilinear: bilinear_filter(pick(self.tex1_1, self.tex1_2), q),
		}
	}
}

/// Whether `TEX1` filters a primitive bilinearly. Where magnification and minification ask for
/// different filters, the level of detail `log2(1 / |Q|) << L) + K`, or `K` alone with `LCM`,
/// decides between them. Mipmap levels are not selected: the base level is sampled.
fn bilinear_filter(tex1: u64, q: f32) -> bool {
	let magnified = (tex1 >> 5) & 1 != 0;
	let minified = matches!((tex1 >> 6) & 7, 1 | 4 | 5);
	if magnified == minified {
		return magnified;
	}
	// `K` is a signed 12-bit number with 4 fraction bits.
	#[allow(clippy::cast_possible_truncation, reason = "12-bit field")]
	let k = f32::from(((((tex1 >> 32) & 0xFFF) << 4) as u16).cast_signed()) / 256.0;
	let lod = if tex1 & 1 != 0 {
		k
	} else {
		#[allow(clippy::cast_possible_truncation, reason = "2-bit field")]
		let scale = f32::from(1u8 << ((tex1 >> 19) & 3) as u8);
		-q.abs().log2() * scale + k
	};
	if lod <= 0.0 { magnified } else { minified }
}
