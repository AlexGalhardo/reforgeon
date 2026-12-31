//! A second, deliberately plain rasteriser: it asks every pixel whether the primitive covers it,
//! weighs the vertices for its attributes and reads and writes memory one pixel at a time. Random
//! primitives under random states must leave local memory bit for bit as the pipeline does.

use super::*;

/// Side of the square of pixels the random primitives are drawn into.
const SIDE: i32 = 64;

struct Random(u64);

impl Random {
	fn next(&mut self) -> u64 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		self.0
	}

	fn below(&mut self, limit: u64) -> u64 {
		self.next() % limit
	}

	#[expect(clippy::cast_possible_truncation, reason = "small test values")]
	fn number(&mut self, limit: u64) -> u32 {
		self.below(limit) as u32
	}

	fn flag(&mut self) -> bool {
		self.next() & 1 != 0
	}

	fn pick<T: Copy>(&mut self, of: &[T]) -> T {
		#[expect(
			clippy::cast_possible_truncation,
			reason = "bounded register and coordinate values"
		)]
		let at = self.below(of.len() as u64) as usize;
		of[at]
	}
}

fn random_vertex(random: &mut Random) -> Vertex {
	// Sixteenths from -8 to 72 pixels, often whole pixels so that edges cross sample points.
	let position = |random: &mut Random| {
		let value = random.number(80 * 16).cast_signed() - 8 * 16;
		if random.flag() { value & !15 } else { value }
	};
	#[expect(clippy::cast_precision_loss, reason = "small test values")]
	let fraction = |random: &mut Random, limit: u64| random.below(limit) as f32 / 16.0;
	Vertex {
		x: position(random),
		y: position(random),
		z: match random.below(3) {
			0 => random.number(1 << 16),
			1 => random.number(1 << 24),
			_ => random.number(u64::from(u32::MAX)),
		},
		u: fraction(random, 48 * 16),
		v: fraction(random, 48 * 16),
		s: fraction(random, 3 * 16),
		t: fraction(random, 3 * 16),
		q: 0.5 + fraction(random, 3 * 16),
		// Often the colour that modulation leaves textures unchanged with.
		rgba: match random.below(4) {
			0 => 0x8080_8080,
			1 => 0x0080_8080 | (random.number(256) << 24),
			_ => random.number(u64::from(u32::MAX)),
		},
		fog: random.number(256).to_le_bytes()[0],
	}
}

const fn buffer(block: u32, width: u32, psm: PixelFormat) -> Buffer {
	Buffer { block, width, psm }
}

fn random_state(random: &mut Random) -> State {
	use PixelFormat as P;
	let frame = buffer(
		0,
		1,
		random.pick(&[P::Psmct32, P::Psmct24, P::Psmct16, P::Psmct16s]),
	);
	let depth = (!random.below(4).eq(&0)).then(|| Depth {
		buffer: buffer(
			64 * 32,
			1,
			random.pick(&[P::Psmz32, P::Psmz24, P::Psmz16, P::Psmz16s]),
		),
		func: random.pick(&[DepthFunc::Always, DepthFunc::Gequal, DepthFunc::Greater]),
		write: random.flag(),
	});
	let alpha_test = random.flag().then(|| AlphaTest {
		method: random.pick(&[0, 2, 3, 4, 5, 6, 7]),
		reference: random.number(256).to_le_bytes()[0],
		fail: random.pick(&[
			AlphaFail::Keep,
			AlphaFail::FrameOnly,
			AlphaFail::DepthOnly,
			AlphaFail::RgbOnly,
		]),
	});
	let texture = random.flag().then(|| {
		let size = |random: &mut Random| 1u32 << random.below(6);
		let (width, height) = (size(random), size(random));
		let wrap = |random: &mut Random, size: u32| match random.below(4) {
			0 => Wrap::Repeat(size - 1),
			1 => Wrap::Clamp(size.cast_signed() - 1),
			2 => Wrap::RegionClamp(
				random.number(32).cast_signed(),
				random.number(32).cast_signed(),
			),
			_ => Wrap::RegionRepeat(random.number(32), random.number(32)),
		};
		Texture {
			buffer: buffer(
				128 * 32,
				2,
				random.pick(&[
					P::Psmct32,
					P::Psmct24,
					P::Psmct16,
					P::Psmt8,
					P::Psmt4,
					P::Psmt8h,
					P::Psmt4hl,
					P::Psmt4hh,
				]),
			),
			width,
			height,
			wrap_u: wrap(random, width),
			wrap_v: wrap(random, height),
			function: random.number(4).to_le_bytes()[0],
			has_alpha: random.flag(),
			texa: random.next() & 0x0000_00FF_0000_80FF,
			bilinear: random.flag(),
		}
	});
	State {
		frame,
		scissor: (
			random.number(8).cast_signed(),
			random.number(8).cast_signed(),
			SIDE - 1 - random.number(8).cast_signed(),
			SIDE - 1 - random.number(8).cast_signed(),
		),
		depth,
		alpha_test,
		blend: random
			.flag()
			.then(|| random.below(256) | (random.below(256) << 32)),
		per_pixel_blend: random.below(4) == 0,
		clamp_colour: random.flag(),
		mask: if random.below(4) == 0 {
			random.number(u64::from(u32::MAX))
		} else {
			0
		},
		alpha_bit: if random.below(4) == 0 { 0x8000_0000 } else { 0 },
		destination_alpha: (random.below(4) == 0 && frame.psm != P::Psmct24)
			.then(|| if random.flag() { 0x8000_0000 } else { 0 }),
		fog: (random.below(4) == 0).then(|| random.number(1 << 24)),
		dither: (random.flag() && is_16_bit(frame.psm)).then(|| random.next()),
		texture,
		gouraud: random.flag(),
		perspective: random.flag(),
	}
}

/// `(U, V)` in texels of a vertex, or of a weighted mix of vertices.
fn texel_of(state: &State, parts: &[(Vertex, f64)], sprite_q: Option<f32>) -> (f64, f64) {
	let mix = |of: fn(&Vertex) -> f32| -> f64 {
		parts
			.iter()
			.map(|(vertex, weight)| f64::from(of(vertex)) * weight)
			.sum()
	};
	match state.texture {
		Some(texture) if state.perspective => {
			let q = sprite_q.map_or_else(|| mix(|v| v.q), f64::from);
			(
				mix(|v| v.s) / q * f64::from(texture.width),
				mix(|v| v.t) / q * f64::from(texture.height),
			)
		}
		_ => (mix(|v| v.u), mix(|v| v.v)),
	}
}

fn reference_texel(memory: &[u8], palette: &[u32; 256], texture: &Texture, u: f64, v: f64) -> u32 {
	let wrap = |wrap: Wrap, coord: i32| match wrap {
		Wrap::Repeat(mask) => coord.rem_euclid(mask.cast_signed() + 1).cast_unsigned(),
		Wrap::Clamp(max) => coord.clamp(0, max).cast_unsigned(),
		Wrap::RegionClamp(low, high) => {
			if coord < low && low <= high {
				low.cast_unsigned()
			} else {
				coord.max(low).min(high).cast_unsigned()
			}
		}
		Wrap::RegionRepeat(mask, set) => (coord.cast_unsigned() & mask) | set,
	};
	let fetch = |x: i32, y: i32| {
		let raw = texture
			.buffer
			.read(memory, wrap(texture.wrap_u, x), wrap(texture.wrap_v, y));
		match texture.buffer.psm {
			PixelFormat::Psmct32 => raw,
			PixelFormat::Psmct24 => expand_alpha(raw, texture.texa),
			PixelFormat::Psmct16 => expand_alpha(expand16(raw), texture.texa),
			_ => palette[raw as usize],
		}
	};
	#[expect(clippy::cast_possible_truncation, reason = "small test values")]
	let floor = |position: f64| position.floor() as i32;
	if !texture.bilinear {
		return fetch(floor(u + BIAS), floor(v + BIAS));
	}
	let (fu, fv) = (
		floor((u + BIAS) * 16.0 - 8.0),
		floor((v + BIAS) * 16.0 - 8.0),
	);
	let (x, y) = (fu.div_euclid(16), fv.div_euclid(16));
	let (right, down) = (fu.rem_euclid(16), fv.rem_euclid(16));
	let corners = [
		(fetch(x, y), (16 - right) * (16 - down)),
		(fetch(x + 1, y), right * (16 - down)),
		(fetch(x, y + 1), (16 - right) * down),
		(fetch(x + 1, y + 1), right * down),
	];
	u32::from_le_bytes([0, 8, 16, 24].map(|shift| {
		let sum: u32 = corners
			.iter()
			.map(|&(texel, weight)| ((texel >> shift) & 0xFF) * weight.cast_unsigned())
			.sum();
		(sum >> 8).to_le_bytes()[0]
	}))
}

/// One pixel through the tests and writes of the `GS`, in the order of the hardware manual.
#[expect(
	clippy::too_many_arguments,
	reason = "bounded register and coordinate values"
)]
fn reference_pixel(
	memory: &mut [u8],
	palette: &[u32; 256],
	state: &State,
	x: u32,
	y: u32,
	z: f64,
	colour: u32,
	texel: (f64, f64),
	fog: f64,
) {
	let mut colour = colour;
	let old = state.frame.read(memory, x, y);
	let destination = match state.frame.psm {
		PixelFormat::Psmct32 => old,
		PixelFormat::Psmct24 => old | 0x8000_0000,
		_ => expand16(old),
	};
	if let Some(wanted) = state.destination_alpha
		&& destination & 0x8000_0000 != wanted
	{
		return;
	}
	if let Some(texture) = &state.texture {
		let sampled = reference_texel(memory, palette, texture, texel.0, texel.1);
		colour = texture_function(sampled, colour, texture.function, texture.has_alpha);
	}
	if let Some(fog_colour) = state.fog {
		#[expect(
			clippy::cast_possible_truncation,
			clippy::cast_sign_loss,
			reason = "the cast saturates"
		)]
		let coefficient = (fog + BIAS) as u8;
		colour = fogged(colour, fog_colour, coefficient);
	}
	let (mut write_colour, mut keep_alpha, mut write_depth) = (true, false, true);
	if let Some(test) = state.alpha_test
		&& !passes_alpha_test(colour.to_le_bytes()[3], test.method, test.reference)
	{
		match test.fail {
			AlphaFail::Keep => return,
			AlphaFail::FrameOnly => write_depth = false,
			AlphaFail::DepthOnly => write_colour = false,
			AlphaFail::RgbOnly => {
				write_depth = false;
				keep_alpha = state.frame.psm == PixelFormat::Psmct32;
			}
		}
	}
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "the cast saturates"
	)]
	let z =
		((z + BIAS).floor() as u32).min(state.depth.map_or(u32::MAX, |d| depth_max(d.buffer.psm)));
	if let Some(depth) = state.depth {
		let old = depth.buffer.read(memory, x, y);
		let pass = match depth.func {
			DepthFunc::Always => true,
			DepthFunc::Gequal => z >= old,
			DepthFunc::Greater => z > old,
		};
		if !pass {
			return;
		}
	}
	if write_colour {
		if let Some(alpha) = state.blend
			&& (!state.per_pixel_blend || colour >> 31 == 1)
		{
			colour = blend(colour, destination, alpha, state.clamp_colour);
		}
		if let Some(matrix) = state.dither {
			colour = dithered(colour, matrix, x.cast_signed(), y.cast_signed());
		}
		colour |= state.alpha_bit;
		// The destination as a 32-bit pixel supplies every protected bit.
		let mut keep = state.mask;
		if keep_alpha {
			keep |= 0xFF00_0000;
		}
		let stored = match state.frame.psm {
			PixelFormat::Psmct16 | PixelFormat::Psmct16s => {
				(pack16(colour) & !pack16(keep)) | (old & pack16(keep))
			}
			PixelFormat::Psmct24 => (colour & !keep) | (old & keep),
			_ => (colour & !keep) | (destination & keep),
		};
		state.frame.write(memory, x, y, stored);
	}
	if let Some(depth) = state.depth
		&& depth.write
		&& write_depth
	{
		depth.buffer.write(memory, x, y, z);
	}
}

fn inside_scissor(state: &State, x: i32, y: i32) -> bool {
	let (x0, y0, x1, y1) = state.scissor;
	(x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn reference_sprite(
	memory: &mut [u8],
	palette: &[u32; 256],
	state: &State,
	v0: Vertex,
	v1: Vertex,
) {
	for y in 0..SIDE {
		for x in 0..SIDE {
			let covered = x * 16 >= v0.x.min(v1.x)
				&& x * 16 < v0.x.max(v1.x)
				&& y * 16 >= v0.y.min(v1.y)
				&& y * 16 < v0.y.max(v1.y);
			if !covered || !inside_scissor(state, x, y) {
				continue;
			}
			let across = f64::from(x * 16 - v0.x) / f64::from(v1.x - v0.x);
			let down = f64::from(y * 16 - v0.y) / f64::from(v1.y - v0.y);
			let (u, _) = texel_of(state, &[(v0, 1.0 - across), (v1, across)], Some(v1.q));
			let (_, v) = texel_of(state, &[(v0, 1.0 - down), (v1, down)], Some(v1.q));
			reference_pixel(
				memory,
				palette,
				state,
				x.cast_unsigned(),
				y.cast_unsigned(),
				f64::from(v1.z),
				v1.rgba,
				(u, v),
				f64::from(v1.fog),
			);
		}
	}
}

fn reference_triangle(
	memory: &mut [u8],
	palette: &[u32; 256],
	state: &State,
	vertices: [Vertex; 3],
) {
	let [a, b, c] = vertices;
	// Twice the signed area of the triangle `from`, `to`, `point`.
	let edge = |from: (i32, i32), to: (i32, i32), point: (i32, i32)| {
		i64::from(to.0 - from.0) * i64::from(point.1 - from.1)
			- i64::from(to.1 - from.1) * i64::from(point.0 - from.0)
	};
	let at = |v: Vertex| (v.x, v.y);
	let area = edge(at(a), at(b), at(c));
	if area == 0 {
		return;
	}
	let ring = if area > 0 { [a, b, c] } else { [a, c, b] };
	for y in 0..SIDE {
		for x in 0..SIDE {
			let point = (x * 16, y * 16);
			let covered = (0..3).all(|i| {
				let (from, to) = (at(ring[i]), at(ring[(i + 1) % 3]));
				let top = from.1 == to.1 && to.0 > from.0;
				let left = to.1 < from.1;
				let side = edge(from, to, point);
				side > 0 || (side == 0 && (top || left))
			});
			if !covered || !inside_scissor(state, x, y) {
				continue;
			}
			#[expect(clippy::cast_precision_loss, reason = "small products")]
			let weight =
				|from: Vertex, to: Vertex| edge(at(from), at(to), point) as f64 / area as f64;
			let parts = [(a, weight(b, c)), (b, weight(c, a)), (c, weight(a, b))];
			let mixed =
				|of: &dyn Fn(&Vertex) -> f64| -> f64 { parts.iter().map(|(v, w)| of(v) * w).sum() };
			let colour = if state.gouraud {
				u32::from_le_bytes([0, 8, 16, 24].map(|shift| {
					let value = mixed(&|v| f64::from((v.rgba >> shift) & 0xFF));
					#[expect(
						clippy::cast_possible_truncation,
						clippy::cast_sign_loss,
						reason = "the cast saturates"
					)]
					let byte = (value + BIAS) as u8;
					byte
				}))
			} else {
				c.rgba
			};
			reference_pixel(
				memory,
				palette,
				state,
				x.cast_unsigned(),
				y.cast_unsigned(),
				mixed(&|v| f64::from(v.z)),
				colour,
				texel_of(state, &parts, None),
				mixed(&|v| f64::from(v.fog)),
			);
		}
	}
}

#[derive(Debug, Clone, Copy)]
enum Shape {
	Sprite,
	Triangle,
}

fn differential(seed: u64, shape: Shape, rounds: u32) {
	let mut random = Random(seed);
	let mut memory = vec![0u8; GS_VRAM_SIZE];
	// Frame, depth and texture pages start with noise, so tests and blending see real values.
	for byte in memory.iter_mut().take(256 * 8192) {
		*byte = random.next().to_le_bytes()[0];
	}
	let mut plain = memory.clone();
	let mut palette = [0; 256];
	for colour in &mut palette {
		*colour = random.number(u64::from(u32::MAX));
	}
	let mut drawing_rounds = 0;
	for round in 0..rounds {
		let before = plain.clone();
		let state = random_state(&mut random);
		let mut vertices = [(); 3].map(|()| random_vertex(&mut random));
		if random.flag() {
			let rgba = vertices[0].rgba;
			for vertex in &mut vertices {
				vertex.rgba = rgba;
			}
		}
		let mut canvas = Canvas {
			memory: <&mut Memory>::try_from(memory.as_chunks_mut::<4>().0)
				.unwrap_or_else(|_| unreachable!("local memory has its fixed size")),
			palette: &palette,
		};
		match shape {
			Shape::Sprite => {
				sprite(&mut canvas, &state, vertices[0], vertices[1]);
				reference_sprite(&mut plain, &palette, &state, vertices[0], vertices[1]);
			}
			Shape::Triangle => {
				triangle(&mut canvas, &state, vertices[0], vertices[1], vertices[2]);
				reference_triangle(&mut plain, &palette, &state, vertices);
			}
		}
		drawing_rounds += u32::from(before != plain);
		// The slice comparison is far faster than the search, which only words the failure.
		assert!(
			memory == plain,
			"byte {:?} differs: seed {seed}, round {round}, {shape:?}, {state:?}, {vertices:?}",
			memory.iter().zip(&plain).position(|(a, b)| a != b)
		);
	}
	assert!(
		drawing_rounds > rounds / 4,
		"only {drawing_rounds} of {rounds} primitives drew anything"
	);
}

#[test]
fn random_sprites_match_the_plain_rasteriser() {
	differential(0x9E37_79B9_7F4A_7C15, Shape::Sprite, 600);
}

#[test]
fn random_triangles_match_the_plain_rasteriser() {
	differential(0x2545_F491_4F6C_DD1D, Shape::Triangle, 600);
}
