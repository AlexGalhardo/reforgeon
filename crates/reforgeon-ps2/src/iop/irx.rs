//! IOP relocatable modules (`IRX`): the ELF container, its `.iopmod` record, MIPS
//! relocations and the library import and export tables inside the loaded image.
//!
//! Module files come from the user's disc, so every offset and size is checked and a hostile
//! file yields an [`IrxError`].

use thiserror::Error;

/// Largest module image accepted: the whole of IOP RAM.
const MAX_IMAGE: u32 = 2 * 1024 * 1024;
const MAX_SECTIONS: usize = 256;
const MAX_SEGMENTS: usize = 16;
/// Entries accepted in one import or export table.
const MAX_ENTRIES: usize = 512;

const ET_EXEC: u16 = 2;
const ET_SCE_IOPRELEXEC: u16 = 0xFF80;
const EM_MIPS: u16 = 8;
const PT_LOAD: u32 = 1;
const SHT_REL: u32 = 9;
/// Both the section and the program header type of the `.iopmod` record.
const SCE_IOPMOD: u32 = 0x7000_0080;

const R_MIPS_NONE: u8 = 0;
const R_MIPS_16: u8 = 1;
const R_MIPS_32: u8 = 2;
const R_MIPS_26: u8 = 4;
const R_MIPS_HI16: u8 = 5;
const R_MIPS_LO16: u8 = 6;

const IMPORT_MAGIC: u32 = 0x41E0_0000;
const EXPORT_MAGIC: u32 = 0x41C0_0000;
/// `jr ra`, the first word of an import stub.
const JR_RA: u32 = 0x03E0_0008;
/// `addiu zero, zero, n`, the delay slot that names the ordinal.
const LI_ZERO: u32 = 0x2400_0000;
/// Magic, link word, version, flags and the eight-byte library name.
const TABLE_HEADER: u32 = 20;

/// Why a module could not be read or relocated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IrxError {
	#[error("RF-IOP-001: the module ends before {0}")]
	Truncated(&'static str),
	#[error("RF-IOP-002: not a little-endian 32-bit MIPS ELF")]
	NotElf,
	#[error("RF-IOP-003: unsupported ELF type {0:#06X}")]
	NotModule(u16),
	#[error("RF-IOP-004: the module needs more than IOP memory")]
	TooLarge,
	#[error("RF-IOP-005: the module has no loadable segment")]
	NoSegment,
	#[error("RF-IOP-006: unsupported relocation type {0}")]
	Relocation(u8),
	#[error("RF-IOP-007: a relocation points outside the module")]
	RelocationRange,
}

/// A parsed module, ready to be placed at any address.
#[derive(Debug, Clone)]
pub struct IrxImage {
	/// Name from `.iopmod`, empty when the record carries none.
	pub name: String,
	pub version: u16,
	/// Entry point and global pointer, relative to the load base.
	pub entry: u32,
	pub gp: u32,
	/// Whether the image may be placed anywhere.
	pub relocatable: bool,
	/// Address the image was linked at.
	link_base: u32,
	/// Loadable bytes followed by zeroed `bss`.
	image: Vec<u8>,
	/// `(offset in the image, relocation type)` in file order.
	relocations: Vec<(u32, u8)>,
}

/// Functions one module asks a library for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportTable {
	pub library: String,
	pub version: u16,
	/// `(stub address, ordinal)`.
	pub stubs: Vec<(u32, u16)>,
}

/// Functions one module offers as a library; the index in `entries` is the ordinal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportTable {
	pub library: String,
	pub version: u16,
	pub entries: Vec<u32>,
}

#[derive(Debug, Clone, Copy)]
struct Section {
	kind: u32,
	offset: u32,
	size: u32,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
	let slice = bytes.get(at..at.checked_add(2)?)?;
	Some(u16::from_le_bytes(slice.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
	let slice = bytes.get(at..at.checked_add(4)?)?;
	Some(u32::from_le_bytes(slice.try_into().ok()?))
}

fn range(bytes: &[u8], offset: u32, size: u32) -> Option<&[u8]> {
	let start = usize::try_from(offset).ok()?;
	let end = start.checked_add(usize::try_from(size).ok()?)?;
	bytes.get(start..end)
}

/// Text up to the first NUL, with anything unprintable shown as a dot.
fn name_from(bytes: &[u8]) -> String {
	bytes
		.iter()
		.take_while(|&&b| b != 0)
		.take(32)
		.map(|&b| {
			if b.is_ascii_graphic() {
				char::from(b)
			} else {
				'.'
			}
		})
		.collect()
}

fn sections(file: &[u8]) -> Result<Vec<Section>, IrxError> {
	let table = u32_at(file, 32).ok_or(IrxError::Truncated("the header"))?;
	let stride = u16_at(file, 46).ok_or(IrxError::Truncated("the header"))?;
	let count = usize::from(u16_at(file, 48).ok_or(IrxError::Truncated("the header"))?);
	if table == 0 || stride < 40 {
		return Ok(Vec::new());
	}
	let mut out = Vec::new();
	for index in 0..count.min(MAX_SECTIONS) {
		let at = usize::try_from(table)
			.ok()
			.and_then(|t| t.checked_add(index * usize::from(stride)));
		let header = at.and_then(|at| file.get(at..at.checked_add(40)?));
		let header = header.ok_or(IrxError::Truncated("a section header"))?;
		out.push(Section {
			kind: u32_at(header, 4).unwrap_or(0),
			offset: u32_at(header, 16).unwrap_or(0),
			size: u32_at(header, 20).unwrap_or(0),
		});
	}
	Ok(out)
}

impl IrxImage {
	/// Reads a module file.
	///
	/// # Errors
	/// Any [`IrxError`] for a file that is truncated, oversized or not a module.
	pub fn parse(file: &[u8]) -> Result<Self, IrxError> {
		if file.get(..6) != Some(b"\x7FELF\x01\x01") || u16_at(file, 18) != Some(EM_MIPS) {
			return Err(IrxError::NotElf);
		}
		let kind = u16_at(file, 16).ok_or(IrxError::Truncated("the header"))?;
		if kind != ET_SCE_IOPRELEXEC && kind != ET_EXEC {
			return Err(IrxError::NotModule(kind));
		}
		let header = |at| u32_at(file, at).ok_or(IrxError::Truncated("the header"));
		let entry = header(24)?;
		let table = header(28)?;
		let stride = u16_at(file, 42).ok_or(IrxError::Truncated("the header"))?;
		let count = usize::from(u16_at(file, 44).ok_or(IrxError::Truncated("the header"))?);

		let mut loads = Vec::new();
		let mut record = None;
		for index in 0..count.min(MAX_SEGMENTS) {
			let at = usize::try_from(table)
				.ok()
				.and_then(|t| t.checked_add(index * usize::from(stride.max(32))));
			let program = at.and_then(|at| file.get(at..at.checked_add(32)?));
			let program = program.ok_or(IrxError::Truncated("a program header"))?;
			let field = |at| u32_at(program, at).unwrap_or(0);
			match field(0) {
				PT_LOAD => loads.push((field(4), field(8), field(16), field(20))),
				SCE_IOPMOD => record = Some((field(4), field(16))),
				_ => {}
			}
		}
		let sections = sections(file)?;
		if record.is_none() {
			record = sections
				.iter()
				.find(|s| s.kind == SCE_IOPMOD)
				.map(|s| (s.offset, s.size));
		}

		let link_base = loads.iter().map(|l| l.1).min().ok_or(IrxError::NoSegment)?;
		let mut length = 0u32;
		for &(_, vaddr, filesz, memsz) in &loads {
			let end = (vaddr - link_base)
				.checked_add(memsz.max(filesz))
				.filter(|&end| end <= MAX_IMAGE)
				.ok_or(IrxError::TooLarge)?;
			length = length.max(end);
		}
		let mut image = vec![0u8; length as usize];
		for &(offset, vaddr, filesz, _) in &loads {
			let source = range(file, offset, filesz).ok_or(IrxError::Truncated("a segment"))?;
			let at = (vaddr - link_base) as usize;
			image
				.get_mut(at..at + source.len())
				.ok_or(IrxError::TooLarge)?
				.copy_from_slice(source);
		}

		let mut relocations = Vec::new();
		for section in sections.iter().filter(|s| s.kind == SHT_REL) {
			let entries = range(file, section.offset, section.size)
				.ok_or(IrxError::Truncated("a relocation section"))?;
			for entry in entries.as_chunks::<8>().0 {
				let offset = u32_at(entry, 0).unwrap_or(0);
				let kind = entry[4];
				if kind == R_MIPS_NONE {
					continue;
				}
				// Sections outside the loaded image (debug information) are relocated too.
				let Some(offset) = offset
					.checked_sub(link_base)
					.filter(|&o| o < length && length - o >= 4)
				else {
					return Err(IrxError::RelocationRange);
				};
				relocations.push((offset, kind));
			}
		}

		let mut module = Self {
			name: String::new(),
			version: 0,
			entry: entry.wrapping_sub(link_base),
			gp: 0,
			relocatable: kind == ET_SCE_IOPRELEXEC,
			link_base,
			image,
			relocations,
		};
		// `{moduleinfo, entry, gp, text size, data size, bss size, u16 version, name}`
		if let Some((offset, size)) = record
			&& let Some(record) = range(file, offset, size)
		{
			module.gp = u32_at(record, 8).unwrap_or(0).wrapping_sub(link_base);
			module.version = u16_at(record, 24).unwrap_or(0);
			module.name = name_from(record.get(26..).unwrap_or_default());
		}
		Ok(module)
	}

	/// Bytes the module occupies once loaded.
	#[must_use]
	pub fn size(&self) -> u32 {
		u32::try_from(self.image.len()).unwrap_or(MAX_IMAGE)
	}

	/// Address the module must be loaded at, when it cannot move.
	#[must_use]
	pub const fn fixed_base(&self) -> Option<u32> {
		if self.relocatable {
			None
		} else {
			Some(self.link_base)
		}
	}

	/// The bytes to place at address `base`.
	///
	/// # Errors
	/// [`IrxError::Relocation`] for a relocation type the IOP loader does not know.
	pub fn relocate(&self, base: u32) -> Result<Vec<u8>, IrxError> {
		let mut out = self.image.clone();
		if !self.relocatable {
			return Ok(out);
		}
		let delta = base.wrapping_sub(self.link_base);
		// Position of the next `LO16`, moved forward only, so that pairing stays linear.
		let mut next_low = 0;
		for (index, &(offset, kind)) in self.relocations.iter().enumerate() {
			let at = offset as usize;
			let word = u32_at(&out, at).ok_or(IrxError::RelocationRange)?;
			let low = word & 0xFFFF;
			let patched = match kind {
				R_MIPS_32 => word.wrapping_add(delta),
				R_MIPS_26 => (word & 0xFC00_0000) | ((word.wrapping_add(delta >> 2)) & 0x03FF_FFFF),
				R_MIPS_16 | R_MIPS_LO16 => {
					(word & 0xFFFF_0000) | (low.wrapping_add(delta) & 0xFFFF)
				}
				R_MIPS_HI16 => {
					// The addend is split with the `LO16` that follows.
					if next_low <= index {
						next_low = self
							.relocations
							.iter()
							.enumerate()
							.skip(index + 1)
							.find(|(_, r)| r.1 == R_MIPS_LO16)
							.map_or(self.relocations.len(), |(i, _)| i);
					}
					let partner = self
						.relocations
						.get(next_low)
						.and_then(|r| u32_at(&out, r.0 as usize))
						.ok_or(IrxError::RelocationRange)?;
					let addend = (low << 16).wrapping_add(sign_extend(partner));
					let value = addend.wrapping_add(delta);
					(word & 0xFFFF_0000) | (value.wrapping_add(0x8000) >> 16)
				}
				other => return Err(IrxError::Relocation(other)),
			};
			out.get_mut(at..at + 4)
				.ok_or(IrxError::RelocationRange)?
				.copy_from_slice(&patched.to_le_bytes());
		}
		Ok(out)
	}

	/// Libraries the module asks for, without placing it in memory.
	#[must_use]
	pub fn imports(&self) -> Vec<ImportTable> {
		import_tables(&self.image, 0)
	}
}

const fn sign_extend(word: u32) -> u32 {
	let low = word & 0xFFFF;
	if low >= 0x8000 {
		low | 0xFFFF_0000
	} else {
		low
	}
}

/// Every import table inside `image`, which starts at address `base`.
#[must_use]
pub fn import_tables(image: &[u8], base: u32) -> Vec<ImportTable> {
	let mut tables = Vec::new();
	let mut at = 0usize;
	while let Some(word) = u32_at(image, at) {
		if word != IMPORT_MAGIC {
			at += 4;
			continue;
		}
		let Some(header) = image.get(at..at + TABLE_HEADER as usize) else {
			break;
		};
		let mut stubs = Vec::new();
		let mut stub = at + TABLE_HEADER as usize;
		while stubs.len() < MAX_ENTRIES
			&& u32_at(image, stub) == Some(JR_RA)
			&& let Some(slot) = u32_at(image, stub + 4)
			&& slot & 0xFFFF_0000 == LI_ZERO
		{
			let address = base.wrapping_add(u32::try_from(stub).unwrap_or(0));
			#[expect(
				clippy::cast_possible_truncation,
				reason = "the low half is the ordinal"
			)]
			stubs.push((address, slot as u16));
			stub += 8;
		}
		if !stubs.is_empty() {
			tables.push(ImportTable {
				library: name_from(header.get(12..20).unwrap_or_default()),
				version: u16_at(header, 8).unwrap_or(0),
				stubs,
			});
		}
		at = stub;
	}
	tables
}

/// The export table a module registers at offset `at` of `memory`.
#[must_use]
pub fn export_table(memory: &[u8], at: u32) -> Option<ExportTable> {
	let at = usize::try_from(at).ok()?;
	if u32_at(memory, at)? != EXPORT_MAGIC {
		return None;
	}
	let header = memory.get(at..at.checked_add(TABLE_HEADER as usize)?)?;
	let entries = (0..MAX_ENTRIES)
		.map_while(|i| u32_at(memory, at + TABLE_HEADER as usize + i * 4).filter(|&w| w != 0))
		.collect();
	Some(ExportTable {
		library: name_from(header.get(12..20)?),
		version: u16_at(header, 8)?,
		entries,
	})
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;
	use crate::iop::test_module::ModuleBuilder;

	#[test]
	fn a_module_keeps_its_name_entry_and_bss() {
		let mut module = ModuleBuilder::new("sample");
		module.code(&[JR_RA, 0]);
		module.entry(4);
		module.bss(0x40);
		let image = IrxImage::parse(&module.build()).unwrap();
		assert_eq!(image.name, "sample");
		assert_eq!(image.entry, 4);
		assert_eq!(image.size(), 8 + 0x40);
		assert!(image.relocatable);
	}

	#[test]
	fn relocations_move_words_jumps_and_split_addresses() {
		let mut module = ModuleBuilder::new("reloc");
		// A pointer, a jump to offset 0x20, and `lui`/`lw` of offset 0x1_8004.
		module.code(&[0x10, 0x0C00_0008, 0x3C04_0002, 0x8C84_8004, 0x2405_0008]);
		module.relocate(0, R_MIPS_32);
		module.relocate(4, R_MIPS_26);
		module.relocate(8, R_MIPS_HI16);
		module.relocate(12, R_MIPS_LO16);
		module.relocate(16, R_MIPS_16);
		let image = IrxImage::parse(&module.build()).unwrap();
		let placed = image.relocate(0x0012_7FF0).unwrap();
		let word = |i: usize| u32_at(&placed, i * 4).unwrap();
		assert_eq!(word(0), 0x0012_8000);
		assert_eq!(word(1), 0x0C00_0000 | (0x0012_8010 >> 2));
		let high = word(2) & 0xFFFF;
		let address = (high << 16).wrapping_add(sign_extend(word(3)));
		assert_eq!(address, 0x0012_7FF0 + 0x1_8004);
		assert_eq!(word(4) & 0xFFFF, 0x7FF8);
	}

	#[test]
	fn import_and_export_tables_are_read_from_the_image() {
		let mut module = ModuleBuilder::new("tables");
		let stubs = module.import("thbase", &[4, 20]);
		let exports = module.export("mylib", &[0, 4]);
		let image = IrxImage::parse(&module.build()).unwrap();
		let imports = image.imports();
		assert_eq!(imports.len(), 1);
		assert_eq!(imports[0].library, "thbase");
		assert_eq!(imports[0].stubs, [(stubs[0], 4), (stubs[1], 20)]);
		let placed = image.relocate(0x1000).unwrap();
		let table = export_table(&placed, exports).unwrap();
		assert_eq!(table.library, "mylib");
		assert_eq!(table.entries, [0x1000, 0x1004]);
	}

	#[test]
	fn hostile_files_return_errors() {
		assert_eq!(IrxImage::parse(&[]).unwrap_err(), IrxError::NotElf);
		let mut module = ModuleBuilder::new("hostile");
		module.code(&[1, 2, 3, 4]);
		module.relocate(0, R_MIPS_32);
		let good = module.build();
		for length in 0..good.len() {
			// Any prefix either parses or is refused; it never panics.
			let _ = IrxImage::parse(&good[..length]);
		}
		for at in 0..good.len() {
			let mut bad = good.clone();
			bad[at] = 0xFF;
			if let Ok(image) = IrxImage::parse(&bad) {
				let _ = image.relocate(0xFFFF_FFF0);
				let _ = image.imports();
			}
		}
		let mut unknown = ModuleBuilder::new("unknown");
		unknown.code(&[0]);
		unknown.relocate(0, 77);
		let image = IrxImage::parse(&unknown.build()).unwrap();
		assert_eq!(image.relocate(0x100), Err(IrxError::Relocation(77)));
		let mut outside = ModuleBuilder::new("outside");
		outside.code(&[0]);
		outside.relocate(0x4000, R_MIPS_32);
		assert_eq!(
			IrxImage::parse(&outside.build()).unwrap_err(),
			IrxError::RelocationRange
		);
	}

	#[test]
	fn an_export_table_without_its_magic_is_refused() {
		assert_eq!(export_table(&[0u8; 64], 0), None);
		assert_eq!(export_table(&[0u8; 8], u32::MAX), None);
	}
}
