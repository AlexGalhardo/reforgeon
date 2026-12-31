//! The opened disc image.

use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use crate::chd::ChdSource;
use crate::error::DiscError;
use crate::error::NotPs2Reason;
use crate::hash::{BUFFER_BYTES, Sha256Hex, hash_reader, pump};
use crate::identity::{BootExecutable, CD_MAX_SECTORS, Identity, Media, Region};
use crate::iso9660::{Pvd, RawEntry, check_extent, read_dir, read_pvd, resolve};
use crate::limits::DiscLimits;
use crate::source::{Detected, IsoSource, SECTOR, SectorReader, SectorSource, detect_format};
use crate::system_cnf::parse_system_cnf_capped;

/// Container format of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
	/// Plain ISO 9660 with 2048-byte sectors.
	Iso,
	/// MAME compressed hunks of data.
	Chd,
}

/// One entry of a disc directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
	/// Name without version suffix; never contains separators, `:`, control characters, and is
	/// never `.` or `..`.
	///
	/// It is still disc-controlled text: never use it as a host path component without
	/// building the path yourself (reserved device names and trailing dots are not filtered).
	pub name: String,
	/// Whether the entry is a directory.
	pub is_dir: bool,
	/// Size of the extent in bytes.
	pub size_bytes: u64,
}

fn changed() -> DiscError {
	DiscError::Io {
		kind: std::io::ErrorKind::Other,
		context: "reading an image that changed in the meantime",
	}
}

fn not_found() -> DiscError {
	DiscError::Io {
		kind: std::io::ErrorKind::NotFound,
		context: "looking up a path on the disc",
	}
}

/// Result of [`DiscImage::export_iso`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
	/// Bytes handed to the writer.
	pub bytes_written: u64,
	/// SHA-256 of exactly those bytes.
	pub sha256: Sha256Hex,
}

/// A disc image opened read-only.
pub struct DiscImage {
	path: PathBuf,
	limits: DiscLimits,
	format: ImageFormat,
	file_size: u64,
	modified: Option<SystemTime>,
	pvd: Pvd,
	source: RefCell<Box<dyn SectorSource>>,
}

/// Opens read-only; on Windows asks to deny concurrent writers and falls back silently.
pub(crate) fn open_read_only(path: &Path) -> Result<File, DiscError> {
	#[cfg(windows)]
	{
		use std::os::windows::fs::OpenOptionsExt;
		const FILE_SHARE_READ: u32 = 1;
		if let Ok(f) = OpenOptions::new()
			.read(true)
			.share_mode(FILE_SHARE_READ)
			.open(path)
		{
			return Ok(f);
		}
	}
	OpenOptions::new()
		.read(true)
		.open(path)
		.map_err(|e| DiscError::io(&e, "opening the image"))
}

impl DiscImage {
	/// Opens `path` read-only and detects its format by content.
	///
	/// # Errors
	///
	/// `RF-DISC-001` if the file cannot be read, `RF-DISC-002` for unsupported content,
	/// `RF-DISC-007` if the image exceeds `limits.max_logical_bytes`. Byte-size limits are first
	/// lowered to their hard ceilings (see [`DiscLimits::clamped`]).
	pub fn open(path: &Path, limits: &DiscLimits) -> Result<Self, DiscError> {
		let limits = &limits.clamped();
		let mut file = open_read_only(path)?;
		let meta = file
			.metadata()
			.map_err(|e| DiscError::io(&e, "reading image metadata"))?;
		let file_size = meta.len();
		let (format, mut source): (ImageFormat, Box<dyn SectorSource>) =
			match detect_format(&mut file)? {
				Detected::Iso => {
					if file_size > limits.max_logical_bytes {
						return Err(DiscError::LimitExceeded("image exceeds the size limit"));
					}
					(ImageFormat::Iso, Box::new(IsoSource::new(file, file_size)))
				}
				Detected::Chd => (ImageFormat::Chd, Box::new(ChdSource::open(file, limits)?)),
			};
		let pvd = read_pvd(source.as_mut(), limits)?;
		Ok(Self {
			path: path.to_owned(),
			limits: limits.clone(),
			format,
			file_size,
			modified: meta.modified().ok(),
			pvd,
			source: RefCell::new(source),
		})
	}

	/// Container format.
	#[must_use]
	pub fn format(&self) -> ImageFormat {
		self.format
	}

	/// Size of the image file on disk.
	#[must_use]
	pub fn file_size(&self) -> u64 {
		self.file_size
	}

	/// Number of 2048-byte sectors visible to ISO 9660.
	#[must_use]
	pub fn logical_sectors(&self) -> u64 {
		self.source.borrow().logical_sectors()
	}

	/// Starting LSN of layer 1 on a dual-layer DVD-9 image, or `None` for single-layer discs.
	#[must_use]
	pub fn dvd_layer1_start(&self) -> Option<u32> {
		let layer0 = self.pvd.volume_sectors;
		(layer0 > 0 && self.logical_sectors() > u64::from(layer0)).then_some(layer0)
	}

	/// Lists the entries of a directory. Entries with unsafe names are not returned.
	///
	/// # Errors
	///
	/// `RF-DISC-001` when the path is absent or not a directory, `RF-DISC-004` for a
	/// malformed structure, `RF-DISC-007` when a limit is exceeded.
	pub fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>, DiscError> {
		let mut source = self.source.borrow_mut();
		let entry = resolve(source.as_mut(), self.pvd.root, path, &self.limits)?
			.filter(|e| e.is_dir)
			.ok_or_else(not_found)?;
		let mut budget = self.limits.max_entries_visited;
		let entries = read_dir(source.as_mut(), entry.extent, &self.limits, &mut budget)?;
		Ok(entries
			.into_iter()
			.map(|e| DirEntry {
				name: e.name,
				is_dir: e.is_dir,
				size_bytes: u64::from(e.extent.len),
			})
			.collect())
	}

	/// Reads a whole file, refusing before allocation if it exceeds `max_len`
	/// or `limits.max_read_file_bytes`.
	///
	/// # Errors
	///
	/// As [`DiscImage::list_dir`], plus `RF-DISC-007` for oversized files.
	pub fn read_file(&self, path: &str, max_len: u64) -> Result<Vec<u8>, DiscError> {
		let entry = self
			.find(path)?
			.filter(|e| !e.is_dir)
			.ok_or_else(not_found)?;
		self.read_entry(&entry, max_len)
	}

	/// Locates a file on the disc and returns its ISO 9660 `(lsn, size_bytes)` without reading
	/// its contents.
	///
	/// # Errors
	///
	/// `RF-DISC-001` when absent or a directory, `RF-DISC-004` for malformed structures,
	/// `RF-DISC-007` when a limit is exceeded.
	pub fn locate_file(&self, path: &str) -> Result<(u32, u32), DiscError> {
		let entry = self
			.find(path)?
			.filter(|e| !e.is_dir)
			.ok_or_else(not_found)?;
		Ok((entry.extent.lba, entry.extent.len))
	}

	/// Reads up to `count` sequential 2048-byte logical sectors starting at `lsn` directly into
	/// `dst`, bounded by `dst.len()`, `limits.max_read_file_bytes`, and `logical_sectors()`.
	/// Returns the number of bytes written to `dst`.
	///
	/// # Errors
	///
	/// `RF-DISC-001` on I/O error, `RF-DISC-004` when `lsn` is past the end of the image,
	/// `RF-DISC-007` when the requested read exceeds `limits.max_read_file_bytes`.
	pub fn read_sectors(&self, lsn: u32, count: u32, dst: &mut [u8]) -> Result<usize, DiscError> {
		let requested_bytes = u64::from(count).saturating_mul(SECTOR as u64);
		if requested_bytes > self.limits.max_read_file_bytes {
			return Err(DiscError::LimitExceeded(
				"sector read exceeds the read limit",
			));
		}
		let mut source = self.source.borrow_mut();
		let total_sectors = source.logical_sectors();
		if u64::from(lsn) >= total_sectors {
			return Err(DiscError::MalformedIso("sector lies beyond the disc image"));
		}
		let mut buf = [0u8; SECTOR];
		let mut written = 0usize;
		for i in 0..u64::from(count) {
			if written >= dst.len() {
				break;
			}
			let sec = u64::from(lsn).saturating_add(i);
			if sec >= total_sectors {
				break;
			}
			source.read_sector(sec, &mut buf)?;
			let take = SECTOR.min(dst.len() - written);
			dst[written..written + take].copy_from_slice(&buf[..take]);
			written += take;
		}
		Ok(written)
	}

	fn find(&self, path: &str) -> Result<Option<RawEntry>, DiscError> {
		let mut source = self.source.borrow_mut();
		resolve(source.as_mut(), self.pvd.root, path, &self.limits)
	}

	fn read_entry(&self, entry: &RawEntry, max_len: u64) -> Result<Vec<u8>, DiscError> {
		if u64::from(entry.extent.len) > max_len.min(self.limits.max_read_file_bytes) {
			return Err(DiscError::LimitExceeded("file exceeds the read limit"));
		}
		let mut source = self.source.borrow_mut();
		check_extent(entry.extent, source.logical_sectors())?;
		let len = usize::try_from(entry.extent.len)
			.map_err(|_| DiscError::LimitExceeded("file exceeds the read limit"))?;
		let mut out = Vec::with_capacity(len);
		let mut sector = [0u8; SECTOR];
		for s in 0..u64::from(entry.extent.len).div_ceil(SECTOR as u64) {
			source.read_sector(u64::from(entry.extent.lba) + s, &mut sector)?;
			let take = (len - out.len()).min(SECTOR);
			out.extend_from_slice(sector.get(..take).unwrap_or_default());
		}
		Ok(out)
	}

	/// Derives the disc identity from `SYSTEM.CNF` and the boot executable. No hashing.
	///
	/// # Errors
	///
	/// `RF-DISC-003` when `SYSTEM.CNF` or the boot executable is missing or the disc is a
	/// PS1 disc, `RF-DISC-006` when the boot name yields no valid serial, plus the
	/// structural errors of [`DiscImage::list_dir`].
	pub fn identify(&self) -> Result<Identity, DiscError> {
		let cnf_entry = self
			.find("SYSTEM.CNF")?
			.filter(|e| !e.is_dir)
			.ok_or(DiscError::NotPs2Disc(NotPs2Reason::SystemCnfMissing))?;
		let cap = self.limits.max_system_cnf_bytes;
		let bytes = self.read_entry(&cnf_entry, u64::from(cap))?;
		let cnf = parse_system_cnf_capped(&bytes, usize::try_from(cap).unwrap_or(usize::MAX))?;
		let boot = self
			.find(&cnf.boot_file)?
			.filter(|e| !e.is_dir)
			.ok_or(DiscError::NotPs2Disc(NotPs2Reason::BootExecutableMissing))?;
		check_extent(boot.extent, self.logical_sectors())?;
		let prefix = cnf.boot_file.get(..4).unwrap_or_default();
		Ok(Identity {
			region: Region::from_prefix(prefix),
			game_id: cnf.game_id,
			serial_raw: cnf.boot_file.clone(),
			disc_version: cnf.version,
			video_mode: cnf.video_mode,
			boot_executable: BootExecutable {
				name: cnf.boot_file,
				size_bytes: u64::from(boot.extent.len),
			},
			volume_id: self.pvd.volume_id.clone(),
			media: if self.logical_sectors() > CD_MAX_SECTORS {
				Media::Dvd
			} else {
				Media::Cd
			},
			image_format: self.format,
			image_size_bytes: self.file_size,
		})
	}

	/// SHA-256 of the image file bytes (for CHD, of the CHD file), streamed through a
	/// 4 MiB buffer with progress and cancellation.
	///
	/// # Errors
	///
	/// `RF-DISC-008` on a read error, `RF-DISC-001` if the file changed while hashing,
	/// [`DiscError::Cancelled`] when `cancel` is set.
	pub fn sha256(
		&self,
		progress: &mut dyn FnMut(u64, u64),
		cancel: &AtomicBool,
	) -> Result<Sha256Hex, DiscError> {
		let mut file = open_read_only(&self.path)?;
		self.ensure_unchanged(&file)?;
		let (hex, done) = hash_reader(&mut file, self.file_size, BUFFER_BYTES, progress, cancel)?;
		if done != self.file_size {
			return Err(changed());
		}
		self.ensure_unchanged(&file)?;
		Ok(hex)
	}

	/// Writes the logical disc as a plain ISO to `out`, hashing the written bytes.
	///
	/// The destination is chosen by the caller; nothing is created next to the source.
	///
	/// # Errors
	///
	/// `RF-DISC-001` for a failing source or destination or an image that changed while
	/// copying, [`DiscError::Cancelled`] when `cancel` is set.
	pub fn export_iso(
		&self,
		out: &mut dyn Write,
		progress: &mut dyn FnMut(u64, u64),
		cancel: &AtomicBool,
	) -> Result<ExportReport, DiscError> {
		let mut file = open_read_only(&self.path)?;
		self.ensure_unchanged(&file)?;
		let read_error = |kind| DiscError::Io {
			kind,
			context: "reading the image for export",
		};
		let (sha256, written) = match self.format {
			ImageFormat::Iso => {
				let r = pump(
					&mut file,
					Some(out),
					self.file_size,
					BUFFER_BYTES,
					progress,
					cancel,
					read_error,
				)?;
				if r.1 != self.file_size {
					return Err(changed());
				}
				r
			}
			ImageFormat::Chd => {
				let mut source = self.source.borrow_mut();
				let total = source.logical_sectors().saturating_mul(SECTOR as u64);
				let mut reader = SectorReader::new(source.as_mut());
				let r = pump(
					&mut reader,
					Some(out),
					total,
					BUFFER_BYTES,
					progress,
					cancel,
					read_error,
				);
				match (r, reader.error.take()) {
					(Err(_), Some(e)) => return Err(e),
					(r, _) => r?,
				}
			}
		};
		self.ensure_unchanged(&file)?;
		Ok(ExportReport {
			bytes_written: written,
			sha256,
		})
	}

	fn ensure_unchanged(&self, file: &File) -> Result<(), DiscError> {
		let meta = file
			.metadata()
			.map_err(|e| DiscError::io(&e, "checking that the image is unchanged"))?;
		if meta.len() != self.file_size || meta.modified().ok() != self.modified {
			return Err(changed());
		}
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::test_support::IsoBuilder;
	use std::io::Write;

	fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
		let p = dir.join(name);
		std::fs::write(&p, bytes).unwrap();
		p
	}

	#[test]
	fn open_reads_iso_regardless_of_extension() {
		let dir = tempfile::tempdir().unwrap();
		let img = IsoBuilder::new().build();
		let p = write(dir.path(), "disc.bin", &img);
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		assert_eq!(d.format(), ImageFormat::Iso);
		assert_eq!(d.file_size(), img.len() as u64);
		assert_eq!(d.logical_sectors(), (img.len() / 2048) as u64);
	}

	#[test]
	fn open_missing_file_is_rf_disc_001() {
		let dir = tempfile::tempdir().unwrap();
		let e = DiscImage::open(&dir.path().join("none.iso"), &DiscLimits::default())
			.err()
			.unwrap();
		assert_eq!(e.code(), Some("RF-DISC-001"));
		assert!(!e.to_string().contains("none.iso"));
	}

	#[test]
	fn open_chd_named_iso_is_read_as_chd() {
		let dir = tempfile::tempdir().unwrap();
		let p = write(dir.path(), "disc.iso", b"MComprHD\0\0\0\0\0\0\0\0");
		let e = DiscImage::open(&p, &DiscLimits::default()).err().unwrap();
		assert_eq!(
			e.code(),
			Some("RF-DISC-005"),
			"a truncated CHD, not a plain ISO error"
		);
	}

	#[test]
	fn open_raw_dump_is_rf_disc_002() {
		let dir = tempfile::tempdir().unwrap();
		let mut raw = vec![0u8; 17 * 2352 + 64];
		raw[1..11].fill(255);
		raw[16 * 2352 + 17..16 * 2352 + 22].copy_from_slice(b"CD001");
		let p = write(dir.path(), "disc.iso", &raw);
		let e = DiscImage::open(&p, &DiscLimits::default()).err().unwrap();
		assert_eq!(e.code(), Some("RF-DISC-002"));
	}

	#[test]
	fn open_oversized_sparse_file_is_rf_disc_007() {
		let dir = tempfile::tempdir().unwrap();
		let p = dir.path().join("big.iso");
		let mut f = File::create(&p).unwrap();
		f.write_all(&IsoBuilder::new().build()).unwrap();
		f.set_len(2 * 1024 * 1024).unwrap();
		drop(f);
		let limits = DiscLimits {
			max_logical_bytes: 1024 * 1024,
			..DiscLimits::default()
		};
		let e = DiscImage::open(&p, &limits).err().unwrap();
		assert_eq!(e.code(), Some("RF-DISC-007"));
		let ok = DiscLimits {
			max_logical_bytes: 2 * 1024 * 1024,
			..DiscLimits::default()
		};
		assert!(DiscImage::open(&p, &ok).is_ok());
	}

	#[test]
	fn open_parses_the_primary_volume_descriptor() {
		let dir = tempfile::tempdir().unwrap();
		let p = write(
			dir.path(),
			"v.iso",
			&IsoBuilder::new().volume_id("VOL1").build(),
		);
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		assert_eq!(d.pvd.volume_id, "VOL1");
		let bad = IsoBuilder::new().corrupt(crate::test_support::Corruption::NoPrimaryVolume);
		let p = write(dir.path(), "b.iso", &bad.build());
		let e = DiscImage::open(&p, &DiscLimits::default()).err().unwrap();
		assert_eq!(e.code(), Some("RF-DISC-003"));
	}

	#[test]
	fn list_dir_and_read_file_walk_the_disc() {
		let dir = tempfile::tempdir().unwrap();
		let b = IsoBuilder::new().file_in(&["MODULES"], "A.IRX", vec![5; 3000]);
		let p = write(dir.path(), "d.iso", &b.build());
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let names: Vec<String> = d
			.list_dir("/")
			.unwrap()
			.into_iter()
			.map(|e| e.name)
			.collect();
		assert!(names.contains(&"SYSTEM.CNF".to_owned()) && names.contains(&"MODULES".to_owned()));
		assert_eq!(d.read_file("modules/a.irx", 10_000).unwrap(), vec![5; 3000]);
		assert_eq!(
			d.read_file("modules/a.irx", 100).unwrap_err().code(),
			Some("RF-DISC-007")
		);
		assert_eq!(
			d.read_file("MODULES", 100).unwrap_err().code(),
			Some("RF-DISC-001")
		);
		assert_eq!(
			d.list_dir("SYSTEM.CNF").unwrap_err().code(),
			Some("RF-DISC-001")
		);
		assert_eq!(
			d.read_file("NOPE", 100).unwrap_err().code(),
			Some("RF-DISC-001")
		);
	}

	#[test]
	fn read_file_checks_size_before_allocating() {
		let dir = tempfile::tempdir().unwrap();
		let mut img = IsoBuilder::new().build();
		let at = img
			.windows(13)
			.position(|w| w == b"SLUS_216.72;1".as_slice())
			.unwrap();
		let rec = at - 33;
		img[rec + 10..rec + 14].copy_from_slice(&u32::MAX.to_le_bytes());
		img[rec + 14..rec + 18].copy_from_slice(&u32::MAX.to_be_bytes());
		let p = write(dir.path(), "huge.iso", &img);
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let e = d.read_file("SLUS_216.72", u64::MAX).unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-007"));
	}

	fn open_built(b: &IsoBuilder, name: &str) -> (tempfile::TempDir, DiscImage) {
		let dir = tempfile::tempdir().unwrap();
		let p = write(dir.path(), name, &b.build());
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		(dir, d)
	}

	#[test]
	fn identify_drops_invalid_version_and_video_mode() {
		let b = IsoBuilder::new()
			.version(Some("\0\0\0abc"))
			.video_mode(Some("BOGUS"));
		let (_dir, d) = open_built(&b, "x.iso");
		let id = d.identify().unwrap();
		assert_eq!(id.disc_version, None);
		assert_eq!(id.video_mode, None);
		let b = IsoBuilder::new()
			.version(Some("1.00"))
			.video_mode(Some("pal"));
		let (_dir, d) = open_built(&b, "y.iso");
		let id = d.identify().unwrap();
		assert_eq!(id.disc_version.as_deref(), Some("1.00"));
		assert_eq!(id.video_mode.as_deref(), Some("PAL"));
	}

	#[test]
	fn identify_reads_serial_region_version_and_boot_size() {
		let b = IsoBuilder::new()
			.serial("SCES_500.01")
			.version(Some("2.10"))
			.video_mode(Some("PAL"))
			.boot_bytes(vec![1; 5000])
			.volume_id("EURO");
		let (_dir, d) = open_built(&b, "x.iso");
		let id = d.identify().unwrap();
		assert_eq!(id.game_id.as_str(), "SCES-50001");
		assert_eq!(id.serial_raw, "SCES_500.01");
		assert_eq!(id.region, Region::Pal);
		assert_eq!(id.disc_version.as_deref(), Some("2.10"));
		assert_eq!(id.video_mode.as_deref(), Some("PAL"));
		assert_eq!(id.boot_executable.name, "SCES_500.01");
		assert_eq!(id.boot_executable.size_bytes, 5000);
		assert_eq!(id.volume_id, "EURO");
		assert_eq!(id.media, Media::Cd);
		assert_eq!(id.image_format, ImageFormat::Iso);
		assert_eq!(id.image_size_bytes, d.file_size());
	}

	#[test]
	fn identify_ignores_the_file_name() {
		let b = IsoBuilder::new();
		let (_d1, a) = open_built(&b, "SLES_999.99.iso");
		let (_d2, c) = open_built(&b, "whatever.bin");
		assert_eq!(a.identify().unwrap(), c.identify().unwrap());
	}

	#[test]
	fn identify_unknown_prefix_and_failures() {
		let (_d, d) = open_built(&IsoBuilder::new().serial("ABCD_123.45"), "a.iso");
		assert_eq!(d.identify().unwrap().region, Region::Unknown);

		let (_d, d) = open_built(&IsoBuilder::new().without_boot_file(), "a.iso");
		assert_eq!(d.identify().unwrap_err().code(), Some("RF-DISC-003"));

		let (_d, d) = open_built(&IsoBuilder::new().serial("SYSTEM.EXE"), "a.iso");
		assert_eq!(d.identify().unwrap_err().code(), Some("RF-DISC-006"));

		let ps1 = IsoBuilder::new().system_cnf_bytes(b"BOOT = cdrom:SLUS_000.01;1".to_vec());
		let (_d, d) = open_built(&ps1, "a.iso");
		assert_eq!(d.identify().unwrap_err().code(), Some("RF-DISC-003"));
	}

	#[test]
	fn identify_boot_extent_beyond_end_is_malformed() {
		let b = IsoBuilder::new().corrupt(crate::test_support::Corruption::ExtentBeyondEnd);
		let (_d, d) = open_built(&b, "a.iso");
		assert_eq!(d.identify().unwrap_err().code(), Some("RF-DISC-004"));
	}

	#[test]
	fn identify_without_system_cnf_is_not_ps2() {
		let (_d, d) = open_built(&IsoBuilder::new().without_system_cnf(), "a.iso");
		assert_eq!(d.identify().unwrap_err().code(), Some("RF-DISC-003"));
	}

	/// Reports a chosen sector count and counts the sectors read, over a real
	/// source, so that size-dependent paths run without a huge file on disk.
	struct Sized {
		inner: Box<dyn SectorSource>,
		sectors: u64,
		reads: std::sync::Arc<std::sync::atomic::AtomicU64>,
	}

	impl SectorSource for Sized {
		fn logical_sectors(&self) -> u64 {
			self.sectors
		}

		fn read_sector(
			&mut self,
			lba: u64,
			buf: &mut [u8; crate::source::SECTOR],
		) -> Result<(), DiscError> {
			self.reads
				.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
			self.inner.read_sector(lba, buf)
		}
	}

	/// Swaps the image's source for one that reports `sectors`; returns the
	/// read counter (reset to zero).
	fn resize(d: &mut DiscImage, sectors: u64) -> std::sync::Arc<std::sync::atomic::AtomicU64> {
		let reads = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
		let placeholder: Box<dyn SectorSource> =
			Box::new(crate::source::MemSource::new(Vec::new()));
		let inner = std::mem::replace(d.source.get_mut(), placeholder);
		*d.source.get_mut() = Box::new(Sized {
			inner,
			sectors,
			reads: reads.clone(),
		});
		reads
	}

	#[test]
	fn identify_media_follows_sector_count() {
		for (sectors, media) in [(360_001u64, Media::Dvd), (360_000, Media::Cd)] {
			let (_d, mut d) = open_built(&IsoBuilder::new(), "m.iso");
			resize(&mut d, sectors);
			assert_eq!(d.identify().unwrap().media, media);
		}
	}

	#[test]
	fn identify_on_a_2_gib_image_reads_only_the_metadata_sectors() {
		let (_d, mut d) = open_built(&IsoBuilder::new(), "big.iso");
		let size = 2u64 * 1024 * 1024 * 1024;
		d.file_size = size;
		let reads = resize(&mut d, size / 2048);
		let identity = d.identify().unwrap();
		assert_eq!(identity.image_size_bytes, size);
		let n = reads.load(std::sync::atomic::Ordering::Relaxed);
		assert!(n > 0 && n < 64, "identify read {n} sectors");
	}

	#[test]
	fn hash_of_image_matches_independent_digest_and_reports_progress() {
		use sha2::{Digest, Sha256};
		let dir = tempfile::tempdir().unwrap();
		let img = IsoBuilder::new()
			.boot_bytes(crate::test_support::deterministic_bytes(7, 3 * 1024 * 1024))
			.build();
		let p = write(dir.path(), "h.iso", &img);
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let mut last = (0, 0);
		let got = d
			.sha256(&mut |a, b| last = (a, b), &AtomicBool::new(false))
			.unwrap();
		let mut reference = Sha256::new();
		for chunk in img.chunks(1000) {
			reference.update(chunk);
		}
		assert_eq!(got, Sha256Hex::from_digest(&reference.finalize()));
		assert_eq!(last, (img.len() as u64, img.len() as u64));
		let cancelled = d.sha256(&mut |_, _| {}, &AtomicBool::new(true));
		assert_eq!(cancelled.unwrap_err(), DiscError::Cancelled);
	}

	#[test]
	fn hash_detects_a_changed_image() {
		let dir = tempfile::tempdir().unwrap();
		let p = write(dir.path(), "c.iso", &IsoBuilder::new().build());
		let mut d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		d.modified = Some(SystemTime::UNIX_EPOCH);
		let e = d
			.sha256(&mut |_, _| {}, &AtomicBool::new(false))
			.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-001"));
		d.file_size += 1;
		let e = d
			.sha256(&mut |_, _| {}, &AtomicBool::new(false))
			.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-001"));
	}

	struct FailAfter(usize);

	impl Write for FailAfter {
		fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
			if self.0 == 0 {
				return Err(std::io::Error::other("disk full at /secret/place"));
			}
			let n = buf.len().min(self.0);
			self.0 -= n;
			Ok(n)
		}

		fn flush(&mut self) -> std::io::Result<()> {
			Ok(())
		}
	}

	#[test]
	fn export_iso_copies_bytes_and_hashes_what_it_wrote() {
		let dir = tempfile::tempdir().unwrap();
		let img = IsoBuilder::new().file("A.BIN", vec![3; 100_000]).build();
		let p = write(dir.path(), "e.iso", &img);
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let mut out = Vec::new();
		let mut last = (0, 0);
		let report = d
			.export_iso(&mut out, &mut |a, b| last = (a, b), &AtomicBool::new(false))
			.unwrap();
		assert_eq!(out, img);
		assert_eq!(report.bytes_written, img.len() as u64);
		let hashed = d.sha256(&mut |_, _| {}, &AtomicBool::new(false)).unwrap();
		assert_eq!(report.sha256, hashed);
		assert_eq!(last, (img.len() as u64, img.len() as u64));
		let e = d
			.export_iso(&mut Vec::new(), &mut |_, _| {}, &AtomicBool::new(true))
			.unwrap_err();
		assert_eq!(e, DiscError::Cancelled);
	}

	#[test]
	fn export_iso_write_failure_is_rf_disc_001_without_paths() {
		let dir = tempfile::tempdir().unwrap();
		let p = write(dir.path(), "w.iso", &IsoBuilder::new().build());
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let e = d
			.export_iso(
				&mut FailAfter(1000),
				&mut |_, _| {},
				&AtomicBool::new(false),
			)
			.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-001"));
		assert!(!e.to_string().contains("secret"));
	}

	#[test]
	fn export_iso_detects_a_source_modified_meanwhile() {
		let dir = tempfile::tempdir().unwrap();
		let p = write(dir.path(), "m.iso", &IsoBuilder::new().build());
		let mut d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		d.modified = Some(SystemTime::UNIX_EPOCH);
		let e = d
			.export_iso(&mut Vec::new(), &mut |_, _| {}, &AtomicBool::new(false))
			.unwrap_err();
		assert_eq!(e.code(), Some("RF-DISC-001"));
	}

	struct Tamper {
		path: PathBuf,
		hit: bool,
		write_open_allowed: Option<bool>,
	}

	impl Write for Tamper {
		fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
			if !self.hit {
				self.hit = true;
				let opened = OpenOptions::new().append(true).open(&self.path);
				self.write_open_allowed = Some(opened.is_ok());
				if let Ok(mut f) = opened {
					f.write_all(&[9; 64])?;
				}
			}
			Ok(buf.len())
		}

		fn flush(&mut self) -> std::io::Result<()> {
			Ok(())
		}
	}

	#[test]
	fn export_iso_reacts_to_a_second_handle_writing_during_the_copy() {
		let dir = tempfile::tempdir().unwrap();
		let p = write(dir.path(), "t.iso", &IsoBuilder::new().build());
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let mut tamper = Tamper {
			path: p,
			hit: false,
			write_open_allowed: None,
		};
		let result = d.export_iso(&mut tamper, &mut |_, _| {}, &AtomicBool::new(false));
		// The platform fixes the outcome: Windows denies writers while the image is open (the
		// share mode set by `open_read_only`), so the copy completes untouched; elsewhere the
		// write succeeds and the end-of-copy check must report it.
		assert_eq!(
			tamper.write_open_allowed,
			Some(!cfg!(windows)),
			"the sink was never written, or the writer policy changed"
		);
		if cfg!(windows) {
			assert!(result.is_ok());
		} else {
			assert_eq!(result.unwrap_err().code(), Some("RF-DISC-001"));
		}
	}

	#[test]
	fn locate_file_and_read_sectors_return_exact_payload() {
		let dir = tempfile::tempdir().unwrap();
		let payload = b"REFORGEON_CLEAN_ROOM_CDVD_TEST";
		let iso = IsoBuilder::new().file("DATA.BIN", payload.to_vec()).build();
		let p = write(dir.path(), "lsn.iso", &iso);
		let d = DiscImage::open(&p, &DiscLimits::default()).unwrap();
		let (lsn, size) = d.locate_file("DATA.BIN").unwrap();
		assert!(lsn >= 16);
		assert_eq!(size, 30);
		let mut sector_buf = vec![0u8; 2048];
		let n = d.read_sectors(lsn, 1, &mut sector_buf).unwrap();
		assert_eq!(n, 2048);
		assert_eq!(&sector_buf[..30], payload);
	}
}
