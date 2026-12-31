//! The C library subset of the kernel (`sysclib`) and `stdio`.

use std::fmt::Write as _;

use super::bus::SCRATCHPAD_SIZE;
use super::cdvd::read_string;
use super::thread::KE_ERROR;
use super::{Call, Env, Iop, read_u32, write_u32};

/// Longest block or string one call handles: all of IOP memory.
const LIMIT: u32 = 0x0020_0000;
const SCRATCHPAD_PHYS: u32 = 0x1F80_0000;
/// Longest formatted text.
const MAX_TEXT: usize = 1024;
/// Where `look_ctype_table` finds the class of each character.
const CTYPE_UPPER: u32 = 0x01;
const CTYPE_LOWER: u32 = 0x02;
const CTYPE_DIGIT: u32 = 0x04;
const CTYPE_SPACE: u32 = 0x08;
const CTYPE_PUNCT: u32 = 0x10;
const CTYPE_CONTROL: u32 = 0x20;
const CTYPE_HEX: u32 = 0x40;

fn slice_at<'a>(
	ram: &'a [u8],
	scratchpad: &'a [u8; SCRATCHPAD_SIZE],
	address: u32,
	length: u32,
) -> &'a [u8] {
	let phys = address & 0x1FFF_FFFF;
	if let Some(off) = phys.checked_sub(SCRATCHPAD_PHYS)
		&& (off as usize) < SCRATCHPAD_SIZE
	{
		let start = off as usize;
		let end = start
			.saturating_add(length.min(LIMIT) as usize)
			.min(SCRATCHPAD_SIZE);
		return &scratchpad[start..end];
	}
	let at = (address as usize & 0x001F_FFFF).min(ram.len());
	let end = at.saturating_add(length.min(LIMIT) as usize).min(ram.len());
	&ram[at..end]
}

fn write_at(ram: &mut [u8], scratchpad: &mut [u8; SCRATCHPAD_SIZE], address: u32, bytes: &[u8]) {
	let phys = address & 0x1FFF_FFFF;
	if let Some(off) = phys.checked_sub(SCRATCHPAD_PHYS)
		&& (off as usize) < SCRATCHPAD_SIZE
	{
		let start = off as usize;
		let len = bytes.len().min(SCRATCHPAD_SIZE - start);
		scratchpad[start..start + len].copy_from_slice(&bytes[..len]);
		return;
	}
	let at = (address as usize & 0x001F_FFFF).min(ram.len());
	let len = bytes.len().min(ram.len() - at);
	ram[at..at + len].copy_from_slice(&bytes[..len]);
}

fn fill_at(
	ram: &mut [u8],
	scratchpad: &mut [u8; SCRATCHPAD_SIZE],
	address: u32,
	value: u8,
	length: u32,
) {
	let phys = address & 0x1FFF_FFFF;
	if let Some(off) = phys.checked_sub(SCRATCHPAD_PHYS)
		&& (off as usize) < SCRATCHPAD_SIZE
	{
		let start = off as usize;
		let end = start
			.saturating_add(length.min(LIMIT) as usize)
			.min(SCRATCHPAD_SIZE);
		scratchpad[start..end].fill(value);
		return;
	}
	let at = (address as usize & 0x001F_FFFF).min(ram.len());
	let end = at.saturating_add(length.min(LIMIT) as usize).min(ram.len());
	ram[at..end].fill(value);
}

fn string_at<'a>(ram: &'a [u8], scratchpad: &'a [u8; SCRATCHPAD_SIZE], address: u32) -> &'a [u8] {
	let all = slice_at(ram, scratchpad, address, LIMIT);
	let end = all.iter().position(|&b| b == 0).unwrap_or(all.len());
	&all[..end]
}

/// The bytes at `address`, at most `length`, cut at the end of RAM.
fn block(ram: &[u8], address: u32, length: u32) -> &[u8] {
	let at = (address as usize & 0x001F_FFFF).min(ram.len());
	let end = at.saturating_add(length.min(LIMIT) as usize).min(ram.len());
	&ram[at..end]
}

/// The string at `address` without its terminator.
fn string(ram: &[u8], address: u32) -> &[u8] {
	let all = block(ram, address, LIMIT);
	let end = all.iter().position(|&b| b == 0).unwrap_or(all.len());
	&all[..end]
}

fn character_class(c: u8) -> u32 {
	let mut class = 0;
	for (test, bit) in [
		(c.is_ascii_uppercase(), CTYPE_UPPER),
		(c.is_ascii_lowercase(), CTYPE_LOWER),
		(c.is_ascii_digit(), CTYPE_DIGIT),
		(c.is_ascii_whitespace(), CTYPE_SPACE),
		(c.is_ascii_punctuation(), CTYPE_PUNCT),
		(c.is_ascii_control(), CTYPE_CONTROL),
		(c.is_ascii_hexdigit(), CTYPE_HEX),
	] {
		if test {
			class |= bit;
		}
	}
	class
}

/// `strtol`: the value and the number of bytes consumed.
fn parse_integer(text: &[u8], base: u32) -> (u32, usize) {
	let mut at = text.iter().take_while(|b| b.is_ascii_whitespace()).count();
	let negative = text.get(at) == Some(&b'-');
	if matches!(text.get(at), Some(b'-' | b'+')) {
		at += 1;
	}
	let mut base = base;
	let prefixed = text.get(at) == Some(&b'0') && matches!(text.get(at + 1), Some(b'x' | b'X'));
	if prefixed && (base == 0 || base == 16) {
		at += 2;
		base = 16;
	} else if base == 0 {
		base = if text.get(at) == Some(&b'0') { 8 } else { 10 };
	}
	if !(2..=36).contains(&base) {
		return (0, 0);
	}
	let mut value = 0u32;
	while let Some(digit) = text.get(at).and_then(|&b| char::from(b).to_digit(base)) {
		value = value.wrapping_mul(base).wrapping_add(digit);
		at += 1;
	}
	(
		if negative {
			value.wrapping_neg()
		} else {
			value
		},
		at,
	)
}

impl Iop {
	/// Formats the `printf` string at `format`, taking values from argument `next` on.
	pub(super) fn format(&self, ram: &[u8], format: u32, next: u32) -> String {
		let mut next = next;
		Self::format_with(ram, format, &mut |ram| {
			let value = self.argument(ram, next);
			next += 1;
			value
		})
	}

	fn format_with(ram: &[u8], format: u32, next: &mut dyn FnMut(&[u8]) -> u32) -> String {
		let mut out = String::new();
		let mut text = string(ram, format).iter().copied().take(MAX_TEXT);
		while let Some(byte) = text.next() {
			if out.len() >= MAX_TEXT {
				break;
			}
			if byte != b'%' {
				out.push(char::from(byte));
				continue;
			}
			let (mut left, mut zero, mut width) = (false, false, 0usize);
			let Some(kind) = text.by_ref().find(|&c| match c {
				b'-' => {
					left = true;
					false
				}
				b'0' if width == 0 => {
					zero = true;
					false
				}
				b'0'..=b'9' => {
					width = (width * 10 + usize::from(c - b'0')).min(64);
					false
				}
				b'l' | b'h' | b'+' | b' ' | b'#' | b'.' => false,
				_ => true,
			}) else {
				break;
			};
			let field = match kind {
				b'd' | b'i' => next(ram).cast_signed().to_string(),
				b'u' => next(ram).to_string(),
				b'x' => format!("{:x}", next(ram)),
				b'X' => format!("{:X}", next(ram)),
				b'p' => format!("{:08x}", next(ram)),
				b'c' => char::from(next(ram).to_le_bytes()[0]).to_string(),
				b's' => {
					let address = next(ram);
					read_string(ram, address)
				}
				other => char::from(other).to_string(),
			};
			let padding = width.saturating_sub(field.len());
			if left {
				out.push_str(&field);
				out.extend(std::iter::repeat_n(' ', padding));
			} else {
				out.extend(std::iter::repeat_n(if zero { '0' } else { ' ' }, padding));
				let _ = out.write_str(&field);
			}
		}
		out
	}

	pub(super) fn stdio(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let first = self.argument(env.ram, 0);
		let value = match ordinal {
			4 => {
				let text = self.format(env.ram, first, 1);
				self.record_message(&text);
				0
			}
			// `putchar`
			6 => first,
			7 => {
				let text = read_string(env.ram, first);
				self.record_message(&text);
				0
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	/// `memcpy` and `memmove` (honouring IOP scratchpad `0x1F80_0000..0x1F80_0400`).
	fn copy(&mut self, ram: &mut [u8], destination: u32, source: u32, length: u32) {
		let bytes = slice_at(ram, &self.io.scratchpad, source, length).to_vec();
		write_at(ram, &mut self.io.scratchpad, destination, &bytes);
	}

	fn fill(&mut self, ram: &mut [u8], destination: u32, value: u8, length: u32) {
		fill_at(ram, &mut self.io.scratchpad, destination, value, length);
	}

	#[expect(clippy::too_many_lines, reason = "one arm per library function")]
	pub(super) fn sysclib(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2].map(|i| self.argument(env.ram, i));
		let ram = &mut *env.ram;
		let low = a[1].to_le_bytes()[0];
		let value = match ordinal {
			// `setjmp(environment)`: return address, stack, frame, `s0..s7` and `gp`.
			4 => {
				let registers = [31, 29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];
				for (offset, register) in (0..).step_by(4).zip(registers) {
					write_u32(ram, a[0].wrapping_add(offset), self.cpu.reg(register));
				}
				0
			}
			5 => {
				let registers = [31, 29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];
				for (offset, register) in (0..).step_by(4).zip(registers) {
					let value = read_u32(ram, a[0].wrapping_add(offset));
					self.cpu.set(register, value);
				}
				let target = self.cpu.reg(31);
				self.cpu.jump(target);
				self.cpu.set(2, a[1].max(1));
				return Call::Done;
			}
			6 => u32::from(low_byte(a[0]).to_ascii_uppercase()),
			7 => u32::from(low_byte(a[0]).to_ascii_lowercase()),
			8 => character_class(low_byte(a[0])),
			// `memchr`, `strchr`, `index`
			10 => slice_at(ram, &self.io.scratchpad, a[0], a[2])
				.iter()
				.position(|&b| b == low)
				.map_or(0, |i| a[0].wrapping_add(u32::try_from(i).unwrap_or(0))),
			// `memcmp`, `bcmp`
			11 | 15 => compare(
				slice_at(ram, &self.io.scratchpad, a[0], a[2]),
				slice_at(ram, &self.io.scratchpad, a[1], a[2]),
			),
			// `memcpy`, `memmove` and `wmemcopy`.
			12 | 13 | 40 => {
				self.copy(ram, a[0], a[1], a[2]);
				a[0]
			}
			14 => {
				self.fill(ram, a[0], low, a[2]);
				a[0]
			}
			// `bcopy(source, destination, length)`, `wmemcopy` takes `memcpy`'s order.
			16 => {
				self.copy(ram, a[1], a[0], a[2]);
				0
			}
			17 => {
				self.fill(ram, a[0], 0, a[1]);
				0
			}
			// `sprintf(buffer, format, ...)`
			19 => {
				let text = self.format(env.ram, a[1], 2);
				return Call::Return(store_string(
					env.ram,
					&mut self.io.scratchpad,
					a[0],
					text.as_bytes(),
				));
			}
			20 => {
				let mut joined = string_at(ram, &self.io.scratchpad, a[0]).to_vec();
				joined.extend_from_slice(string_at(ram, &self.io.scratchpad, a[1]));
				store_string(ram, &mut self.io.scratchpad, a[0], &joined);
				a[0]
			}
			21 | 25 => find(
				string_at(ram, &self.io.scratchpad, a[0]),
				a[0],
				|b| b == low,
				false,
			),
			22 => compare(
				string_at(ram, &self.io.scratchpad, a[0]),
				string_at(ram, &self.io.scratchpad, a[1]),
			),
			23 => {
				let source = string_at(ram, &self.io.scratchpad, a[1]).to_vec();
				store_string(ram, &mut self.io.scratchpad, a[0], &source);
				a[0]
			}
			// `strcspn` and `strspn`
			24 | 33 => {
				let set = string_at(ram, &self.io.scratchpad, a[1]);
				let wanted = ordinal == 33;
				let run = string_at(ram, &self.io.scratchpad, a[0])
					.iter()
					.take_while(|b| set.contains(b) == wanted)
					.count();
				u32::try_from(run).unwrap_or(0)
			}
			26 | 32 => find(
				string_at(ram, &self.io.scratchpad, a[0]),
				a[0],
				|b| b == low,
				true,
			),
			27 => u32::try_from(string_at(ram, &self.io.scratchpad, a[0]).len()).unwrap_or(0),
			28 => {
				let mut joined = string_at(ram, &self.io.scratchpad, a[0]).to_vec();
				let tail = string_at(ram, &self.io.scratchpad, a[1]);
				joined.extend_from_slice(&tail[..tail.len().min(a[2] as usize)]);
				store_string(ram, &mut self.io.scratchpad, a[0], &joined);
				a[0]
			}
			29 => {
				let sp = &self.io.scratchpad;
				let cut = |text: &[u8]| text[..text.len().min(a[2] as usize)].to_vec();
				compare(
					&cut(string_at(ram, sp, a[0])),
					&cut(string_at(ram, sp, a[1])),
				)
			}
			// `strncpy` pads with zeros to the full length.
			30 => {
				let source = string_at(ram, &self.io.scratchpad, a[1]);
				let length = a[2].min(LIMIT) as usize;
				let mut out = source[..source.len().min(length)].to_vec();
				out.resize(length, 0);
				write_at(ram, &mut self.io.scratchpad, a[0], &out);
				a[0]
			}
			31 => {
				let set = string_at(ram, &self.io.scratchpad, a[1]);
				find(
					string_at(ram, &self.io.scratchpad, a[0]),
					a[0],
					|b| set.contains(&b),
					false,
				)
			}
			34 => {
				let needle = string_at(ram, &self.io.scratchpad, a[1]);
				let haystack = string_at(ram, &self.io.scratchpad, a[0]);
				if needle.is_empty() {
					a[0]
				} else {
					haystack
						.windows(needle.len())
						.position(|w| w == needle)
						.map_or(0, |i| a[0].wrapping_add(u32::try_from(i).unwrap_or(0)))
				}
			}
			// `strtok(s, delim)`
			35 => {
				let start = if a[0] != 0 {
					a[0]
				} else if self.strtok_cursor != 0 {
					self.strtok_cursor
				} else {
					return Call::Return(0);
				};
				let delim = string_at(ram, &self.io.scratchpad, a[1]).to_vec();
				let tail = string_at(ram, &self.io.scratchpad, start).to_vec();
				let Some(first) = tail.iter().position(|b| !delim.contains(b)) else {
					self.strtok_cursor = 0;
					return Call::Return(0);
				};
				let token_addr = start.wrapping_add(u32::try_from(first).unwrap_or(0));
				if let Some(end_rel) = tail[first..].iter().position(|b| delim.contains(b)) {
					let nul_addr = token_addr.wrapping_add(u32::try_from(end_rel).unwrap_or(0));
					write_at(ram, &mut self.io.scratchpad, nul_addr, &[0]);
					self.strtok_cursor = nul_addr.wrapping_add(1);
				} else {
					self.strtok_cursor = 0;
				}
				token_addr
			}
			// `strtol` and `strtoul`
			36 | 38 => {
				let (value, used) = parse_integer(string_at(ram, &self.io.scratchpad, a[0]), a[2]);
				if a[1] != 0 {
					let end = a[0].wrapping_add(u32::try_from(used).unwrap_or(0));
					write_u32(ram, a[1], end);
				}
				value
			}
			// `wmemset(destination, word, length)`
			41 => {
				let pattern = a[1].to_le_bytes();
				let filled: Vec<u8> = pattern
					.iter()
					.copied()
					.cycle()
					.take(a[2].min(LIMIT) as usize)
					.collect();
				write_at(ram, &mut self.io.scratchpad, a[0], &filled);
				a[0]
			}
			// `vsprintf(buffer, format, arguments)`
			42 => {
				let mut at = a[2];
				let text = Self::format_with(env.ram, a[1], &mut |ram| {
					let value = read_u32(ram, at);
					at = at.wrapping_add(4);
					value
				});
				return Call::Return(store_string(
					env.ram,
					&mut self.io.scratchpad,
					a[0],
					text.as_bytes(),
				));
			}
			9 | 18 | 37 | 39 | 43 => return Call::Missing,
			_ => KE_ERROR,
		};
		Call::Return(value)
	}
}

const fn low_byte(value: u32) -> u8 {
	value.to_le_bytes()[0]
}

/// Writes `text` and its terminator; returns the length without it.
fn store_string(
	ram: &mut [u8],
	scratchpad: &mut [u8; SCRATCHPAD_SIZE],
	address: u32,
	text: &[u8],
) -> u32 {
	let length = u32::try_from(text.len()).unwrap_or(LIMIT);
	write_at(ram, scratchpad, address, text);
	write_at(ram, scratchpad, address.wrapping_add(length), &[0]);
	length
}

fn compare(a: &[u8], b: &[u8]) -> u32 {
	match a.cmp(b) {
		std::cmp::Ordering::Less => u32::MAX,
		std::cmp::Ordering::Equal => 0,
		std::cmp::Ordering::Greater => 1,
	}
}

/// Address of the first, or last, byte of `text` (at `base`) that `pick` accepts, else zero.
fn find(text: &[u8], base: u32, pick: impl Fn(u8) -> bool, last: bool) -> u32 {
	let found = if last {
		text.iter().rposition(|&b| pick(b))
	} else {
		text.iter().position(|&b| pick(b))
	};
	found.map_or(0, |i| base.wrapping_add(u32::try_from(i).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn integers_parse_with_signs_and_prefixes() {
		assert_eq!(parse_integer(b" -42x", 10), (42u32.wrapping_neg(), 4));
		assert_eq!(parse_integer(b"0x1F,", 0), (31, 4));
		assert_eq!(parse_integer(b"017", 0), (15, 3));
		assert_eq!(parse_integer(b"9", 1), (0, 0));
		assert_eq!(character_class(b'A') & CTYPE_UPPER, CTYPE_UPPER);
	}

	#[test]
	fn formatting_pads_and_reads_strings() {
		let mut ram = vec![0u8; 0x1000];
		ram[0x100..0x111].copy_from_slice(b"%s=%04d|%-3x|%c%%");
		ram[0x200..0x203].copy_from_slice(b"ab\0");
		let mut values = [0x200, 7, 10, 65].into_iter();
		let text = Iop::format_with(&ram, 0x100, &mut |_| values.next().unwrap_or(0));
		assert_eq!(text, "ab=0007|a  |A%");
	}
}
