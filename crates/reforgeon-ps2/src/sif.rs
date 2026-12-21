//! Clean-room PlayStation 2 Subsystem Interface (`SIF`) + `IOP` RPC HLE (`CDVDFSV`, `FILEIO`,
//! `PADMAN`, `MCMAN`) backed directly by `reforgeon-disc` for read-only `.iso` / `.chd` access.

use std::collections::BTreeMap;

use reforgeon_disc::DiscImage;
use reforgeon_input::DualShock2State;

/// Well-known PS2 IOP RPC service IDs.
pub const SID_FILEIO: u32 = 0x8000_0001;
pub const SID_IOPHEAP: u32 = 0x8000_0003;
pub const SID_LOADFILE: u32 = 0x8000_0006;
pub const SID_PADMAN: u32 = 0x8000_0100;
pub const SID_PADMAN_OLD: u32 = 0x8000_010F;
pub const SID_MCMAN: u32 = 0x8000_0400;
pub const SID_CDVD_INIT: u32 = 0x8000_0592;
pub const SID_CDVD_SCMD: u32 = 0x8000_0593;
pub const SID_CDVD_NCMD: u32 = 0x8000_0595;
pub const SID_CDVD_SEARCHFILE: u32 = 0x8000_0597;
pub const SID_CDVD_DISKREADY: u32 = 0x8000_059A;

/// SIF command IDs exchanged between EE and IOP.
const SIF_CMD_BIND: u32 = 0x8000_0009;
const SIF_CMD_CALL: u32 = 0x8000_000A;

/// Open virtual file descriptor served by the clean-room `FILEIO` HLE.
#[derive(Debug, Clone)]
struct OpenFile {
	bytes: Vec<u8>,
	cursor: usize,
}

/// Clean-room `SIF` register bank + `IOP` RPC & `CDVD` HLE.
pub struct SifState {
	pub mscom: u32,
	pub smcom: u32,
	pub msflag: u32,
	pub smflag: u32,
	pub ctrl: u32,
	pub bd6: u32,
	/// Kernel SIF system registers (`0x8000_0000..=0x8000_0003`: SUBADDR, MAINADDR, RPCINIT, ...).
	pub sys_regs: [u32; 4],
	pub rpc_binds: u64,
	pub rpc_calls: u64,
	pub disc_reads: u64,
	pub seen_sids: Vec<u32>,
	/// Pending `SifRpcClientData_t.end_function(end_param)` callbacks to invoke on EE.
	pub pending_callbacks: Vec<(u32, u32)>,
	/// Live `PADMAN` DMA buffer addresses registered by guest games for controller injection.
	pub pad_dma_buffers: Vec<u32>,
	iop_heap_cursor: u32,
	disc: Option<DiscImage>,
	open_files: BTreeMap<i32, OpenFile>,
	next_fd: i32,
}

impl Default for SifState {
	fn default() -> Self {
		Self::new()
	}
}

impl SifState {
	#[must_use]
	pub fn new() -> Self {
		Self {
			mscom: 0,
			smcom: 0,
			msflag: 0,
			// Report IOP booted (0x0002_0000) and SIF RPC server ready (0x0004_0000).
			smflag: 0x0006_0000,
			ctrl: 0xF000_0000,
			bd6: 0,
			// SUBADDR=0x0001_0000, MAINADDR=0, RPCINIT=1 (IOP RPC server ready)
			sys_regs: [0x0001_0000, 0, 1, 0],
			rpc_binds: 0,
			rpc_calls: 0,
			disc_reads: 0,
			seen_sids: Vec::new(),
			pending_callbacks: Vec::new(),
			pad_dma_buffers: Vec::new(),
			iop_heap_cursor: 0x0008_0000,
			disc: None,
			open_files: BTreeMap::new(),
			next_fd: 3,
		}
	}

	/// Attaches an opened read-only `PlayStation` 2 disc image for `CDVD` / `FILEIO` HLE reads.
	pub fn attach_disc(&mut self, disc: DiscImage) {
		self.disc = Some(disc);
	}

	/// Reads a 32-bit SIF MMIO register (`0x1000_F200..=0x1000_F260`).
	#[must_use]
	pub const fn read_u32(&self, phys: u32) -> u32 {
		match phys {
			0x1000_F200 => self.mscom,
			0x1000_F210 => self.smcom,
			0x1000_F220 => self.msflag,
			0x1000_F230 => self.smflag,
			0x1000_F240 => self.ctrl,
			0x1000_F260 => self.bd6,
			_ => 0,
		}
	}

	/// Writes a 32-bit SIF MMIO register (`0x1000_F200..=0x1000_F260`).
	pub fn write_u32(&mut self, phys: u32, val: u32) {
		match phys {
			0x1000_F200 => self.mscom = val,
			0x1000_F210 => self.smcom = val,
			0x1000_F220 => self.msflag |= val,
			0x1000_F230 => {
				// Keep IOP ready bits alive when guest resets flag bits
				self.smflag = (self.smflag & !val) | 0x0006_0000;
			}
			0x1000_F240 => self.ctrl = val,
			0x1000_F260 => self.bd6 = val,
			_ => {}
		}
	}

	/// Reads a kernel SIF register (`1..=4` hardware regs or `0x8000_0000..=0x8000_0003` sysregs).
	#[must_use]
	pub const fn get_kernel_reg(&self, reg: u32) -> u32 {
		match reg {
			1 => self.mscom,
			2 => self.smcom,
			3 => self.msflag,
			4 => self.smflag,
			0x8000_0000..=0x8000_0003 => self.sys_regs[(reg & 3) as usize],
			_ => 0,
		}
	}

	/// Writes a kernel SIF register (`1..=4` hardware regs or `0x8000_0000..=0x8000_0003` sysregs).
	pub fn set_kernel_reg(&mut self, reg: u32, val: u32) {
		match reg {
			1 => self.mscom = val,
			2 => self.smcom = val,
			3 => self.msflag |= val,
			4 => self.smflag = (self.smflag & !val) | 0x0006_0000,
			0x8000_0000..=0x8000_0003 => self.sys_regs[(reg & 3) as usize] = val,
			_ => {}
		}
	}

	/// Executes a `SifSetDma` (`syscall 0x77`) transfer descriptor array in EE RAM, delivering
	/// packets directly into the clean-room IOP/SIF RPC HLE.
	pub fn execute_sif_set_dma(&mut self, sdd_ptr: u32, count: u32, ram: &mut [u8]) -> u32 {
		let total = count.min(32);
		for i in 0..total {
			let desc = sdd_ptr.wrapping_add(i.wrapping_mul(16));
			let phys = (desc & 0x01FF_FFFF) as usize;
			if phys + 16 > ram.len() {
				break;
			}
			let src = read_le_u32(ram, phys);
			let size = read_le_u32(ram, phys + 8).min(64 * 1024);
			let src_phys = (src & 0x01FF_FFFF) as usize;
			let qwc = (size as usize).div_ceil(16);
			if src_phys + qwc * 16 > ram.len() {
				continue;
			}
			let mut qws = Vec::with_capacity(qwc);
			for q in 0..qwc {
				let off = src_phys + q * 16;
				let mut arr = [0u8; 16];
				arr.copy_from_slice(&ram[off..off + 16]);
				qws.push(u128::from_le_bytes(arr));
			}
			self.receive_ee_qwords(&qws, ram);
		}
		1
	}

	/// Handles a burst of 128-bit quadwords sent over DMAC Channel 6 (`SIF1`, EE -> IOP).
	pub fn receive_ee_qwords(&mut self, qwords: &[u128], ram: &mut [u8]) {
		if qwords.is_empty() {
			return;
		}
		let mut bytes = Vec::with_capacity(qwords.len() * 16);
		for qw in qwords {
			bytes.extend_from_slice(&qw.to_le_bytes());
		}
		if bytes.len() < 16 {
			return;
		}
		let cid = read_le_u32(&bytes, 8);
		match cid {
			SIF_CMD_BIND => self.handle_rpc_bind(&bytes, ram),
			SIF_CMD_CALL => self.handle_rpc_call(&bytes, ram),
			_ => {}
		}
	}

	fn handle_rpc_bind(&mut self, pkt: &[u8], ram: &mut [u8]) {
		if pkt.len() < 40 {
			return;
		}
		self.rpc_binds = self.rpc_binds.saturating_add(1);
		let client_ptr = read_le_u32(pkt, 28);
		let sid = read_le_u32(pkt, 32);
		if !self.seen_sids.contains(&sid) && self.seen_sids.len() < 32 {
			self.seen_sids.push(sid);
		}
		// SifRpcClientData_t:
		//   +0x00 hdr.pkt_addr = 0 (marks RPC complete for sceSifCheckStatRpc)
		//   +0x1C end_function / +0x20 end_param
		//   +0x24 server       = synthetic IOP server handle encoding `sid`
		write_ram_u32(ram, client_ptr, 0);
		write_ram_u32(ram, client_ptr.wrapping_add(0x24), sid | 0x0000_0001);
		let cphys = (client_ptr & 0x01FF_FFFF) as usize;
		if cphys + 0x24 <= ram.len() {
			let end_fn = read_le_u32(ram, cphys + 0x1C);
			let end_arg = read_le_u32(ram, cphys + 0x20);
			if end_fn >= 0x0001_0000 && self.pending_callbacks.len() < 16 {
				self.pending_callbacks.push((end_fn, end_arg));
			}
		}
	}

	fn handle_rpc_call(&mut self, pkt: &[u8], ram: &mut [u8]) {
		if pkt.len() < 56 {
			return;
		}
		self.rpc_calls = self.rpc_calls.saturating_add(1);
		// SifRpcCallPkt_t layout:
		//   +28 client, +32 rpc_number, +36 send_size, +40 receive, +44 recv_size, +48 rmode, +52 server
		let client_ptr = read_le_u32(pkt, 28);
		let rpc_number = read_le_u32(pkt, 32);
		let recv_ptr = read_le_u32(pkt, 40);
		let recv_size = read_le_u32(pkt, 44);
		let pkt_server = read_le_u32(pkt, 52);
		let client_phys = (client_ptr & 0x01FF_FFFF) as usize;
		let sid = if pkt_server != 0 {
			pkt_server & !1
		} else if client_phys + 0x28 <= ram.len() {
			read_le_u32(ram, client_phys + 0x24) & !1
		} else {
			0
		};
		if sid != 0 && !self.seen_sids.contains(&sid) && self.seen_sids.len() < 32 {
			self.seen_sids.push(sid);
		}
		// Mark RPC complete (`client->hdr.pkt_addr = 0`) so sceSifCheckStatRpc unblocks immediately.
		write_ram_u32(ram, client_ptr, 0);
		if client_phys + 0x24 <= ram.len() {
			let end_fn = read_le_u32(ram, client_phys + 0x1C);
			let end_arg = read_le_u32(ram, client_phys + 0x20);
			if end_fn >= 0x0001_0000 && self.pending_callbacks.len() < 16 {
				self.pending_callbacks.push((end_fn, end_arg));
			}
		}

		match sid {
			SID_IOPHEAP => {
				// SifAllocIopHeap (rpc 1): bump-allocate inside 2 MiB IOP RAM
				if recv_size >= 4 {
					let ret = if rpc_number == 1 {
						let addr = self.iop_heap_cursor;
						self.iop_heap_cursor = self.iop_heap_cursor.wrapping_add(0x0001_0000);
						addr
					} else {
						0
					};
					write_ram_u32(ram, recv_ptr, ret);
				}
			}
			SID_CDVD_INIT | SID_CDVD_DISKREADY => {
				if recv_size >= 4 {
					// Return SCECdComplete (2)
					write_ram_u32(ram, recv_ptr, 2);
				}
			}
			SID_CDVD_SCMD => {
				// S-Commands: DiskType (0x03 -> 0x14 PS2DVD), ReadClock (0x01), Status (0x0B -> 0x02)
				if recv_size >= 4 {
					let val = match rpc_number {
						0x03 => 0x14, // SCECdPS2DVD
						0x0B => 0x02, // SCECdStatPause (ready)
						_ => 1,
					};
					write_ram_u32(ram, recv_ptr, val);
				}
			}
			SID_CDVD_NCMD => {
				// N-Commands (sceCdRead / sceCdSync): report ready / success
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 1);
				}
			}
			SID_CDVD_SEARCHFILE => {
				// Search a file path inside the mounted ISO and populate sceCdlFILE struct
				let path = extract_cstr(pkt, 64);
				if let Some(size) = self.lookup_disc_file_size(&path)
					&& recv_size >= 16
				{
					write_ram_u32(ram, recv_ptr, 16); // lsn placeholder
					write_ram_u32(ram, recv_ptr.wrapping_add(4), size);
				}
			}
			SID_FILEIO => {
				self.handle_fileio(rpc_number, pkt, recv_ptr, recv_size, ram);
			}
			SID_PADMAN | SID_PADMAN_OLD => {
				// Track pad DMA buffer if passed in payload (rpc 6 = padPortOpen)
				let buf_ptr = read_le_u32(pkt, 76);
				if (0x0001_0000..0x0200_0000).contains(&buf_ptr)
					&& !self.pad_dma_buffers.contains(&buf_ptr)
					&& self.pad_dma_buffers.len() < 4
				{
					self.pad_dma_buffers.push(buf_ptr);
				}
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 1);
				}
			}
			// SID_LOADFILE, SID_MCMAN, and other IOP services:
			// return positive status (1) so RPC clients progress cleanly.
			_ => {
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 1);
				}
			}
		}
	}

	fn handle_fileio(
		&mut self,
		rpc_number: u32,
		pkt: &[u8],
		recv_ptr: u32,
		recv_size: u32,
		ram: &mut [u8],
	) {
		match rpc_number {
			0 => {
				// fioOpen
				let path = extract_cstr(pkt, 68);
				let clean = normalize_cdrom_path(&path);
				let fd = if let Some(disc) = &self.disc
					&& let Ok(data) = disc.read_file(&clean, 32 * 1024 * 1024)
				{
					let id = self.next_fd;
					self.next_fd = self.next_fd.saturating_add(1);
					self.open_files.insert(
						id,
						OpenFile {
							bytes: data,
							cursor: 0,
						},
					);
					self.disc_reads = self.disc_reads.saturating_add(1);
					id
				} else {
					-1
				};
				if recv_size >= 4 {
					#[allow(clippy::cast_sign_loss, reason = "PS2 file descriptor return code")]
					write_ram_u32(ram, recv_ptr, fd as u32);
				}
			}
			1 => {
				// fioClose
				#[allow(clippy::cast_possible_wrap, reason = "PS2 fd is signed i32")]
				let fd = read_le_u32(pkt, 64) as i32;
				self.open_files.remove(&fd);
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 0);
				}
			}
			2 => {
				// fioRead
				#[allow(clippy::cast_possible_wrap, reason = "PS2 fd is signed i32")]
				let fd = read_le_u32(pkt, 64) as i32;
				let dst = read_le_u32(pkt, 68);
				let len = read_le_u32(pkt, 72) as usize;
				let mut n = 0usize;
				if let Some(file) = self.open_files.get_mut(&fd) {
					let avail = file.bytes.len().saturating_sub(file.cursor);
					n = len.min(avail);
					if n > 0 {
						write_ram_bytes(ram, dst, &file.bytes[file.cursor..file.cursor + n]);
						file.cursor += n;
						self.disc_reads = self.disc_reads.saturating_add(1);
					}
				}
				if recv_size >= 4 {
					#[allow(clippy::cast_possible_truncation, reason = "read size fits u32")]
					write_ram_u32(ram, recv_ptr, n as u32);
				}
			}
			_ => {
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 0);
				}
			}
		}
	}

	/// Injects live `DualShock 2` button and analog stick bytes into the registered `PADMAN` DMA
	/// buffer in EE RAM for `port` (`0..4`).
	///
	/// Writes the standard 32-byte PS2 `padButtonStatus` layout (status `0x00`, mode `0x79`,
	/// active-low buttons, right stick, left stick, analog pressures) into both double-buffer
	/// slots (`+0` and `+128`) so `libpad` and `libpad2` always read fresh controller input.
	pub fn write_pad_state(&self, ram: &mut [u8], port: usize, ds2: DualShock2State) {
		let Some(&buf_addr) = self.pad_dma_buffers.get(port) else {
			return;
		};
		let mut packet = [0u8; 32];
		packet[0] = 0x00; // OK
		packet[1] = 0x79; // DualShock 2 analog + pressure mode (0x79)
		let [lo, hi] = ds2.buttons_active_low.to_le_bytes();
		packet[2] = lo;
		packet[3] = hi;
		packet[4] = ds2.rx;
		packet[5] = ds2.ry;
		packet[6] = ds2.lx;
		packet[7] = ds2.ly;
		packet[18] = ds2.l2_pressure;
		packet[19] = ds2.r2_pressure;
		// Populate both 128-byte libpad DMA double-buffer slots
		write_ram_bytes(ram, buf_addr, &packet);
		write_ram_bytes(ram, buf_addr.wrapping_add(128), &packet);
	}

	fn lookup_disc_file_size(&self, raw_path: &str) -> Option<u32> {
		let disc = self.disc.as_ref()?;
		let clean = normalize_cdrom_path(raw_path);
		let bytes = disc.read_file(&clean, 32 * 1024 * 1024).ok()?;
		u32::try_from(bytes.len()).ok()
	}
}

fn normalize_cdrom_path(raw: &str) -> String {
	let stripped = raw
		.trim()
		.strip_prefix("cdrom0:")
		.or_else(|| raw.trim().strip_prefix("CDROM0:"))
		.unwrap_or(raw.trim());
	let no_ver = stripped.split(';').next().unwrap_or(stripped);
	no_ver.trim_start_matches(['\\', '/']).replace('/', "\\")
}

fn extract_cstr(buf: &[u8], offset: usize) -> String {
	let Some(slice) = buf.get(offset..) else {
		return String::new();
	};
	let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
	String::from_utf8_lossy(&slice[..end.min(256)]).into_owned()
}

fn read_le_u32(buf: &[u8], offset: usize) -> u32 {
	let Some(slice) = buf.get(offset..offset + 4) else {
		return 0;
	};
	u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
}

fn write_ram_u32(ram: &mut [u8], addr: u32, val: u32) {
	let phys = (addr & 0x01FF_FFFF) as usize;
	if phys + 4 <= ram.len() {
		ram[phys..phys + 4].copy_from_slice(&val.to_le_bytes());
	}
}

fn write_ram_bytes(ram: &mut [u8], addr: u32, data: &[u8]) {
	let phys = (addr & 0x01FF_FFFF) as usize;
	let len = data.len().min(ram.len().saturating_sub(phys));
	if len > 0 {
		ram[phys..phys + len].copy_from_slice(&data[..len]);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn normalize_cdrom_path_strips_prefix_and_iso_version() {
		assert_eq!(normalize_cdrom_path("cdrom0:\\SYSTEM.CNF;1"), "SYSTEM.CNF");
		assert_eq!(
			normalize_cdrom_path("CDROM0:/DATA/MENU.BIN;1"),
			"DATA\\MENU.BIN"
		);
	}

	#[test]
	fn sif_reports_iop_ready_and_handles_rpc_bind() {
		let mut sif = SifState::new();
		assert_eq!(sif.read_u32(0x1000_F230), 0x0006_0000);
		let mut ram = vec![0u8; 32 * 1024 * 1024];

		let mut pkt = [0u8; 64];
		pkt[8..12].copy_from_slice(&SIF_CMD_BIND.to_le_bytes());
		pkt[28..32].copy_from_slice(&0x0010_0000u32.to_le_bytes());
		pkt[32..36].copy_from_slice(&SID_CDVD_INIT.to_le_bytes());
		let qws: Vec<u128> = pkt
			.as_chunks::<16>()
			.0
			.iter()
			.copied()
			.map(u128::from_le_bytes)
			.collect();

		sif.receive_ee_qwords(&qws, &mut ram);
		assert_eq!(sif.rpc_binds, 1);
		let handle = read_le_u32(&ram, 0x0010_0024);
		assert_ne!(handle, 0);
	}

	#[test]
	fn write_pad_state_injects_dualshock2_buttons_and_sticks_into_ee_ram() {
		use reforgeon_input::{DS2_CROSS, DS2_START, PadState};

		let mut sif = SifState::new();
		sif.pad_dma_buffers.push(0x0020_0000);
		let mut ram = vec![0u8; 32 * 1024 * 1024];

		let pad = PadState {
			buttons: DS2_CROSS | DS2_START,
			lx: 0x20,
			ly: 0xE0,
			rx: 0x80,
			ry: 0x80,
			l2_analog: 180,
			r2_analog: 240,
			..PadState::default()
		};
		sif.write_pad_state(&mut ram, 0, pad.to_dualshock2());

		for slot in [0x0020_0000usize, 0x0020_0080usize] {
			assert_eq!(ram[slot], 0x00);
			assert_eq!(ram[slot + 1], 0x79);
			let btns = u16::from_le_bytes([ram[slot + 2], ram[slot + 3]]);
			assert_eq!(btns & DS2_CROSS, 0, "Cross must be active-low pressed");
			assert_eq!(btns & DS2_START, 0, "Start must be active-low pressed");
			assert_eq!(ram[slot + 6], 0x20);
			assert_eq!(ram[slot + 7], 0xE0);
			assert_eq!(ram[slot + 18], 180);
			assert_eq!(ram[slot + 19], 240);
		}
	}
}
