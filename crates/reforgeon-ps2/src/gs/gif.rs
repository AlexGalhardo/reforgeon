//! The Graphics Interface: the `GIFtag` of each of its three paths, `PATH3` masking and the
//! `GIF_*` registers.
//!
//! `PATH1` is `XGKICK` from VU1, `PATH2` is `DIRECT` through VIF1 and `PATH3` is the GIF DMA
//! channel and FIFO. Each keeps its own packet, so data of one path never continues a packet of
//! another. The paths share the drawing registers.

use std::collections::VecDeque;

use super::GsState;

/// Quadwords that a masked `PATH3` holds before the DMA channel has to wait (16 MiB).
const QUEUE_LIMIT: usize = 1 << 20;

/// One of the three paths into the GIF.
#[derive(Debug, Clone, Copy)]
enum Path {
	Vu1,
	Vif1,
	Dma,
}

/// The `GIFtag` transfer in progress on one path.
#[derive(Debug, Clone, Copy, Default)]
struct GifTagState {
	nloop: u32,
	flg: u8, // 0 = PACKED, 1 = REGLIST, 2/3 = IMAGE
	nreg: u8,
	regs: u64,
	reg_idx: u8,
	/// The last tag had no `EOP`, so its packet goes on in another tag.
	open: bool,
}

/// State of the Graphics Interface that is not a drawing register.
#[derive(Debug, Clone, Default)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "independent mask and mode bits"
)]
pub(super) struct Gif {
	tags: [GifTagState; 3],
	/// `PATH3` data held back by a mask, in arrival order.
	held: VecDeque<u128>,
	/// `MSKPATH3` of VIF1 (`GIF_STAT.M3P`).
	vif_mask: bool,
	/// `GIF_MODE.M3R`.
	mode_mask: bool,
	/// `GIF_MODE.IMT`, which only shows in `GIF_STAT`.
	intermittent: bool,
	/// A packet was let through by an unmask; the rest follows if the mask stays clear.
	drain_due: bool,
}

impl Gif {
	const fn masked(&self) -> bool {
		self.vif_mask || self.mode_mask
	}

	/// True between packets of `PATH3`, where a mask takes effect.
	const fn path3_between_packets(&self) -> bool {
		let tag = &self.tags[Path::Dma as usize];
		tag.nloop == 0 && !tag.open
	}
}

impl GsState {
	/// Feeds one quadword through `PATH1`, the path of `XGKICK`.
	pub fn write_gif_qword(&mut self, qw: u128) {
		self.gif_quadword(Path::Vu1, qw);
	}

	/// Feeds one quadword through `PATH2`, the path of VIF1 `DIRECT` and `DIRECTHL`.
	pub(crate) fn write_gif_path2(&mut self, qw: u128) {
		self.gif_quadword(Path::Vif1, qw);
	}

	/// Feeds whole quadwords through `PATH3`, the path of the GIF DMA channel and FIFO, and
	/// returns how many were taken. A mask holds them back from the next packet on; once the
	/// queue is full the rest is refused, so the channel has to wait.
	pub(crate) fn feed_path3(&mut self, data: &[u8]) -> usize {
		let mut taken = 0;
		for &bytes in data.as_chunks::<16>().0 {
			let qw = u128::from_le_bytes(bytes);
			if self.gif.held.is_empty() && !(self.gif.masked() && self.gif.path3_between_packets())
			{
				self.gif_quadword(Path::Dma, qw);
			} else if self.gif.held.len() < QUEUE_LIMIT {
				self.gif.held.push_back(qw);
			} else {
				break;
			}
			taken += 1;
		}
		taken
	}

	/// True while masked `PATH3` data waits, which keeps the GIF channel busy.
	pub(crate) fn path3_pending(&self) -> bool {
		!self.gif.held.is_empty()
	}

	/// `MSKPATH3`. Unmasking lets one packet through at once: a mask set again right away takes
	/// effect at its end, which is how programs feed textures in between their draws.
	pub(crate) fn set_path3_vif_mask(&mut self, mask: bool) {
		let was_masked = self.gif.masked();
		self.gif.vif_mask = mask;
		if mask {
			self.gif.drain_due = false;
		} else if was_masked && !self.gif.masked() {
			self.release_packet();
			self.gif.drain_due = true;
		}
	}

	/// VIF1 moved on, or waits for `PATH3`, with the mask still clear: everything held goes.
	pub(crate) fn path3_sync(&mut self) {
		if std::mem::take(&mut self.gif.drain_due) && !self.gif.masked() {
			self.drain_path3();
		}
	}

	fn release_packet(&mut self) {
		while let Some(qw) = self.gif.held.pop_front() {
			self.gif_quadword(Path::Dma, qw);
			if self.gif.path3_between_packets() {
				break;
			}
		}
	}

	fn drain_path3(&mut self) {
		while let Some(qw) = self.gif.held.pop_front() {
			self.gif_quadword(Path::Dma, qw);
		}
	}

	/// Drops every packet in progress, as `GIF_CTRL.RST` and `GS_CSR.RESET` do.
	pub(crate) fn reset_gif(&mut self) {
		self.gif = Gif::default();
		self.vtx_count = 0;
	}

	/// A write to `GIF_CTRL` (`0x00`) or `GIF_MODE` (`0x10`).
	pub(crate) fn write_gif_register(&mut self, offset: u32, value: u32) {
		match offset {
			0x00 if value & 1 != 0 => self.reset_gif(),
			0x10 => {
				self.gif.mode_mask = value & 1 != 0;
				self.gif.intermittent = value & 4 != 0;
				if !self.gif.masked() {
					self.drain_path3();
				}
			}
			_ => {}
		}
	}

	/// `GIF_STAT` (`0x20`): the masks and, while data is held, the filled part of the FIFO. No
	/// path is ever seen in the middle of an output, since transfers take no time here.
	pub(crate) fn read_gif_register(&self, offset: u32) -> u32 {
		if offset != 0x20 {
			return 0;
		}
		#[expect(clippy::cast_possible_truncation, reason = "at most 16")]
		let queued = self.gif.held.len().min(16) as u32;
		u32::from(self.gif.mode_mask)
			| (u32::from(self.gif.vif_mask) << 1)
			| (u32::from(self.gif.intermittent) << 2)
			| (queued << 24)
	}

	#[expect(
		clippy::cast_possible_truncation,
		reason = "splitting 128-bit GIF quadword into 64-bit halves"
	)]
	fn gif_quadword(&mut self, path: Path, qw: u128) {
		self.gif_qwords = self.gif_qwords.saturating_add(1);
		let lo = qw as u64;
		let hi = (qw >> 64) as u64;
		let tag = self.gif.tags[path as usize];

		if tag.nloop == 0 {
			self.parse_gif_tag(path, lo, hi);
			return;
		}

		match tag.flg {
			0 => self.process_packed_qword(path, tag, lo, hi),
			1 => self.process_reglist_qword(path, tag, lo, hi),
			_ => {
				self.gif.tags[path as usize].nloop -= 1;
				self.transfer_hwreg(lo);
				self.transfer_hwreg(hi);
			}
		}
	}

	fn parse_gif_tag(&mut self, path: Path, lo: u64, hi: u64) {
		self.gif_packets = self.gif_packets.saturating_add(1);
		let nloop = (lo & 0x7FFF) as u32;
		let eop = (lo >> 15) & 1 != 0;
		let pre = ((lo >> 46) & 1) != 0;
		let prim = (lo >> 47) & 0x07FF;
		let flg = ((lo >> 58) & 0x03) as u8;
		let raw_nreg = ((lo >> 60) & 0x0F) as u8;
		let nreg = if raw_nreg == 0 { 16 } else { raw_nreg };

		// With `NLOOP = 0` only `EOP` counts.
		if nloop != 0 && flg == 0 && pre {
			self.write_internal_reg(0x00, prim);
		}
		self.gif.tags[path as usize] = GifTagState {
			nloop,
			flg,
			nreg,
			regs: hi,
			reg_idx: 0,
			open: !eop,
		};
	}

	/// Moves a tag to its next register descriptor.
	fn advance(tag: &mut GifTagState) {
		tag.reg_idx += 1;
		if tag.reg_idx >= tag.nreg {
			tag.reg_idx = 0;
			tag.nloop = tag.nloop.saturating_sub(1);
		}
	}

	fn process_packed_qword(&mut self, path: Path, mut tag: GifTagState, lo: u64, hi: u64) {
		let reg_desc = ((tag.regs >> (u32::from(tag.reg_idx) * 4)) & 0x0F) as u8;
		Self::advance(&mut tag);
		self.gif.tags[path as usize] = tag;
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
				let adc = ((hi >> 47) & 1) != 0;
				self.write_internal_reg(if adc { 0x0C } else { 0x04 }, packed_xyzf(lo, hi));
			}
			0x05 => {
				// PACKED XYZ2
				let adc = ((hi >> 47) & 1) != 0;
				self.write_internal_reg(if adc { 0x0D } else { 0x05 }, packed_xyz(lo, hi));
			}
			// `TEX0_1/2` and `CLAMP_1/2` take the low 64 bits as they are.
			0x06..=0x09 => self.write_internal_reg(reg_desc, lo),
			// FOG: the coefficient sits in bits 100..108.
			0x0A => self.write_internal_reg(0x0A, ((hi >> 36) & 0xFF) << 56),
			// PACKED XYZF3 and XYZ3, which never draw.
			0x0C => self.write_internal_reg(0x0C, packed_xyzf(lo, hi)),
			0x0D => self.write_internal_reg(0x0D, packed_xyz(lo, hi)),
			0x0E => {
				let addr = (hi & 0xFF) as u8;
				self.write_internal_reg(addr, lo);
			}
			_ => {}
		}
	}

	fn process_reglist_qword(&mut self, path: Path, mut tag: GifTagState, lo: u64, hi: u64) {
		for word in [lo, hi] {
			if tag.nloop == 0 {
				break;
			}
			let reg = ((tag.regs >> (u32::from(tag.reg_idx) * 4)) & 0x0F) as u8;
			Self::advance(&mut tag);
			self.gif.tags[path as usize] = tag;
			// `A+D` and `NOP` descriptors carry nothing in this format.
			if reg < 0x0E {
				self.write_internal_reg(reg, word);
			}
		}
	}
}

/// The `XYZF` register value of a `PACKED` quadword: `X`, `Y`, a 24-bit `Z` and the fog.
const fn packed_xyzf(lo: u64, hi: u64) -> u64 {
	let position = (lo & 0xFFFF) | (((lo >> 32) & 0xFFFF) << 16);
	position | (((hi >> 4) & 0x00FF_FFFF) << 32) | (((hi >> 36) & 0xFF) << 56)
}

/// The `XYZ` register value of a `PACKED` quadword.
const fn packed_xyz(lo: u64, hi: u64) -> u64 {
	(lo & 0xFFFF) | (((lo >> 32) & 0xFFFF) << 16) | ((hi & 0xFFFF_FFFF) << 32)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// An `A+D` tag of `nloop` registers.
	fn ad_tag(nloop: u64, eop: bool) -> u128 {
		u128::from(nloop | (u64::from(eop) << 15) | (1 << 60)) | (0x0E_u128 << 64)
	}

	fn ad(register: u8, value: u64) -> u128 {
		u128::from(value) | (u128::from(register) << 64)
	}

	fn path3(gs: &mut GsState, quadwords: &[u128]) -> usize {
		let bytes: Vec<u8> = quadwords.iter().flat_map(|qw| qw.to_le_bytes()).collect();
		gs.feed_path3(&bytes)
	}

	#[test]
	fn the_packet_of_one_path_is_not_continued_by_another() {
		let mut gs = GsState::new(16, 16);
		// PATH3 stops in the middle of its packet; PATH1 and PATH2 then send their own.
		path3(&mut gs, &[ad_tag(2, true), ad(0x42, 1)]);
		gs.write_gif_qword(ad_tag(1, true));
		gs.write_gif_qword(ad(0x47, 2));
		gs.write_gif_path2(ad_tag(1, true));
		gs.write_gif_path2(ad(0x48, 3));
		path3(&mut gs, &[ad(0x43, 4)]);
		assert_eq!((gs.alpha_1, gs.test_1, gs.test_2, gs.alpha_2), (1, 2, 3, 4));
	}

	#[test]
	fn a_tag_without_loops_writes_no_primitive() {
		let mut gs = GsState::new(16, 16);
		let tag = (1u64 << 15) | (1 << 46) | (6 << 47) | (1 << 60);
		gs.write_gif_qword(u128::from(tag));
		assert_eq!(gs.prim, 0);
	}

	#[test]
	fn a_masked_path3_waits_from_the_next_packet_boundary() {
		let mut gs = GsState::new(16, 16);
		path3(&mut gs, &[ad_tag(2, false), ad(0x42, 1)]);
		gs.set_path3_vif_mask(true);
		// The open packet ends: the rest of the tag and the closing tag still pass.
		path3(&mut gs, &[ad(0x43, 2), ad_tag(1, true), ad(0x47, 3)]);
		assert_eq!((gs.alpha_2, gs.test_1), (2, 3));
		assert!(!gs.path3_pending());
		assert_eq!(gs.read_gif_register(0x20), 2, "M3P");
		assert_eq!(path3(&mut gs, &[ad_tag(1, true), ad(0x48, 4)]), 2);
		assert!(gs.path3_pending());
		assert_eq!(gs.test_2, 0);
		assert_eq!(gs.read_gif_register(0x20), 2 | (2 << 24), "M3P and FQC");
	}

	#[test]
	fn an_unmask_followed_by_a_mask_lets_exactly_one_packet_through() {
		let mut gs = GsState::new(16, 16);
		gs.set_path3_vif_mask(true);
		path3(
			&mut gs,
			&[ad_tag(1, true), ad(0x42, 1), ad_tag(1, true), ad(0x43, 2)],
		);
		gs.set_path3_vif_mask(false);
		gs.set_path3_vif_mask(true);
		gs.path3_sync();
		assert_eq!((gs.alpha_1, gs.alpha_2), (1, 0));
		// The mask stays clear: once VIF1 moves on, the rest follows.
		gs.set_path3_vif_mask(false);
		assert_eq!(gs.alpha_2, 2);
		assert!(!gs.path3_pending());
	}

	#[test]
	fn the_rest_of_the_held_data_follows_when_the_mask_stays_clear() {
		let mut gs = GsState::new(16, 16);
		gs.write_gif_register(0x10, 1);
		path3(
			&mut gs,
			&[ad_tag(1, true), ad(0x42, 1), ad_tag(1, true), ad(0x43, 2)],
		);
		assert_eq!(gs.alpha_1, 0, "M3R");
		gs.write_gif_register(0x10, 0);
		assert_eq!((gs.alpha_1, gs.alpha_2), (1, 2));

		gs.set_path3_vif_mask(true);
		path3(
			&mut gs,
			&[ad_tag(1, true), ad(0x47, 5), ad_tag(1, true), ad(0x48, 6)],
		);
		gs.set_path3_vif_mask(false);
		assert_eq!((gs.test_1, gs.test_2), (5, 0));
		gs.path3_sync();
		assert_eq!(gs.test_2, 6);
	}

	#[test]
	fn a_reset_drops_the_packet_and_the_held_data() {
		let mut gs = GsState::new(16, 16);
		path3(&mut gs, &[ad_tag(2, true), ad(0x42, 1)]);
		gs.write_gif_register(0x00, 1);
		path3(&mut gs, &[ad_tag(1, true), ad(0x43, 2)]);
		assert_eq!(gs.alpha_2, 2);
	}
}
