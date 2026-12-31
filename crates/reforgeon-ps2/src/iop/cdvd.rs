//! The disc drive as modules see it (`cdvdman`) and the file functions over it (`ioman`).
//! The disc image is only ever read.

use std::collections::BTreeMap;

use reforgeon_disc::DiscImage;

use super::intr::{Handler, Source};
use super::thread::Wait;
use super::{Call, Env, Iop, write_bytes, write_u32};

const SECTOR: usize = 2048;
const SECTOR_BYTES: u32 = 2048;
/// Sectors accepted in one read.
const MAX_SECTORS: u32 = 1024;
const MAX_FILES: i32 = 16;
/// First descriptor handed to a module; 0 to 2 are the console.
const FIRST_FILE: i32 = 3;
/// `SCECdFuncRead`, the reason the read callback receives.
const FUNCTION_READ: u32 = 1;
const ENOENT: u32 = (-2i32).cast_unsigned();
const EBADF: u32 = (-9i32).cast_unsigned();

#[derive(Debug, Clone, Copy)]
struct Read {
	sector: u32,
	count: u32,
	destination: u32,
	due: u64,
}

#[derive(Debug, Clone, Copy)]
struct File {
	sector: u32,
	size: u32,
	cursor: u32,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Drive {
	read: Option<Read>,
	/// `(function, gp)` called when a read completes.
	callback: Option<(u32, u32)>,
	/// Next sector of the stream.
	stream: u32,
	files: BTreeMap<i32, File>,
}

impl Drive {
	pub(super) fn next_due(&self) -> Option<u64> {
		self.read.map(|r| r.due)
	}
}

/// The path of a `cdrom` file as `reforgeon-disc` resolves it, or `None` for another device.
fn disc_path(raw: &str) -> Option<String> {
	let (device, path) = raw.split_once(':')?;
	let device = device.trim_end_matches(|c: char| c.is_ascii_digit());
	if !device.eq_ignore_ascii_case("cdrom") {
		return None;
	}
	let path = path.split(';').next().unwrap_or(path);
	Some(path.replace('\\', "/").trim_start_matches('/').to_owned())
}

fn locate(disc: Option<&DiscImage>, raw: &str) -> Option<(u32, u32)> {
	let path = disc_path(raw).unwrap_or_else(|| {
		let path = raw.split(';').next().unwrap_or(raw);
		path.replace('\\', "/").trim_start_matches('/').to_owned()
	});
	disc?.locate_file(&path).ok()
}

/// The NUL-terminated text at IOP address `address`.
pub(super) fn read_string(ram: &[u8], address: u32) -> String {
	let at = (address as usize & 0x001F_FFFF).min(ram.len());
	let slice = &ram[at..];
	let end = slice
		.iter()
		.position(|&b| b == 0)
		.unwrap_or(slice.len())
		.min(256);
	String::from_utf8_lossy(&slice[..end]).into_owned()
}

impl Iop {
	/// Copies `count` sectors from `sector` to IOP memory; returns the bytes written.
	fn read_disc(&mut self, sector: u32, count: u32, destination: u32, env: &mut Env<'_>) -> usize {
		let count = count.min(MAX_SECTORS);
		let start = (destination as usize & 0x001F_FFFF).min(env.ram.len());
		let end = start
			.saturating_add(count as usize * SECTOR)
			.min(env.ram.len());
		let Some(disc) = env.disc else {
			return 0;
		};
		if disc
			.read_sectors(sector, count, &mut env.ram[start..end])
			.is_err()
		{
			return 0;
		}
		self.disc_reads = self.disc_reads.saturating_add(1);
		end - start
	}

	pub(super) fn cdvd_events(&mut self, now: u64, env: &mut Env<'_>) {
		let Some(read) = self.cdvd.read.filter(|r| r.due <= now) else {
			return;
		};
		self.cdvd.read = None;
		self.read_disc(read.sector, read.count, read.destination, env);
		for (id, _) in self.threads.waiting(|w| w == Wait::Disc) {
			self.wake(id, 0);
		}
		if let Some((entry, gp)) = self.cdvd.callback {
			self.intr.queue(Handler {
				entry,
				arguments: [FUNCTION_READ, 0],
				gp,
				source: Source::Plain,
			});
		}
	}

	pub(super) fn cdvdman(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let value = match ordinal {
			// `sceCdInit`, `sceCdStandby`, `sceCdTrayReq`, `sceCdStop`, `sceCdPause`,
			// `sceCdBreak`, `sceCdNop`, `sceCdMmode` and the stream controls succeed.
			4 | 5 | 7 | 14 | 15 | 38 | 39 | 46 | 56 | 61 | 67 | 68 | 75 => 1,
			// `sceCdRead(sector, count, buffer, mode)`
			6 | 62 => {
				if self.cdvd.read.is_some() {
					0
				} else {
					let count = a[1].min(MAX_SECTORS);
					self.cdvd.read = Some(Read {
						sector: a[0],
						count,
						destination: a[2],
						due: self.cycles + 4096 + u64::from(count) * 512,
					});
					1
				}
			}
			// `sceCdSearchFile(&file, path)`
			10 | 84 => {
				let name = read_string(env.ram, a[1]);
				match locate(env.disc, &name) {
					Some((sector, size)) => {
						let file = name.rsplit(['\\', '/', ':']).next().unwrap_or_default();
						let mut entry = [0u8; 32];
						entry[..4].copy_from_slice(&sector.to_le_bytes());
						entry[4..8].copy_from_slice(&size.to_le_bytes());
						let length = file.len().min(15);
						entry[8..8 + length].copy_from_slice(&file.as_bytes()[..length]);
						write_bytes(env.ram, a[0], &entry);
						1
					}
					None => 0,
				}
			}
			// `sceCdSync(mode)`: 0 waits, anything else only asks.
			11 => {
				if self.cdvd.read.is_none() {
					0
				} else if a[0] == 0 && !self.intr.in_handler() {
					return self.block(Wait::Disc);
				} else {
					1
				}
			}
			// `sceCdGetDiskType`: a PS2 DVD.
			12 => 0x14,
			// `sceCdDiskReady`: complete.
			13 => 2,
			// `sceCdStatus`: paused, the drive at rest.
			28 => 0x0A,
			// `sceCdCallback(function)` returns the previous one.
			37 => {
				let previous = self.cdvd.callback.map_or(0, |c| c.0);
				let gp = self.cpu.reg(28);
				self.cdvd.callback = (a[0] != 0).then_some((a[0], gp));
				previous
			}
			// `sceCdGetError` (none), `sceCdGetReadPos` and the disc authentication words
			// some loaders poll.
			8 | 44 | 50 | 51 => 0,
			// `sceCdStRead(sectors, buffer, mode, &error)`
			57 => {
				let read = self.read_disc(self.cdvd.stream, a[0], a[1], env);
				let sectors = u32::try_from(read / SECTOR).unwrap_or(0);
				self.cdvd.stream = self.cdvd.stream.saturating_add(sectors);
				if a[3] != 0 {
					write_u32(env.ram, a[3], 0);
				}
				sectors
			}
			// `sceCdStSeek`, `sceCdStStart(sector, mode)`, `sceCdStSeekF`
			58 | 59 | 77 => {
				self.cdvd.stream = a[0];
				1
			}
			// `sceCdStStat`: the stream is never behind.
			60 => 16,
			// `sceCdReadDvdDualInfo(&on_dual, &layer1_start)`
			83 => {
				let layer1 = env.disc.and_then(DiscImage::dvd_layer1_start);
				if a[0] != 0 {
					write_u32(env.ram, a[0], u32::from(layer1.is_some()));
				}
				if a[1] != 0 {
					write_u32(env.ram, a[1], layer1.unwrap_or(0));
				}
				1
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	pub(super) fn ioman(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2].map(|i| self.argument(env.ram, i));
		let fd = a[0].cast_signed();
		let value = match ordinal {
			// `open(name, flags)`
			4 => {
				let name = read_string(env.ram, a[0]);
				let found = disc_path(&name).and_then(|_| locate(env.disc, &name));
				let free = (FIRST_FILE..=FIRST_FILE + MAX_FILES)
					.find(|id| !self.cdvd.files.contains_key(id));
				match (found, free) {
					(Some((sector, size)), Some(id))
						if self.cdvd.files.len() < MAX_FILES.unsigned_abs() as usize =>
					{
						self.cdvd.files.insert(
							id,
							File {
								sector,
								size,
								cursor: 0,
							},
						);
						id.cast_unsigned()
					}
					_ => {
						self.record_message(&format!("ioman: cannot open {name}"));
						ENOENT
					}
				}
			}
			5 => {
				if self.cdvd.files.remove(&fd).is_some() {
					0
				} else {
					EBADF
				}
			}
			// `read(fd, buffer, size)`
			6 => match self.cdvd.files.get(&fd).copied() {
				Some(file) => {
					let length = a[2].min(file.size.saturating_sub(file.cursor)) as usize;
					let skip = file.cursor as usize % SECTOR;
					let count = u32::try_from((skip + length).div_ceil(SECTOR)).unwrap_or(0);
					let count = count.min(MAX_SECTORS);
					let mut sectors = vec![0; count as usize * SECTOR];
					let first = file.sector.saturating_add(file.cursor / SECTOR_BYTES);
					let read = env
						.disc
						.is_some_and(|d| d.read_sectors(first, count, &mut sectors).is_ok());
					if read && length > 0 {
						let length = length.min(sectors.len() - skip);
						write_bytes(env.ram, a[1], &sectors[skip..skip + length]);
						self.disc_reads = self.disc_reads.saturating_add(1);
						let length = u32::try_from(length).unwrap_or(0);
						if let Some(file) = self.cdvd.files.get_mut(&fd) {
							file.cursor += length;
						}
						length
					} else {
						0
					}
				}
				None => EBADF,
			},
			// `write`: only the console accepts it.
			7 if fd == 1 || fd == 2 => {
				let at = (a[1] as usize & 0x001F_FFFF).min(env.ram.len());
				let end = at.saturating_add(a[2].min(96) as usize).min(env.ram.len());
				let text = String::from_utf8_lossy(&env.ram[at..end]).into_owned();
				self.record_message(&text);
				a[2]
			}
			// `lseek(fd, offset, whence)`
			8 => match self.cdvd.files.get_mut(&fd) {
				Some(file) => {
					let base = match a[2] {
						1 => file.cursor,
						2 => file.size,
						_ => 0,
					};
					let next = i64::from(base) + i64::from(a[1].cast_signed());
					file.cursor = u32::try_from(next.max(0))
						.unwrap_or(file.size)
						.min(file.size);
					file.cursor
				}
				None => EBADF,
			},
			// `AddDrv`, `DelDrv`: the driver table is not used by the runtime's file functions.
			20 | 21 => 0,
			_ => return Call::Missing,
		};
		Call::Return(value)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_the_disc_device_names_files() {
		assert_eq!(
			disc_path("cdrom0:\\DATA\\A.BIN;1").as_deref(),
			Some("DATA/A.BIN")
		);
		assert_eq!(disc_path("cdrom:/A").as_deref(), Some("A"));
		assert_eq!(disc_path("host0:A"), None);
		assert_eq!(disc_path("A"), None);
		assert_eq!(read_string(b"ab\0cd", 0), "ab");
		assert_eq!(read_string(b"ab", u32::MAX), "");
	}
}
