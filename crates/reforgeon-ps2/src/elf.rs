//! Clean-room 32-bit little-endian MIPS ELF (`EM_MIPS`) loader for PlayStation 2 executables.

use thiserror::Error;

use crate::ee::EE_RAM_SIZE;

const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
const ELFCLASS32: u8 = 1;
const ELFDATA2LSB: u8 = 1;
const EM_MIPS: u16 = 8;
const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;

/// Errors returned while parsing a PlayStation 2 ELF executable.
#[derive(Debug, Error)]
pub enum ElfError {
	#[error("ELF file is too small ({0} bytes)")]
	TooSmall(usize),
	#[error("invalid ELF magic header")]
	BadMagic,
	#[error("unsupported ELF class/endianness/machine (expected 32-bit LE MIPS)")]
	UnsupportedFormat,
	#[error("program header table is out of bounds")]
	ProgramHeaderOutOfBounds,
	#[error("segment data extends past end of ELF file")]
	SegmentOutOfBounds,
	#[error("segments hold more data than the console's main memory")]
	SegmentsTooLarge,
}

/// One loadable `PT_LOAD` segment from a PS2 ELF executable.
#[derive(Debug, Clone)]
pub struct ElfSegment {
	pub vaddr: u32,
	pub filesz: u32,
	pub memsz: u32,
	pub flags: u32,
	pub data: Vec<u8>,
}

impl ElfSegment {
	#[must_use]
	pub const fn is_executable(&self) -> bool {
		(self.flags & PF_X) != 0
	}
}

/// Parsed PlayStation 2 MIPS ELF image ready for static analysis and EE RAM loading.
#[derive(Debug, Clone)]
pub struct ElfImage {
	pub entry: u32,
	pub segments: Vec<ElfSegment>,
}

impl ElfImage {
	/// Parses raw ELF bytes into a validated 32-bit little-endian MIPS [`ElfImage`].
	///
	/// # Errors
	/// Returns [`ElfError`] if headers are malformed or truncated.
	pub fn parse(bytes: &[u8]) -> Result<Self, ElfError> {
		if bytes.len() < 52 {
			return Err(ElfError::TooSmall(bytes.len()));
		}
		if bytes[0..4] != ELF_MAGIC {
			return Err(ElfError::BadMagic);
		}
		let class = bytes[4];
		let endian = bytes[5];
		let machine = read_u16(bytes, 18);
		if class != ELFCLASS32 || endian != ELFDATA2LSB || machine != EM_MIPS {
			return Err(ElfError::UnsupportedFormat);
		}

		let entry = read_u32(bytes, 24);
		let phoff = read_u32(bytes, 28) as usize;
		let phentsize = usize::from(read_u16(bytes, 42));
		let phnum = usize::from(read_u16(bytes, 44));
		if phentsize < 32 {
			return Err(ElfError::ProgramHeaderOutOfBounds);
		}

		let mut segments = Vec::new();
		let mut loaded = 0usize;
		for i in 0..phnum {
			let off = phoff
				.checked_add(
					i.checked_mul(phentsize)
						.ok_or(ElfError::ProgramHeaderOutOfBounds)?,
				)
				.ok_or(ElfError::ProgramHeaderOutOfBounds)?;
			let end = off
				.checked_add(32)
				.ok_or(ElfError::ProgramHeaderOutOfBounds)?;
			if end > bytes.len() {
				return Err(ElfError::ProgramHeaderOutOfBounds);
			}
			let p_type = read_u32(bytes, off);
			if p_type != PT_LOAD {
				continue;
			}
			let p_offset = read_u32(bytes, off + 4) as usize;
			let p_vaddr = read_u32(bytes, off + 8);
			let p_filesz = read_u32(bytes, off + 16);
			let p_memsz = read_u32(bytes, off + 20);
			let p_flags = read_u32(bytes, off + 24);
			let data_end = p_offset
				.checked_add(p_filesz as usize)
				.ok_or(ElfError::SegmentOutOfBounds)?;
			if data_end > bytes.len() {
				return Err(ElfError::SegmentOutOfBounds);
			}
			// Headers may name the same bytes thousands of times, and each segment is a copy.
			loaded = loaded.saturating_add(p_filesz as usize);
			if loaded > EE_RAM_SIZE {
				return Err(ElfError::SegmentsTooLarge);
			}
			segments.push(ElfSegment {
				vaddr: p_vaddr,
				filesz: p_filesz,
				memsz: p_memsz,
				flags: p_flags,
				data: bytes[p_offset..data_end].to_vec(),
			});
		}

		Ok(Self { entry, segments })
	}

	/// Iterates over every aligned `(pc, word)` 32-bit instruction in executable segments.
	pub fn executable_words(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
		self.segments
			.iter()
			.filter(|s| s.is_executable())
			.flat_map(|seg| {
				seg.data
					.as_chunks::<4>()
					.0
					.iter()
					.enumerate()
					.map(|(idx, chunk)| {
						#[allow(
							clippy::cast_possible_truncation,
							reason = "PS2 ELF segments fit in 32-bit EE RAM"
						)]
						let offset = (idx as u32).wrapping_mul(4);
						let pc = seg.vaddr.wrapping_add(offset);
						let word = u32::from_le_bytes(*chunk);
						(pc, word)
					})
			})
	}

	/// Reads a 32-bit little-endian instruction word at `vaddr` if present in a loaded segment.
	#[must_use]
	pub fn read_word(&self, vaddr: u32) -> Option<u32> {
		for seg in &self.segments {
			if vaddr >= seg.vaddr && vaddr.saturating_sub(seg.vaddr).saturating_add(4) <= seg.filesz
			{
				let off = (vaddr - seg.vaddr) as usize;
				let slice = seg.data.get(off..off + 4)?;
				return Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]));
			}
		}
		None
	}
}

fn read_u16(b: &[u8], off: usize) -> u16 {
	u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
	u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_minimal_mips_elf_with_one_executable_segment() {
		let mut buf = vec![0u8; 52 + 32 + 8];
		buf[0..4].copy_from_slice(&ELF_MAGIC);
		buf[4] = ELFCLASS32;
		buf[5] = ELFDATA2LSB;
		buf[18..20].copy_from_slice(&EM_MIPS.to_le_bytes());
		buf[24..28].copy_from_slice(&0x0010_0000u32.to_le_bytes()); // entry
		buf[28..32].copy_from_slice(&52u32.to_le_bytes()); // phoff
		buf[42..44].copy_from_slice(&32u16.to_le_bytes()); // phentsize
		buf[44..46].copy_from_slice(&1u16.to_le_bytes()); // phnum
		// PT_LOAD
		buf[52..56].copy_from_slice(&PT_LOAD.to_le_bytes());
		buf[56..60].copy_from_slice(&84u32.to_le_bytes()); // offset
		buf[60..64].copy_from_slice(&0x0010_0000u32.to_le_bytes()); // vaddr
		buf[68..72].copy_from_slice(&8u32.to_le_bytes()); // filesz
		buf[72..76].copy_from_slice(&8u32.to_le_bytes()); // memsz
		buf[76..80].copy_from_slice(&PF_X.to_le_bytes()); // flags
		// two words: NOP, JR $ra
		buf[84..88].copy_from_slice(&0u32.to_le_bytes());
		buf[88..92].copy_from_slice(&0x03E0_0008u32.to_le_bytes());

		let elf = ElfImage::parse(&buf);
		assert!(elf.is_ok());
		if let Ok(img) = elf {
			assert_eq!(img.entry, 0x0010_0000);
			assert_eq!(img.read_word(0x0010_0004), Some(0x03E0_0008));
		}
	}

	#[test]
	fn headers_that_repeat_one_large_segment_are_refused() {
		const HEADERS: usize = 40;
		const SEGMENT: usize = 1024 * 1024;
		let table = 52 + HEADERS * 32;
		let mut buf = vec![0u8; table + SEGMENT];
		buf[0..4].copy_from_slice(&ELF_MAGIC);
		buf[4] = ELFCLASS32;
		buf[5] = ELFDATA2LSB;
		buf[18..20].copy_from_slice(&EM_MIPS.to_le_bytes());
		buf[28..32].copy_from_slice(&52u32.to_le_bytes()); // phoff
		buf[42..44].copy_from_slice(&32u16.to_le_bytes()); // phentsize
		buf[44..46].copy_from_slice(&40u16.to_le_bytes()); // phnum
		for header in buf[52..table].as_chunks_mut::<32>().0 {
			header[0..4].copy_from_slice(&PT_LOAD.to_le_bytes());
			header[4..8].copy_from_slice(&1332u32.to_le_bytes()); // offset
			header[16..20].copy_from_slice(&0x0010_0000u32.to_le_bytes()); // filesz
		}
		// 40 MiB of segments from a 1 MiB file: more than the console's memory.
		assert!(matches!(
			ElfImage::parse(&buf),
			Err(ElfError::SegmentsTooLarge)
		));
		buf[44..46].copy_from_slice(&32u16.to_le_bytes());
		assert!(ElfImage::parse(&buf).is_ok(), "32 MiB still fit");
	}
}
