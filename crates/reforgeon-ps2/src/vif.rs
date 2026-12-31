//! Clean-room PlayStation 2 Vector Interface 1 (`VIF1`) packet unpacker & `VU1` / `GS` feeder.
//!
//! Implemented strictly from public PlayStation 2 EE User's Manual specifications in safe Rust
//! (`#![forbid(unsafe_code)]`):
//! - `STCYCL`, `OFFSET`, `BASE`, `ITOP`, `STMOD`, `MARK`, `STMASK`, `STROW`, `STCOL`
//! - `MPG` (uploads VU1 microprograms into 16 KiB MicroMem)
//! - `MSCAL` / `MSCALF` / `MSCNT` (invokes `Vu1State::run_microprogram` -> `XGKICK` -> `GsState`)
//! - `DIRECT` / `DIRECTHL` (streams embedded GIF packets straight into `GsState`)
//! - `UNPACK` (`S-32/16/8`, `V2-32/16/8`, `V3-32/16/8`, `V4-32/16/8/5` into 16 KiB VU1 DataMem).
//! - `MSKPATH3` and the `VIFn_*` registers
//!
//! The same unit serves as VIF0, which feeds VU0 and has no double buffer and no GIF.

use std::collections::VecDeque;

use crate::gs::GsState;
use crate::vu::Vu1State;

/// Maximum words buffered behind an `i`-bit stall.
const MAX_STALLED_WORDS: usize = 64;

/// `VIFn_STAT` bits.
const STAT_WAITING: u32 = 1;
const STAT_MRK: u32 = 1 << 6;
const STAT_DBF: u32 = 1 << 7;
const STAT_INT: u32 = 1 << 11;
const STAT_FDR: u32 = 1 << 23;

/// Active multi-word VIF1 payload transfer.
#[derive(Debug, Clone, Copy)]
enum VifTransfer {
	Idle,
	StMask,
	StRow {
		idx: usize,
	},
	StCol {
		idx: usize,
	},
	Mpg {
		addr: u16,
		rem_words: usize,
		lo_word: Option<u32>,
	},
	Direct {
		rem_words: usize,
		buf: [u32; 4],
		fill: usize,
	},
	Unpack(UnpackState),
}

/// Progress of one `UNPACK`: elements are packed back to back in the stream, so bytes are buffered
/// until the next element is complete and only the transfer as a whole is word aligned.
#[derive(Debug, Clone, Copy)]
struct UnpackState {
	vn: u8,
	vl: u8,
	usn: bool,
	masked: bool,
	addr: u16,
	writes_left: usize,
	words_left: usize,
	/// Position inside the current `CL` / `WL` write cycle.
	cycle: usize,
	buf: [u8; 24],
	fill: usize,
}

/// Clean-room PlayStation 2 `VIF1` state.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "independent register bits")]
pub struct Vif1State {
	pub cycle_cl: u8,
	pub cycle_wl: u8,
	pub offset: u16,
	pub base: u16,
	pub itop: u16,
	pub tops: u16,
	pub mode: u8,
	pub mark: u16,
	/// A VIFcode with its `i` bit set ran and the interrupt is not raised yet.
	pub irq: bool,
	/// `VIFn_STAT.INT`: set when an `i`-bit interrupt fires, cleared by `FBRST.STC` or `RST`.
	pub int_stat: bool,
	/// A multi-word VIFcode with its `i` bit set is transferring its payload and stalls once idle.
	pending_irq_stall: bool,
	/// Words already fetched from a quadword/tag/FIFO while stalled on `STAT.INT`.
	stalled_words: VecDeque<u32>,
	/// `VIFn_CODE`: the last `VIFcode`, held while its interrupt is pending as the stall that
	/// follows the `i` bit would hold it.
	pub code: u32,
	pub mask: u32,
	pub row: [u32; 4],
	pub col: [u32; 4],
	transfer: VifTransfer,
	pub direct_qwords: u64,
	pub unpack_ops: u64,
	pub mscal_ops: u64,
	/// `VIF1_STAT.DBF`: which of the two buffers `TOPS` names.
	dbf: bool,
	/// `VIF1_STAT.FDR`: the FIFO runs from the GS to the EE.
	reverse: bool,
	/// `VIF1_STAT.MRK`: a `MARK` ran since the register was last written.
	marked: bool,
	/// `VIFn_ERR`.
	err: u32,
	/// This unit is VIF0.
	is_vif0: bool,
}

impl Default for Vif1State {
	fn default() -> Self {
		Self::new()
	}
}

impl Vif1State {
	#[must_use]
	pub fn new() -> Self {
		Self {
			cycle_cl: 1,
			cycle_wl: 1,
			offset: 0,
			base: 0,
			itop: 0,
			tops: 0,
			mode: 0,
			mark: 0,
			irq: false,
			int_stat: false,
			pending_irq_stall: false,
			stalled_words: VecDeque::new(),
			code: 0,
			mask: 0,
			row: [0; 4],
			col: [0; 4],
			transfer: VifTransfer::Idle,
			direct_qwords: 0,
			unpack_ops: 0,
			mscal_ops: 0,
			dbf: false,
			reverse: false,
			marked: false,
			err: 0,
			is_vif0: false,
		}
	}

	/// VIF0: VU0 has 4 KiB of each memory, and there is no `TOPS`, `DIRECT` or `MSKPATH3`.
	#[must_use]
	pub fn vif0() -> Self {
		Self {
			is_vif0: true,
			..Self::new()
		}
	}

	/// Address mask of VU data memory, in quadwords.
	const fn data_mask(&self) -> u16 {
		if self.is_vif0 { 0x00FF } else { 0x03FF }
	}

	/// Address mask of VU micro memory, in instructions.
	const fn micro_mask(&self) -> u16 {
		if self.is_vif0 { 0x01FF } else { 0x07FF }
	}

	/// Feeds one 128-bit quadword (4 × 32-bit VIFcode words) into VIF1.
	#[allow(clippy::cast_possible_truncation)]
	pub fn write_qword(&mut self, qw: u128, vu1: &mut Vu1State, gs: &mut GsState) {
		for lane in 0..4u32 {
			let word = (qw >> (lane * 32)) as u32;
			self.write_word(word, vu1, gs);
		}
	}

	/// True while VIF is stalled on an `i`-bit interrupt waiting for `FBRST.STC`.
	#[must_use]
	pub const fn is_stalled(&self) -> bool {
		self.int_stat
	}

	/// True when leftover words from a stalled quadword or tag still wait for `FBRST.STC`.
	#[must_use]
	pub fn has_buffered_words(&self) -> bool {
		!self.stalled_words.is_empty()
	}

	/// Feeds whole quadwords of a DMA transfer, stopping before the next quadword if an `i`-bit
	/// stalls VIF. Returns the number of quadwords consumed.
	pub(crate) fn feed_dma_quadwords(
		&mut self,
		data: &[u8],
		vu1: &mut Vu1State,
		gs: &mut GsState,
	) -> usize {
		let mut taken = 0;
		for &qw in data.as_chunks::<16>().0 {
			if self.int_stat {
				break;
			}
			if let VifTransfer::Direct {
				rem_words,
				buf,
				fill: 0,
			} = self.transfer
				&& rem_words >= 4
			{
				gs.write_gif_path2(u128::from_le_bytes(qw));
				self.direct_qwords = self.direct_qwords.saturating_add(1);
				let rem_words = rem_words - 4;
				self.transfer = if rem_words == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Direct {
						rem_words,
						buf,
						fill: 0,
					}
				};
				self.finish_pending_irq_stall();
				taken += 1;
				continue;
			}
			for &word in qw.as_chunks::<4>().0 {
				self.write_word(u32::from_le_bytes(word), vu1, gs);
			}
			taken += 1;
		}
		taken
	}

	/// Drains words buffered behind an `i`-bit stall after `FBRST.STC` clears `STAT.INT`.
	pub(crate) fn resume_after_stc(&mut self, vu1: &mut Vu1State, gs: &mut GsState) {
		while !self.int_stat {
			let Some(word) = self.stalled_words.pop_front() else {
				break;
			};
			self.write_word(word, vu1, gs);
		}
	}

	fn finish_pending_irq_stall(&mut self) {
		if self.pending_irq_stall && matches!(self.transfer, VifTransfer::Idle) {
			self.pending_irq_stall = false;
			self.irq = true;
			self.int_stat = true;
		}
	}

	/// Feeds whole words of a DMA transfer. `DIRECT` payload goes to the GIF a quadword at a time.
	pub(crate) fn write_words(&mut self, data: &[u8], vu1: &mut Vu1State, gs: &mut GsState) {
		let mut words = data.as_chunks::<4>().0;
		while let Some((&first, rest)) = words.split_first() {
			if !self.int_stat
				&& let VifTransfer::Direct {
					rem_words,
					buf,
					fill: 0,
				} = self.transfer
				&& rem_words.min(words.len()) >= 4
			{
				let whole = rem_words.min(words.len()) / 4;
				let (direct, after) = words.split_at(whole * 4);
				for &qw in direct.as_flattened().as_chunks::<16>().0 {
					gs.write_gif_path2(u128::from_le_bytes(qw));
				}
				self.direct_qwords = self.direct_qwords.saturating_add(whole as u64);
				let rem_words = rem_words - whole * 4;
				self.transfer = if rem_words == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Direct {
						rem_words,
						buf,
						fill: 0,
					}
				};
				self.finish_pending_irq_stall();
				words = after;
				continue;
			}
			self.write_word(u32::from_le_bytes(first), vu1, gs);
			words = rest;
		}
	}

	/// Feeds one 32-bit word into the VIF1 FIFO.
	#[allow(clippy::too_many_lines, clippy::cast_possible_truncation)]
	pub fn write_word(&mut self, word: u32, vu1: &mut Vu1State, gs: &mut GsState) {
		if self.int_stat {
			if self.stalled_words.len() < MAX_STALLED_WORDS {
				self.stalled_words.push_back(word);
			}
			return;
		}
		match self.transfer {
			VifTransfer::Idle => {
				// Any code but `NOP` and `MSKPATH3` gives an unmasked PATH3 time to finish.
				if !matches!((word >> 24) & 0x7F, 0x00 | 0x06) {
					gs.path3_sync();
				}
				self.decode_vifcode(word, vu1, gs);
			}
			VifTransfer::StMask => {
				self.mask = word;
				self.transfer = VifTransfer::Idle;
			}
			VifTransfer::StRow { mut idx } => {
				self.row[idx] = word;
				idx += 1;
				self.transfer = if idx >= 4 {
					VifTransfer::Idle
				} else {
					VifTransfer::StRow { idx }
				};
			}
			VifTransfer::StCol { mut idx } => {
				self.col[idx] = word;
				idx += 1;
				self.transfer = if idx >= 4 {
					VifTransfer::Idle
				} else {
					VifTransfer::StCol { idx }
				};
			}
			VifTransfer::Mpg {
				mut addr,
				mut rem_words,
				lo_word,
			} => {
				let next_lo = if let Some(lo) = lo_word {
					let instr = u64::from(lo) | (u64::from(word) << 32);
					vu1.micro_mem[usize::from(addr & self.micro_mask())] = instr;
					addr = addr.wrapping_add(1) & self.micro_mask();
					None
				} else {
					Some(word)
				};
				rem_words = rem_words.saturating_sub(1);
				self.transfer = if rem_words == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Mpg {
						addr,
						rem_words,
						lo_word: next_lo,
					}
				};
			}
			VifTransfer::Direct {
				mut rem_words,
				mut buf,
				mut fill,
			} => {
				buf[fill] = word;
				fill += 1;
				if fill == 4 {
					let qw = u128::from(buf[0])
						| (u128::from(buf[1]) << 32)
						| (u128::from(buf[2]) << 64)
						| (u128::from(buf[3]) << 96);
					gs.write_gif_path2(qw);
					self.direct_qwords = self.direct_qwords.saturating_add(1);
					fill = 0;
				}
				rem_words = rem_words.saturating_sub(1);
				self.transfer = if rem_words == 0 {
					VifTransfer::Idle
				} else {
					VifTransfer::Direct {
						rem_words,
						buf,
						fill,
					}
				};
			}
			VifTransfer::Unpack(mut unpack) => {
				unpack.buf[unpack.fill..unpack.fill + 4].copy_from_slice(&word.to_le_bytes());
				unpack.fill += 4;
				unpack.words_left = unpack.words_left.saturating_sub(1);
				self.pump_unpack(unpack, vu1);
			}
		}
		self.finish_pending_irq_stall();
	}

	/// Performs every `UNPACK` write whose data has arrived.
	fn pump_unpack(&mut self, mut unpack: UnpackState, vu1: &mut Vu1State) {
		let (cl, wl) = self.write_cycle();
		let size = element_bytes(unpack.vn, unpack.vl);
		while unpack.writes_left > 0 {
			// Filling writes (`WL > CL`) take no data once `CL` elements of the cycle are read.
			let needs_data = wl <= cl || unpack.cycle < cl;
			if needs_data && unpack.fill < size {
				break;
			}
			let lanes = needs_data.then(|| {
				let lanes = decode_element(unpack.vn, unpack.vl, unpack.usn, &unpack.buf);
				unpack.buf.copy_within(size..unpack.fill, 0);
				unpack.fill -= size;
				lanes
			});
			let value = self.compose_write(&unpack, lanes, vu1.read_data_qw(unpack.addr));
			vu1.write_data_qw(unpack.addr, value);
			unpack.writes_left -= 1;
			unpack.cycle += 1;
			unpack.addr = unpack.addr.wrapping_add(1) & self.data_mask();
			if unpack.cycle >= wl {
				unpack.cycle = 0;
				if wl < cl {
					#[allow(clippy::cast_possible_truncation, reason = "CL and WL are 8-bit")]
					let skip = (cl - wl) as u16;
					unpack.addr = unpack.addr.wrapping_add(skip) & self.data_mask();
				}
			}
		}
		self.transfer = if unpack.words_left == 0 {
			VifTransfer::Idle
		} else {
			VifTransfer::Unpack(unpack)
		};
	}

	/// `(CL, WL)` with the hardware reading of zero as 256.
	fn write_cycle(&self) -> (usize, usize) {
		let wide = |v: u8| if v == 0 { 256 } else { usize::from(v) };
		(wide(self.cycle_cl), wide(self.cycle_wl))
	}

	/// Merges one unpacked element with the `STMASK`, `STROW`, `STCOL` and `STMOD` settings.
	#[allow(clippy::cast_possible_truncation)]
	fn compose_write(
		&mut self,
		unpack: &UnpackState,
		lanes: Option<[u32; 4]>,
		previous: u128,
	) -> u128 {
		let cycle = unpack.cycle.min(3);
		let mut out = 0u128;
		for lane in 0..4usize {
			let select = if unpack.masked {
				(self.mask >> (8 * cycle + 2 * lane)) & 3
			} else {
				0
			};
			let value = match select {
				1 => self.row[lane],
				2 => self.col[cycle],
				3 => (previous >> (lane * 32)) as u32,
				_ => {
					let data = lanes.map_or(0, |l| l[lane]);
					// `STMOD` leaves the expanded colours of `V4-5` alone.
					let mode = if unpack.vl == 3 { 0 } else { self.mode };
					match mode {
						1 => data.wrapping_add(self.row[lane]),
						2 => {
							self.row[lane] = data.wrapping_add(self.row[lane]);
							self.row[lane]
						}
						_ => data,
					}
				}
			};
			out |= u128::from(value) << (lane * 32);
		}
		out
	}

	#[allow(clippy::cast_possible_truncation)]
	fn decode_vifcode(&mut self, word: u32, vu1: &mut Vu1State, gs: &mut GsState) {
		let cmd = ((word >> 24) & 0x7F) as u8;
		let num = ((word >> 16) & 0xFF) as usize;
		let imm = (word & 0xFFFF) as u16;
		let triggers_irq = word & 0x8000_0000 != 0 && self.err & 1 == 0;
		self.code = word;
		if triggers_irq {
			self.pending_irq_stall = true;
		}

		match cmd {
			0x01 => {
				// STCYCL
				self.cycle_cl = (imm & 0xFF) as u8;
				self.cycle_wl = ((imm >> 8) & 0xFF) as u8;
			}
			// VIF1 only: VIF0 has neither a double buffer nor a GIF.
			0x02 | 0x03 | 0x06 | 0x50 | 0x51 if self.is_vif0 => {}
			0x02 => {
				self.offset = imm & 0x03FF;
				self.dbf = false;
				self.tops = self.base;
			}
			0x03 => self.base = imm & 0x03FF,
			0x04 => self.itop = imm & 0x03FF,
			0x05 => self.mode = (imm & 0x03) as u8,
			0x06 => gs.set_path3_vif_mask(imm & 0x8000 != 0),
			0x07 => {
				self.mark = imm;
				self.marked = true;
			}
			// `FLUSHA` waits for PATH3 to be done, which the sync before every code covers.
			0x14 | 0x15 => {
				// MSCAL / MSCALF
				let entry = imm & self.micro_mask();
				self.start_microprogram(entry, vu1, gs);
			}
			0x17 => {
				// MSCNT
				let resume = vu1.pc;
				self.start_microprogram(resume, vu1, gs);
			}
			0x20 => self.transfer = VifTransfer::StMask,
			0x30 => self.transfer = VifTransfer::StRow { idx: 0 },
			0x31 => self.transfer = VifTransfer::StCol { idx: 0 },
			0x4A => {
				// MPG: load `num` (256 if 0) 64-bit instructions (2 × 32-bit words each)
				let count = if num == 0 { 256 } else { num };
				self.transfer = VifTransfer::Mpg {
					addr: imm & self.micro_mask(),
					rem_words: count * 2,
					lo_word: None,
				};
			}
			0x50 | 0x51 => {
				// DIRECT / DIRECTHL: transfer `imm` (65536 if 0) quadwords straight to GIF!
				let qwc = if imm == 0 { 65_536 } else { usize::from(imm) };
				self.transfer = VifTransfer::Direct {
					rem_words: qwc * 4,
					buf: [0; 4],
					fill: 0,
				};
			}
			0x60..=0x7F => {
				// UNPACK
				self.unpack_ops = self.unpack_ops.saturating_add(1);
				let vn = (cmd >> 2) & 0x03;
				let vl = cmd & 0x03;
				let usn = ((imm >> 14) & 1) != 0;
				let flg = ((imm >> 15) & 1) != 0 && !self.is_vif0;
				let offset = if flg { self.tops } else { 0 };
				let base_addr = offset.wrapping_add(imm & 0x03FF) & self.data_mask();
				let count = if num == 0 { 256 } else { num };
				let (cl, wl) = self.write_cycle();
				let elements = if wl <= cl {
					count
				} else {
					cl * (count / wl) + (count % wl).min(cl)
				};
				let unpack = UnpackState {
					vn,
					vl,
					usn,
					masked: cmd & 0x10 != 0,
					addr: base_addr,
					writes_left: count,
					words_left: (elements * element_bytes(vn, vl)).div_ceil(4),
					cycle: 0,
					buf: [0; 24],
					fill: 0,
				};
				self.pump_unpack(unpack, vu1);
			}
			_ => {}
		}
	}

	/// Hands `TOP` and `ITOP` to the VU, swaps the double buffer and runs from `entry`.
	fn start_microprogram(&mut self, entry: u16, vu1: &mut Vu1State, gs: &mut GsState) {
		self.mscal_ops = self.mscal_ops.saturating_add(1);
		vu1.xtop = self.tops;
		vu1.itop = self.itop;
		self.dbf = !self.dbf;
		let offset = if self.dbf { self.offset } else { 0 };
		self.tops = self.base.wrapping_add(offset) & 0x03FF;
		vu1.run_microprogram(entry, gs, 16_384);
	}

	/// The `VIFn` register at `offset` from the start of the unit's block. `None` for offsets
	/// that are not answered here (`CODE` and the FIFO).
	pub(crate) fn read_register(&self, offset: u32, vu: &Vu1State, gs: &GsState) -> Option<u32> {
		let value = match offset {
			0x00 => self.status(gs),
			0x10 | 0x60 => 0,
			0x20 => self.err,
			0x30 => u32::from(self.mark),
			0x40 => u32::from(self.cycle_cl) | (u32::from(self.cycle_wl) << 8),
			0x50 => u32::from(self.mode),
			0x70 => self.mask,
			// `ITOPS`, `BASE`, `OFST`, `TOPS`, `ITOP`, `TOP`
			0x90 => u32::from(self.itop),
			0xA0 => u32::from(self.base),
			0xB0 => u32::from(self.offset),
			0xC0 => u32::from(self.tops),
			0xD0 => u32::from(vu.itop),
			0xE0 => u32::from(vu.xtop),
			0x100..=0x130 => self.row[(offset as usize >> 4) & 3],
			0x140..=0x170 => self.col[((offset - 0x140) as usize >> 4) & 3],
			_ => return None,
		};
		Some(value)
	}

	fn status(&self, gs: &GsState) -> u32 {
		let waiting = !matches!(self.transfer, VifTransfer::Idle);
		let mut status = u32::from(waiting) * STAT_WAITING;
		status |= u32::from(self.marked) * STAT_MRK;
		status |= u32::from(self.dbf) * STAT_DBF;
		status |= u32::from(self.int_stat) * STAT_INT;
		if self.reverse {
			// `FQC`: quadwords of a readback that the FIFO holds.
			let queued = gs.download_quadwords().min(16) as u32;
			status |= STAT_FDR | (queued << 24);
		}
		status
	}

	/// A write to `STAT` (`FDR` only), `FBRST`, `ERR` or `MARK`.
	pub(crate) fn write_register(&mut self, offset: u32, value: u32) {
		match offset {
			0x00 => self.reverse = !self.is_vif0 && value & STAT_FDR != 0,
			0x10 => {
				if value & 0x08 != 0 {
					// `FBRST.STC`: clear stall / interrupt status flags.
					self.int_stat = false;
				}
				if value & 0x01 != 0 {
					self.reset();
				}
			}
			0x20 => self.err = value & 0x07,
			0x30 => {
				#[expect(clippy::cast_possible_truncation, reason = "16-bit register")]
				let mark = value as u16;
				self.mark = mark;
				self.marked = false;
			}
			_ => {}
		}
	}

	/// `FBRST.RST`: the unit forgets the code in progress and its settings. The counters and
	/// `ROW`/`COL` filling registers stay.
	fn reset(&mut self) {
		*self = Self {
			is_vif0: self.is_vif0,
			row: self.row,
			col: self.col,
			direct_qwords: self.direct_qwords,
			unpack_ops: self.unpack_ops,
			mscal_ops: self.mscal_ops,
			..Self::new()
		};
	}
}

/// Size in bytes of one `UNPACK` element in the VIF stream.
const fn element_bytes(vn: u8, vl: u8) -> usize {
	let comps = (vn as usize) + 1;
	match vl {
		0 => comps * 4,
		1 => comps * 2,
		2 => comps,
		_ => 2, // V4-5 packs RGBA5551 into one halfword
	}
}

/// Expands one stream element to the four 32-bit lanes written to VU DataMem.
fn decode_element(vn: u8, vl: u8, usn: bool, bytes: &[u8; 24]) -> [u32; 4] {
	if vl == 3 {
		let p = u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
		return [
			(p & 0x1F) << 3,
			((p >> 5) & 0x1F) << 3,
			((p >> 10) & 0x1F) << 3,
			(p >> 15) << 7,
		];
	}
	let comps = usize::from(vn) + 1;
	let mut lanes = [0u32; 4];
	for (i, slot) in lanes.iter_mut().enumerate().take(comps) {
		*slot = match vl {
			0 => u32::from_le_bytes([
				bytes[i * 4],
				bytes[i * 4 + 1],
				bytes[i * 4 + 2],
				bytes[i * 4 + 3],
			]),
			1 => {
				let raw = u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
				if usn {
					u32::from(raw)
				} else {
					i32::from(raw.cast_signed()).cast_unsigned()
				}
			}
			_ => {
				if usn {
					u32::from(bytes[i])
				} else {
					i32::from(bytes[i].cast_signed()).cast_unsigned()
				}
			}
		};
	}
	match vn {
		0 => [lanes[0]; 4],
		1 => [lanes[0], lanes[1], lanes[0], lanes[1]],
		_ => lanes,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vif1_direct_forwards_gif_sprite_straight_to_gs() {
		let mut vif = Vif1State::new();
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(64, 64);

		// VIFcode: DIRECT(5 quadwords) = 0x5000_0005
		vif.write_word(0x5000_0005, &mut vu, &mut gs);
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let prim = 6u128;
		let color = 0x8000_00FFu128 | (0x01u128 << 64);
		let v0 = ((4u128 << 4) | ((4u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((16u128 << 4) | ((16u128 << 4) << 16)) | (0x05u128 << 64);
		for qw in [gif_tag, prim, color, v0, v1] {
			vif.write_qword(qw, &mut vu, &mut gs);
		}
		assert_eq!(vif.direct_qwords, 5);
		assert_eq!(gs.primitives_drawn, 1);
	}

	#[test]
	fn vif1_mpg_unpack_mscal_runs_vu1_xgkick_to_gs() {
		let mut vif = Vif1State::new();
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(64, 64);

		// 1. UNPACK V4-32 (cmd=0x6C, num=5, addr=0)
		vif.write_word(0x6C05_0000, &mut vu, &mut gs);
		let gif_tag = 4u128 | (1u128 << 15) | (1u128 << 60) | (0x0Eu128 << 64);
		let prim = 6u128;
		let color = 0x8000_FF00u128 | (0x01u128 << 64);
		let v0 = ((1u128 << 4) | ((1u128 << 4) << 16)) | (0x05u128 << 64);
		let v1 = ((10u128 << 4) | ((10u128 << 4) << 16)) | (0x05u128 << 64);
		for qw in [gif_tag, prim, color, v0, v1] {
			vif.write_qword(qw, &mut vu, &mut gs);
		}

		// 2. MPG (cmd=0x4A, num=2, addr=0): upload XGKICK + delay NOP
		vif.write_word(0x4A02_0000, &mut vu, &mut gs);
		let lower_xgkick = (0x40u32 << 25) | (0x1Bu32 << 6) | 0x3Cu32;
		vif.write_word(lower_xgkick, &mut vu, &mut gs);
		vif.write_word(0x4000_02FF, &mut vu, &mut gs);
		vif.write_word(0x8000_033C, &mut vu, &mut gs);
		vif.write_word(0x0000_02FF, &mut vu, &mut gs);

		// 3. MSCAL(0) = 0x1400_0000
		vif.write_word(0x1400_0000, &mut vu, &mut gs);

		assert_eq!(vif.unpack_ops, 1);
		assert_eq!(vif.mscal_ops, 1);
		assert_eq!(vu.xgkick_count, 1);
		assert_eq!(gs.primitives_drawn, 1);
	}

	#[test]
	fn unpack_packs_narrow_elements_back_to_back_and_stays_in_sync() {
		let mut vif = Vif1State::new();
		let mut vu = Vu1State::new();
		let mut gs = GsState::new(16, 16);

		// STCYCL CL=1 WL=1, UNPACK V3-16 num=2 addr=0: 12 bytes of data, 3 words.
		vif.write_word(0x0100_0101, &mut vu, &mut gs);
		vif.write_word(0x6902_0000, &mut vu, &mut gs);
		for word in [0x0002_0001, 0x0004_0003, 0x0006_0005] {
			vif.write_word(word, &mut vu, &mut gs);
		}
		// The very next word is a VIFcode again.
		vif.write_word(0x0700_1234, &mut vu, &mut gs);

		assert_eq!(vif.mark, 0x1234);
		assert_eq!(vu.data_mem[0], 1 | (2 << 32) | (3 << 64));
		assert_eq!(vu.data_mem[1], 4 | (5 << 32) | (6 << 64));
	}

	fn feed(vif: &mut Vif1State, vu: &mut Vu1State, gs: &mut GsState, words: &[u32]) {
		for &word in words {
			vif.write_word(word, vu, gs);
		}
	}

	#[test]
	fn mscal_alternates_tops_between_the_two_buffers_and_latches_top_and_itop() {
		let (mut vif, mut vu, mut gs) = (Vif1State::new(), Vu1State::new(), GsState::new(16, 16));
		vu.micro_mem[0] = (0x4000_02FF << 32) | 0x8000_033C;
		// BASE 0x100, OFFSET 0x80, ITOP 7: OFFSET selects the first buffer.
		feed(
			&mut vif,
			&mut vu,
			&mut gs,
			&[0x0300_0100, 0x0200_0080, 0x0400_0007],
		);
		assert_eq!((vif.tops, vu.itop), (0x100, 0), "ITOP waits for MSCAL");
		feed(&mut vif, &mut vu, &mut gs, &[0x1400_0000]);
		assert_eq!((vu.xtop, vu.itop, vif.tops), (0x100, 7, 0x180));
		feed(&mut vif, &mut vu, &mut gs, &[0x1400_0000]);
		assert_eq!((vu.xtop, vif.tops), (0x180, 0x100));
		// BASE alone leaves TOPS; OFFSET moves it to the new base.
		feed(&mut vif, &mut vu, &mut gs, &[0x0300_0200]);
		assert_eq!(vif.tops, 0x100);
		feed(&mut vif, &mut vu, &mut gs, &[0x0200_0080]);
		assert_eq!(vif.tops, 0x200);
	}

	#[test]
	fn an_unpack_with_flg_writes_at_tops_on_vif1_and_wraps_at_256_quadwords_on_vif0() {
		let (mut vu, mut gs) = (Vu1State::new(), GsState::new(16, 16));
		let mut vif1 = Vif1State::new();
		// BASE 0x40, OFFSET 0, then UNPACK S-32 num=1 addr=2 with FLG.
		feed(
			&mut vif1,
			&mut vu,
			&mut gs,
			&[0x0300_0040, 0x0200_0000, 0x6001_8002, 9],
		);
		assert_eq!(vu.data_mem[0x42] & 0xFFFF_FFFF, 9);

		let mut vif0 = Vif1State::vif0();
		let mut vu0 = Vu1State::new();
		// UNPACK S-32 num=2 addr=0xFF: the second write wraps to 0. FLG means nothing here.
		feed(&mut vif0, &mut vu0, &mut gs, &[0x6002_80FF, 5, 6]);
		let first_lane = |qw: u128| qw & 0xFFFF_FFFF;
		assert_eq!(
			(first_lane(vu0.data_mem[0xFF]), first_lane(vu0.data_mem[0])),
			(5, 6)
		);
	}

	#[test]
	fn stmod_offset_does_not_touch_v4_5_colours() {
		let (mut vif, mut vu, mut gs) = (Vif1State::new(), Vu1State::new(), GsState::new(16, 16));
		// STROW 0x100 in every field, STMOD offset, UNPACK V4-5 num=1.
		feed(
			&mut vif,
			&mut vu,
			&mut gs,
			&[
				0x3000_0000,
				0x100,
				0x100,
				0x100,
				0x100,
				0x0500_0001,
				0x6F01_0000,
				1,
			],
		);
		assert_eq!(vu.data_mem[0], 8);
	}

	#[test]
	fn fbrst_reset_drops_a_half_fed_code_and_mark_reads_back() {
		let (mut vif, mut vu, mut gs) = (Vif1State::new(), Vu1State::new(), GsState::new(16, 16));
		// UNPACK V4-32 num=2 waits for eight words.
		feed(&mut vif, &mut vu, &mut gs, &[0x6C02_0000, 1, 2]);
		let stat = |vif: &Vif1State, vu: &Vu1State, gs: &GsState| vif.read_register(0, vu, gs);
		assert_eq!(stat(&vif, &vu, &gs), Some(STAT_WAITING));
		vif.write_register(0x10, 1);
		assert_eq!(stat(&vif, &vu, &gs), Some(0));
		feed(&mut vif, &mut vu, &mut gs, &[0x0700_1234]);
		assert_eq!(stat(&vif, &vu, &gs), Some(STAT_MRK));
		assert_eq!(vif.read_register(0x30, &vu, &gs), Some(0x1234));
		vif.write_register(0x30, 0);
		assert_eq!(stat(&vif, &vu, &gs), Some(0), "writing MARK clears MRK");
		assert_eq!(vif.unpack_ops, 1, "counters stay");
	}

	#[test]
	fn mskpath3_holds_the_gif_channel_back_and_releases_it() {
		let (mut vif, mut vu, mut gs) = (Vif1State::new(), Vu1State::new(), GsState::new(16, 16));
		feed(&mut vif, &mut vu, &mut gs, &[0x0600_8000]);
		let ad = |register: u128, value: u128| value | (register << 64);
		let tag = 1u128 | (1 << 15) | (1 << 60) | (0x0E << 64);
		let data: Vec<u8> = [tag, ad(0x42, 1), tag, ad(0x43, 2)]
			.iter()
			.flat_map(|qw| qw.to_le_bytes())
			.collect();
		assert_eq!(gs.feed_path3(&data), 4);
		assert_eq!(gs.alpha_1, 0);
		// Unmask and mask again: one packet goes through.
		feed(
			&mut vif,
			&mut vu,
			&mut gs,
			&[0x0600_0000, 0x0000_0000, 0x0600_8000, 0x1100_0000],
		);
		assert_eq!((gs.alpha_1, gs.alpha_2), (1, 0));
		// Unmask and flush: everything held goes.
		feed(&mut vif, &mut vu, &mut gs, &[0x0600_0000, 0x1300_0000]);
		assert_eq!(gs.alpha_2, 2);
	}

	#[test]
	fn direct_payload_split_across_transfers_stays_whole() {
		let (mut vif, mut vu, mut gs) = (Vif1State::new(), Vu1State::new(), GsState::new(16, 16));
		let tag = 1u128 | (1 << 15) | (1 << 60) | (0x0E << 64);
		let value = 7u128 | (0x42 << 64);
		let mut stream = vec![0u8; 12];
		stream.extend(0x5000_0002u32.to_le_bytes());
		stream.extend(tag.to_le_bytes());
		stream.extend(value.to_le_bytes());
		stream.extend(0x0700_0001u32.to_le_bytes());
		// The pieces end in the middle of the payload quadwords.
		for piece in [&stream[..24], &stream[24..40], &stream[40..]] {
			vif.write_words(piece, &mut vu, &mut gs);
		}
		assert_eq!((gs.alpha_1, vif.direct_qwords, vif.mark), (7, 2, 1));
	}

	#[test]
	fn i_bit_sets_stat_int_until_fbrst_stc_clears_it_and_rst_keeps_row_col() {
		let (mut vif, mut vu, mut gs) = (Vif1State::new(), Vu1State::new(), GsState::new(16, 16));
		// STROW + STCOL before reset.
		feed(
			&mut vif,
			&mut vu,
			&mut gs,
			&[0x3000_0000, 1, 2, 3, 4, 0x3100_0000, 5, 6, 7, 8],
		);
		// ERR.MII masks i-bit interrupts.
		vif.write_register(0x20, 1);
		feed(&mut vif, &mut vu, &mut gs, &[0x8000_0000]);
		assert!(!vif.irq);
		// Unmask MII and issue an i-bit NOP.
		vif.write_register(0x20, 0);
		feed(&mut vif, &mut vu, &mut gs, &[0x8000_0000]);
		assert!(vif.irq);
		// Simulating raise_vif_interrupts latching STAT.INT.
		vif.irq = false;
		vif.int_stat = true;
		assert_ne!(vif.read_register(0x00, &vu, &gs).unwrap() & STAT_INT, 0);
		assert_eq!(vif.read_register(0x10, &vu, &gs), Some(0));
		// FBRST.STC (bit 3) clears STAT.INT.
		vif.write_register(0x10, 0x08);
		assert_eq!(vif.read_register(0x00, &vu, &gs).unwrap() & STAT_INT, 0);
		// FBRST.RST preserves ROW and COL.
		vif.write_register(0x10, 0x01);
		assert_eq!(vif.row, [1, 2, 3, 4]);
		assert_eq!(vif.col, [5, 6, 7, 8]);
	}
}
