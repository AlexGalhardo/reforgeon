//! Clean-room PlayStation 2 Graphics Synthesizer (`GS`) and Graphics Interface (`GIF`).
//!
//! Implemented strictly from public PlayStation 2 EE/GS hardware specifications in
//! `#![forbid(unsafe_code)]` safe Rust:
//! - 4 MiB GS local VRAM in the hardware page, block and column order of every format
//! - Full `GIFtag` packet decoder (`PACKED`, `REGLIST`, `IMAGE`, `A+D` `0x0E` register dispatch)
//! - Privileged GS registers (`PMODE`, `SMODE2`, `DISPFB1/2`, `DISPLAY1/2`, `BGCOLOR`, `CSR`)
//! - Software rasterizer for `IMAGE` host->VRAM uploads, `SPRITE`, `TRIANGLE` / `TRI_STRIP` /
//!   `TRI_FAN`, `LINE` / `LINE_STRIP`, and `POINT` with:
//!   - Gouraud & flat shading
//!   - Texture mapping (`TEX0_1/2`, `CLAMP_1/2`, `UV`, `STQ`, `PSMCT32`/`16`/`PSMT8`/`PSMT4` CLUT,
//!     `TFX` Modulate/Decal/Highlight)
//!   - 32-bit Z-buffer (`ZBUF_1/2`, `TEST_1/2` `ZTE`/`ZTST` NEVER/ALWAYS/GEQUAL/GREATER)
//!   - Alpha test (`ATE`/`ATST`/`AREF`) and PS2 Alpha Blending (`ALPHA_1/2` `(A-B)*C>>7 + D`)
//! - Zero-dependency 32-bit top-down BGRA BMP scanout for live presentation in the native window.

use crate::vram::{Buffer, PixelFormat};

/// Size of PlayStation 2 Graphics Synthesizer embedded local VRAM (4 MiB).
pub const GS_VRAM_SIZE: usize = 4 * 1024 * 1024;
/// Default NTSC display width.
pub const GS_DEFAULT_WIDTH: u32 = 640;
/// Default NTSC display height.
pub const GS_DEFAULT_HEIGHT: u32 = 448;

/// Entries of the on-chip CLUT buffer, which `CSA` addresses in steps of 16.
const CLUT_ENTRIES: usize = 512;
/// `TEX2` rewrites only these `TEX0` fields: `PSM` and everything from `CBP` upwards.
const TEX2_FIELDS: u64 = (0x3F << 20) | (u64::MAX << 37);

/// Column and row of a palette entry in the `CSM1` rectangle of a 64-pixel-wide buffer: 16x16
/// pixels for 256 entries or 8x2 for 16, with bits 3 and 4 of the entry number exchanged.
const fn csm1_position(entry: u32) -> (u32, u32) {
	let swapped = (entry & 0xE7) | ((entry & 0x08) << 1) | ((entry & 0x10) >> 1);
	(swapped & 0x0F, swapped >> 4)
}

/// Vertex pushed into the GS 3-slot vertex queue (`XYZ2` / `XYZ3` / `XYZF2` / `XYZF3`).
#[derive(Debug, Clone, Copy, Default)]
struct GsVertex {
	x: f32,
	y: f32,
	z: u32,
	u: f32,
	v: f32,
	s: f32,
	t: f32,
	q: f32,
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

/// Decoded per-primitive drawing attributes and render target parameters.
#[derive(Debug, Clone, Copy)]
struct DrawParams {
	frame: Buffer,
	scissor: (i32, i32, i32, i32),
	attrs: u64,
	tex0: u64,
	clamp: u64,
	alpha: u64,
	test: u64,
	texa: u64,
	zmsk: bool,
}

impl DrawParams {
	const fn gouraud(&self) -> bool {
		((self.attrs >> 3) & 1) != 0
	}
	const fn tme(&self) -> bool {
		((self.attrs >> 4) & 1) != 0
	}
	const fn abe(&self) -> bool {
		((self.attrs >> 6) & 1) != 0
	}
	const fn fst(&self) -> bool {
		((self.attrs >> 8) & 1) != 0
	}
}

/// Interpolated pixel fragment fed into the GS fragment pipeline.
#[derive(Debug, Clone, Copy)]
struct Fragment {
	px: i32,
	py: i32,
	z: u32,
	rgba: [u8; 4],
	tc_u: f32,
	tc_v: f32,
}

/// Clean-room Graphics Synthesizer (`GS`) + `GIF` state with 4 MiB VRAM and 32-bit Z-buffer.
#[derive(Debug, Clone)]
pub struct GsState {
	pub width: u32,
	pub height: u32,
	/// 4 MiB GS local VRAM.
	pub vram: Vec<u8>,
	/// 32-bit depth buffer (`width * height`) matching active display dimensions.
	pub zbuffer: Vec<u32>,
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
	// Internal GS drawing registers (via GIF A+D / PACKED / REGLIST)
	pub prim: u64,
	pub prmode: u64,
	pub prmodecont: u64,
	pub rgbaq: u64,
	pub st: u64,
	pub uv: u64,
	pub tex0_1: u64,
	pub tex0_2: u64,
	pub clamp_1: u64,
	pub clamp_2: u64,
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
	/// Buffer width and offset of a `CSM2` palette.
	pub texclut: u64,
	/// Alpha of 24-bit and 16-bit texels.
	pub texa: u64,
	// VRAM transfer registers (`BITBLTBUF`, `TRXPOS`, `TRXREG`, `TRXDIR`)
	pub bitbltbuf: u64,
	pub trxpos: u64,
	pub trxreg: u64,
	pub trxdir: u64,
	trx_x: u32,
	trx_y: u32,
	/// Bytes of a 24-bit pixel that a transfer has not completed yet.
	trx_rest: [u8; 3],
	trx_rest_len: usize,
	// GIF state & vertex queue
	gif_tag: GifTagState,
	vtx_queue: [GsVertex; 3],
	vtx_count: usize,
	clut: [[u8; 4]; CLUT_ENTRIES],
	// Telemetry counters
	pub gif_qwords: u64,
	pub gif_packets: u64,
	pub primitives_drawn: u64,
	pub vram_uploads: u64,
	pub frames_presented: u64,
	pub dirty: bool,
	signal_irq: bool,
	finish_irq: bool,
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
			zbuffer: vec![0u32; pixels],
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
			rgbaq: (0x3F80_0000u64 << 32) | 0x80FF_FFFF,
			st: 0,
			uv: 0,
			tex0_1: 0,
			tex0_2: 0,
			clamp_1: 0,
			clamp_2: 0,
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
			texclut: 0,
			texa: 0,
			bitbltbuf: 0,
			trxpos: 0,
			trxreg: 0,
			trxdir: 3,
			trx_x: 0,
			trx_y: 0,
			trx_rest: [0; 3],
			trx_rest_len: 0,
			gif_tag: GifTagState::default(),
			vtx_queue: [GsVertex::default(); 3],
			vtx_count: 0,
			clut: [[0; 4]; CLUT_ENTRIES],
			gif_qwords: 0,
			gif_packets: 0,
			primitives_drawn: 0,
			vram_uploads: 0,
			signal_irq: false,
			finish_irq: false,
			frames_presented: 0,
			dirty: false,
		}
	}

	/// True once the guest has drawn primitives, uploaded VRAM pixels, or set a non-black `BGCOLOR`.
	#[must_use]
	pub const fn has_visual_output(&self) -> bool {
		self.primitives_drawn > 0 || self.vram_uploads > 0 || (self.bgcolor & 0x00FF_FFFF) != 0
	}

	/// Clears the scanout display buffer to `rgba` (`0xAABBGGRR`) and resets the Z-buffer.
	pub fn clear(&mut self, rgba: u32) {
		self.framebuffer.fill(rgba);
		self.zbuffer.fill(0);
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
				// PACKED RGBAQ
				let r = lo & 0xFF;
				let g = (lo >> 32) & 0xFF;
				let b = hi & 0xFF;
				let a = (hi >> 32) & 0xFF;
				let packed =
					r | (g << 8) | (b << 16) | (a << 24) | (self.rgbaq & 0xFFFF_FFFF_0000_0000);
				self.write_internal_reg(0x01, packed);
			}
			0x02 => {
				// PACKED STQ: S=lo[31:0], T=lo[63:32], Q=hi[31:0]
				self.st = lo;
				self.rgbaq = (self.rgbaq & 0x0000_0000_FFFF_FFFF) | ((hi & 0xFFFF_FFFF) << 32);
			}
			0x03 => {
				// PACKED UV: U=lo[13:0], V=lo[45:32]
				let u = lo & 0x3FFF;
				let v = (lo >> 32) & 0x3FFF;
				self.uv = u | (v << 16);
			}
			0x04 => {
				// PACKED XYZF2
				let x = lo & 0xFFFF;
				let y = (lo >> 32) & 0xFFFF;
				let z = (hi >> 4) & 0x00FF_FFFF;
				let adc = ((hi >> 47) & 1) != 0;
				let val = x | (y << 16) | (z << 32);
				self.write_internal_reg(if adc { 0x0C } else { 0x04 }, val);
			}
			0x05 => {
				// PACKED XYZ2
				let x = lo & 0xFFFF;
				let y = (lo >> 32) & 0xFFFF;
				let z = hi & 0xFFFF_FFFF;
				let adc = ((hi >> 47) & 1) != 0;
				let val = x | (y << 16) | (z << 32);
				self.write_internal_reg(if adc { 0x0D } else { 0x05 }, val);
			}
			0x0E => {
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
			0x02 => self.st = val,
			0x03 => self.uv = val,
			0x04 => self.push_vertex(val, true, true),
			0x05 => self.push_vertex(val, true, false),
			0x06 => {
				self.tex0_1 = val;
				self.load_clut(val);
			}
			0x07 => {
				self.tex0_2 = val;
				self.load_clut(val);
			}
			0x08 => self.clamp_1 = val,
			0x09 => self.clamp_2 = val,
			0x0C => self.push_vertex(val, false, true),
			0x0D => self.push_vertex(val, false, false),
			0x16 => {
				self.tex0_1 = (self.tex0_1 & !TEX2_FIELDS) | (val & TEX2_FIELDS);
				self.load_clut(self.tex0_1);
			}
			0x17 => {
				self.tex0_2 = (self.tex0_2 & !TEX2_FIELDS) | (val & TEX2_FIELDS);
				self.load_clut(self.tex0_2);
			}
			0x18 => self.xyoffset_1 = val,
			0x1C => self.texclut = val,
			0x3B => self.texa = val,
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
				self.trx_rest_len = 0;
			}
			0x54 => self.transfer_hwreg(val),
			0x60 => {
				// SIGNAL
				self.csr |= 0x0001;
				self.signal_irq = true;
			}
			0x61 => {
				// FINISH: rasterisation is immediate, so the event is complete at once.
				self.csr |= 0x0002;
				self.finish_irq = true;
			}
			_ => {}
		}
	}

	/// Takes the pending `SIGNAL` interrupt request.
	pub(crate) fn take_signal_irq(&mut self) -> bool {
		std::mem::take(&mut self.signal_irq)
	}

	/// Takes the pending `FINISH` interrupt request.
	pub(crate) fn take_finish_irq(&mut self) -> bool {
		std::mem::take(&mut self.finish_irq)
	}

	#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
	fn build_vertex(&self, xyz: u64, with_fog: bool) -> GsVertex {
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
		let raw_z = if with_fog {
			((xyz >> 32) & 0x00FF_FFFF) as u32
		} else {
			(xyz >> 32) as u32
		};

		let pos_x = (raw_x.cast_signed() - ofx.cast_signed()) as f32 / 16.0;
		let pos_y = (raw_y.cast_signed() - ofy.cast_signed()) as f32 / 16.0;
		let tex_u = ((self.uv & 0x3FFF) as f32) / 16.0;
		let tex_v = (((self.uv >> 16) & 0x3FFF) as f32) / 16.0;
		let tex_s = f32::from_bits(self.st as u32);
		let tex_t = f32::from_bits((self.st >> 32) as u32);
		let q_raw = f32::from_bits((self.rgbaq >> 32) as u32);
		let tex_q = if q_raw.is_finite() && q_raw.abs() > 1e-6 {
			q_raw
		} else {
			1.0
		};

		GsVertex {
			x: pos_x,
			y: pos_y,
			z: raw_z,
			u: tex_u,
			v: tex_v,
			s: tex_s,
			t: tex_t,
			q: tex_q,
			r: (self.rgbaq & 0xFF) as u8,
			g: ((self.rgbaq >> 8) & 0xFF) as u8,
			b: ((self.rgbaq >> 16) & 0xFF) as u8,
			a: ((self.rgbaq >> 24) & 0xFF) as u8,
		}
	}

	fn push_vertex(&mut self, xyz: u64, kick: bool, with_fog: bool) {
		let vtx = self.build_vertex(xyz, with_fog);

		let prim_type = (self.prim & 0x07) as u8;
		match prim_type {
			0 => {
				self.vtx_queue[0] = vtx;
				if kick {
					self.raster_point(vtx);
				}
			}
			1 | 6 => {
				if self.vtx_count == 0 {
					self.vtx_queue[0] = vtx;
					self.vtx_count = 1;
				} else {
					self.vtx_queue[1] = vtx;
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
				if self.vtx_count == 0 {
					self.vtx_queue[0] = vtx;
					self.vtx_count = 1;
				} else {
					let prev = self.vtx_queue[0];
					self.vtx_queue[0] = vtx;
					if kick {
						self.raster_line(prev, vtx);
					}
				}
			}
			3 => {
				self.vtx_queue[self.vtx_count.min(2)] = vtx;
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
				if self.vtx_count < 2 {
					self.vtx_queue[self.vtx_count] = vtx;
					self.vtx_count += 1;
				} else {
					let (v0, v1) = (self.vtx_queue[0], self.vtx_queue[1]);
					self.vtx_queue[0] = v1;
					self.vtx_queue[1] = vtx;
					if kick {
						self.raster_triangle(v0, v1, vtx);
					}
				}
			}
			5 => {
				if self.vtx_count < 2 {
					self.vtx_queue[self.vtx_count] = vtx;
					self.vtx_count += 1;
				} else {
					let (v0, v1) = (self.vtx_queue[0], self.vtx_queue[1]);
					self.vtx_queue[1] = vtx;
					if kick {
						self.raster_triangle(v0, v1, vtx);
					}
				}
			}
			_ => {}
		}
	}

	const fn active_attrs(&self) -> u64 {
		if (self.prmodecont & 1) != 0 {
			self.prim
		} else {
			self.prmode
		}
	}

	const fn active_context(&self) -> u8 {
		((self.active_attrs() >> 9) & 1) as u8
	}

	const fn draw_params(&self) -> DrawParams {
		let attrs = self.active_attrs();
		let ctx = ((attrs >> 9) & 1) as u8;
		let (frame_reg, scissor_reg, tex0, clamp, alpha, test, zbuf) = if ctx == 0 {
			(
				self.frame_1,
				self.scissor_1,
				self.tex0_1,
				self.clamp_1,
				self.alpha_1,
				self.test_1,
				self.zbuf_1,
			)
		} else {
			(
				self.frame_2,
				self.scissor_2,
				self.tex0_2,
				self.clamp_2,
				self.alpha_2,
				self.test_2,
				self.zbuf_2,
			)
		};
		let raw_fbw = ((frame_reg >> 16) & 0x3F) as u32;
		let frame = Buffer {
			block: (frame_reg & 0x1FF) as u32 * 32,
			width: if raw_fbw == 0 { 1 } else { raw_fbw },
			psm: PixelFormat::from_code(((frame_reg >> 24) & 0x3F) as u32),
		};
		let scissor = (
			(scissor_reg & 0x7FF) as i32,
			((scissor_reg >> 16) & 0x7FF) as i32,
			((scissor_reg >> 32) & 0x7FF) as i32,
			((scissor_reg >> 48) & 0x7FF) as i32,
		);
		DrawParams {
			frame,
			scissor,
			attrs,
			tex0,
			clamp,
			alpha,
			test,
			texa: self.texa,
			zmsk: ((zbuf >> 32) & 1) != 0,
		}
	}

	/// Reads a colour pixel `[r, g, b, a]` of `buffer` at `(px_x, px_y)`. A 24-bit pixel reads
	/// with the alpha 0x80 that blending uses as its destination alpha.
	#[allow(clippy::cast_sign_loss)]
	fn read_vram_pixel(&self, buffer: Buffer, px_x: i32, px_y: i32) -> [u8; 4] {
		if px_x < 0 || px_y < 0 {
			return [0, 0, 0, 0];
		}
		let raw = buffer.read(&self.vram, px_x as u32, px_y as u32);
		match buffer.psm {
			PixelFormat::Psmct32 => raw.to_le_bytes(),
			PixelFormat::Psmct24 => {
				let [r, g, b, _] = raw.to_le_bytes();
				[r, g, b, 0x80]
			}
			PixelFormat::Psmct16 | PixelFormat::Psmct16s => expand_rgba16(raw),
			_ => [0, 0, 0, 0],
		}
	}

	/// Samples a texel from GS VRAM according to `TEX0` (`PSMCT32`/`24`/`16`, `PSMT8`/`PSMT4` CLUT)
	/// and `CLAMP` (`REPEAT`/`CLAMP`).
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		clippy::cast_precision_loss,
		clippy::cast_possible_wrap
	)]
	fn sample_texture(&self, p: &DrawParams, u_in: f32, v_in: f32) -> [u8; 4] {
		let texture = Buffer {
			block: (p.tex0 & 0x3FFF) as u32,
			width: (((p.tex0 >> 14) & 0x3F) as u32).max(1),
			psm: PixelFormat::from_code(((p.tex0 >> 20) & 0x3F) as u32),
		};
		let tw = 1i32 << (((p.tex0 >> 26) & 0x0F).min(10));
		let th = 1i32 << (((p.tex0 >> 30) & 0x0F).min(10));
		let wms = (p.clamp & 0x03) as u8;
		let wmt = ((p.clamp >> 2) & 0x03) as u8;

		let raw_u = if p.fst() { u_in } else { u_in * tw as f32 };
		let raw_v = if p.fst() { v_in } else { v_in * th as f32 };
		let tx = wrap_texcoord(raw_u.floor() as i32, tw, wms);
		let ty = wrap_texcoord(raw_v.floor() as i32, th, wmt);

		match texture.psm {
			PixelFormat::Psmct32 => self.read_vram_pixel(texture, tx, ty),
			PixelFormat::Psmct24 | PixelFormat::Psmct16 | PixelFormat::Psmct16s => {
				let colour = self.read_vram_pixel(texture, tx, ty);
				expand_alpha(texture.psm, colour, p.texa)
			}
			_ => {
				let index = texture.read(&self.vram, tx.max(0) as u32, ty.max(0) as u32);
				let colour = self.clut_colour(p.tex0, index as usize);
				match PixelFormat::from_code(((p.tex0 >> 51) & 0x0F) as u32) {
					PixelFormat::Psmct32 => colour,
					narrow => expand_alpha(narrow, colour, p.texa),
				}
			}
		}
	}

	/// Copies the palette named by a `TEX0` value from VRAM into the CLUT buffer, when the texture
	/// is indexed and `CLD` asks for a load. `CSA` chooses where in the buffer it lands.
	fn load_clut(&mut self, tex0: u64) {
		let entries: u32 = match PixelFormat::from_code(((tex0 >> 20) & 0x3F) as u32) {
			PixelFormat::Psmt8 | PixelFormat::Psmt8h => 256,
			PixelFormat::Psmt4 | PixelFormat::Psmt4hl | PixelFormat::Psmt4hh => 16,
			_ => return,
		};
		if tex0 >> 61 == 0 {
			return;
		}
		let csm2 = (tex0 >> 55) & 1 != 0;
		// A `CSM1` palette sits in a 64-pixel buffer; a `CSM2` one is a line placed by `TEXCLUT`.
		let (width, left, top) = if csm2 {
			(
				(self.texclut & 0x3F) as u32,
				((self.texclut >> 6) & 0x3F) as u32 * 16,
				((self.texclut >> 12) & 0x3FF) as u32,
			)
		} else {
			(1, 0, 0)
		};
		let palette = Buffer {
			block: ((tex0 >> 37) & 0x3FFF) as u32,
			width,
			psm: PixelFormat::from_code(((tex0 >> 51) & 0x0F) as u32),
		};
		let first = (((tex0 >> 56) & 0x1F) as usize) * 16;
		for index in 0..entries {
			let (x, y) = if csm2 {
				(index, 0)
			} else {
				csm1_position(index)
			};
			let raw = palette.read(&self.vram, left + x, top + y);
			let colour = if palette.psm == PixelFormat::Psmct32 {
				raw.to_le_bytes()
			} else {
				expand_rgba16(raw)
			};
			self.clut[(first + index as usize) % CLUT_ENTRIES] = colour;
		}
	}

	/// Palette colour of texel value `index` under the `CSA` offset of `tex0`.
	fn clut_colour(&self, tex0: u64, index: usize) -> [u8; 4] {
		let first = (((tex0 >> 56) & 0x1F) as usize) * 16;
		self.clut[(first + index) % CLUT_ENTRIES]
	}

	#[allow(clippy::cast_sign_loss)]
	fn write_vram_pixel(&mut self, buffer: Buffer, px_x: i32, px_y: i32, rgba: [u8; 4]) {
		if px_x < 0 || px_y < 0 {
			return;
		}
		let value = match buffer.psm {
			PixelFormat::Psmct32 | PixelFormat::Psmct24 => u32::from_le_bytes(rgba),
			PixelFormat::Psmct16 | PixelFormat::Psmct16s => {
				u32::from(rgba[0] >> 3)
					| (u32::from(rgba[1] >> 3) << 5)
					| (u32::from(rgba[2] >> 3) << 10)
					| (u32::from(rgba[3] >= 0x40) << 15)
			}
			_ => u32::from(rgba[0]),
		};
		buffer.write(&mut self.vram, px_x as u32, px_y as u32, value);
	}

	/// Executes the GS per-fragment pipeline: Texture (`TFX`) -> Alpha Test -> Z-Buffer ->
	/// Alpha Blend (`ALPHA_1/2`) -> VRAM + Z write.
	#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
	fn shade_and_write_pixel(&mut self, p: &DrawParams, frag: Fragment) {
		// 1. Texture mapping (when PRIM.TME is set)
		let mut color = if p.tme() {
			let tex = self.sample_texture(p, frag.tc_u, frag.tc_v);
			apply_tfx(tex, frag.rgba, p.tex0)
		} else {
			frag.rgba
		};

		// 2. Alpha test (TEST.ATE bit 0). A failing pixel still updates what AFAIL names.
		let (mut write_colour, mut keep_alpha, mut write_depth) = (true, false, true);
		if (p.test & 1) != 0 {
			let atst = ((p.test >> 1) & 0x07) as u8;
			let aref = ((p.test >> 4) & 0xFF) as u8;
			if !passes_alpha_test(color[3], atst, aref) {
				match (p.test >> 12) & 0x03 {
					0 => return,               // KEEP
					1 => write_depth = false,  // FB_ONLY
					2 => write_colour = false, // ZB_ONLY
					// RGB_ONLY keeps destination alpha in PSMCT32 and is FB_ONLY otherwise.
					_ => {
						write_depth = false;
						keep_alpha = p.frame.psm == PixelFormat::Psmct32;
					}
				}
			}
		}

		// 3. Depth test (TEST.ZTE bit 16)
		let z_idx = if frag.px >= 0
			&& frag.py >= 0
			&& (frag.px as u32) < self.width
			&& (frag.py as u32) < self.height
		{
			Some((frag.py as usize) * (self.width as usize) + (frag.px as usize))
		} else {
			None
		};
		if ((p.test >> 16) & 1) != 0
			&& let Some(idx) = z_idx
			&& idx < self.zbuffer.len()
		{
			let ztst = ((p.test >> 17) & 0x03) as u8;
			let old_z = self.zbuffer[idx];
			let pass = match ztst {
				0 => false,           // NEVER
				1 => true,            // ALWAYS
				2 => frag.z >= old_z, // GEQUAL
				_ => frag.z > old_z,  // GREATER
			};
			if !pass {
				return;
			}
		}

		// 4. Alpha blending (PRIM.ABE bit 6): ((A - B) * C) >> 7 + D, then the colour write
		if write_colour {
			if p.abe() || keep_alpha {
				let dst = self.read_vram_pixel(p.frame, frag.px, frag.py);
				if p.abe() {
					color = blend_ps2(color, dst, p.alpha);
				}
				if keep_alpha {
					color[3] = dst[3];
				}
			}
			self.write_vram_pixel(p.frame, frag.px, frag.py, color);
		}

		// 5. Commit depth
		if write_depth
			&& !p.zmsk
			&& let Some(idx) = z_idx
			&& idx < self.zbuffer.len()
		{
			self.zbuffer[idx] = frag.z;
		}
	}

	#[allow(clippy::cast_possible_truncation)]
	fn raster_point(&mut self, v: GsVertex) {
		let p = self.draw_params();
		let (sx0, sx1, sy0, sy1) = p.scissor;
		let px_x = v.x.round() as i32;
		let px_y = v.y.round() as i32;
		if px_x >= sx0 && px_x <= sx1 && px_y >= sy0 && px_y <= sy1 {
			let (tc_u, tc_v) = if p.fst() {
				(v.u, v.v)
			} else {
				(v.s / v.q, v.t / v.q)
			};
			self.shade_and_write_pixel(
				&p,
				Fragment {
					px: px_x,
					py: px_y,
					z: v.z,
					rgba: [v.r, v.g, v.b, v.a],
					tc_u,
					tc_v,
				},
			);
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
	fn raster_sprite(&mut self, v0: GsVertex, v1: GsVertex) {
		let p = self.draw_params();
		let (sx0, sx1, sy0, sy1) = p.scissor;
		let x0 = (v0.x.min(v1.x).floor() as i32).max(sx0);
		let x1 = (v0.x.max(v1.x).ceil() as i32).min(sx1 + 1);
		let y0 = (v0.y.min(v1.y).floor() as i32).max(sy0);
		let y1 = (v0.y.max(v1.y).ceil() as i32).min(sy1 + 1);
		let dx = (v1.x - v0.x).abs().max(1.0);
		let dy = (v1.y - v0.y).abs().max(1.0);
		let (u0, v0_tc, u1, v1_tc) = if p.fst() {
			(v0.u, v0.v, v1.u, v1.v)
		} else {
			(v0.s / v0.q, v0.t / v0.q, v1.s / v1.q, v1.t / v1.q)
		};
		let color = [v1.r, v1.g, v1.b, v1.a];
		for py in y0..y1 {
			let ty = ((py as f32 + 0.5 - v0.y.min(v1.y)) / dy).clamp(0.0, 1.0);
			let tc_v = v0_tc + (v1_tc - v0_tc) * ty;
			for px in x0..x1 {
				let tx = ((px as f32 + 0.5 - v0.x.min(v1.x)) / dx).clamp(0.0, 1.0);
				let tc_u = u0 + (u1 - u0) * tx;
				self.shade_and_write_pixel(
					&p,
					Fragment {
						px,
						py,
						z: v1.z,
						rgba: color,
						tc_u,
						tc_v,
					},
				);
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
	fn raster_line(&mut self, v0: GsVertex, v1: GsVertex) {
		let p = self.draw_params();
		let (sx0, sx1, sy0, sy1) = p.scissor;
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
				let z = (f64::from(v0.z) + (f64::from(v1.z) - f64::from(v0.z)) * f64::from(frac))
					.round() as u32;
				let (tc_u, tc_v) = if p.fst() {
					(v0.u + (v1.u - v0.u) * frac, v0.v + (v1.v - v0.v) * frac)
				} else {
					let q = (v0.q + (v1.q - v0.q) * frac).max(1e-6);
					(
						(v0.s + (v1.s - v0.s) * frac) / q,
						(v0.t + (v1.t - v0.t) * frac) / q,
					)
				};
				self.shade_and_write_pixel(
					&p,
					Fragment {
						px: px_x,
						py: px_y,
						z,
						rgba: color,
						tc_u,
						tc_v,
					},
				);
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_precision_loss,
		clippy::cast_sign_loss
	)]
	fn raster_triangle(&mut self, v0: GsVertex, v1: GsVertex, v2: GsVertex) {
		let p = self.draw_params();
		let (sx0, sx1, sy0, sy1) = p.scissor;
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

		for row in min_y..=max_y {
			let py = row as f32 + 0.5;
			for col in min_x..=max_x {
				let px = col as f32 + 0.5;
				let w0 = edge(v1.x, v1.y, v2.x, v2.y, px, py) * inv_area;
				let w1 = edge(v2.x, v2.y, v0.x, v0.y, px, py) * inv_area;
				let w2 = edge(v0.x, v0.y, v1.x, v1.y, px, py) * inv_area;
				if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
					let color = if p.gouraud() {
						[
							bary_u8(v0.r, v1.r, v2.r, w0, w1, w2),
							bary_u8(v0.g, v1.g, v2.g, w0, w1, w2),
							bary_u8(v0.b, v1.b, v2.b, w0, w1, w2),
							bary_u8(v0.a, v1.a, v2.a, w0, w1, w2),
						]
					} else {
						[v2.r, v2.g, v2.b, v2.a]
					};
					let z = (f64::from(v0.z) * f64::from(w0)
						+ f64::from(v1.z) * f64::from(w1)
						+ f64::from(v2.z) * f64::from(w2))
					.round()
					.clamp(0.0, f64::from(u32::MAX)) as u32;
					let (tc_u, tc_v) = if p.fst() {
						(
							v0.u * w0 + v1.u * w1 + v2.u * w2,
							v0.v * w0 + v1.v * w1 + v2.v * w2,
						)
					} else {
						let q = (v0.q * w0 + v1.q * w1 + v2.q * w2).max(1e-6);
						(
							(v0.s * w0 + v1.s * w1 + v2.s * w2) / q,
							(v0.t * w0 + v1.t * w1 + v2.t * w2) / q,
						)
					};
					self.shade_and_write_pixel(
						&p,
						Fragment {
							px: col,
							py: row,
							z,
							rgba: color,
							tc_u,
							tc_v,
						},
					);
				}
			}
		}
		self.primitives_drawn = self.primitives_drawn.saturating_add(1);
		self.dirty = true;
	}

	/// Processes a 64-bit host->VRAM pixel/texel transfer write (`HWREG`, `TRXDIR = 0`).
	#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
	fn transfer_hwreg(&mut self, val: u64) {
		if self.trxdir != 0 {
			return;
		}
		let target = Buffer {
			block: ((self.bitbltbuf >> 32) & 0x3FFF) as u32,
			width: (((self.bitbltbuf >> 48) & 0x3F) as u32).max(1),
			psm: PixelFormat::from_code(((self.bitbltbuf >> 56) & 0x3F) as u32),
		};
		let dst_origin_x = ((self.trxpos >> 32) & 0x7FF) as u32;
		let dst_origin_y = ((self.trxpos >> 48) & 0x7FF) as u32;
		let rrw = (self.trxreg & 0xFFF) as u32;
		let rrh = ((self.trxreg >> 32) & 0xFFF) as u32;
		if rrw == 0 || rrh == 0 {
			return;
		}

		match target.psm {
			PixelFormat::Psmct24 | PixelFormat::Psmz24 => {
				for byte in val.to_le_bytes() {
					if self.trx_y >= rrh {
						break;
					}
					if let Some([r, g, b]) = self.collect_packed_byte(byte) {
						let rgba = [r, g, b, 0];
						self.commit_trx_pixel(target, dst_origin_x, dst_origin_y, rrw, rgba);
					}
				}
			}
			PixelFormat::Psmct32 | PixelFormat::Psmz32 => {
				for shift in [0u32, 32] {
					if self.trx_y >= rrh {
						break;
					}
					let px = (val >> shift) as u32;
					self.commit_trx_pixel(
						target,
						dst_origin_x,
						dst_origin_y,
						rrw,
						[
							(px & 0xFF) as u8,
							((px >> 8) & 0xFF) as u8,
							((px >> 16) & 0xFF) as u8,
							((px >> 24) & 0xFF) as u8,
						],
					);
				}
			}
			PixelFormat::Psmct16
			| PixelFormat::Psmct16s
			| PixelFormat::Psmz16
			| PixelFormat::Psmz16s => {
				for shift in [0u32, 16, 32, 48] {
					if self.trx_y >= rrh {
						break;
					}
					let px = ((val >> shift) & 0xFFFF) as u16;
					self.commit_trx_pixel(
						target,
						dst_origin_x,
						dst_origin_y,
						rrw,
						[
							((px & 0x1F) as u8) << 3,
							(((px >> 5) & 0x1F) as u8) << 3,
							(((px >> 10) & 0x1F) as u8) << 3,
							if (px & 0x8000) != 0 { 0x80 } else { 0x00 },
						],
					);
				}
			}
			PixelFormat::Psmt8 | PixelFormat::Psmt8h => {
				for byte in val.to_le_bytes() {
					if self.trx_y >= rrh {
						break;
					}
					self.commit_trx_pixel(target, dst_origin_x, dst_origin_y, rrw, [byte, 0, 0, 0]);
				}
			}
			PixelFormat::Psmt4 | PixelFormat::Psmt4hl | PixelFormat::Psmt4hh => {
				for byte in val.to_le_bytes() {
					for nib in [byte & 0x0F, byte >> 4] {
						if self.trx_y >= rrh {
							break;
						}
						self.commit_trx_pixel(
							target,
							dst_origin_x,
							dst_origin_y,
							rrw,
							[nib, 0, 0, 0],
						);
					}
				}
			}
		}
		self.vram_uploads = self.vram_uploads.saturating_add(1);
		self.dirty = true;
	}

	/// Collects one byte of a 24-bit transfer and returns the pixel that it completes.
	fn collect_packed_byte(&mut self, byte: u8) -> Option<[u8; 3]> {
		// The count stays below 3: a full pixel is handed out at once.
		self.trx_rest[self.trx_rest_len] = byte;
		self.trx_rest_len += 1;
		(self.trx_rest_len == self.trx_rest.len()).then(|| {
			self.trx_rest_len = 0;
			self.trx_rest
		})
	}

	#[allow(clippy::cast_possible_wrap)]
	fn commit_trx_pixel(
		&mut self,
		target: Buffer,
		origin_x: u32,
		origin_y: u32,
		rrw: u32,
		rgba: [u8; 4],
	) {
		let dst_x = (origin_x + self.trx_x) as i32;
		let dst_y = (origin_y + self.trx_y) as i32;
		self.write_vram_pixel(target, dst_x, dst_y, rgba);
		self.trx_x += 1;
		if self.trx_x >= rrw {
			self.trx_x = 0;
			self.trx_y += 1;
		}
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
	#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
	pub fn scanout_vram(&mut self) {
		let enabled = self.pmode & 3;
		let (fbp, raw_fbw, psm) = if enabled == 0 {
			let reg = self.frame_1;
			(reg & 0x1FF, (reg >> 16) & 0x3F, (reg >> 24) & 0x3F)
		} else {
			let disp = if (enabled & 1) != 0 {
				self.dispfb1
			} else {
				self.dispfb2
			};
			(disp & 0x1FF, (disp >> 9) & 0x3F, (disp >> 15) & 0x1F)
		};
		let shown = Buffer {
			block: fbp as u32 * 32,
			width: if raw_fbw == 0 {
				self.width.div_ceil(64)
			} else {
				raw_fbw as u32
			},
			psm: PixelFormat::from_code(psm as u32),
		};
		let shown_width = shown.width as usize * 64;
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
			let fb_row = row * disp_w;
			for col in 0..disp_w {
				let px = if col >= shown_width {
					bg_pixel
				} else {
					let [red, green, blue, _] = self.read_vram_pixel(shown, col as i32, row as i32);
					if (red, green, blue) == (0, 0, 0)
						&& shown.psm != PixelFormat::Psmct16
						&& bg_pixel != 0xFF00_0000
					{
						bg_pixel
					} else {
						0xFF00_0000
							| (u32::from(blue) << 16)
							| (u32::from(green) << 8)
							| u32::from(red)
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
			let red = (px & 0xFF) as u8;
			let green = ((px >> 8) & 0xFF) as u8;
			let blue = ((px >> 16) & 0xFF) as u8;
			let alpha = ((px >> 24) & 0xFF) as u8;
			out.extend_from_slice(&[blue, green, red, alpha]);
		}
		out
	}
}

/// A 16-bit pixel as `[r, g, b, a]`, with the alpha bit read as 0 or 0x80.
#[allow(clippy::cast_possible_truncation, reason = "five-bit channels")]
const fn expand_rgba16(raw: u32) -> [u8; 4] {
	[
		((raw & 0x1F) << 3) as u8,
		(((raw >> 5) & 0x1F) << 3) as u8,
		(((raw >> 10) & 0x1F) << 3) as u8,
		if (raw & 0x8000) != 0 { 0x80 } else { 0x00 },
	]
}

/// Alpha that `TEXA` gives a 24-bit or 16-bit texel: `TA0`, or `TA1` for a 16-bit texel with its
/// alpha bit set. With `AEM`, a black texel without that bit is transparent.
#[allow(clippy::cast_possible_truncation, reason = "8-bit fields")]
fn expand_alpha(psm: PixelFormat, [r, g, b, a]: [u8; 4], texa: u64) -> [u8; 4] {
	let alpha_bit = psm != PixelFormat::Psmct24 && a != 0;
	let alpha = if alpha_bit {
		(texa >> 32) as u8
	} else if (texa >> 15) & 1 != 0 && (r, g, b) == (0, 0, 0) {
		0
	} else {
		texa as u8
	};
	[r, g, b, alpha]
}

fn wrap_texcoord(coord: i32, size: i32, mode: u8) -> i32 {
	if size <= 1 {
		return 0;
	}
	match mode {
		1 => coord.clamp(0, size - 1),
		_ => coord.rem_euclid(size),
	}
}

#[allow(clippy::cast_possible_truncation)]
fn apply_tfx(tex: [u8; 4], vtx: [u8; 4], tex0: u64) -> [u8; 4] {
	let tcc = ((tex0 >> 34) & 1) != 0;
	let tfx = ((tex0 >> 35) & 0x03) as u8;
	let mod_ch = |t: u8, v: u8| -> u8 { ((u32::from(t) * u32::from(v)) >> 7).min(255) as u8 };
	match tfx {
		0 => {
			// Modulate
			let a = if tcc { mod_ch(tex[3], vtx[3]) } else { vtx[3] };
			[
				mod_ch(tex[0], vtx[0]),
				mod_ch(tex[1], vtx[1]),
				mod_ch(tex[2], vtx[2]),
				a,
			]
		}
		1 => {
			// Decal
			let a = if tcc { tex[3] } else { vtx[3] };
			[tex[0], tex[1], tex[2], a]
		}
		_ => {
			// Highlight / Highlight2
			let add = u32::from(vtx[3]);
			let a = if tcc { tex[3] } else { vtx[3] };
			[
				(u32::from(mod_ch(tex[0], vtx[0])) + add).min(255) as u8,
				(u32::from(mod_ch(tex[1], vtx[1])) + add).min(255) as u8,
				(u32::from(mod_ch(tex[2], vtx[2])) + add).min(255) as u8,
				a,
			]
		}
	}
}

const fn passes_alpha_test(alpha: u8, atst: u8, aref: u8) -> bool {
	match atst {
		0 => false,
		1 => true,
		2 => alpha < aref,
		3 => alpha <= aref,
		4 => alpha == aref,
		5 => alpha >= aref,
		6 => alpha > aref,
		_ => alpha != aref,
	}
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn blend_ps2(src: [u8; 4], dst: [u8; 4], alpha_reg: u64) -> [u8; 4] {
	let a_sel = (alpha_reg & 0x03) as u8;
	let b_sel = ((alpha_reg >> 2) & 0x03) as u8;
	let c_sel = ((alpha_reg >> 4) & 0x03) as u8;
	let d_sel = ((alpha_reg >> 6) & 0x03) as u8;
	let fix = ((alpha_reg >> 32) & 0xFF) as i32;
	let c_val = match c_sel {
		0 => i32::from(src[3]),
		1 => i32::from(dst[3]),
		_ => fix,
	};
	let mut out = [0u8; 4];
	for ch in 0..3 {
		let a = match a_sel {
			0 => i32::from(src[ch]),
			1 => i32::from(dst[ch]),
			_ => 0,
		};
		let b = match b_sel {
			0 => i32::from(src[ch]),
			1 => i32::from(dst[ch]),
			_ => 0,
		};
		let d = match d_sel {
			0 => i32::from(src[ch]),
			1 => i32::from(dst[ch]),
			_ => 0,
		};
		let res = (((a - b) * c_val) >> 7) + d;
		out[ch] = res.clamp(0, 255) as u8;
	}
	out[3] = src[3];
	out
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

	fn xyz2(x: u64, y: u64, z: u64) -> u64 {
		(x << 4) | ((y << 4) << 16) | (z << 32)
	}

	#[test]
	fn gif_ad_sprite_rasterizes_into_vram_and_encodes_valid_bmp() {
		let mut gs = GsState::new(64, 64);
		let tag_lo = 4u64 | (1u64 << 15) | (1u64 << 60);
		let tag_hi = 0x0Eu64;
		gs.write_gif_qword(u128::from(tag_lo) | (u128::from(tag_hi) << 64));

		gs.write_gif_qword(6u128);
		let color = 255u64 | (106u64 << 8) | (26u64 << 16) | (128u64 << 24);
		gs.write_gif_qword(u128::from(color) | (0x01u128 << 64));
		gs.write_gif_qword(u128::from(xyz2(8, 8, 0)) | (0x05u128 << 64));
		gs.write_gif_qword(u128::from(xyz2(24, 24, 0)) | (0x05u128 << 64));

		assert_eq!(gs.primitives_drawn, 1);
		assert!(gs.has_visual_output());
		gs.scanout_vram();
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
		gs.write_internal_reg(0x50, 1u64 << 48);
		gs.write_internal_reg(0x51, 0);
		gs.write_internal_reg(0x52, 4u64 | (1u64 << 32));
		gs.write_internal_reg(0x53, 0);
		let tag_lo = 1u64 | (1u64 << 15) | (2u64 << 58);
		gs.write_gif_qword(u128::from(tag_lo));
		let two_px = 0xFF00_FF00u64 | (0xFF00_FF00u64 << 32);
		gs.write_gif_qword(u128::from(two_px) | (u128::from(two_px) << 64));

		assert!(gs.vram_uploads >= 2);
		gs.scanout_vram();
		assert_eq!(gs.framebuffer[0] & 0x00FF_FFFF, 0x0000_FF00);
		assert_eq!(gs.framebuffer[3] & 0x00FF_FFFF, 0x0000_FF00);
	}

	#[test]
	fn gs_zbuffer_gequal_occludes_farther_triangle() {
		let mut gs = GsState::new(64, 64);
		// TEST_1: ZTE=1 (bit 16), ZTST=GEQUAL (2 << 17)
		gs.write_internal_reg(0x47, (1 << 16) | (2 << 17));
		// Draw near RED triangle at Z=1000
		gs.write_internal_reg(0x00, 3); // TRIANGLE
		gs.write_internal_reg(0x01, 255u64 | (0x80u64 << 24));
		gs.write_internal_reg(0x05, xyz2(4, 4, 1000));
		gs.write_internal_reg(0x05, xyz2(40, 4, 1000));
		gs.write_internal_reg(0x05, xyz2(4, 40, 1000));
		// Attempt to draw farther BLUE triangle at Z=500 over same area (must be occluded!)
		gs.write_internal_reg(0x01, (255u64 << 16) | (0x80u64 << 24));
		gs.write_internal_reg(0x05, xyz2(4, 4, 500));
		gs.write_internal_reg(0x05, xyz2(40, 4, 500));
		gs.write_internal_reg(0x05, xyz2(4, 40, 500));

		gs.scanout_vram();
		let px = gs.framebuffer[10 * 64 + 10];
		assert_eq!(px & 0xFF, 255, "near red triangle must stay visible");
		assert_eq!((px >> 16) & 0xFF, 0, "far blue triangle must be occluded");
	}

	#[test]
	fn a_failed_alpha_test_writes_what_afail_names() {
		// ATE = 1, ATST = NEVER, ZTE = 1, ZTST = ALWAYS, with AFAIL varied.
		let draw = |afail: u64| {
			let mut gs = GsState::new(16, 16);
			gs.vram[..4].copy_from_slice(&[1, 2, 3, 4]);
			gs.write_internal_reg(0x47, 1 | (afail << 12) | (1 << 16) | (1 << 17));
			gs.write_internal_reg(0x00, 6);
			gs.write_internal_reg(0x01, 0x6432_1EC8);
			gs.write_internal_reg(0x05, xyz2(0, 0, 9));
			gs.write_internal_reg(0x05, xyz2(2, 2, 9));
			(
				[gs.vram[0], gs.vram[1], gs.vram[2], gs.vram[3]],
				gs.zbuffer[0],
			)
		};
		assert_eq!(draw(0), ([1, 2, 3, 4], 0), "KEEP");
		assert_eq!(draw(1), ([0xC8, 0x1E, 0x32, 0x64], 0), "FB_ONLY");
		assert_eq!(draw(2), ([1, 2, 3, 4], 9), "ZB_ONLY");
		assert_eq!(draw(3), ([0xC8, 0x1E, 0x32, 4], 0), "RGB_ONLY");
	}

	#[test]
	fn gs_alpha_blending_composites_source_over_destination() {
		let mut gs = GsState::new(64, 64);
		// Draw opaque RED background sprite (200, 0, 0)
		gs.write_internal_reg(0x00, 6);
		gs.write_internal_reg(0x01, 0x00C8u64 | (0x80u64 << 24));
		gs.write_internal_reg(0x05, xyz2(0, 0, 0));
		gs.write_internal_reg(0x05, xyz2(32, 32, 0));

		// ALPHA_1: A=Cs(0), B=Cd(1), C=As(0), D=Cd(1) -> ((Cs - Cd) * As >> 7) + Cd
		gs.write_internal_reg(0x42, (1 << 2) | (1 << 6));
		// PRIM: SPRITE (6) | ABE (1 << 6)
		gs.write_internal_reg(0x00, 6 | (1 << 6));
		// 50% alpha (0x40 = 64/128) BLUE (0, 0, 200)
		gs.write_internal_reg(0x01, (0x00C8u64 << 16) | (0x40u64 << 24));
		gs.write_internal_reg(0x05, xyz2(0, 0, 0));
		gs.write_internal_reg(0x05, xyz2(32, 32, 0));

		gs.scanout_vram();
		let px = gs.framebuffer[10 * 64 + 10];
		assert_eq!(px & 0xFF, 100, "red channel should blend to 50% (100)");
		assert_eq!(
			(px >> 16) & 0xFF,
			100,
			"blue channel should blend to 50% (100)"
		);
	}

	#[test]
	fn gs_textured_sprite_samples_psmct32_and_psmt8_clut_from_vram() {
		let mut gs = GsState::new(64, 64);
		// Upload a 4x4 PSMT8 indexed texture at TBP=0x100 (offset 65536), TBW=1 (64)
		// Every texel uses palette index 5.
		let tbp_block = 0x100usize;
		let cbp_block = 0x200usize;
		gs.vram[tbp_block * 256] = 5;
		// Put bright cyan (0, 240, 255, 0x80) at CLUT entry 5 (PSMCT32)
		let mut palette = [0u32; 16];
		palette[5] = u32::from_le_bytes([0, 240, 255, 0x80]);
		upload_ct32(&mut gs, cbp_block as u64, 16, &palette);

		// TEX0_1: TBP0=0x100, TBW=1, PSM=0x13 (PSMT8), TW=2 (4px), TH=2 (4px), TCC=1, TFX=1 (Decal),
		// CBP=0x200, CPSM=0 (PSMCT32)
		let tex0 = (tbp_block as u64)
			| (1u64 << 14)
			| (0x13u64 << 20)
			| (2u64 << 26)
			| (2u64 << 30)
			| (1u64 << 34)
			| (1u64 << 35)
			| ((cbp_block as u64) << 37)
			| (1u64 << 61);
		gs.write_internal_reg(0x06, tex0);
		// CLAMP_1: CLAMP both U and V
		gs.write_internal_reg(0x08, 0x05);
		// PRIM: SPRITE (6) | TME (1<<4) | FST (1<<8)
		gs.write_internal_reg(0x00, 6 | (1 << 4) | (1 << 8));
		gs.write_internal_reg(0x01, 0x8080_8080);
		gs.write_internal_reg(0x03, 0); // UV = (0, 0)
		gs.write_internal_reg(0x05, xyz2(4, 4, 0));
		gs.write_internal_reg(0x03, (1u64 << 4) | ((1u64 << 4) << 16)); // UV = (1, 1)
		gs.write_internal_reg(0x05, xyz2(12, 12, 0));

		gs.scanout_vram();
		let px = gs.framebuffer[6 * 64 + 6];
		assert_eq!(px & 0xFF, 0);
		assert_eq!((px >> 8) & 0xFF, 240);
		assert_eq!((px >> 16) & 0xFF, 255);
	}

	/// Uploads `width x height` 32-bit pixels to block `dbp` of a 64-pixel-wide buffer.
	fn upload_ct32(gs: &mut GsState, dbp: u64, width: u64, pixels: &[u32]) {
		gs.write_internal_reg(0x50, (dbp << 32) | (1 << 48));
		gs.write_internal_reg(0x51, 0);
		gs.write_internal_reg(0x52, width | ((pixels.len() as u64 / width) << 32));
		gs.write_internal_reg(0x53, 0);
		for pair in pixels.chunks(2) {
			gs.write_internal_reg(0x54, u64::from(pair[0]) | (u64::from(pair[1]) << 32));
		}
	}

	#[test]
	fn a_texture_and_palette_uploaded_as_32_bit_are_read_in_their_own_layout() {
		let mut gs = GsState::new(64, 64);
		// One 64x32 page of words from block 0x100. The third nibble of word (0, 0) is texel
		// (8, 0) of a `PSMT4` page. Block 10 of the page starts at pixel (0, 24) and holds the
		// palette.
		let mut page = vec![0u32; 64 * 32];
		page[0] = 0x0000_0300;
		page[24 * 64 + 3] = u32::from_le_bytes([0, 0, 255, 0x80]); // palette entry 3
		upload_ct32(&mut gs, 0x100, 64, &page);
		// PSMT4, TBW = 2, 16x16, decal; CBP = 0x10A, CLD = 1.
		let tex0 = 0x100 | (2 << 14) | (0x14 << 20) | (4 << 26) | (4 << 30) | (1 << 34) | (1 << 35);
		gs.write_internal_reg(0x06, tex0 | (0x10A << 37) | (1 << 61));
		gs.write_internal_reg(0x00, 6 | (1 << 4) | (1 << 8));
		gs.write_internal_reg(0x03, 8 << 4); // UV = (8, 0)
		gs.write_internal_reg(0x05, xyz2(0, 40, 0));
		gs.write_internal_reg(0x03, 9 << 4 | (1 << 4) << 16);
		gs.write_internal_reg(0x05, xyz2(1, 41, 0));

		gs.scanout_vram();
		assert_eq!(gs.framebuffer[40 * 64] & 0x00FF_FFFF, 0x00FF_0000);
	}

	/// Draws the texel `(u, 0)` of a 64-pixel-wide texture at block 0x100 to pixel `(0, 0)`,
	/// decal with texture alpha, and returns the pixel of the 32-bit frame buffer.
	fn draw_texel(gs: &mut GsState, psm: u64, u: u64) -> u32 {
		let tex0 = 0x100 | (1 << 14) | (psm << 20) | (6 << 26) | (6 << 30) | (1 << 34) | (1 << 35);
		gs.write_internal_reg(0x06, tex0);
		gs.write_internal_reg(0x00, 6 | (1 << 4) | (1 << 8));
		gs.write_internal_reg(0x03, u << 4);
		gs.write_internal_reg(0x05, xyz2(0, 0, 0));
		gs.write_internal_reg(0x03, (u + 1) << 4 | (1 << 4) << 16);
		gs.write_internal_reg(0x05, xyz2(1, 1, 0));
		Buffer {
			block: 0,
			width: 1,
			psm: PixelFormat::Psmct32,
		}
		.read(&gs.vram, 0, 0)
	}

	#[test]
	fn a_24_bit_upload_is_packed_and_keeps_the_fourth_byte() {
		let mut gs = GsState::new(64, 64);
		upload_ct32(&mut gs, 0x100, 8, &[0xAB00_0000; 8]);
		// Eight 3-byte pixels, pixel `n` holding the bytes `3n+1`, `3n+2`, `3n+3`.
		let bytes: Vec<u8> = (1..=24).collect();
		gs.write_internal_reg(0x50, (0x100 << 32) | (1 << 48) | (1 << 56));
		gs.write_internal_reg(0x52, 8 | (1 << 32));
		gs.write_internal_reg(0x53, 0);
		for &word in bytes.as_chunks::<8>().0 {
			gs.write_internal_reg(0x54, u64::from_le_bytes(word));
		}

		let pixel = |x| {
			Buffer {
				block: 0x100,
				width: 1,
				psm: PixelFormat::Psmct32,
			}
			.read(&gs.vram, x, 0)
		};
		assert_eq!(pixel(0), 0xAB03_0201);
		assert_eq!(pixel(2), 0xAB09_0807);
		assert_eq!(pixel(7), 0xAB18_1716);
	}

	#[test]
	fn texa_supplies_the_alpha_of_24_and_16_bit_texels() {
		let mut gs = GsState::new(64, 64);
		// TA0 = 0x40, AEM = 1, TA1 = 0x70.
		gs.write_internal_reg(0x3B, 0x40 | (1 << 15) | (0x70 << 32));
		upload_ct32(&mut gs, 0x100, 2, &[0x9900_00FF, 0x9900_0000]);
		assert_eq!(draw_texel(&mut gs, 1, 0), 0x4000_00FF, "24-bit colour");
		assert_eq!(draw_texel(&mut gs, 1, 1), 0, "24-bit black with AEM");

		// 16-bit texels: red with the alpha bit, red without it, black without it.
		gs.write_internal_reg(0x50, (0x100 << 32) | (1 << 48) | (2 << 56));
		gs.write_internal_reg(0x52, 4 | (1 << 32));
		gs.write_internal_reg(0x53, 0);
		gs.write_internal_reg(0x54, 0x0000_0000_001F_801F);
		assert_eq!(draw_texel(&mut gs, 2, 0), 0x7000_00F8, "alpha bit set");
		assert_eq!(draw_texel(&mut gs, 2, 1), 0x4000_00F8, "alpha bit clear");
		assert_eq!(draw_texel(&mut gs, 2, 2), 0, "16-bit black with AEM");
	}

	#[test]
	fn destination_alpha_of_a_24_bit_buffer_is_one() {
		let mut gs = GsState::new(64, 64);
		gs.write_internal_reg(0x4C, (1 << 16) | (1 << 24)); // FRAME: PSMCT24
		gs.write_internal_reg(0x00, 6);
		gs.write_internal_reg(0x01, 0x0000_0050);
		gs.write_internal_reg(0x05, xyz2(0, 0, 0));
		gs.write_internal_reg(0x05, xyz2(1, 1, 0));
		// ALPHA: (Cs - 0) * Ad >> 7 + 0, so the source passes unchanged when Ad is 0x80.
		gs.write_internal_reg(0x42, (2 << 2) | (1 << 4) | (2 << 6));
		gs.write_internal_reg(0x00, 6 | (1 << 6));
		gs.write_internal_reg(0x01, 0x0000_0064);
		gs.write_internal_reg(0x05, xyz2(0, 0, 0));
		gs.write_internal_reg(0x05, xyz2(1, 1, 0));
		gs.scanout_vram();
		assert_eq!(gs.framebuffer[0] & 0x00FF_FFFF, 0x64);
	}

	#[test]
	fn palettes_are_read_from_their_csm1_rectangle_at_load_time() {
		let mut gs = GsState::new(64, 64);
		// 16x16 palette at block 0x200 holding entry number `y * 16 + x` in its red channel.
		let large: Vec<u32> = (0..256).collect();
		upload_ct32(&mut gs, 0x200, 16, &large);
		// PSMT8, CBP = 0x200, CLD = 1.
		gs.write_internal_reg(0x06, (0x13 << 20) | (0x200u64 << 37) | (1 << 61));
		assert_eq!(gs.clut_colour(gs.tex0_1, 7)[0], 7);
		assert_eq!(gs.clut_colour(gs.tex0_1, 8)[0], 16);
		assert_eq!(gs.clut_colour(gs.tex0_1, 16)[0], 8);

		// 8x2 palette at block 0x240, loaded into the second 16-colour slot through `TEX2`.
		let small: Vec<u32> = (100..116).collect();
		upload_ct32(&mut gs, 0x240, 8, &small);
		gs.write_internal_reg(
			0x16,
			(0x14 << 20) | (0x240u64 << 37) | (1 << 56) | (1 << 61),
		);
		assert_eq!(gs.clut_colour(gs.tex0_1, 8)[0], 108);
		assert_eq!(gs.clut_colour(gs.tex0_1, 15)[0], 115);

		// The buffer keeps the colours after VRAM is reused, and `CLD = 0` loads nothing.
		upload_ct32(&mut gs, 0x240, 8, &[0; 16]);
		gs.write_internal_reg(0x16, (0x14 << 20) | (0x240u64 << 37) | (1 << 56));
		assert_eq!(gs.clut_colour(gs.tex0_1, 8)[0], 108);
	}
}
