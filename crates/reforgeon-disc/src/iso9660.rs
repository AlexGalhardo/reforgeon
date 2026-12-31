//! ISO 9660 structures: volume descriptors and (later) directory records.

use crate::error::{DiscError, NotPs2Reason};
use crate::limits::DiscLimits;
use crate::source::{SECTOR, SectorSource};

const FIRST_DESCRIPTOR: u64 = 16;

/// A directory extent as stored in a directory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Extent {
	pub(crate) lba: u32,
	pub(crate) len: u32,
}

/// The fields of the primary volume descriptor this crate uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pvd {
	pub(crate) volume_id: String,
	pub(crate) volume_sectors: u32,
	pub(crate) root: Extent,
}

fn bytes<const N: usize>(sector: &[u8; SECTOR], at: usize) -> Option<[u8; N]> {
	sector.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn both_u32(sector: &[u8], at: usize) -> Result<u32, DiscError> {
	let le = sector
		.get(at..at + 4)
		.and_then(|b| <[u8; 4]>::try_from(b).ok());
	let be = sector
		.get(at + 4..at + 8)
		.and_then(|b| <[u8; 4]>::try_from(b).ok());
	match (le, be) {
		(Some(l), Some(b)) if u32::from_le_bytes(l) == u32::from_be_bytes(b) => {
			Ok(u32::from_le_bytes(l))
		}
		_ => Err(DiscError::MalformedIso(
			"both-endian fields of a descriptor disagree",
		)),
	}
}

fn both_u16(sector: &[u8; SECTOR], at: usize) -> Result<u16, DiscError> {
	match (bytes::<2>(sector, at), bytes::<2>(sector, at + 2)) {
		(Some(l), Some(b)) if u16::from_le_bytes(l) == u16::from_be_bytes(b) => {
			Ok(u16::from_le_bytes(l))
		}
		_ => Err(DiscError::MalformedIso(
			"both-endian fields of a descriptor disagree",
		)),
	}
}

/// Printable ASCII only, at most 32 characters, trailing padding removed.
fn sanitise_volume_id(raw: &[u8]) -> String {
	let text: String = raw
		.iter()
		.take(32)
		.map(|&b| {
			if (0x20..0x7f).contains(&b) {
				char::from(b)
			} else {
				'?'
			}
		})
		.collect();
	text.trim_end().to_owned()
}

/// Scans the volume descriptor sequence and parses the primary volume descriptor.
pub(crate) fn read_pvd(
	source: &mut dyn SectorSource,
	limits: &DiscLimits,
) -> Result<Pvd, DiscError> {
	let mut sector = [0u8; SECTOR];
	let mut pvd = None;
	for i in 0..u64::from(limits.max_volume_descriptors) {
		source.read_sector(FIRST_DESCRIPTOR + i, &mut sector)?;
		if sector.get(1..6) != Some(b"CD001".as_slice()) {
			return Err(DiscError::MalformedIso("bad volume descriptor identifier"));
		}
		match sector.first() {
			Some(255) => {
				return pvd.ok_or(DiscError::NotPs2Disc(NotPs2Reason::NoPrimaryVolume));
			}
			Some(1) if pvd.is_none() => pvd = Some(parse_pvd(&sector, limits)?),
			_ => {}
		}
	}
	Err(DiscError::LimitExceeded(
		"volume descriptor sequence has no terminator within the limit",
	))
}

fn parse_pvd(sector: &[u8; SECTOR], limits: &DiscLimits) -> Result<Pvd, DiscError> {
	if sector.get(6) != Some(&1) {
		return Err(DiscError::MalformedIso(
			"unsupported volume descriptor version",
		));
	}
	let volume_sectors = both_u32(sector, 80)?;
	if both_u16(sector, 128)? != 2048 {
		return Err(DiscError::MalformedIso("logical block size is not 2048"));
	}
	if u64::from(volume_sectors) * 2048 > limits.max_logical_bytes {
		return Err(DiscError::LimitExceeded("volume exceeds the size limit"));
	}
	let rec = sector
		.get(156..190)
		.ok_or(DiscError::MalformedIso("root record missing"))?;
	if rec.first().is_none_or(|&l| l < 34) || rec.get(25).is_none_or(|f| f & 2 == 0) {
		return Err(DiscError::MalformedIso("root directory record is invalid"));
	}
	Ok(Pvd {
		volume_id: sanitise_volume_id(sector.get(40..72).unwrap_or_default()),
		volume_sectors,
		root: Extent {
			lba: both_u32(rec, 2)?,
			len: both_u32(rec, 10)?,
		},
	})
}

/// One directory record that survived sanitising.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawEntry {
	pub(crate) name: String,
	pub(crate) is_dir: bool,
	pub(crate) extent: Extent,
}

/// Checks that `extent` lies inside an image of `total_sectors` sectors.
pub(crate) fn check_extent(extent: Extent, total_sectors: u64) -> Result<(), DiscError> {
	let end = u64::from(extent.lba) + u64::from(extent.len).div_ceil(SECTOR as u64);
	if end > total_sectors {
		return Err(DiscError::MalformedIso(
			"extent lies beyond the end of the image",
		));
	}
	Ok(())
}

/// True for the Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`,
/// `CLOCK$`, `COM0`-`COM9`, `LPT0`-`LPT9`, including the superscript digits Windows also
/// treats as devices), which Windows resolves to a device whatever the extension and whatever
/// trailing dots or spaces follow the stem. Mirrored by `is_device_name` in reforgeon-core;
/// both are checked against one fixed table.
fn is_reserved_device_name(name: &str) -> bool {
	let stem = name.split('.').next().unwrap_or("");
	let stem = stem.trim_end_matches([' ', '.']);
	let upper = stem.to_ascii_uppercase();
	if matches!(
		upper.as_str(),
		"CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
	) {
		return true;
	}
	let mut chars = upper.chars();
	let prefix: String = chars.by_ref().take(3).collect();
	matches!(prefix.as_str(), "COM" | "LPT")
		&& matches!(
			chars.next(),
			Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}')
		)
		&& chars.next().is_none()
}

/// Names that are unsafe as a host path component are skipped, not reported as corruption: the
/// epic maps them to "not returned" (TASK-014), so one hostile name cannot fail a whole listing.
fn entry_name(raw: &[u8]) -> Option<String> {
	let base = match raw.iter().rposition(|&b| b == b';') {
		Some(i) => raw.get(..i)?,
		None => raw,
	};
	if base.is_empty()
		|| base == b"."
		|| base == b".."
		|| !base
			.iter()
			.all(|&b| (0x20..0x7f).contains(&b) && !matches!(b, b'/' | b'\\' | b':'))
	{
		return None;
	}
	let name = String::from_utf8_lossy(base).into_owned();
	if is_reserved_device_name(&name) {
		return None;
	}
	Some(name)
}

/// Reads every record of one directory under the entry and size bounds.
///
/// `budget` counts records over the whole operation and is decremented here.
pub(crate) fn read_dir(
	source: &mut dyn SectorSource,
	dir: Extent,
	limits: &DiscLimits,
	budget: &mut u32,
) -> Result<Vec<RawEntry>, DiscError> {
	if dir.len > limits.max_dir_extent_bytes {
		return Err(DiscError::LimitExceeded(
			"directory extent exceeds the limit",
		));
	}
	check_extent(dir, source.logical_sectors())?;
	let mut out = Vec::new();
	let mut count = 0u32;
	let mut sector = [0u8; SECTOR];
	for s in 0..u64::from(dir.len).div_ceil(SECTOR as u64) {
		source.read_sector(u64::from(dir.lba) + s, &mut sector)?;
		let mut pos = 0usize;
		while let Some(&rl) = sector.get(pos) {
			let rl = usize::from(rl);
			if rl == 0 {
				break;
			}
			let rec = pos
				.checked_add(rl)
				.and_then(|end| sector.get(pos..end))
				.filter(|_| rl >= 33)
				.ok_or(DiscError::MalformedIso(
					"directory record overflows its sector",
				))?;
			count += 1;
			if count > limits.max_entries_per_dir || *budget == 0 {
				return Err(DiscError::LimitExceeded("too many directory entries"));
			}
			*budget -= 1;
			let name_len = usize::from(rec.get(32).copied().unwrap_or(0));
			let name = rec
				.get(33..33 + name_len)
				.ok_or(DiscError::MalformedIso("directory record name overflows"))?;
			let special = name_len == 1 && matches!(name.first(), Some(0 | 1));
			if !special && let Some(name) = entry_name(name) {
				out.push(RawEntry {
					name,
					is_dir: rec.get(25).is_some_and(|f| f & 2 != 0),
					extent: Extent {
						lba: both_u32(rec, 2)?,
						len: both_u32(rec, 10)?,
					},
				});
			}
			pos += rl;
		}
	}
	Ok(out)
}

/// Resolves a `/`-separated path from the root; `None` when a component is absent.
///
/// Walks iteratively with an ancestor set so directory loops fail instead of spinning.
pub(crate) fn resolve(
	source: &mut dyn SectorSource,
	root: Extent,
	path: &str,
	limits: &DiscLimits,
) -> Result<Option<RawEntry>, DiscError> {
	let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
	if parts.len() > usize::from(limits.max_dir_depth) {
		return Err(DiscError::LimitExceeded("path is deeper than the limit"));
	}
	let mut budget = limits.max_entries_visited;
	let mut ancestors = vec![root.lba];
	let mut current = RawEntry {
		name: String::new(),
		is_dir: true,
		extent: root,
	};
	for part in parts {
		if !current.is_dir {
			return Ok(None);
		}
		let wanted = part.split(';').next().unwrap_or(part);
		let entries = read_dir(source, current.extent, limits, &mut budget)?;
		let Some(next) = entries
			.into_iter()
			.find(|e| e.name.eq_ignore_ascii_case(wanted))
		else {
			return Ok(None);
		};
		if next.is_dir {
			if ancestors.contains(&next.extent.lba) {
				return Err(DiscError::MalformedIso("directory loop"));
			}
			ancestors.push(next.extent.lba);
		}
		current = next;
	}
	Ok(Some(current))
}

#[cfg(test)]
mod dir {
	use super::*;
	use crate::source::MemSource;
	use crate::test_support::{Corruption, IsoBuilder};

	fn setup(b: &IsoBuilder) -> (MemSource, Pvd) {
		let mut src = MemSource::new(b.build());
		let pvd = read_pvd(&mut src, &DiscLimits::default()).unwrap();
		(src, pvd)
	}

	fn find(
		b: &IsoBuilder,
		path: &str,
		limits: &DiscLimits,
	) -> Result<Option<RawEntry>, DiscError> {
		let (mut src, pvd) = setup(b);
		resolve(&mut src, pvd.root, path, limits)
	}

	#[test]
	fn lookup_by_path_is_case_insensitive_and_drops_versions() {
		let b = IsoBuilder::new().file_in(&["MODULES", "SUB"], "A.IRX", vec![9; 10]);
		let d = DiscLimits::default();
		let e = find(&b, "/modules/sub/a.irx;1", &d).unwrap().unwrap();
		assert_eq!(
			(e.name.as_str(), e.is_dir, e.extent.len),
			("A.IRX", false, 10)
		);
		assert!(find(&b, "MODULES/NOPE", &d).unwrap().is_none());
		assert!(find(&b, "SYSTEM.CNF/X", &d).unwrap().is_none());
		assert!(find(&b, "", &d).unwrap().unwrap().is_dir);
	}

	#[test]
	fn directory_loop_is_malformed() {
		let b = IsoBuilder::new().corrupt(Corruption::DirectoryLoop);
		let d = DiscLimits::default();
		for p in ["LOOP", "LOOP/X", "SUB/BACK/X"] {
			assert_eq!(
				find(&b, p, &d).unwrap_err().code(),
				Some("RF-DISC-004"),
				"{p}"
			);
		}
	}

	#[test]
	fn extent_beyond_end_is_malformed() {
		let b = IsoBuilder::new().corrupt(Corruption::ExtentBeyondEnd);
		let (_, pvd) = setup(&b);
		let e = find(&b, "SLUS_216.72", &DiscLimits::default())
			.unwrap()
			.unwrap();
		let total = u64::from(pvd.volume_sectors);
		assert_eq!(
			check_extent(e.extent, total).unwrap_err().code(),
			Some("RF-DISC-004")
		);
	}

	#[test]
	fn entry_caps_stop_large_directories() {
		let b = IsoBuilder::new().corrupt(Corruption::ManyEntries(40_000));
		let e = find(&b, "SYSTEM.CNF", &DiscLimits::default()).unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-007"));
		let b = IsoBuilder::new().corrupt(Corruption::ManyEntries(500));
		let tight = DiscLimits {
			max_dir_extent_bytes: 4096,
			..DiscLimits::default()
		};
		assert_eq!(
			find(&b, "SYSTEM.CNF", &tight).unwrap_err().code(),
			Some("RF-DISC-007")
		);
		let few = DiscLimits {
			max_entries_visited: 10,
			..DiscLimits::default()
		};
		assert_eq!(
			find(&b, "SYSTEM.CNF", &few).unwrap_err().code(),
			Some("RF-DISC-007")
		);
	}

	#[test]
	fn depth_cap_applies() {
		let limits = DiscLimits {
			max_dir_depth: 2,
			..DiscLimits::default()
		};
		let b = IsoBuilder::new();
		assert!(find(&b, "A/B", &limits).is_ok());
		assert_eq!(
			find(&b, "A/B/C", &limits).unwrap_err().code(),
			Some("RF-DISC-007")
		);
	}

	#[test]
	fn dot_and_drive_like_names_are_not_entries() {
		for raw in [
			&b"."[..],
			b"..",
			b"..;1",
			b"C:",
			b"C:EVIL.TXT",
			b"A:B;1",
			b"A/B",
			b"A\\B",
		] {
			assert_eq!(entry_name(raw), None, "{raw:?}");
		}
		assert_eq!(entry_name(b"SLUS_216.72;1").as_deref(), Some("SLUS_216.72"));
		assert_eq!(entry_name(b"...").as_deref(), Some("..."));
		assert_eq!(entry_name(b"A.B.C").as_deref(), Some("A.B.C"));
	}

	/// Keep byte-identical with the same table in the other crate (reforgeon-core
	/// `user_path.rs` and reforgeon-disc `iso9660.rs`): the crates share no code, so this
	/// table is what keeps their device-name rules in step.
	const DEVICE_NAME_TABLE: &[(&str, bool)] = &[
		("CON", true),
		("con", true),
		("Prn.txt", true),
		("AUX.tar.gz", true),
		("NUL", true),
		("nul.", true),
		("CON .TXT", true),
		("CON  ", true),
		("CON. .", true),
		("CONIN$", true),
		("conout$.x", true),
		("CLOCK$", true),
		("COM0", true),
		("COM1", true),
		("COM9.BIN", true),
		("LPT0", true),
		("lpt9.txt", true),
		("COM\u{b9}", true),
		("LPT\u{b2}.TXT", true),
		("COM\u{b3}", true),
		("CONSOLE", false),
		("COM10", false),
		("COM\u{b9}\u{b2}", false),
		("COM", false),
		("LPT", false),
		("COMA", false),
		("NULL.TXT", false),
		("A.CON", false),
		("PRNT", false),
		("AUXILIARY", false),
		("CONIN", false),
		("CLOCK", false),
		(".CON", false),
		("", false),
	];

	#[test]
	fn device_name_rules_match_the_shared_table() {
		for (name, reserved) in DEVICE_NAME_TABLE {
			assert_eq!(is_reserved_device_name(name), *reserved, "{name:?}");
		}
	}

	#[test]
	fn windows_reserved_device_names_are_not_entries() {
		for raw in [
			&b"CON"[..],
			b"con;1",
			b"PRN.TXT",
			b"Aux.tar.gz;1",
			b"NUL",
			b"COM0",
			b"COM9.BIN",
			b"LPT1",
			b"lpt9.txt",
			b"CON .TXT",
			b"CON. ",
			b"NUL..",
			b"CON  ",
		] {
			assert_eq!(entry_name(raw), None, "{raw:?}");
		}
		for name in ["COM\u{b9}", "LPT\u{b2}.TXT", "COM\u{b3}"] {
			assert!(is_reserved_device_name(name), "{name:?}");
		}
		for raw in [
			&b"CONSOLE"[..],
			b"COM10",
			b"COM",
			b"LPT",
			b"NULL.TXT",
			b"A.CON",
			b"PRNT",
			b"AUXILIARY",
		] {
			assert!(entry_name(raw).is_some(), "{raw:?}");
		}
	}

	#[test]
	fn reserved_device_names_in_a_listing_are_skipped_not_corrupt() {
		let b = IsoBuilder::new()
			.file("CON", vec![1])
			.file("NUL.TXT", vec![1])
			.file("COM1", vec![1]);
		let (mut src, pvd) = setup(&b);
		let mut budget = u32::MAX;
		let names: Vec<String> = read_dir(&mut src, pvd.root, &DiscLimits::default(), &mut budget)
			.unwrap()
			.into_iter()
			.map(|e| e.name)
			.collect();
		assert_eq!(names.len(), 2, "SYSTEM.CNF and the boot file: {names:?}");
	}

	#[test]
	fn unsafe_names_are_not_returned() {
		let b = IsoBuilder::new().corrupt(Corruption::SeparatorNames);
		let (mut src, pvd) = setup(&b);
		let mut budget = u32::MAX;
		let names: Vec<String> = read_dir(&mut src, pvd.root, &DiscLimits::default(), &mut budget)
			.unwrap()
			.into_iter()
			.map(|e| e.name)
			.collect();
		assert!(names.contains(&"GOOD.TXT".to_owned()));
		assert_eq!(names.len(), 3, "SYSTEM.CNF, boot, GOOD.TXT: {names:?}");
	}
}

#[cfg(test)]
mod pvd {
	use super::*;
	use crate::source::MemSource;
	use crate::test_support::{Corruption, IsoBuilder};

	fn parse(img: Vec<u8>) -> Result<Pvd, DiscError> {
		read_pvd(&mut MemSource::new(img), &DiscLimits::default())
	}

	#[test]
	fn valid_image() {
		let img = IsoBuilder::new().volume_id("MY_DISC").build();
		let sectors = img.len() / SECTOR;
		let p = parse(img).unwrap();
		assert_eq!(p.volume_id, "MY_DISC");
		assert_eq!(p.volume_sectors as usize, sectors);
		assert_eq!(p.root.lba, 18);
		assert_eq!(p.root.len, 2048);
	}

	#[test]
	fn endian_mismatch_is_malformed() {
		let e = parse(
			IsoBuilder::new()
				.corrupt(Corruption::EndianMismatch)
				.build(),
		)
		.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-004"));
	}

	#[test]
	fn block_size_4096_is_malformed() {
		let e = parse(IsoBuilder::new().corrupt(Corruption::BlockSize4096).build()).unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-004"));
	}

	#[test]
	fn missing_terminator_hits_the_bound() {
		let e = parse(
			IsoBuilder::new()
				.corrupt(Corruption::MissingTerminator)
				.build(),
		)
		.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-007"));
		let wide = DiscLimits {
			max_volume_descriptors: 100,
			..DiscLimits::default()
		};
		let img = IsoBuilder::new()
			.corrupt(Corruption::MissingTerminator)
			.build();
		let e = read_pvd(&mut MemSource::new(img), &wide).unwrap_err();
		assert_eq!(
			e.code(),
			Some("RF-DISC-004"),
			"a non-descriptor sector follows"
		);
	}

	#[test]
	fn no_primary_descriptor_is_not_ps2() {
		let e = parse(
			IsoBuilder::new()
				.corrupt(Corruption::NoPrimaryVolume)
				.build(),
		)
		.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-003"));
	}

	#[test]
	fn volume_beyond_size_limit_is_rejected() {
		let limits = DiscLimits {
			max_logical_bytes: 4096,
			..DiscLimits::default()
		};
		let e = read_pvd(&mut MemSource::new(IsoBuilder::new().build()), &limits).unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-007"));
	}
}
