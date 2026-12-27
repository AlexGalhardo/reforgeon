//! Parallel multiply, divide, shuffle and `HI`/`LO` transfer instructions of the EE's 128-bit
//! multimedia set, as described by the EE Core Instruction Set Manual.
//!
//! `HI` and `LO` are 128 bits wide: `hi`/`lo` hold the low doubleword, `hi1`/`lo1` the high one.

use crate::ee::EeState;

impl EeState {
	/// Executes the `MMI` encodings not covered by the arithmetic groups in `ee.rs`.
	/// Returns `false` for an encoding that does not exist.
	#[allow(
		clippy::many_single_char_names,
		clippy::too_many_lines,
		clippy::cast_possible_truncation,
		clippy::cast_possible_wrap,
		clippy::cast_sign_loss
	)]
	pub(crate) fn execute_mmi_wide(&mut self, funct: u8, sub: u8, rd: u8, rs: u8, rt: u8) -> bool {
		let a = self.gpr[usize::from(rs & 31)];
		let b = self.gpr[usize::from(rt & 31)];
		let (aw, bw) = (words(a), words(b));
		let (ah, bh) = (halves(a), halves(b));
		match (funct, sub) {
			// PMFHL.LW / UW / SLW / LH / SH
			(0x30, 0 | 1) => {
				let (lo, hi) = (words(self.lo_q()), words(self.hi_q()));
				let n = usize::from(sub);
				self.set_gpr_u128(rd, from_words([lo[n], hi[n], lo[n + 2], hi[n + 2]]));
			}
			(0x30, 2) => {
				let (lo, hi) = (words(self.lo_q()), words(self.hi_q()));
				let saturate = |h: u32, l: u32| {
					let wide = ((u64::from(h) << 32) | u64::from(l)) as i64;
					i64::from(wide.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32) as u64
				};
				let low = saturate(hi[0], lo[0]);
				let high = saturate(hi[2], lo[2]);
				self.set_gpr_u128(rd, u128::from(low) | (u128::from(high) << 64));
			}
			(0x30, 3) => {
				let (lo, hi) = (halves(self.lo_q()), halves(self.hi_q()));
				self.set_gpr_u128(
					rd,
					from_halves([lo[0], lo[2], hi[0], hi[2], lo[4], lo[6], hi[4], hi[6]]),
				);
			}
			(0x30, 4) => {
				let (lo, hi) = (words(self.lo_q()), words(self.hi_q()));
				let sat = |w: u32| (w as i32).clamp(i16::MIN.into(), i16::MAX.into()) as u16;
				self.set_gpr_u128(
					rd,
					from_halves([lo[0], lo[1], hi[0], hi[1], lo[2], lo[3], hi[2], hi[3]].map(sat)),
				);
			}
			// PMTHL.LW
			(0x31, 0) => {
				let (mut lo, mut hi) = (words(self.lo_q()), words(self.hi_q()));
				lo[0] = aw[0];
				hi[0] = aw[1];
				lo[2] = aw[2];
				hi[2] = aw[3];
				self.set_lo_hi(from_words(lo), from_words(hi));
			}
			// PADSBH: subtract the low four halfwords, add the high four
			(0x28, 0x04) => {
				let mut out = [0u16; 8];
				for (i, slot) in out.iter_mut().enumerate() {
					*slot = if i < 4 {
						ah[i].wrapping_sub(bh[i])
					} else {
						ah[i].wrapping_add(bh[i])
					};
				}
				self.set_gpr_u128(rd, from_halves(out));
			}
			// PMADDW / PMSUBW / PMULTW (signed), PMADDUW / PMULTUW (unsigned)
			(0x09, 0x00 | 0x04 | 0x0C) | (0x29, 0x00 | 0x0C) => {
				let unsigned = funct == 0x29;
				let (lo, hi) = (words(self.lo_q()), words(self.hi_q()));
				let mut result = [0u64; 2];
				for (i, slot) in result.iter_mut().enumerate() {
					let w = i * 2;
					let product = if unsigned {
						u64::from(aw[w]) * u64::from(bw[w])
					} else {
						(i64::from(aw[w] as i32) * i64::from(bw[w] as i32)) as u64
					};
					let accumulator = (u64::from(hi[w]) << 32) | u64::from(lo[w]);
					*slot = match sub {
						0x00 => accumulator.wrapping_add(product),
						0x04 => accumulator.wrapping_sub(product),
						_ => product,
					};
				}
				self.set_lo_hi(
					from_doubles(result.map(|v| i64::from(v as i32) as u64)),
					from_doubles(result.map(|v| i64::from((v >> 32) as i32) as u64)),
				);
				self.set_gpr_u128(rd, from_doubles(result));
			}
			// PDIVW / PDIVUW
			(0x09 | 0x29, 0x0D) => {
				let mut lo = [0u64; 2];
				let mut hi = [0u64; 2];
				for i in 0..2 {
					let (n, d) = (aw[i * 2], bw[i * 2]);
					let (q, r) = if funct == 0x29 {
						unsigned_divide(n, d)
					} else {
						signed_divide(n as i32, d as i32)
					};
					lo[i] = i64::from(q as i32) as u64;
					hi[i] = i64::from(r as i32) as u64;
				}
				self.set_lo_hi(from_doubles(lo), from_doubles(hi));
			}
			// PDIVBW: four words divided by one halfword
			(0x09, 0x1D) => {
				let divisor = i32::from(bh[0] as i16);
				let results = aw.map(|n| signed_divide(n as i32, divisor));
				self.set_lo_hi(
					from_words(results.map(|(q, _)| q)),
					from_words(results.map(|(_, r)| i32::from(r as i16) as u32)),
				);
			}
			// PMADDH / PMSUBH / PMULTH
			(0x09, 0x10 | 0x14 | 0x1C) => {
				let (lo, hi) = (words(self.lo_q()), words(self.hi_q()));
				let previous = [lo[0], lo[1], hi[0], hi[1], lo[2], lo[3], hi[2], hi[3]];
				let mut p = [0u32; 8];
				for (i, slot) in p.iter_mut().enumerate() {
					let product = i32::from(ah[i] as i16) * i32::from(bh[i] as i16);
					*slot = match sub {
						0x10 => previous[i].wrapping_add(product as u32),
						0x14 => previous[i].wrapping_sub(product as u32),
						_ => product as u32,
					};
				}
				self.set_lo_hi(
					from_words([p[0], p[1], p[4], p[5]]),
					from_words([p[2], p[3], p[6], p[7]]),
				);
				self.set_gpr_u128(rd, from_words([p[0], p[2], p[4], p[6]]));
			}
			// PHMADH / PHMSBH
			(0x09, 0x11 | 0x15) => {
				let mut p = [0i32; 8];
				for (i, slot) in p.iter_mut().enumerate() {
					*slot = i32::from(ah[i] as i16) * i32::from(bh[i] as i16);
				}
				let pair = |i: usize| {
					if sub == 0x11 {
						(p[i + 1].wrapping_add(p[i]) as u32, p[i + 1] as u32)
					} else {
						(p[i + 1].wrapping_sub(p[i]) as u32, !p[i + 1] as u32)
					}
				};
				let [q0, q1, q2, q3] = [pair(0), pair(2), pair(4), pair(6)];
				self.set_lo_hi(
					from_words([q0.0, q0.1, q2.0, q2.1]),
					from_words([q1.0, q1.1, q3.0, q3.1]),
				);
				self.set_gpr_u128(rd, from_words([q0.0, q1.0, q2.0, q3.0]));
			}
			// PSLLVW / PSRLVW / PSRAVW: variable shifts of words 0 and 2
			(0x09, 0x02 | 0x03) | (0x29, 0x03) => {
				let shift = |i: usize| {
					let amount = aw[i] & 31;
					let value = match (funct, sub) {
						(0x09, 0x02) => bw[i] << amount,
						(0x09, _) => bw[i] >> amount,
						_ => ((bw[i] as i32) >> amount) as u32,
					};
					i64::from(value as i32) as u64
				};
				self.set_gpr_u128(rd, from_doubles([shift(0), shift(2)]));
			}
			// PEXEH / PREVH / PEXCH
			(0x09, 0x1A) => self.shuffle_halves(rd, bh, [2, 1, 0, 3]),
			(0x09, 0x1B) => self.shuffle_halves(rd, bh, [3, 2, 1, 0]),
			(0x29, 0x1A) => self.shuffle_halves(rd, bh, [0, 2, 1, 3]),
			// PEXEW / PROT3W / PEXCW
			(0x09, 0x1E) => self.set_gpr_u128(rd, from_words([bw[2], bw[1], bw[0], bw[3]])),
			(0x09, 0x1F) => self.set_gpr_u128(rd, from_words([bw[1], bw[2], bw[0], bw[3]])),
			(0x29, 0x1E) => self.set_gpr_u128(rd, from_words([bw[0], bw[2], bw[1], bw[3]])),
			_ => return false,
		}
		true
	}

	/// Applies the same halfword permutation to both doublewords.
	fn shuffle_halves(&mut self, rd: u8, source: [u16; 8], order: [usize; 4]) {
		let mut out = [0u16; 8];
		for (i, slot) in out.iter_mut().enumerate() {
			*slot = source[(i & 4) + order[i & 3]];
		}
		self.set_gpr_u128(rd, from_halves(out));
	}

	fn lo_q(&self) -> u128 {
		u128::from(self.lo) | (u128::from(self.lo1) << 64)
	}

	fn hi_q(&self) -> u128 {
		u128::from(self.hi) | (u128::from(self.hi1) << 64)
	}

	#[allow(clippy::cast_possible_truncation, reason = "doubleword halves")]
	fn set_lo_hi(&mut self, lo: u128, hi: u128) {
		self.lo = lo as u64;
		self.lo1 = (lo >> 64) as u64;
		self.hi = hi as u64;
		self.hi1 = (hi >> 64) as u64;
	}
}

/// Unsigned division; dividing by zero gives all ones and leaves the dividend.
pub(crate) fn unsigned_divide(n: u32, d: u32) -> (u32, u32) {
	(
		n.checked_div(d).unwrap_or(u32::MAX),
		n.checked_rem(d).unwrap_or(n),
	)
}

/// Signed division with the EE's defined results for division by zero and overflow.
pub(crate) fn signed_divide(n: i32, d: i32) -> (u32, u32) {
	if d == 0 {
		let q = if n < 0 { 1 } else { -1i32 };
		return (q.cast_unsigned(), n.cast_unsigned());
	}
	(
		n.wrapping_div(d).cast_unsigned(),
		n.wrapping_rem(d).cast_unsigned(),
	)
}

#[allow(clippy::cast_possible_truncation, reason = "lane extraction")]
fn words(v: u128) -> [u32; 4] {
	std::array::from_fn(|i| (v >> (i * 32)) as u32)
}

#[allow(clippy::cast_possible_truncation, reason = "lane extraction")]
fn halves(v: u128) -> [u16; 8] {
	std::array::from_fn(|i| (v >> (i * 16)) as u16)
}

fn from_words(w: [u32; 4]) -> u128 {
	w.iter()
		.rev()
		.fold(0, |acc, lane| (acc << 32) | u128::from(*lane))
}

fn from_halves(h: [u16; 8]) -> u128 {
	h.iter()
		.rev()
		.fold(0, |acc, lane| (acc << 16) | u128::from(*lane))
}

fn from_doubles(d: [u64; 2]) -> u128 {
	u128::from(d[0]) | (u128::from(d[1]) << 64)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn prot3w_rotates_three_words_and_pmultw_fills_hi_lo() {
		let mut ee = EeState::new();
		ee.set_gpr_u128(4, from_words([10, 11, 12, 13]));
		assert!(ee.execute_mmi_wide(0x09, 0x1F, 5, 0, 4));
		assert_eq!(words(ee.gpr[5]), [11, 12, 10, 13]);

		ee.set_gpr_u128(6, from_words([0x0001_0000, 0, 3, 0]));
		ee.set_gpr_u128(7, from_words([0x0001_0000, 0, 5, 0]));
		assert!(ee.execute_mmi_wide(0x09, 0x0C, 8, 6, 7));
		assert_eq!(words(ee.gpr[8]), [0, 1, 15, 0]);
		assert_eq!((ee.lo, ee.hi, ee.lo1, ee.hi1), (0, 1, 15, 0));
	}

	#[test]
	fn pmulth_distributes_products_and_pmfhl_reads_them_back() {
		let mut ee = EeState::new();
		ee.set_gpr_u128(4, from_halves([1, 2, 3, 4, 5, 6, 7, 8]));
		ee.set_gpr_u128(5, from_halves([10; 8]));
		assert!(ee.execute_mmi_wide(0x09, 0x1C, 6, 4, 5));
		assert_eq!(words(ee.gpr[6]), [10, 30, 50, 70]);
		assert!(ee.execute_mmi_wide(0x30, 1, 7, 0, 0));
		assert_eq!(words(ee.gpr[7]), [20, 40, 60, 80]);
	}
}
