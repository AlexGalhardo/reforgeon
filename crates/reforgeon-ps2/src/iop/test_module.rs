//! Builds small `IRX` files for tests, so no test needs a module of a real title.

pub(crate) struct ModuleBuilder {
	name: String,
	code: Vec<u32>,
	relocations: Vec<(u32, u8)>,
	entry: u32,
	bss: u32,
}

impl ModuleBuilder {
	pub(crate) fn new(name: &str) -> Self {
		Self {
			name: name.to_owned(),
			code: Vec::new(),
			relocations: Vec::new(),
			entry: 0,
			bss: 0,
		}
	}

	/// Offset of the next word.
	pub(crate) fn here(&self) -> u32 {
		u32::try_from(self.code.len() * 4).unwrap()
	}

	/// Appends words and returns the offset of the first.
	pub(crate) fn code(&mut self, words: &[u32]) -> u32 {
		let at = self.here();
		self.code.extend_from_slice(words);
		at
	}

	pub(crate) fn entry(&mut self, offset: u32) {
		self.entry = offset;
	}

	pub(crate) fn bss(&mut self, bytes: u32) {
		self.bss = bytes;
	}

	pub(crate) fn relocate(&mut self, offset: u32, kind: u8) {
		self.relocations.push((offset, kind));
	}

	fn table_name(&mut self, library: &str) {
		let mut name = [0u8; 8];
		name[..library.len()].copy_from_slice(library.as_bytes());
		let (low, high) = name.split_at(4);
		self.code(&[
			u32::from_le_bytes(low.try_into().unwrap()),
			u32::from_le_bytes(high.try_into().unwrap()),
		]);
	}

	/// Appends an import table and returns the offset of each stub.
	pub(crate) fn import(&mut self, library: &str, ordinals: &[u16]) -> Vec<u32> {
		self.code(&[0x41E0_0000, 0, 0x0101]);
		self.table_name(library);
		let stubs = ordinals
			.iter()
			.map(|&ordinal| self.code(&[0x03E0_0008, 0x2400_0000 | u32::from(ordinal)]))
			.collect();
		self.code(&[0, 0]);
		stubs
	}

	/// Appends an export table naming the code offsets in `entries` and returns its offset.
	pub(crate) fn export(&mut self, library: &str, entries: &[u32]) -> u32 {
		let at = self.code(&[0x41C0_0000, 0, 0x0101]);
		self.table_name(library);
		for &entry in entries {
			let slot = self.code(&[entry]);
			self.relocate(slot, 2);
		}
		self.code(&[0]);
		at
	}

	/// The module file: header, two program headers, `.iopmod`, the code and its relocations.
	pub(crate) fn build(&self) -> Vec<u8> {
		const PROGRAMS: u32 = 52;
		let record_at = PROGRAMS + 2 * 32;
		let mut record = vec![0u8; 26];
		record[4..8].copy_from_slice(&self.entry.to_le_bytes());
		record[24..26].copy_from_slice(&0x0101u16.to_le_bytes());
		record.extend_from_slice(self.name.as_bytes());
		record.push(0);
		record.resize(record.len().next_multiple_of(4), 0);
		let record_size = u32::try_from(record.len()).unwrap();
		let code_at = record_at + record_size;
		let code_size = self.here();
		let relocations_at = code_at + code_size;
		let relocations_size = u32::try_from(self.relocations.len() * 8).unwrap();
		let sections_at = relocations_at + relocations_size;

		let mut file = vec![0u8; PROGRAMS as usize];
		file[..7].copy_from_slice(b"\x7FELF\x01\x01\x01");
		file[16..18].copy_from_slice(&0xFF80u16.to_le_bytes());
		file[18..20].copy_from_slice(&8u16.to_le_bytes());
		file[24..28].copy_from_slice(&self.entry.to_le_bytes());
		file[28..32].copy_from_slice(&PROGRAMS.to_le_bytes());
		file[32..36].copy_from_slice(&sections_at.to_le_bytes());
		file[42..44].copy_from_slice(&32u16.to_le_bytes());
		file[44..46].copy_from_slice(&2u16.to_le_bytes());
		file[46..48].copy_from_slice(&40u16.to_le_bytes());
		file[48..50].copy_from_slice(&2u16.to_le_bytes());
		let mut words = |values: &[u32]| {
			file.extend(values.iter().flat_map(|w| w.to_le_bytes()));
		};
		words(&[0x7000_0080, record_at, 0, 0, record_size, 0, 0, 4]);
		let memory = code_size + self.bss;
		words(&[1, code_at, 0, 0, code_size, memory, 7, 16]);
		file.extend_from_slice(&record);
		file.extend(self.code.iter().flat_map(|w| w.to_le_bytes()));
		for &(offset, kind) in &self.relocations {
			file.extend_from_slice(&offset.to_le_bytes());
			file.extend_from_slice(&u32::from(kind).to_le_bytes());
		}
		// A null section and the relocation section.
		file.extend_from_slice(&[0; 40]);
		let relocation_section = [0, 9, 0, 0, relocations_at, relocations_size, 0, 0, 4, 8];
		file.extend(
			relocation_section
				.iter()
				.flat_map(|w: &u32| w.to_le_bytes()),
		);
		file
	}
}
