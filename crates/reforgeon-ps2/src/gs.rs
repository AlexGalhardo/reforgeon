//! Clean-room PlayStation 2 Graphics Synthesizer (`GS`) and Graphics Interface (`GIF`).
//!
//! Implemented strictly from public PlayStation 2 EE/GS hardware specifications in `#![forbid(unsafe_code)]`
//! safe Rust:
//! - 4 MiB GS local VRAM (`PSMCT32` / `PSMCT16` linear page addressing)
//! - Full `GIFtag` packet decoder (`PACKED`, `REGLIST`, `IMAGE`, `A+D` `0x0E` register dispatch)
//! - Privileged GS registers (`PMODE`, `SMODE2`, `DISPFB1/2`, `DISPLAY1/2`, `BGCOLOR`, `CSR`)
//! - Software rasterizer for `IMAGE` host->VRAM uploads, `SPRITE`, `TRIANGLE` / `TRI_STRIP` /
//!   `TRI_FAN` (Gouraud shaded with scissor clip), `LINE` / `LINE_STRIP`, and `POINT`
//! - Zero-dependency 32-bit top-down BGRA BMP scanout for live presentation in the native window.

/// Size of PlayStation 2 Graphics Synthesizer embedded local VRAM (4 MiB).
pub const GS_VRAM_SIZE: usize = 4 * 1024 * 1024;
/// Default NTSC display width.
pub const GS_DEFAULT_WIDTH: u32 = 640;
/// Default NTSC display height.
pub const GS_DEFAULT_HEIGHT: u32 = 448;

/// Vertex pushed into the GS 3-slot vertex queue (`XYZ2` / `XYZ3`).
#[derive(Debug, Clone, Copy, Default)]
struct GsVertex {
	x: f32,
	y: f32,
	r: u8,
	g: u8,
	b: u8,
	a: u8,
}

/// Active `GIFtag` transfer state parsed from a 128-bit quadword.
#[derive(Debug, Clone, Copy, Default)]
struct GifTagState {
	nloop: u32,
	flg: u8, // 0 = PACKED, 1 = REGLIST, 2/3 = IMAGE
	nreg: u8,
	regs: u64,
	reg_idx: u8,
}

/// GS pixel storage format (subset of `PSM*` codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PixelFormat {
	#[default]
	Psmct32,
	Psmct24,
	Psmct16,
}

impl PixelFormat {
	const fn from_code(code: u32) -> Self {
		match code & 0x3F {
			0x01 => Self::Psmct24,
			0x02 | 0x0A => Self::Psmct16,
			_ => Self::Psmct32,
		}
	}
}

/// Clean-room Graphics Synthesizer (`GS`) + `GIF` state with 4 MiB VRAM.
#[derive(Debug, Clone)]
pub struct GsState {
	pub width: u32,
	pub height: u32,
	/// 4 MiB GS local VRAM.
	pub vram: Vec<u8>,
	/// Scanout RGBA buffer (`0xAABBGGRR`, `width * height`).
	pub framebuffer: Vec<u32>,
	// Privileged GS registers (`0x1200_0000..=0x1200_1080`)
	pub pmode: u64,
	pub smode2: u64,
	pub dispfb1: u64,
	pub display1: u64,
	pub dispfb2: u64,
	pub display2: u64,
	pub bgcolor: u64,
	pub csr: u64,
	// Internal GS drawing registers (via GIF A+D)
	pub prim: u64,
	pub prmode: u64,
	pub prmodecont: u64,
	pub rgbaq: u64,
	pub frame_1: u64,
	pub frame_2: u64,
	pub zbuf_1: u64,
	pub zbuf_2: u64,
	pub xyoffset_1: u64,
	pub xyoffset_2: u64,
	pub scissor_1: u64,
	pub scissor_2: u64,
	pub alpha_1: u64,
	pub alpha_2: u64,
	pub test_1: u64,
	pub test_2: u64,
	// VRAM transfer registers (`BITBLTBUF`, `TRXPOS`, `TRXREG`, `TRXDIR`)
	pub bitbltbuf: u64,
	pub trxpos: u64,
	pub trxreg: u64,
	pub trxdir: u64,
	trx_x: u32,
	trx_y: u32,
	// GIF state & vertex queue
	gif_tag: GifTagState,
	vtx_queue: [GsVertex; 3],
	vtx_count: usize,
	// Telemetry counters
	pub gif_qwords: u64,
	pub gif_packets: u64,
	pub primitives_drawn: u64,
	pub vram_uploads: u64,
	pub frames_presented: u64,
	pub dirty: bool,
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
		let fbw = (width.div_ceil(64)).clamp(1, 32);
		let default_frame = u64::from(fbw) << 16;
		let default_scissor = (u64::from(width.saturating_sub(1)) << 16)
			| (u64::from(height.saturating_sub(1)) << 48);
		Self {
			width,
			height,
			vram: vec![0u8; GS_VRAM_SIZE],
			framebuffer: vec![0xFF00_0000; pixels],
			pmode: 0,
			smode2: 0,
			dispfb1: default_frame,
			display1: 0,
			dispfb2: default_frame,
			display2: 0,
			bgcolor: 0,
			csr: 0,
			prim: 0,
			prmode: 0,
			prmodecont: 1,
			rgbaq: 0x0080_0000_00FF_FFFF,
			frame_1: default_frame,
			frame_2: default_frame,
			zbuf_1: 0,
			zbuf_2: 0,
			xyoffset_1: 0,
			xyoffset_2: 0,
			scissor_1: default_scissor,
			scissor_2: default_scissor,
			alpha_1: 0,
			alpha_2: 0,
			test_1: 0,
			test_2: 0,
			bitbltbuf: 0,
			trxpos: 0,
			trxreg: 0,
			trxdir: 3,
			trx_x: 0,
			trx_y: 0,
			gif_tag: GifTagState::default(),
			vtx_queue: [GsVertex::default(); 3],
			vtx_count: 0,
			gif_qwords: 0,
			gif_packets: 0,
			primitives_drawn: 0,
			vram_uploads: 0,
			frames_presented: 0,
			dirty: false,
		}
	}

	/// True once the guest has drawn primitives, uploaded VRAM pixels, or set a non-black `BGCOLOR`.
	#[must_use]
	pub const fn has_visual_output(&self) -> bool {
		self.primitives_drawn > 0 || self.vram_uploads > 0 || (self.bgcolor & 0x00FF_FFFF) != 0
	}

	/// Clears the scanout display buffer to `rgba` (`0xAABBGGRR`).
	pub fn clear(&mut self, rgba: u32) {
		self.framebuffer.fill(rgba);
		self.dirty = true;
	}

	/// Writes a 64-bit privileged GS register (`0x1200_0000..=0x1200_1080`).
	pub fn write_privileged(&mut self, offset: u32, val: u64) {
		match offset & 0x1FFF {
			0x0000 => self.pmode = val,
			0x0020 => self.smode2 = val,
			0x0070 => {
				self.dispfb1 = val;
				self.dirty = true;
			}
			0x0080 => self.display1 = val,
			0x0090 => {
				self.dispfb2 = val;
				self.dirty = true;
			}
			0x00A0 => self.display2 = val,
			0x00E0 => {
				self.bgcolor = val;
				self.dirty = true;
			}
			0x1000 => {
				// Writing 1 bits to CSR clears status flags; bit 9 resets GS
				self.csr &= !(val & 0x0F);
				if (val & (1 << 9)) != 0 {
					self.gif_tag = GifTagState::default();
					self.vtx_count = 0;
				}
			}
			_ => {}
		}
	}

	/// Feeds one 128-bit quadword into the Graphics Interface (`GIF`) FIFO.
	#[allow(
		clippy::cast_possible_truncation,
		reason = "splitting 128-bit GIF quadword into 64-bit halves"
	)]
	pub fn write_gif_qword(&mut self, qw: u128) {
		self.gif_qwords = self.gif_qwords.saturating_add(1);
		let lo = qw as u64;
		let hi = (qw >> 64) as u64;

		if self.gif_tag.nloop == 0 {
			self.parse_gif_tag(lo, hi);
			return;
		}

		match self.gif_tag.flg {
			0 => self.process_packed_qword(lo, hi),
			1 => self.process_reglist_qword(lo, hi),
			_ => {
				// IMAGE mode: 16 raw bytes of host->VRAM pixel transfer (`HWREG`)
				self.transfer_hwreg(lo);
				self.transfer_hwreg(hi);
				self.gif_tag.nloop = self.gif_tag.nloop.saturating_sub(1);
			}
		}
	}

	#[allow(clippy::cast_possible_truncation)]
	fn parse_gif_tag(&mut self, lo: u64, hi: u64) {
		self.gif_packets = self.gif_packets.saturating_add(1);
		let nloop = (lo & 0x7FFF) as u32;
		let pre = ((lo >> 46) & 1) != 0;
		let prim = (lo >> 47) & 0x07FF;
		let flg = ((lo >> 58) & 0x03) as u8;
		let raw_nreg = ((lo >> 60) & 0x0F) as u8;
		let nreg = if raw_nreg == 0 { 16 } else { raw_nreg };

		if flg == 0 && pre {
			self.write_internal_reg(0x00, prim);
		}
		self.gif_tag = GifTagState {
			nloop,
			flg,
			nreg,
			regs: hi,
			reg_idx: 0,
		};
	}

	fn process_packed_qword(&mut self, lo: u64, hi: u64) {
		let reg_desc = ((self.gif_tag.regs >> (u32::from(self.gif_tag.reg_idx) * 4)) & 0x0F) as u8;
		match reg_desc {
			0x00 => self.write_internal_reg(0x00, lo & 0x07FF),
			0x01 => {
				// PACKED RGBAQ: R[7:0]=lo[7:0], G=lo[39:32], B=hi[7:0], A=hi[39:32]
				let r = lo & 0xFF;
				let g = (lo >> 32) & 0xFF;
				let b = hi & 0xFF;
				let a = (hi >> 32) & 0xFF;
				let packed =
					r | (g << 8) | (b << 16) | (a << 24) | (self.rgbaq & 0xFFFF_FFFF_0000_0000);
				self.write_internal_reg(0x01, packed);
			}
			0x04 | 0x05 => {
				// PACKED XYZF2 / XYZ2
				let x = lo & 0xFFFF;
				let y = (lo >> 32) & 0xFFFF;
				let z = (hi >> 4) & 0xFFFF_FFFF;
				let adc = ((hi >> 47) & 1) != 0;
				let val = x | (y << 16) | ((z & 0xFFFF_FFFF) << 32);
				self.write_internal_reg(if adc { 0x0D } else { 0x05 }, val);
			}
			0x0E => {
				// A+D: hi[7:0] = GS internal register address, lo = 64-bit value
				let addr = (hi & 0xFF) as u8;
				self.write_internal_reg(addr, lo);
			}
			_ => {}
		}

		self.gif_tag.reg_idx += 1;
		if self.gif_tag.reg_idx >= self.gif_tag.nreg {
			self.gif_tag.reg_idx = 0;
			self.gif_tag.nloop = self.gif_tag.nloop.saturating_sub(1);
		}
	}

	fn process_reglist_qword(&mut self, lo: u64, hi: u64) {
		for word in [lo, hi] {
			if self.gif_tag.nloop == 0 {
				break;
			}
			let reg = ((self.gif_tag.regs >> (u32::from(self.gif_tag.reg_idx) * 4)) & 0x0F) as u8;
			if reg != 0x0F {
				self.write_internal_reg(reg, word);
			}
			self.gif_tag.reg_idx += 1;
			if self.gif_tag.reg_idx >= self.gif_tag.nreg {
				self.gif_tag.reg_idx = 0;
				self.gif_tag.nloop = self.gif_tag.nloop.saturating_sub(1);
			}
		}
	}

	/// Writes a 64-bit internal GS register (addressed via GIF `A+D` or `REGLIST`).
	pub fn write_internal_reg(&mut self, reg: u8, val: u64) {
		match reg {
			0x00 => {
				self.prim = val;
				self.vtx_count = 0;
			}
			0x01 => self.rgbaq = val,
			0x04 | 0x05 => self.push_vertex(val, true),
			0x0C | 0x0D => self.push_vertex(val, false),
			0x18 => self.xyoffset_1 = val,
			0x19 => self.xyoffset_2 = val,
			0x1A => self.prmodecont = val,
			0x1B => self.prmode = val,
			0x40 => self.scissor_1 = val,
			0x41 => self.scissor_2 = val,
			0x42 => self.alpha_1 = val,
			0x43 => self.alpha_2 = val,
			0x47 => self.test_1 = val,
			0x48 => self.test_2 = val,
			0x4C => self.frame_1 = val,
			0x4D => self.frame_2 = val,
			0x4E => self.zbuf_1 = val,
			0x4F => self.zbuf_2 = val,
			0x50 => self.bitbltbuf = val,
			0x51 => self.trxpos = val,
			0x52 => self.trxreg = val,
			0x53 => {
				self.trxdir = val & 0x03;
				self.trx_x = 0;
				self.trx_y = 0;
			}
			0x54 => self.transfer_hwreg(val),
			_ => {}
		}
	}

	#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
	fn push_vertex(&mut self, xyz: u64, kick: bool) {
		let ctx = self.active_context();
		let xyoff = if ctx == 0 {
			self.xyoffset_1
		} else {
			self.xyoffset_2
		};
		let ofx = (xyoff & 0xFFFF) as u32;
		let ofy = ((xyoff >> 32) & 0xFFFF) as u32;
		let raw_x = (xyz & 0xFFFF) as u32;
		let raw_y = ((xyz >> 16) & 0xFFFF) as u32;

		let x = (raw_x.cast_signed() - ofx.cast_signed()) as f32 / 16.0;
		let y = (raw_y.cast_signed() - ofy.cast_signed()) as f32 / 16.0;

		let v = GsVertex {
			x,
			y,
			r: (self.rgbaq & 0xFF) as u8,
			g: ((self.rgbaq >> 8) & 0xFF) as u8,
			b: ((self.rgbaq >> 16) & 0xFF) as u8,
			a: ((self.rgbaq >> 24) & 0xFF) as u8,
		};

		let prim_type = (self.prim & 0x07) as u8;
		match prim_type {
			0 => {
				// POINT
				self.vtx_queue[0] = v;
				if kick {
					self.raster_point(v);
				}
			}
			1 | 6 => {
				// LINE or SPRITE (2 vertices)
				if self.vtx_count == 0 {
					self.vtx_queue[0] = v;
					self.vtx_count = 1;
				} else {
					self.vtx_queue[1] = v;
					self.vtx_count = 0;
					if kick {
						if prim_type == 6 {
							self.raster_sprite(self.vtx_queue[0], self.vtx_queue[1]);
						} else {
							self.raster_line(self.vtx_queue[0], self.vtx_queue[1]);
						}
					}
				}
			}
			2 => {
				// LINE_STRIP
				if self.vtx_count == 0 {
					self.vtx_queue[0] = v;
					self.vtx_count = 1;
				} else {
					let prev = self.vtx_queue[0];
					self.vtx_queue[0] = v;
					if kick {
						self.raster_line(prev, v);
					}
				}
			}
			3 => {
				// TRIANGLE
				self.vtx_queue[self.vtx_count.min(2)] = v;
				self.vtx_count += 1;
				if self.vtx_count >= 3 {
					self.vtx_count = 0;
					if kick {
						self.raster_triangle(
							self.vtx_queue[0],
							self.vtx_queue[1],
							self.vtx_queue[2],
						);
					}
				}
			}
			4 => {
				// TRIANGLE_STRIP
				if self.vtx_count < 2 {
					self.vtx_queue[self.vtx_count] = v;
					self.vtx_count += 1;
				} else {
					let (v0, v1) = (self.vtx_queue[0], self.vtx_queue[1]);
					self.vtx_queue[0] = v1;
					self.vtx_queue[1] = v;
					if kick {
						self.raster_triangle(v0, v1, v);
					}
				}
			}
			5 => {
				// TRIANGLE_FAN
				if self.vtx_count < 2 {
					self.vtx_queue[self.vtx_count] = v;
					self.vtx_count += 1;
				} else {
					let (v0, v1) = (self.vtx_queue[0], self.vtx_queue[1]);
					self.vtx_queue[1] = v;
					if kick {
						self.raster_triangle(v0, v1, v);
					}
				}
			}
			_ => {}
		}
	}

	const fn active_context(&self) -> u8 {
		let attrs = if (self.prmodecont & 1) != 0 {
			self.prim
		} else {
			self.prmode
		};
		((attrs >> 9) & 1) as u8
	}

	const fn active_frame(&self) -> (usize, u32, PixelFormat) {
		let reg = if self.active_context() == 0 {
			self.frame_1
		} else {
			self.frame_2
		};
		let fbp = ((reg & 0x1FF) as usize) * 8192;
		let raw_fbw = ((reg >> 16) & 0x3F) as u32;
		let fbw = (if raw_fbw == 0 { 1 } else { raw_fbw }) * 64;
		let psm = PixelFormat::from_code(((reg >> 24) & 0x3F) as u32);
		(fbp, fbw, psm)
	}

	const fn active_scissor(&self) -> (i32, i32, i32, i32) {
		let reg = if self.active_context() == 0 {
			self.scissor_1
		} else {
			self.scissor_2
		};
		let x0 = (reg & 0x7FF) as i32;
		let x1 = ((reg >> 16) & 0x7FF) as i32;
		let y0 = ((reg >> 32) & 0x7FF) as i32;
		let y1 = ((reg >> 48) & 0x7FF) as i32;
		(x0, x1, y0, y1)
	}

	#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
	fn write_vram_pixel(
		&mut self,
		base: usize,
		stride: u32,
		psm: PixelFormat,
		px_x: i32,
		px_y: i32,
		rgba: [u8; 4],
	) {
		if px_x < 0 || px_y < 0 {
			return;
		}
		let idx = (px_y as usize)
			.saturating_mul(stride as usize)
			.saturating_add(px_x as usize);
		match psm {
			PixelFormat::Psmct32 | PixelFormat::Psmct24 => {
				let off = base.saturating_add(idx.saturating_mul(4));
				if off + 4 <= self.vram.len() {
					self.vram[off..off + 4].copy_from_slice(&rgba);
				}
			}
			PixelFormat::Psmct16 => {
				let off = base.saturating_add(idx.saturating_mul(2));
				if off + 2 <= self.vram.len() {
					let px16 = (u16::from(rgba[0] >> 3))
						| (u16::from(rgba[1] >> 3) << 5)
						| (u16::from(rgba[2] >> 3) << 10)
						| (u16::from(rgba[3] >= 0x40) << 15);
					let bytes = px16.to_le_bytes();
					self.vram[off] = bytes[0];
					self.vram[off + 1] = bytes[1];
				}
			}
		}
	}

	#[allow(clippy::cast_possible_truncation)]
	fn raster_point(&mut self, v: GsVertex) {
		let (fbp, fbw, psm) = self.active_frame();
		let (sx0, sx1, sy0, sy1) = self.active_scissor();
		let px_x = v.x.round() as i32;
		let px_y = v.y.round() as i32;
		if px_x >= sx0 && px_x <= sx1 && px_y >= sy0 && px_y <= sy1 {
			self.write_vram_pixel(fbp, fbw, psm, px_x, px_y, [v.r, v.g, v.b, v.a]);
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	#[allow(clippy::cast_possible_truncation)]
	fn raster_sprite(&mut self, v0: GsVertex, v1: GsVertex) {
		let (fbp, fbw, psm) = self.active_frame();
		let (sx0, sx1, sy0, sy1) = self.active_scissor();
		let x0 = (v0.x.min(v1.x).floor() as i32).max(sx0);
		let x1 = (v0.x.max(v1.x).ceil() as i32).min(sx1 + 1);
		let y0 = (v0.y.min(v1.y).floor() as i32).max(sy0);
		let y1 = (v0.y.max(v1.y).ceil() as i32).min(sy1 + 1);
		let color = [v1.r, v1.g, v1.b, v1.a];
		for py in y0..y1 {
			for px in x0..x1 {
				self.write_vram_pixel(fbp, fbw, psm, px, py, color);
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	#[allow(clippy::cast_possible_truncation)]
	fn raster_line(&mut self, v0: GsVertex, v1: GsVertex) {
		let (fbp, fbw, psm) = self.active_frame();
		let (sx0, sx1, sy0, sy1) = self.active_scissor();
		let dx = v1.x - v0.x;
		let dy = v1.y - v0.y;
		let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 2048.0) as i32;
		#[expect(clippy::cast_precision_loss, reason = "steps <= 2048")]
		let inv = 1.0 / steps as f32;
		for step in 0..=steps {
			#[expect(clippy::cast_precision_loss, reason = "step <= 2048")]
			let frac = step as f32 * inv;
			let px_x = (v0.x + dx * frac).round() as i32;
			let px_y = (v0.y + dy * frac).round() as i32;
			if px_x >= sx0 && px_x <= sx1 && px_y >= sy0 && px_y <= sy1 {
				let color = [
					lerp_u8(v0.r, v1.r, frac),
					lerp_u8(v0.g, v1.g, frac),
					lerp_u8(v0.b, v1.b, frac),
					lerp_u8(v0.a, v1.a, frac),
				];
				self.write_vram_pixel(fbp, fbw, psm, px_x, px_y, color);
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
	fn raster_triangle(&mut self, v0: GsVertex, v1: GsVertex, v2: GsVertex) {
		let (fbp, fbw, psm) = self.active_frame();
		let (sx0, sx1, sy0, sy1) = self.active_scissor();
		let min_x = (v0.x.min(v1.x).min(v2.x).floor() as i32).max(sx0);
		let max_x = (v0.x.max(v1.x).max(v2.x).ceil() as i32).min(sx1);
		let min_y = (v0.y.min(v1.y).min(v2.y).floor() as i32).max(sy0);
		let max_y = (v0.y.max(v1.y).max(v2.y).ceil() as i32).min(sy1);
		let area = edge(v0.x, v0.y, v1.x, v1.y, v2.x, v2.y);
		if area.abs() < 1e-4 {
			self.primitives_drawn = self.primitives_drawn.saturating_add(1);
			return;
		}
		let inv_area = 1.0 / area;
		let gouraud = ((self.prim >> 3) & 1) != 0;

		for row in min_y..=max_y {
			let py = row as f32 + 0.5;
			for col in min_x..=max_x {
				let px = col as f32 + 0.5;
				let w0 = edge(v1.x, v1.y, v2.x, v2.y, px, py) * inv_area;
				let w1 = edge(v2.x, v2.y, v0.x, v0.y, px, py) * inv_area;
				let w2 = edge(v0.x, v0.y, v1.x, v1.y, px, py) * inv_area;
				if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
					let color = if gouraud {
						[
							bary_u8(v0.r, v1.r, v2.r, w0, w1, w2),
							bary_u8(v0.g, v1.g, v2.g, w0, w1, w2),
							bary_u8(v0.b, v1.b, v2.b, w0, w1, w2),
							bary_u8(v0.a, v1.a, v2.a, w0, w1, w2),
						]
					} else {
						[v2.r, v2.g, v2.b, v2.a]
					};
					self.write_vram_pixel(fbp, fbw, psm, col, row, color);
				}
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	/// Processes a 64-bit host->VRAM pixel transfer write (`HWREG`, `TRXDIR = 0`).
	#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
	fn transfer_hwreg(&mut self, val: u64) {
		if self.trxdir != 0 {
			return;
		}
		let dbp = (((self.bitbltbuf >> 32) & 0x3FFF) as usize) * 256;
		let dbw = (((self.bitbltbuf >> 48) & 0x3F) as u32).max(1) * 64;
		let dpsm = PixelFormat::from_code(((self.bitbltbuf >> 56) & 0x3F) as u32);
		let dst_origin_x = ((self.trxpos >> 32) & 0x7FF) as u32;
		let dst_origin_y = ((self.trxpos >> 48) & 0x7FF) as u32;
		let rrw = (self.trxreg & 0xFFF) as u32;
		let rrh = ((self.trxreg >> 32) & 0xFFF) as u32;
		if rrw == 0 || rrh == 0 {
			return;
		}

		match dpsm {
			PixelFormat::Psmct32 | PixelFormat::Psmct24 => {
				for shift in [0u32, 32u32] {
					if self.trx_y >= rrh {
						break;
					}
					let px = (val >> shift) as u32;
					let dst_x = (dst_origin_x + self.trx_x) as i32;
					let dst_y = (dst_origin_y + self.trx_y) as i32;
					self.write_vram_pixel(
						dbp,
						dbw,
						dpsm,
						dst_x,
						dst_y,
						[
							(px & 0xFF) as u8,
							((px >> 8) & 0xFF) as u8,
							((px >> 16) & 0xFF) as u8,
							((px >> 24) & 0xFF) as u8,
						],
					);
					self.trx_x += 1;
					if self.trx_x >= rrw {
						self.trx_x = 0;
						self.trx_y += 1;
					}
				}
			}
			PixelFormat::Psmct16 => {
				for shift in [0u32, 16, 32, 48] {
					if self.trx_y >= rrh {
						break;
					}
					let px = ((val >> shift) & 0xFFFF) as u16;
					let color = [
						((px & 0x1F) as u8) << 3,
						(((px >> 5) & 0x1F) as u8) << 3,
						(((px >> 10) & 0x1F) as u8) << 3,
						if (px & 0x8000) != 0 { 0x80 } else { 0x00 },
					];
					let dst_x = (dst_origin_x + self.trx_x) as i32;
					let dst_y = (dst_origin_y + self.trx_y) as i32;
					self.write_vram_pixel(dbp, dbw, dpsm, dst_x, dst_y, color);
					self.trx_x += 1;
					if self.trx_x >= rrw {
						self.trx_x = 0;
						self.trx_y += 1;
					}
				}
			}
		}
		self.vram_uploads = self.vram_uploads.saturating_add(1);
		self.dirty = true;
	}

	/// Draws an axis-aligned GS sprite directly onto `framebuffer` (convenience helper for tests).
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
		self.dirty = true;
	}

	/// Scans out the active GS VRAM display circuit (`DISPFB1`/`DISPFB2` or `FRAME_1`) into
	/// `self.framebuffer` (`0xAABBGGRR`).
	#[allow(clippy::cast_possible_truncation)]
	pub fn scanout_vram(&mut self) {
		let (fbp, fbw, psm) = if (self.pmode & 1) != 0 || (self.pmode & 2) != 0 {
			let disp = if (self.pmode & 1) != 0 {
				self.dispfb1
			} else {
				self.dispfb2
			};
			let fbp = ((disp & 0x1FF) as usize) * 8192;
			let fbw = (((disp >> 9) & 0x3F) as u32).max(self.width.div_ceil(64)) * 64;
			let psm = PixelFormat::from_code(((disp >> 15) & 0x1F) as u32);
			(fbp, fbw, psm)
		} else {
			let reg = self.frame_1;
			let fbp = ((reg & 0x1FF) as usize) * 8192;
			let fbw = (((reg >> 16) & 0x3F) as u32).max(self.width.div_ceil(64)) * 64;
			let psm = PixelFormat::from_code(((reg >> 24) & 0x3F) as u32);
			(fbp, fbw, psm)
		};
		let bg_r = (self.bgcolor & 0xFF) as u32;
		let bg_g = ((self.bgcolor >> 8) & 0xFF) as u32;
		let bg_b = ((self.bgcolor >> 16) & 0xFF) as u32;
		let bg_pixel = 0xFF00_0000 | (bg_b << 16) | (bg_g << 8) | bg_r;

		let disp_w = self.width as usize;
		let disp_h = self.height as usize;
		if self.framebuffer.len() != disp_w * disp_h {
			self.framebuffer.resize(disp_w * disp_h, bg_pixel);
		}
		for row in 0..disp_h {
			let vram_row = row.saturating_mul(fbw as usize);
			let fb_row = row * disp_w;
			for col in 0..disp_w {
				let px = match psm {
					PixelFormat::Psmct32 | PixelFormat::Psmct24 => {
						let off = fbp + (vram_row + col) * 4;
						if off + 4 <= self.vram.len() {
							let red = u32::from(self.vram[off]);
							let green = u32::from(self.vram[off + 1]);
							let blue = u32::from(self.vram[off + 2]);
							if red == 0 && green == 0 && blue == 0 && bg_pixel != 0xFF00_0000 {
								bg_pixel
							} else {
								0xFF00_0000 | (blue << 16) | (green << 8) | red
							}
						} else {
							bg_pixel
						}
					}
					PixelFormat::Psmct16 => {
						let off = fbp + (vram_row + col) * 2;
						if off + 2 <= self.vram.len() {
							let raw = u16::from_le_bytes([self.vram[off], self.vram[off + 1]]);
							let red = u32::from((raw & 0x1F) << 3);
							let green = u32::from(((raw >> 5) & 0x1F) << 3);
							let blue = u32::from(((raw >> 10) & 0x1F) << 3);
							0xFF00_0000 | (blue << 16) | (green << 8) | red
						} else {
							bg_pixel
						}
					}
				};
				self.framebuffer[fb_row + col] = px;
			}
		}
		self.dirty = false;
	}

	/// Encodes `self.framebuffer` into an uncompressed top-down 32-bit BGRA Windows BMP
	/// (54-byte header + raw pixels) for zero-dependency presentation in GPUI.
	#[must_use]
	#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
	pub fn encode_display_bmp(&self) -> Vec<u8> {
		let img_w = self.width;
		let img_h = self.height;
		let pixel_bytes = (img_w as usize) * (img_h as usize) * 4;
		let file_size = (54 + pixel_bytes) as u32;
		let mut out = Vec::with_capacity(54 + pixel_bytes);
		// BITMAPFILEHEADER (14 bytes)
		out.extend_from_slice(b"BM");
		out.extend_from_slice(&file_size.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());
		out.extend_from_slice(&54u32.to_le_bytes());
		// BITMAPINFOHEADER (40 bytes), negative height = top-down scanlines
		out.extend_from_slice(&40u32.to_le_bytes());
		out.extend_from_slice(&(img_w as i32).to_le_bytes());
		out.extend_from_slice(&(-(img_h as i32)).to_le_bytes());
		out.extend_from_slice(&1u16.to_le_bytes()); // planes
		out.extend_from_slice(&32u16.to_le_bytes()); // bpp
		out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
		out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
		out.extend_from_slice(&2835u32.to_le_bytes());
		out.extend_from_slice(&2835u32.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());
		out.extend_from_slice(&0u32.to_le_bytes());

		for &px in &self.framebuffer {
			let red = (px & 0xFF) as u8;
			let green = ((px >> 8) & 0xFF) as u8;
			let blue = ((px >> 16) & 0xFF) as u8;
			let alpha = ((px >> 24) & 0xFF) as u8;
			out.extend_from_slice(&[blue, green, red, alpha]);
		}
		out
	}
}

fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
	(px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
	(f32::from(a) + (f32::from(b) - f32::from(a)) * t)
		.round()
		.clamp(0.0, 255.0) as u8
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn bary_u8(c0: u8, c1: u8, c2: u8, w0: f32, w1: f32, w2: f32) -> u8 {
	(f32::from(c0) * w0 + f32::from(c1) * w1 + f32::from(c2) * w2)
		.round()
		.clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn gif_ad_sprite_rasterizes_into_vram_and_encodes_valid_bmp() {
		let mut gs = GsState::new(64, 64);
		// GIFtag: NLOOP=4, EOP=1, FLG=PACKED(0), NREG=1, REGS=A+D(0xE)
		let tag_lo = 4u64 | (1u64 << 15) | (1u64 << 60);
		let tag_hi = 0x0Eu64;
		gs.write_gif_qword(u128::from(tag_lo) | (u128::from(tag_hi) << 64));

		// 1. PRIM = SPRITE (6) at internal register 0x00
		gs.write_gif_qword(6u128);
		// 2. RGBAQ = fire orange (R=255, G=106, B=26, A=128)
		let color = 255u64 | (106u64 << 8) | (26u64 << 16) | (128u64 << 24);
		gs.write_gif_qword(u128::from(color) | (0x01u128 << 64));
		// 3. XYZ2 = (8.0, 8.0) in 12.4 fixed point
		let v0 = (8u64 << 4) | ((8u64 << 4) << 16);
		gs.write_gif_qword(u128::from(v0) | (0x05u128 << 64));
		// 4. XYZ2 = (24.0, 24.0)
		let v1 = (24u64 << 4) | ((24u64 << 4) << 16);
		gs.write_gif_qword(u128::from(v1) | (0x05u128 << 64));

		assert_eq!(gs.primitives_drawn, 1);
		assert!(gs.has_visual_output());
		gs.scanout_vram();
		// Pixel at (12, 12) should be fire-orange (R=255, G=106, B=26)
		let px = gs.framebuffer[12 * 64 + 12];
		assert_eq!(px & 0xFF, 255);
		assert_eq!((px >> 8) & 0xFF, 106);
		assert_eq!((px >> 16) & 0xFF, 26);

		let bmp = gs.encode_display_bmp();
		assert_eq!(&bmp[0..2], b"BM");
		assert_eq!(bmp.len(), 54 + 64 * 64 * 4);
	}

	#[test]
	fn gif_image_transfer_uploads_pixels_to_vram() {
		let mut gs = GsState::new(64, 64);
		// BITBLTBUF: DBP=0, DBW=1 (64 px), DPSM=0 (PSMCT32)
		gs.write_internal_reg(0x50, 1u64 << 48);
		// TRXPOS: DSAX=0, DSAY=0
		gs.write_internal_reg(0x51, 0);
		// TRXREG: RRW=4, RRH=1
		gs.write_internal_reg(0x52, 4u64 | (1u64 << 32));
		// TRXDIR: Host->Local (0)
		gs.write_internal_reg(0x53, 0);
		// GIFtag: NLOOP=1, EOP=1, FLG=IMAGE(2)
		let tag_lo = 1u64 | (1u64 << 15) | (2u64 << 58);
		gs.write_gif_qword(u128::from(tag_lo));
		// 4 pixels of green (R=0, G=255, B=0, A=255) = 0xFF00_FF00
		let two_px = 0xFF00_FF00u64 | (0xFF00_FF00u64 << 32);
		gs.write_gif_qword(u128::from(two_px) | (u128::from(two_px) << 64));

		assert!(gs.vram_uploads >= 2);
		gs.scanout_vram();
		assert_eq!(gs.framebuffer[0] & 0x00FF_FFFF, 0x0000_FF00);
		assert_eq!(gs.framebuffer[3] & 0x00FF_FFFF, 0x0000_FF00);
	}
}
