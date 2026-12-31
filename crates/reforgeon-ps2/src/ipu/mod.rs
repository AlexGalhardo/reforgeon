//! Clean-room PlayStation 2 Image Processing Unit (`IPU`, `0x1000_2000..=0x1000_203F`,
//! FIFOs `0x1000_7000..=0x1000_701F`, DMAC channel 3 `fromIPU` and channel 4 `toIPU`).
//!
//! Implemented strictly from the public PlayStation 2 EE User's Manual (Chapter 7) and
//! ISO/IEC 13818-2 (MPEG-2 Video) in safe Rust (`#![forbid(unsafe_code)]`).

mod vlc;

use std::collections::VecDeque;

use vlc::{
	ALTERNATE_SCAN, DEFAULT_INTRA_IQ, DctToken, MB_INTRA, MB_QUANT, NON_LINEAR_QSCALE, ZIGZAG_SCAN,
	decode_cbp, decode_dc_diff, decode_dct_ac, decode_dmvector, decode_mb_type, decode_mbai,
	decode_motion_code, idct_8x8, rgba32_to_rgba16, ycbcr_to_rgba32,
};

const FIFO_CAPACITY: usize = 8;

/// Active IPU command executing across `toIPU` / `fromIPU` FIFO refills.
#[derive(Debug, Clone)]
enum ActiveCommand {
	Fdec {
		fb: u8,
	},
	Vdec {
		tbl: u8,
		fb: u8,
	},
	SetIq {
		non_intra: bool,
		fb: u8,
		advanced: bool,
		index: usize,
	},
	SetVq {
		index: usize,
	},
	Csc {
		mb_left: u16,
		rgb16: bool,
		in_buf: Vec<[u8; 16]>,
	},
	Pack {
		mb_left: u16,
		indx4: bool,
		in_buf: Vec<[u8; 16]>,
	},
	Bdec(BdecState),
	Idec(IdecState),
}

/// Resumable state for a 6-block `BDEC` decode.
#[derive(Debug, Clone)]
struct BdecState {
	intra: bool,
	field_dct: bool,
	qsc: u8,
	fb: u8,
	phase: BdecPhase,
	cbp: u8,
	block_idx: usize,
	coeff_idx: usize,
	coeffs: [i16; 64],
	blocks: [[i16; 64]; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BdecPhase {
	SkipFb,
	ReadCbp,
	BlockDc,
	BlockAc,
	DrainOut,
	CheckEnd,
	ScanStartCode,
	LoadTop,
}

/// Resumable state for an `IDEC` intra-slice decode.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "independent IDEC flags")]
struct IdecState {
	rgb16: bool,
	signed_y: bool,
	dtd: bool,
	qsc: u8,
	fb: u8,
	phase: IdecPhase,
	field_dct: bool,
	block_idx: usize,
	coeff_idx: usize,
	coeffs: [i16; 64],
	blocks: [[i16; 64]; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdecPhase {
	SkipFb,
	MbHeader,
	MbQsc,
	MbDctType,
	BlockDc,
	BlockAc,
	EmitMacroblock,
	CheckNext,
	DrainOut,
}

/// Clean-room PlayStation 2 `IPU` state.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "independent IPU_CTRL flags")]
pub struct IpuState {
	/// 8-quadword input FIFO (`IFC`).
	in_fifo: VecDeque<[u8; 16]>,
	/// 2-quadword internal bitstream prefetch (`FP`, `BP`).
	prefetch: [[u8; 16]; 2],
	fp: usize,
	bp: usize,
	/// Staging quadword for 32/64-bit writes to `IPU_IN_FIFO` (`0x1000_7010..=0x1000_701F`).
	in_stage: [u8; 16],
	/// 8-quadword output FIFO (`OFC`) backed by `pending_out`.
	out_fifo: VecDeque<[u8; 16]>,
	pending_out: VecDeque<[u8; 16]>,

	/// `IPU_CMD.DATA` (low 32 bits) and `IPU_TOP` (low 32 bits).
	cmd_data: u32,
	top_data: u32,
	/// True when the most recent command was `FDEC` or `VDEC` (whose result lives in `cmd_data`).
	last_cmd_is_dec: bool,

	/// `IPU_CTRL` fields.
	cbp: u8,
	ecd: bool,
	scd: bool,
	idp: u8,
	alt_scan: bool,
	ivf: bool,
	qst: bool,
	mp1: bool,
	pct: u8,

	/// Intra DC predictors `[Y, Cb, Cr]`.
	dc_pred: [i32; 3],
	/// Quantization matrices (stored in raster order).
	iq_intra: [u8; 64],
	iq_non_intra: [u8; 64],
	/// 16-entry RGBA5551 CLUT for `PACK` `INDX4`.
	vqclut: [u16; 16],
	/// Alpha thresholds (`SETTH`).
	th0: u16,
	th1: u16,

	active: Option<ActiveCommand>,
	/// Set when `SCD` or `ECD` or command completion should notify INTC 8 if enabled.
	pub irq: bool,
	pub commands_run: u64,
	/// Per-opcode execution count (`0..10` = `BCLR..SETTH`).
	pub op_counts: [u64; 10],
	/// Total `ECD` (error code detected) and `SCD` (start code detected) events.
	pub ecd_count: u64,
	pub scd_count: u64,
	/// Optional command trace (only filled when enabled by `trace_boot`).
	pub trace_events: bool,
	pub trace_log: Vec<String>,
	last_cmd_word: u32,
	last_top_before: u32,
}

impl Default for IpuState {
	fn default() -> Self {
		Self::new()
	}
}

impl IpuState {
	#[must_use]
	pub fn new() -> Self {
		Self {
			in_fifo: VecDeque::with_capacity(FIFO_CAPACITY),
			prefetch: [[0; 16]; 2],
			fp: 0,
			bp: 0,
			in_stage: [0; 16],
			out_fifo: VecDeque::with_capacity(FIFO_CAPACITY),
			pending_out: VecDeque::new(),
			cmd_data: 0,
			top_data: 0,
			last_cmd_is_dec: false,
			cbp: 0,
			ecd: false,
			scd: false,
			idp: 0,
			alt_scan: false,
			ivf: false,
			qst: false,
			mp1: false,
			pct: 0,
			dc_pred: [128, 128, 128],
			iq_intra: DEFAULT_INTRA_IQ,
			iq_non_intra: [16; 64],
			vqclut: [0; 16],
			th0: 0,
			th1: 0,
			active: None,
			irq: false,
			commands_run: 0,
			op_counts: [0; 10],
			ecd_count: 0,
			scd_count: 0,
			trace_events: false,
			trace_log: Vec::new(),
			last_cmd_word: 0,
			last_top_before: 0,
		}
	}

	/// True while a command is executing or still has buffered output to deliver.
	#[must_use]
	pub const fn is_busy(&self) -> bool {
		self.active.is_some()
	}

	/// True when `in_fifo` (or `prefetch`) can accept at least one more quadword from `toIPU`.
	#[must_use]
	pub fn has_input_space(&self) -> bool {
		self.in_fifo.len() < FIFO_CAPACITY || self.fp < 2
	}

	/// True when `out_fifo` has at least one quadword ready for `fromIPU`.
	#[must_use]
	pub fn has_output(&self) -> bool {
		!self.out_fifo.is_empty() || !self.pending_out.is_empty()
	}

	/// Reads a 32-bit IPU register at offset `0x00..=0x3C` from `0x1000_2000`.
	#[must_use]
	pub fn read_reg_u32(&self, offset: u32) -> u32 {
		match offset {
			0x00 => {
				if self.last_cmd_is_dec {
					self.cmd_data
				} else {
					self.top_data
				}
			}
			0x04 => u32::from(self.is_busy()) << 31,
			0x10 => self.read_ctrl(),
			0x20 => self.read_bp(),
			0x30 => self.top_data,
			0x34 => u32::from(self.is_busy() || self.available_bits() < 32) << 31,
			_ => 0,
		}
	}

	/// Reads a 64-bit IPU register (`IPU_CMD`, `IPU_CTRL`, `IPU_BP`, `IPU_TOP`).
	#[must_use]
	pub fn read_reg_u64(&self, offset: u32) -> u64 {
		let lo = u64::from(self.read_reg_u32(offset));
		let hi = u64::from(self.read_reg_u32(offset + 4));
		lo | (hi << 32)
	}

	#[expect(clippy::cast_possible_truncation, reason = "FIFO counts are <= 8")]
	fn read_ctrl(&self) -> u32 {
		let ifc = (self.in_fifo.len().min(FIFO_CAPACITY) as u32) & 0xF;
		let ofc = (self.out_fifo.len().min(FIFO_CAPACITY) as u32) & 0xF;
		ifc | (ofc << 4)
			| (u32::from(self.cbp & 0x3F) << 8)
			| (u32::from(self.ecd) << 14)
			| (u32::from(self.scd) << 15)
			| (u32::from(self.idp & 3) << 16)
			| (u32::from(self.alt_scan) << 20)
			| (u32::from(self.ivf) << 21)
			| (u32::from(self.qst) << 22)
			| (u32::from(self.mp1) << 23)
			| (u32::from(self.pct & 7) << 24)
			| (u32::from(self.is_busy()) << 31)
	}

	#[expect(
		clippy::cast_possible_truncation,
		reason = "BP <= 127, IFC <= 8, FP <= 2"
	)]
	fn read_bp(&self) -> u32 {
		let bp = (self.bp as u32) & 0x7F;
		let ifc = (self.in_fifo.len().min(FIFO_CAPACITY) as u32) & 0xF;
		let fp = (self.fp.min(2) as u32) & 3;
		bp | (ifc << 8) | (fp << 16)
	}

	/// Writes a 32-bit IPU register at offset `0x00..=0x3C` from `0x1000_2000`.
	pub fn write_reg_u32(&mut self, offset: u32, value: u32) {
		match offset {
			0x00 => self.start_command(value),
			0x10 => self.write_ctrl(value),
			_ => {}
		}
	}

	fn write_ctrl(&mut self, value: u32) {
		self.idp = ((value >> 16) & 3) as u8;
		self.alt_scan = (value >> 20) & 1 != 0;
		self.ivf = (value >> 21) & 1 != 0;
		self.qst = (value >> 22) & 1 != 0;
		self.mp1 = (value >> 23) & 1 != 0;
		self.pct = ((value >> 24) & 7) as u8;
		if value & (1 << 30) != 0 {
			self.reset();
		}
	}

	fn reset(&mut self) {
		self.in_fifo.clear();
		self.out_fifo.clear();
		self.pending_out.clear();
		self.prefetch = [[0; 16]; 2];
		self.fp = 0;
		self.bp = 0;
		self.cbp = 0;
		self.ecd = false;
		self.scd = false;
		self.active = None;
		self.cmd_data = 0;
		self.top_data = 0;
		self.last_cmd_is_dec = false;
		self.reset_dc_predictors();
	}

	fn reset_dc_predictors(&mut self) {
		let base = 128i32 << self.idp;
		self.dc_pred = [base, base, base];
	}

	/// Writes one 32-bit word into `IPU_IN_FIFO` (`0x1000_7010..=0x1000_701C`).
	pub fn write_in_fifo_u32(&mut self, offset: u32, value: u32) {
		let lane = ((offset & 0x0C) >> 2) as usize;
		let bytes = value.to_le_bytes();
		self.in_stage[lane * 4..lane * 4 + 4].copy_from_slice(&bytes);
		if lane == 3 {
			let qw = self.in_stage;
			let _ = self.push_in_qword(qw);
		}
	}

	/// Pushes one 128-bit quadword into `IPU_IN_FIFO` (returns `false` when full).
	pub fn push_in_qword(&mut self, qw: [u8; 16]) -> bool {
		if self.fp < 2 && self.in_fifo.is_empty() {
			self.prefetch[self.fp] = qw;
			self.fp += 1;
			self.update_top();
			return true;
		}
		if self.in_fifo.len() >= FIFO_CAPACITY {
			return false;
		}
		self.in_fifo.push_back(qw);
		self.refill_prefetch();
		self.update_top();
		true
	}

	/// Feeds quadwords from `toIPU` DMA (channel 4), returning how many were accepted.
	pub fn feed_dma_in(&mut self, data: &[u8]) -> usize {
		let mut taken = 0;
		for &qw in data.as_chunks::<16>().0 {
			if !self.push_in_qword(qw) {
				break;
			}
			taken += 1;
		}
		taken
	}

	/// Reads one 128-bit quadword from `IPU_OUT_FIFO` (`fromIPU` channel 3 or `0x1000_7000`).
	pub fn pop_out_qword(&mut self) -> Option<[u8; 16]> {
		self.flush_out_fifo();
		let qw = self.out_fifo.pop_front()?;
		self.flush_out_fifo();
		Some(qw)
	}

	fn push_out_qword(&mut self, qw: [u8; 16]) {
		self.pending_out.push_back(qw);
		self.flush_out_fifo();
	}

	fn flush_out_fifo(&mut self) {
		while self.out_fifo.len() < FIFO_CAPACITY {
			let Some(qw) = self.pending_out.pop_front() else {
				break;
			};
			self.out_fifo.push_back(qw);
		}
	}

	fn refill_prefetch(&mut self) {
		while self.fp < 2 {
			let Some(qw) = self.in_fifo.pop_front() else {
				break;
			};
			self.prefetch[self.fp] = qw;
			self.fp += 1;
		}
	}

	/// Total unread bits currently in `prefetch` + `in_fifo`.
	fn available_bits(&self) -> usize {
		(self.fp + self.in_fifo.len())
			.saturating_mul(128)
			.saturating_sub(self.bp)
	}

	/// Peeks `count` bits (`1..=32`) in MSB-first bitstream order, left-aligned in the returned
	/// `u32` (for `count == 32`, returns all 32 bits directly). Returns `None` if fewer than
	/// `count` bits are buffered.
	fn peek_bits_aligned(&mut self, count: usize) -> Option<u32> {
		self.refill_prefetch();
		if self.available_bits() < count || count == 0 {
			return None;
		}
		let mut out = 0u32;
		for i in 0..count {
			let pos = self.bp + i;
			let q = pos / 128;
			let byte = (pos % 128) / 8;
			let bit = 7 - (pos % 8);
			let b = (self.prefetch[q][byte] >> bit) & 1;
			out |= u32::from(b) << (31 - i);
		}
		Some(out)
	}

	/// Peeks `count` bits (`1..=32`) right-aligned in the returned `u32`.
	fn peek_bits(&mut self, count: usize) -> Option<u32> {
		self.peek_bits_aligned(count).map(|v| v >> (32 - count))
	}

	/// Advances the bitstream by `count` bits. Returns `false` if not enough bits are buffered.
	fn advance_bits(&mut self, count: usize) -> bool {
		self.refill_prefetch();
		if self.available_bits() < count {
			return false;
		}
		self.bp += count;
		while self.bp >= 128 && self.fp > 0 {
			self.bp -= 128;
			if self.fp == 2 {
				self.prefetch[0] = self.prefetch[1];
				self.fp = 1;
			} else {
				self.fp = 0;
			}
			self.refill_prefetch();
		}
		self.update_top();
		true
	}

	fn read_bits(&mut self, count: usize) -> Option<u32> {
		let val = self.peek_bits(count)?;
		self.advance_bits(count);
		Some(val)
	}

	/// Pops one whole quadword from the input stream (used by `CSC` and `PACK`).
	fn pop_in_qword(&mut self) -> Option<[u8; 16]> {
		self.refill_prefetch();
		if self.fp == 0 {
			return None;
		}
		let qw = self.prefetch[0];
		if self.fp == 2 {
			self.prefetch[0] = self.prefetch[1];
			self.fp = 1;
		} else {
			self.fp = 0;
		}
		self.bp = 0;
		self.refill_prefetch();
		self.update_top();
		Some(qw)
	}

	fn update_top(&mut self) {
		if let Some(top) = self.peek_bits_aligned(32) {
			self.top_data = top;
		}
	}

	#[expect(clippy::too_many_lines, reason = "one arm per PS2 IPU command opcode")]
	fn start_command(&mut self, value: u32) {
		self.commands_run = self.commands_run.saturating_add(1);
		self.ecd = false;
		self.scd = false;
		let opcode = (value >> 28) & 0xF;
		self.last_cmd_is_dec = matches!(opcode, 0x3 | 0x4);
		self.last_cmd_word = value;
		self.last_top_before = self.top_data;
		if let Some(slot) = self.op_counts.get_mut(opcode as usize) {
			*slot = slot.saturating_add(1);
		}
		match opcode {
			// BCLR: clear input FIFO and set bit offset
			0x0 => {
				self.in_fifo.clear();
				self.prefetch = [[0; 16]; 2];
				self.fp = 0;
				self.bp = (value & 0x7F) as usize;
				self.active = None;
			}
			// IDEC: intra macroblock slice decode
			0x1 => {
				self.reset_dc_predictors();
				self.active = Some(ActiveCommand::Idec(IdecState {
					rgb16: (value >> 27) & 1 != 0,
					signed_y: (value >> 25) & 1 != 0,
					dtd: (value >> 24) & 1 != 0,
					qsc: ((value >> 16) & 0x1F) as u8,
					fb: (value & 0x3F) as u8,
					phase: IdecPhase::SkipFb,
					field_dct: false,
					block_idx: 0,
					coeff_idx: 0,
					coeffs: [0; 64],
					blocks: [[0; 64]; 6],
				}));
			}
			// BDEC: 6-block MPEG-2 decode
			0x2 => {
				if (value >> 26) & 1 != 0 {
					self.reset_dc_predictors();
				}
				self.active = Some(ActiveCommand::Bdec(BdecState {
					intra: (value >> 27) & 1 != 0,
					field_dct: (value >> 25) & 1 != 0,
					qsc: ((value >> 16) & 0x1F) as u8,
					fb: (value & 0x3F) as u8,
					phase: BdecPhase::SkipFb,
					cbp: 0x3F,
					block_idx: 0,
					coeff_idx: 0,
					coeffs: [0; 64],
					blocks: [[0; 64]; 6],
				}));
			}
			// VDEC: variable-length code decode
			0x3 => {
				self.active = Some(ActiveCommand::Vdec {
					tbl: ((value >> 26) & 3) as u8,
					fb: (value & 0x3F) as u8,
				});
			}
			// FDEC: fixed-length 32-bit peek after skipping FB bits
			0x4 => {
				self.active = Some(ActiveCommand::Fdec {
					fb: (value & 0x3F) as u8,
				});
			}
			// SETIQ: load 64-byte quantization matrix from bitstream
			0x5 => {
				self.active = Some(ActiveCommand::SetIq {
					non_intra: (value >> 27) & 1 != 0,
					fb: (value & 0x3F) as u8,
					advanced: false,
					index: 0,
				});
			}
			// SETVQ: load 16 × 16-bit VQCLUT colors from bitstream
			0x6 => {
				self.active = Some(ActiveCommand::SetVq { index: 0 });
			}
			// CSC: YCbCr 4:2:0 -> RGBA32 / RGBA16
			0x7 => {
				let mbc = (value & 0x7FF) as u16;
				if mbc > 0 {
					self.active = Some(ActiveCommand::Csc {
						mb_left: mbc,
						rgb16: (value >> 27) & 1 != 0,
						in_buf: Vec::with_capacity(24),
					});
				}
			}
			// PACK: RGBA32 -> RGBA16 / INDX4
			0x8 => {
				let mbc = (value & 0x7FF) as u16;
				if mbc > 0 {
					self.active = Some(ActiveCommand::Pack {
						mb_left: mbc,
						indx4: (value >> 27) & 1 != 0,
						in_buf: Vec::with_capacity(64),
					});
				}
			}
			// SETTH: set alpha thresholds TH0, TH1
			0x9 => {
				self.th0 = (value & 0x1FF) as u16;
				self.th1 = ((value >> 16) & 0x1FF) as u16;
				self.active = None;
			}
			_ => {
				self.active = None;
			}
		}
		self.step();
	}

	/// Advances the active IPU command as far as `in_fifo` and `out_fifo` permit.
	/// Returns `true` if any progress was made (bits consumed, output written, or finished).
	pub fn step(&mut self) -> bool {
		let Some(mut cmd) = self.active.take() else {
			return false;
		};
		let before_bits = self.available_bits();
		let before_out = self.pending_out.len() + self.out_fifo.len();
		let done = match &mut cmd {
			ActiveCommand::Fdec { fb } => self.step_fdec(*fb),
			ActiveCommand::Vdec { tbl, fb } => self.step_vdec(*tbl, *fb),
			ActiveCommand::SetIq {
				non_intra,
				fb,
				advanced,
				index,
			} => self.step_setiq(*non_intra, *fb, advanced, index),
			ActiveCommand::SetVq { index } => self.step_setvq(index),
			ActiveCommand::Csc {
				mb_left,
				rgb16,
				in_buf,
			} => self.step_csc(mb_left, *rgb16, in_buf),
			ActiveCommand::Pack {
				mb_left,
				indx4,
				in_buf,
			} => self.step_pack(mb_left, *indx4, in_buf),
			ActiveCommand::Bdec(state) => self.step_bdec(state),
			ActiveCommand::Idec(state) => self.step_idec(state),
		};
		if done {
			if self.ecd {
				self.ecd_count = self.ecd_count.saturating_add(1);
			}
			if self.scd {
				self.scd_count = self.scd_count.saturating_add(1);
			}
			if self.trace_events && self.trace_log.len() < 48 {
				let op = (self.last_cmd_word >> 28) & 0xF;
				if op != 4 || self.trace_log.len() < 8 || self.ecd {
					self.trace_log.push(format!(
						"op={op} w=0x{:08X} top0=0x{:08X} data=0x{:08X} top=0x{:08X} ctrl=0x{:08X} ecd={} scd={}",
						self.last_cmd_word,
						self.last_top_before,
						self.cmd_data,
						self.top_data,
						self.read_ctrl(),
						u8::from(self.ecd),
						u8::from(self.scd),
					));
				}
			}
			self.irq = true;
		} else {
			self.active = Some(cmd);
		}
		done || self.available_bits() != before_bits
			|| (self.pending_out.len() + self.out_fifo.len()) != before_out
	}

	fn step_fdec(&mut self, fb: u8) -> bool {
		let need = usize::from(fb) + 32;
		if self.available_bits() < need {
			return false;
		}
		self.advance_bits(usize::from(fb));
		if let Some(top) = self.peek_bits_aligned(32) {
			self.cmd_data = top;
			self.top_data = top;
		}
		true
	}

	fn step_vdec(&mut self, tbl: u8, fb: u8) -> bool {
		let need = usize::from(fb) + 32;
		if self.available_bits() < need {
			return false;
		}
		self.advance_bits(usize::from(fb));
		let Some(bits) = self.peek_bits_aligned(32) else {
			return false;
		};
		let decoded = match tbl {
			0 => decode_mbai(bits, self.mp1),
			1 => decode_mb_type(bits, self.pct),
			2 => decode_motion_code(bits),
			_ => Some(decode_dmvector(bits)),
		};
		if let Some((val, len)) = decoded {
			self.cmd_data = u32::from(val) | (u32::from(len) << 16);
		} else {
			self.cmd_data = 0;
			self.ecd = true;
		}
		self.top_data = bits;
		true
	}

	fn step_setiq(
		&mut self,
		non_intra: bool,
		fb: u8,
		advanced: &mut bool,
		index: &mut usize,
	) -> bool {
		if !*advanced {
			if !self.advance_bits(usize::from(fb)) {
				return false;
			}
			*advanced = true;
		}
		let scan = if self.alt_scan {
			&ALTERNATE_SCAN
		} else {
			&ZIGZAG_SCAN
		};
		while *index < 64 {
			let Some(byte) = self.read_bits(8) else {
				return false;
			};
			#[expect(clippy::cast_possible_truncation, reason = "8-bit read")]
			let val = byte as u8;
			let target = if non_intra {
				&mut self.iq_non_intra
			} else {
				&mut self.iq_intra
			};
			target[scan[*index]] = val;
			*index += 1;
		}
		self.update_top();
		true
	}

	fn step_setvq(&mut self, index: &mut usize) -> bool {
		while *index < 16 {
			let Some(lo) = self.read_bits(8) else {
				return false;
			};
			let Some(hi) = self.read_bits(8) else {
				return false;
			};
			#[expect(clippy::cast_possible_truncation, reason = "16-bit color")]
			let color = (lo | (hi << 8)) as u16;
			self.vqclut[*index] = color;
			*index += 1;
		}
		self.update_top();
		true
	}

	fn step_csc(&mut self, mb_left: &mut u16, rgb16: bool, in_buf: &mut Vec<[u8; 16]>) -> bool {
		while *mb_left > 0 {
			if !self.pending_out.is_empty() {
				return false;
			}
			while in_buf.len() < 24 {
				let Some(qw) = self.pop_in_qword() else {
					return false;
				};
				in_buf.push(qw);
			}
			let y_plane = &in_buf[0..16];
			let blue_chroma = &in_buf[16..20];
			let red_chroma = &in_buf[20..24];
			self.emit_csc_macroblock(y_plane, blue_chroma, red_chroma, rgb16);
			in_buf.clear();
			*mb_left -= 1;
		}
		self.pending_out.is_empty()
	}

	fn emit_csc_macroblock(
		&mut self,
		y_plane: &[[u8; 16]],
		blue_chroma: &[[u8; 16]],
		red_chroma: &[[u8; 16]],
		rgb16: bool,
	) {
		if rgb16 {
			for (row, y_row) in y_plane.iter().enumerate().take(16) {
				let mut q0 = [0u8; 16];
				let mut q1 = [0u8; 16];
				for (col, &y) in y_row.iter().enumerate() {
					let c_idx = (row / 2) * 8 + (col / 2);
					let cb = blue_chroma[c_idx / 16][c_idx % 16];
					let cr = red_chroma[c_idx / 16][c_idx % 16];
					let px = rgba32_to_rgba16(ycbcr_to_rgba32(y, cb, cr, self.th0, self.th1))
						.to_le_bytes();
					if col < 8 {
						q0[col * 2..col * 2 + 2].copy_from_slice(&px);
					} else {
						q1[(col - 8) * 2..(col - 8) * 2 + 2].copy_from_slice(&px);
					}
				}
				self.push_out_qword(q0);
				self.push_out_qword(q1);
			}
		} else {
			for (row, y_row) in y_plane.iter().enumerate().take(16) {
				for chunk in 0..4 {
					let mut qw = [0u8; 16];
					for sub in 0..4 {
						let col = chunk * 4 + sub;
						let y = y_row[col];
						let c_idx = (row / 2) * 8 + (col / 2);
						let cb = blue_chroma[c_idx / 16][c_idx % 16];
						let cr = red_chroma[c_idx / 16][c_idx % 16];
						let rgba = ycbcr_to_rgba32(y, cb, cr, self.th0, self.th1);
						qw[sub * 4..sub * 4 + 4].copy_from_slice(&rgba);
					}
					self.push_out_qword(qw);
				}
			}
		}
	}

	fn step_pack(&mut self, mb_left: &mut u16, indx4: bool, in_buf: &mut Vec<[u8; 16]>) -> bool {
		while *mb_left > 0 {
			if !self.pending_out.is_empty() {
				return false;
			}
			while in_buf.len() < 64 {
				let Some(qw) = self.pop_in_qword() else {
					return false;
				};
				in_buf.push(qw);
			}
			if indx4 {
				for pair in in_buf.as_chunks::<8>().0 {
					let mut out = [0u8; 16];
					for (i, byte) in out.iter_mut().enumerate() {
						let qw0 = pair[i / 2];
						let off = (i % 2) * 8;
						let p0 = self.nearest_vq([qw0[off], qw0[off + 1], qw0[off + 2]]);
						let p1 = self.nearest_vq([qw0[off + 4], qw0[off + 5], qw0[off + 6]]);
						*byte = (p0 & 0xF) | ((p1 & 0xF) << 4);
					}
					self.push_out_qword(out);
				}
			} else {
				for pair in in_buf.as_chunks::<2>().0 {
					let mut out = [0u8; 16];
					for (half, qw) in pair.iter().enumerate() {
						for sub in 0..4 {
							let rgba = [
								qw[sub * 4],
								qw[sub * 4 + 1],
								qw[sub * 4 + 2],
								qw[sub * 4 + 3],
							];
							let px = rgba32_to_rgba16(rgba).to_le_bytes();
							let at = half * 8 + sub * 2;
							out[at..at + 2].copy_from_slice(&px);
						}
					}
					self.push_out_qword(out);
				}
			}
			in_buf.clear();
			*mb_left -= 1;
		}
		self.pending_out.is_empty()
	}

	fn nearest_vq(&self, rgb: [u8; 3]) -> u8 {
		let mut best = 0u8;
		let mut best_dist = i32::MAX;
		for (i, &c) in self.vqclut.iter().enumerate() {
			let cr = i32::from((c & 0x1F) << 3);
			let cg = i32::from(((c >> 5) & 0x1F) << 3);
			let cb = i32::from(((c >> 10) & 0x1F) << 3);
			let dr = i32::from(rgb[0]) - cr;
			let dg = i32::from(rgb[1]) - cg;
			let db = i32::from(rgb[2]) - cb;
			let dist = dr * dr + dg * dg + db * db;
			if dist < best_dist {
				best_dist = dist;
				#[expect(clippy::cast_possible_truncation, reason = "VQCLUT has 16 entries")]
				{
					best = i as u8;
				}
			}
		}
		best
	}

	fn quantizer_scale(&self, qsc: u8) -> i32 {
		if self.qst {
			i32::from(NON_LINEAR_QSCALE[usize::from(qsc & 31)])
		} else {
			i32::from(qsc & 31) * 2
		}
	}

	fn decode_one_block_dc(
		&mut self,
		block_idx: usize,
		intra: bool,
		coeffs: &mut [i16; 64],
	) -> Result<bool, ()> {
		if !intra {
			return Ok(true);
		}
		if self.available_bits() < 24 {
			return Ok(false);
		}
		let bits = self.peek_bits_aligned(32).unwrap_or(0);
		let is_chroma = block_idx >= 4;
		let Some((diff, len)) = decode_dc_diff(bits, is_chroma) else {
			self.ecd = true;
			return Err(());
		};
		self.advance_bits(usize::from(len));
		let comp = match block_idx {
			0..=3 => 0,
			4 => 1,
			_ => 2,
		};
		let pred = self.dc_pred[comp].wrapping_add(diff);
		self.dc_pred[comp] = pred;
		let mult = 8 >> self.idp;
		#[expect(clippy::cast_possible_truncation, reason = "clamped to [-2048, 2047]")]
		{
			coeffs[0] = (pred * mult).clamp(-2048, 2047) as i16;
		}
		Ok(true)
	}

	fn decode_one_block_ac(
		&mut self,
		intra: bool,
		qsc: u8,
		coeff_idx: &mut usize,
		coeffs: &mut [i16; 64],
	) -> Result<bool, ()> {
		let scan = if self.alt_scan {
			&ALTERNATE_SCAN
		} else {
			&ZIGZAG_SCAN
		};
		let iq = if intra {
			self.iq_intra
		} else {
			self.iq_non_intra
		};
		let qscale = self.quantizer_scale(qsc);
		let use_b15 = intra && self.ivf && !self.mp1;

		loop {
			if self.available_bits() < 32 {
				return Ok(false);
			}
			let bits = self.peek_bits_aligned(32).unwrap_or(0);
			let first_non_intra = !intra && *coeff_idx == 0;
			let Some(token) = decode_dct_ac(bits, use_b15, first_non_intra) else {
				self.ecd = true;
				return Err(());
			};
			match token {
				DctToken::Eob(len) => {
					self.advance_bits(usize::from(len));
					return Ok(true);
				}
				DctToken::Escape(len) => {
					let extra = if self.mp1 { 14 } else { 18 };
					if self.available_bits() < usize::from(len) + extra {
						return Ok(false);
					}
					self.advance_bits(usize::from(len));
					let run = self.read_bits(6).unwrap_or(0) as usize;
					let level = if self.mp1 {
						let raw = self.read_bits(8).unwrap_or(0);
						match raw {
							0 => self.read_bits(8).unwrap_or(0).cast_signed(),
							128 => self.read_bits(8).unwrap_or(0).cast_signed() - 256,
							v if v >= 128 => v.cast_signed() - 256,
							v => v.cast_signed(),
						}
					} else {
						let raw = self.read_bits(12).unwrap_or(0);
						if raw & 0x800 != 0 {
							raw.cast_signed() - 4096
						} else {
							raw.cast_signed()
						}
					};
					*coeff_idx += run;
					if *coeff_idx >= 64 {
						self.ecd = true;
						return Err(());
					}
					let pos = scan[*coeff_idx];
					coeffs[pos] = dequantize(level, intra, i32::from(iq[pos]), qscale);
					*coeff_idx += 1;
				}
				DctToken::Coeff {
					run,
					level,
					bits: len,
				} => {
					self.advance_bits(usize::from(len));
					*coeff_idx += usize::from(run);
					if *coeff_idx >= 64 {
						self.ecd = true;
						return Err(());
					}
					let pos = scan[*coeff_idx];
					coeffs[pos] = dequantize(i32::from(level), intra, i32::from(iq[pos]), qscale);
					*coeff_idx += 1;
				}
			}
		}
	}

	#[expect(
		clippy::too_many_lines,
		reason = "resumable BDEC macroblock state machine"
	)]
	fn step_bdec(&mut self, st: &mut BdecState) -> bool {
		loop {
			match st.phase {
				BdecPhase::SkipFb => {
					if !self.advance_bits(usize::from(st.fb)) {
						return false;
					}
					st.phase = if st.intra {
						st.cbp = 0x3F;
						BdecPhase::BlockDc
					} else {
						BdecPhase::ReadCbp
					};
				}
				BdecPhase::ReadCbp => {
					if self.available_bits() < 16 {
						return false;
					}
					let bits = self.peek_bits_aligned(32).unwrap_or(0);
					let Some((cbp, len)) = decode_cbp(bits) else {
						self.ecd = true;
						return true;
					};
					self.advance_bits(usize::from(len));
					st.cbp = cbp;
					self.cbp = cbp;
					st.phase = BdecPhase::BlockDc;
				}
				BdecPhase::BlockDc => {
					while st.block_idx < 6 && (st.cbp & (1 << (5 - st.block_idx))) == 0 {
						st.blocks[st.block_idx] = [0; 64];
						st.block_idx += 1;
					}
					if st.block_idx >= 6 {
						self.cbp = st.cbp;
						self.emit_bdec_blocks(&st.blocks, st.field_dct);
						st.phase = BdecPhase::DrainOut;
						continue;
					}
					st.coeffs = [0; 64];
					match self.decode_one_block_dc(st.block_idx, st.intra, &mut st.coeffs) {
						Ok(true) => {
							st.coeff_idx = usize::from(st.intra);
							st.phase = BdecPhase::BlockAc;
						}
						Ok(false) => return false,
						Err(()) => return true,
					}
				}
				BdecPhase::BlockAc => {
					match self.decode_one_block_ac(
						st.intra,
						st.qsc,
						&mut st.coeff_idx,
						&mut st.coeffs,
					) {
						Ok(true) => {
							mismatch_control(&mut st.coeffs, self.mp1);
							idct_8x8(&mut st.coeffs);
							if st.intra {
								for s in &mut st.coeffs {
									*s = (*s + 128).clamp(0, 255);
								}
							} else {
								for s in &mut st.coeffs {
									*s = (*s).clamp(-256, 255);
								}
							}
							st.blocks[st.block_idx] = st.coeffs;
							st.block_idx += 1;
							st.phase = BdecPhase::BlockDc;
						}
						Ok(false) => return false,
						Err(()) => return true,
					}
				}
				BdecPhase::DrainOut => {
					self.flush_out_fifo();
					if !self.pending_out.is_empty() {
						return false;
					}
					st.phase = BdecPhase::CheckEnd;
				}
				BdecPhase::CheckEnd => {
					if self.available_bits() < 8 {
						return false;
					}
					if self.peek_bits(8) == Some(0) {
						let rem = self.bp % 8;
						if rem != 0 {
							self.advance_bits(8 - rem);
						}
						st.phase = BdecPhase::ScanStartCode;
					} else {
						st.phase = BdecPhase::LoadTop;
					}
				}
				BdecPhase::ScanStartCode => {
					if self.available_bits() < 24 {
						return false;
					}
					let top24 = self.peek_bits(24).unwrap_or(0);
					if top24 != 0 {
						if top24 == 1 {
							self.scd = true;
						} else {
							self.ecd = true;
						}
						st.phase = BdecPhase::LoadTop;
					} else {
						self.advance_bits(8);
					}
				}
				BdecPhase::LoadTop => {
					if self.available_bits() < 32 {
						return false;
					}
					self.update_top();
					return true;
				}
			}
		}
	}

	/// Emits the 6 decoded 8×8 blocks as 48 quadwords of signed 16-bit samples in PS2 `BDEC`
	/// layout: 16×16 interleaved luma (32 QWs), then 8×8 Cb (8 QWs), then 8×8 Cr (8 QWs).
	fn emit_bdec_blocks(&mut self, blocks: &[[i16; 64]; 6], field_dct: bool) {
		for row in 0..16 {
			let (left_blk, right_blk, sub_row) = if field_dct {
				if row % 2 == 0 {
					(0, 1, row / 2)
				} else {
					(2, 3, row / 2)
				}
			} else if row < 8 {
				(0, 1, row)
			} else {
				(2, 3, row - 8)
			};
			let mut left_qw = [0u8; 16];
			let mut right_qw = [0u8; 16];
			for col in 0..8 {
				left_qw[col * 2..col * 2 + 2]
					.copy_from_slice(&blocks[left_blk][sub_row * 8 + col].to_le_bytes());
				right_qw[col * 2..col * 2 + 2]
					.copy_from_slice(&blocks[right_blk][sub_row * 8 + col].to_le_bytes());
			}
			self.push_out_qword(left_qw);
			self.push_out_qword(right_qw);
		}
		for blk in [&blocks[4], &blocks[5]] {
			for row in 0..8 {
				let mut qw = [0u8; 16];
				for col in 0..8 {
					qw[col * 2..col * 2 + 2].copy_from_slice(&blk[row * 8 + col].to_le_bytes());
				}
				self.push_out_qword(qw);
			}
		}
	}

	#[expect(clippy::too_many_lines, reason = "resumable intra-slice state machine")]
	fn step_idec(&mut self, st: &mut IdecState) -> bool {
		loop {
			match st.phase {
				IdecPhase::SkipFb => {
					if !self.advance_bits(usize::from(st.fb)) {
						return false;
					}
					st.phase = IdecPhase::MbHeader;
				}
				IdecPhase::MbHeader => {
					if !self.pending_out.is_empty() {
						return false;
					}
					if self.available_bits() < 32 {
						return false;
					}
					let bits = self.peek_bits_aligned(32).unwrap_or(0);
					let Some((mbai, mlen)) = decode_mbai(bits, self.mp1) else {
						self.ecd = true;
						return true;
					};
					self.advance_bits(usize::from(mlen));
					if mbai == 34 || mbai == 35 {
						continue;
					}
					if self.available_bits() < 16 {
						return false;
					}
					let tbits = self.peek_bits_aligned(32).unwrap_or(0);
					let Some((mtype, tlen)) = decode_mb_type(tbits, 1) else {
						self.ecd = true;
						return true;
					};
					self.advance_bits(usize::from(tlen));
					if mtype & MB_INTRA == 0 {
						self.ecd = true;
						return true;
					}
					st.field_dct = false;
					st.block_idx = 0;
					st.phase = if mtype & MB_QUANT != 0 {
						IdecPhase::MbQsc
					} else if st.dtd {
						IdecPhase::MbDctType
					} else {
						IdecPhase::BlockDc
					};
				}
				IdecPhase::MbQsc => {
					let Some(q) = self.read_bits(5) else {
						return false;
					};
					#[expect(clippy::cast_possible_truncation, reason = "5-bit qsc")]
					{
						st.qsc = q as u8;
					}
					st.phase = if st.dtd {
						IdecPhase::MbDctType
					} else {
						IdecPhase::BlockDc
					};
				}
				IdecPhase::MbDctType => {
					let Some(dt) = self.read_bits(1) else {
						return false;
					};
					st.field_dct = dt != 0;
					st.phase = IdecPhase::BlockDc;
				}
				IdecPhase::BlockDc => {
					if st.block_idx >= 6 {
						st.phase = IdecPhase::EmitMacroblock;
						continue;
					}
					st.coeffs = [0; 64];
					match self.decode_one_block_dc(st.block_idx, true, &mut st.coeffs) {
						Ok(true) => {
							st.coeff_idx = 1;
							st.phase = IdecPhase::BlockAc;
						}
						Ok(false) => return false,
						Err(()) => return true,
					}
				}
				IdecPhase::BlockAc => {
					match self.decode_one_block_ac(true, st.qsc, &mut st.coeff_idx, &mut st.coeffs)
					{
						Ok(true) => {
							mismatch_control(&mut st.coeffs, self.mp1);
							idct_8x8(&mut st.coeffs);
							for s in &mut st.coeffs {
								*s = if st.signed_y {
									(*s).clamp(-128, 127) + 128
								} else {
									(*s + 128).clamp(0, 255)
								};
							}
							st.blocks[st.block_idx] = st.coeffs;
							st.block_idx += 1;
							st.phase = IdecPhase::BlockDc;
						}
						Ok(false) => return false,
						Err(()) => return true,
					}
				}
				IdecPhase::EmitMacroblock => {
					let mut y_plane = [[0u8; 16]; 16];
					for (row, y_row) in y_plane.iter_mut().enumerate() {
						let (lb, rb, sr) = if st.field_dct {
							if row % 2 == 0 {
								(0, 1, row / 2)
							} else {
								(2, 3, row / 2)
							}
						} else if row < 8 {
							(0, 1, row)
						} else {
							(2, 3, row - 8)
						};
						for col in 0..8 {
							#[expect(clippy::cast_sign_loss)]
							{
								y_row[col] = st.blocks[lb][sr * 8 + col].clamp(0, 255) as u8;
								y_row[col + 8] = st.blocks[rb][sr * 8 + col].clamp(0, 255) as u8;
							}
						}
					}
					let mut blue_chroma = [[0u8; 16]; 4];
					let mut red_chroma = [[0u8; 16]; 4];
					for i in 0..64 {
						#[expect(clippy::cast_sign_loss)]
						{
							blue_chroma[i / 16][i % 16] = st.blocks[4][i].clamp(0, 255) as u8;
							red_chroma[i / 16][i % 16] = st.blocks[5][i].clamp(0, 255) as u8;
						}
					}
					self.emit_csc_macroblock(&y_plane, &blue_chroma, &red_chroma, st.rgb16);
					st.phase = IdecPhase::CheckNext;
				}
				IdecPhase::CheckNext => {
					if !self.pending_out.is_empty() {
						return false;
					}
					if self.available_bits() < 24 {
						return false;
					}
					// 23 zero bits mark the next start code (end of slice).
					let next23 = self.peek_bits(23).unwrap_or(1);
					if next23 == 0 {
						let rem = self.bp % 8;
						if rem != 0 {
							self.advance_bits(8 - rem);
						}
						self.scd = true;
						st.phase = IdecPhase::DrainOut;
					} else {
						st.phase = IdecPhase::MbHeader;
					}
				}
				IdecPhase::DrainOut => {
					self.flush_out_fifo();
					self.update_top();
					return self.pending_out.is_empty();
				}
			}
		}
	}
}

#[expect(clippy::cast_possible_truncation, reason = "clamped to [-2048, 2047]")]
fn dequantize(level: i32, intra: bool, iq: i32, qscale: i32) -> i16 {
	let raw = if intra {
		(level * iq * qscale * 2) / 32
	} else {
		let sign = level.signum();
		((2 * level + sign) * iq * qscale) / 32
	};
	raw.clamp(-2048, 2047) as i16
}

/// ISO/IEC 13818-2 §7.4.4 mismatch control (MPEG-2 forces odd sum on coeff 63).
fn mismatch_control(coeffs: &mut [i16; 64], mpeg1: bool) {
	if mpeg1 {
		return;
	}
	let sum: i32 = coeffs.iter().map(|&c| i32::from(c)).sum();
	if sum & 1 == 0 {
		coeffs[63] ^= 1;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fdec_and_bclr_track_bit_position_and_start_codes() {
		let mut ipu = IpuState::new();
		// Sequence header start code `00 00 01 B3` followed by `12 34 56 78`.
		let mut qw = [0u8; 16];
		qw[0..8].copy_from_slice(&[0x00, 0x00, 0x01, 0xB3, 0x12, 0x34, 0x56, 0x78]);
		assert!(ipu.push_in_qword(qw));
		assert_eq!(ipu.read_reg_u32(0x20), 1 << 16); // BP=0, IFC=0, FP=1

		// FDEC(0): peeks 0x0000_01B3 without advancing BP.
		ipu.write_reg_u32(0x00, 0x4000_0000);
		assert!(!ipu.is_busy());
		assert_eq!(ipu.read_reg_u32(0x00), 0x0000_01B3);
		assert_eq!(ipu.read_reg_u32(0x30), 0x0000_01B3);

		// FDEC(32): advances 32 bits and peeks 0x1234_5678.
		ipu.write_reg_u32(0x00, 0x4000_0020);
		assert_eq!(ipu.read_reg_u32(0x00), 0x1234_5678);
		assert_eq!(ipu.read_reg_u32(0x20) & 0x7F, 32);

		// BCLR(8): clears FIFO and sets BP=8; next quadword skips its first byte.
		ipu.write_reg_u32(0x00, 0x0000_0008);
		assert_eq!(ipu.read_reg_u32(0x20), 8);
		let mut qw2 = [0u8; 16];
		qw2[0..5].copy_from_slice(&[0xFF, 0xAA, 0xBB, 0xCC, 0xDD]);
		assert!(ipu.push_in_qword(qw2));
		ipu.write_reg_u32(0x00, 0x4000_0000);
		assert_eq!(ipu.read_reg_u32(0x00), 0xAABB_CCDD);
	}

	#[test]
	fn vdec_returns_value_and_bit_length_without_consuming_symbol() {
		let mut ipu = IpuState::new();
		// MBAI = 1 ('1'), then MB_TYPE I-picture with QUANT ('01'), then motion code 0 ('1').
		let mut qw = [0u8; 16];
		qw[0] = 0b1011_0000;
		assert!(ipu.push_in_qword(qw));
		ipu.write_reg_u32(0x10, 1 << 24); // PCT = 1 (I-picture)

		// VDEC table 0 (MBAI), fb=0 -> value=1, len=1 -> 0x0001_0001
		ipu.write_reg_u32(0x00, 0x3000_0000);
		assert_eq!(ipu.read_reg_u32(0x00), 0x0001_0001);
		assert_eq!(ipu.read_reg_u32(0x20) & 0x7F, 0);

		// VDEC table 1 (MB Type), fb=1 -> value=0x11 (QUANT|INTRA), len=2 -> 0x0002_0011
		ipu.write_reg_u32(0x00, 0x3400_0001);
		assert_eq!(ipu.read_reg_u32(0x00), 0x0002_0011);
		assert_eq!(ipu.read_reg_u32(0x20) & 0x7F, 1);

		// VDEC table 2 (Motion Code), fb=2 -> value=0, len=1 -> 0x0001_0000
		ipu.write_reg_u32(0x00, 0x3800_0002);
		assert_eq!(ipu.read_reg_u32(0x00), 0x0001_0000);
	}

	#[test]
	fn csc_converts_ycbcr_macroblock_to_rgba32() {
		let mut ipu = IpuState::new();
		ipu.write_reg_u32(0x00, 0x7000_0001); // CSC: 1 macroblock, RGBA32
		assert!(ipu.is_busy());
		// Feed 24 quadwords: pure white Y=235, Cb=128, Cr=128.
		let mut out = Vec::new();
		for i in 0..24 {
			let fill = if i < 16 { 235u8 } else { 128u8 };
			while !ipu.push_in_qword([fill; 16]) {
				ipu.step();
				while let Some(qw) = ipu.pop_out_qword() {
					out.push(qw);
				}
			}
			ipu.step();
			while let Some(qw) = ipu.pop_out_qword() {
				out.push(qw);
			}
		}
		while ipu.is_busy() || ipu.has_output() {
			ipu.step();
			while let Some(qw) = ipu.pop_out_qword() {
				out.push(qw);
			}
		}
		assert_eq!(out.len(), 64);
		assert_eq!(&out[0][0..4], &[255, 255, 255, 0x80]);
	}

	#[test]
	fn bdec_sets_scd_on_trailing_start_code_and_reports_bstop() {
		let mut ipu = IpuState::new();
		// Empty input FIFO reports BSTOP = 1 in IPU_TOP high word (0x34).
		assert_ne!(ipu.read_reg_u32(0x34) & (1 << 31), 0);

		// Build 6 intra blocks with DC diff=0 (luma '100', chroma '00') and immediate EOB ('10'):
		// 4 luma blocks = 4 * 5 bits (10010) = 20 bits; 2 chroma blocks = 2 * 4 bits (0010) = 8 bits;
		// total = 28 bits, followed by 4 zero padding bits -> byte-aligned 0x0000_0101 start code.
		let mut bits = 0u32;
		let mut push_bits = |val: u32, len: u32, used: &mut u32| {
			bits = (bits << len) | val;
			*used += len;
		};
		let mut used = 0u32;
		for _ in 0..4 {
			push_bits(0b10010, 5, &mut used);
		}
		for _ in 0..2 {
			push_bits(0b0010, 4, &mut used);
		}
		push_bits(0, 4, &mut used); // align to 32 bits (4 bytes)
		assert_eq!(used, 32);

		let mut qw = [0u8; 16];
		qw[0..4].copy_from_slice(&bits.to_be_bytes());
		qw[4..8].copy_from_slice(&0x0000_0101u32.to_be_bytes());
		assert!(ipu.push_in_qword(qw));
		assert_eq!(ipu.read_reg_u32(0x34) & (1 << 31), 0);

		// BDEC: MBI=1 (intra), DCR=1, DT=0, QSC=1, FB=0
		ipu.write_reg_u32(0x00, 0x2C01_0000);
		let mut out = Vec::new();
		while ipu.is_busy() || ipu.has_output() {
			while let Some(q) = ipu.pop_out_qword() {
				out.push(q);
			}
			ipu.step();
		}
		assert_eq!(out.len(), 48);
		let ctrl = ipu.read_reg_u32(0x10);
		assert_eq!(ctrl & (1 << 14), 0, "ECD must stay clear");
		assert_ne!(
			ctrl & (1 << 15),
			0,
			"SCD must be set on 0x000001 start code"
		);
		assert_eq!(ipu.read_reg_u32(0x30), 0x0000_0101);
		assert_eq!(ipu.read_reg_u32(0x00), 0x0000_0101);
	}
}
