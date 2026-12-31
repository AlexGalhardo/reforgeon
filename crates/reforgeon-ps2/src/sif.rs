//! Clean-room PlayStation 2 Subsystem Interface (`SIF`) + `IOP` 2 MiB RAM + `IOP` RPC HLE
//! (`CDVDFSV`, `FILEIO`, `LOADFILE`, `IOPHEAP`, `PADMAN`, `MCMAN`) backed directly by
//! `reforgeon-disc` for read-only `.iso` / `.chd` access.

use std::collections::{BTreeMap, VecDeque};

use reforgeon_disc::DiscImage;
use reforgeon_input::DualShock2State;

use crate::elf::ElfImage;
use crate::iop::irx::IrxImage;
use crate::iop::memory::Placement;
use crate::iop::{Env, Iop, Outbound, Ticket, is_answered};

/// Size of PlayStation 2 IOP local RAM (2 MiB).
pub const IOP_RAM_SIZE: usize = 2 * 1024 * 1024;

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
/// Second `sceCdDiskReady` server, bound by later `libcdvd` releases.
pub const SID_CDVD_DISKREADY_EXT: u32 = 0x8000_059C;
pub const SID_DBCMAN: u32 = 0x8000_1300;
/// SN Systems ProDG debugger IOP service ID; absent on retail consoles.
const SID_SN_DEBUGGER: u32 = 0x0053_4E03;

// Releases the IOP modules report. `libdbc` and `libpad` demand the one they were built with;
// `libmc` only refuses an older one.
const DBCMAN_VERSION: u32 = 0x0310;
const PADMAN_VERSION: u32 = 0x0400;
const MCMAN_VERSION: u32 = 0x0A00;

const DBC_GET_VERSION: u32 = 0x8000_1363;
const MC_INIT: u32 = 0xFE;
/// `PADMAN` commands, carried in the first word of the request.
const PAD_CMD_OPEN: u32 = 0x01;
/// `padPortOpen` of the libraries built for the console's own `rom0:PADMAN`.
const PAD_CMD_OPEN_OLD: u32 = 0x8000_0100;
const PAD_CMD_INIT: u32 = 0x10;
const PAD_CMD_GET_VERSION: u32 = 0x12;

/// SIF command IDs exchanged between EE and IOP.
const SIF_CMD_CHANGE_SADDR: u32 = 0x8000_0000;
const SIF_CMD_SET_SREG: u32 = 0x8000_0001;
const SIF_CMD_INIT: u32 = 0x8000_0002;
const SIF_CMD_RESET: u32 = 0x8000_0003;
const SIF_CMD_REND: u32 = 0x8000_0008;
/// `sceSifGetOtherData`: the EE asks for a block of IOP memory.
const SIF_CMD_RDATA: u32 = 0x8000_000C;
/// Lowest address the IOP heap service hands out, clear of the RPC receive buffers.
const IOP_HEAP_START: u32 = 0x0008_0000;
/// Longest `SifSetDma` descriptor honoured: all of IOP memory.
const MAX_DESCRIPTOR: u32 = 2 * 1024 * 1024;
/// Largest module file read from the disc.
const MAX_MODULE: u64 = 2 * 1024 * 1024;
/// Files the IOP's file manager can hold open at once.
const MAX_OPEN_FILES: i32 = 32;
/// Completion of an asynchronous `FILEIO` 3.x call.
const SIF_CMD_FILEIO_DONE: u32 = 0x8000_0011;
/// `{semaphore, result pointer, result size}` ahead of the arguments of an asynchronous call.
const FIO_ASYNC_HEADER: usize = 12;
/// Synthetic `rom0:ROMVER` text (version, region, type and build date); no BIOS content.
const ROM_VERSION: &[u8] = b"0160AC20020207\n\0";
/// A queued `SIF0` packet and the data the IOP writes to EE memory just before it.
type SifReply = (Vec<u8>, Option<(u32, Vec<u8>)>);
/// Packets that may wait for `SIF0` at once.
const MAX_REPLIES: usize = 256;
/// IOP address of the SIF command receive buffer (`SIF_SYSREG_SUBADDR`).
const IOP_CMD_BUFFER: u32 = 0x0001_0000;
/// IOP addresses reported as the RPC server's receive buffers.
const IOP_RPC_BUFFER: u32 = 0x0005_0000;
const IOP_RPC_CALLBACK_BUFFER: u32 = 0x0005_8000;
const SIF_CMD_BIND: u32 = 0x8000_0009;
const SIF_CMD_CALL: u32 = 0x8000_000A;

/// Open virtual file descriptor served by the clean-room `FILEIO` HLE.
#[derive(Debug, Clone)]
struct OpenFile {
	source: FileSource,
	size: usize,
	cursor: usize,
}

#[derive(Debug, Clone, Copy)]
enum FileSource {
	/// Contiguous ISO 9660 extent, read on demand.
	Disc { lsn: u32 },
	/// Contents the runtime provides itself.
	Memory(&'static [u8]),
}

impl OpenFile {
	const fn disc(lsn: u32, size: u32) -> Self {
		Self {
			source: FileSource::Disc { lsn },
			size: size as usize,
			cursor: 0,
		}
	}

	const fn memory(bytes: &'static [u8]) -> Self {
		Self {
			source: FileSource::Memory(bytes),
			size: bytes.len(),
			cursor: 0,
		}
	}

	/// Reads from the cursor into `out`, returning the number of bytes copied.
	fn read(&mut self, disc: Option<&DiscImage>, out: &mut [u8]) -> usize {
		const SECTOR: usize = 2048;
		let wanted = out.len().min(self.size.saturating_sub(self.cursor));
		if wanted == 0 {
			return 0;
		}
		match self.source {
			FileSource::Memory(bytes) => {
				out[..wanted].copy_from_slice(&bytes[self.cursor..self.cursor + wanted]);
			}
			FileSource::Disc { lsn } => {
				let Some(disc) = disc else {
					return 0;
				};
				let skip = self.cursor % SECTOR;
				let (Ok(first), Ok(count)) = (
					u32::try_from(self.cursor / SECTOR),
					u32::try_from((skip + wanted).div_ceil(SECTOR)),
				) else {
					return 0;
				};
				let mut sectors = vec![0u8; count as usize * SECTOR];
				if disc
					.read_sectors(lsn.saturating_add(first), count, &mut sectors)
					.is_err()
				{
					return 0;
				}
				out[..wanted].copy_from_slice(&sectors[skip..skip + wanted]);
			}
		}
		self.cursor += wanted;
		wanted
	}
}

/// Outcome of attempting to load an IOP module via `LOADFILE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModuleLoad {
	/// Loaded onto the emulated IOP; reply is sent when its start routine returns.
	Started,
	/// Handled natively by the runtime (`rom0:` or answered module); return a positive ID.
	Answered,
	/// File was absent or invalid (`KE_NOFILE` / `-203`); return a negative error so guests
	/// fall back from DevKit/optional paths to retail disc archives.
	NotFound,
}

/// IOP kernel `KE_NOFILE` error returned by `SifLoadModule` when a module is not found.
const KE_NOFILE: u32 = (-203i32).cast_unsigned();
pub struct SifState {
	pub mscom: u32,
	pub smcom: u32,
	pub msflag: u32,
	pub smflag: u32,
	pub ctrl: u32,
	pub bd6: u32,
	/// Kernel SIF system registers (`0x8000_0000..=0x8000_0003`: SUBADDR, MAINADDR, RPCINIT, ...).
	pub sys_regs: [u32; 4],
	/// 2 MiB IOP RAM receiving `SifSetDma` data payloads before `SIF_CMD_CALL`.
	pub iop_ram: Vec<u8>,
	pub rpc_binds: u64,
	pub rpc_calls: u64,
	pub disc_reads: u64,
	pub seen_sids: Vec<u32>,
	/// Recent SIF command IDs received from EE (metadata telemetry).
	pub seen_cids: Vec<u32>,
	/// Metadata trace of RPC calls: `(sid, rpc_number, send_len, recv_size)`.
	pub rpc_trace: Vec<(u32, u32, u32, u32)>,
	/// Pending `SifRpcClientData_t.end_function(end_param)` callbacks to invoke on EE.
	pub pending_callbacks: Vec<(u32, u32)>,
	/// IOP packets waiting for `SIF0`, oldest first: each one owns the EE receive buffer
	/// (`sys_regs[1]`) only while its interrupt is handled.
	sif0_queue: VecDeque<SifReply>,
	/// EE address where `FILEIO` 3.x expects its asynchronous results, or zero.
	fio_result_buffer: u32,
	/// Cached result of [`find_library_version`].
	library_version: Option<[u8; 4]>,
	/// Live `PADMAN` DMA buffer addresses registered by guest games for controller injection.
	pub pad_dma_buffers: Vec<u32>,
	/// Last non-command DMA payload sent from EE to IOP (`sdd[0]` in `sceSifCallRpc`).
	last_send_payload: Vec<u8>,
	/// The processor that runs the game's own modules.
	pub iop: Iop,
	next_mod_id: u32,
	next_server_handle: u32,
	/// Maps synthetic IOP `server` pointer handles -> exact 32-bit `sid` (preserving bit 0!).
	server_handles: BTreeMap<u32, u32>,
	disc: Option<DiscImage>,
	open_files: BTreeMap<i32, OpenFile>,
	/// Paths of the most recent `FILEIO` opens, for boot tracing.
	pub open_trace: Vec<String>,
	/// Modules the program asked the IOP to load: a path, or `@address` in IOP memory.
	pub module_loads: Vec<String>,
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
			iop_ram: vec![0u8; IOP_RAM_SIZE],
			rpc_binds: 0,
			rpc_calls: 0,
			disc_reads: 0,
			seen_sids: Vec::new(),
			seen_cids: Vec::new(),
			rpc_trace: Vec::new(),
			pending_callbacks: Vec::new(),
			sif0_queue: VecDeque::new(),
			library_version: None,
			fio_result_buffer: 0,
			pad_dma_buffers: Vec::new(),
			last_send_payload: Vec::new(),
			iop: Iop::new(),
			next_mod_id: 1,
			next_server_handle: 0x0004_0000,
			server_handles: BTreeMap::new(),
			disc: None,
			open_files: BTreeMap::new(),
			open_trace: Vec::new(),
			module_loads: Vec::new(),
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

	/// Executes a `SifSetDma` (`syscall 0x77`) transfer descriptor array in EE RAM.
	///
	/// Real PS2 `sceSifCallRpc` transfers either 2 descriptors (`[send_buf -> iop_dst, call_pkt -> sub_addr]`)
	/// or 2 back-to-back 1-descriptor calls. Data transfers are mirrored into 2 MiB `iop_ram` and
	/// preserved in `last_send_payload` so `handle_rpc_call` reads the real RPC arguments!
	pub fn execute_sif_set_dma(&mut self, sdd_ptr: u32, count: u32, ram: &mut [u8]) -> u32 {
		let total = count.min(32);
		for i in 0..total {
			let desc = sdd_ptr.wrapping_add(i.wrapping_mul(16));
			let phys = (desc & 0x01FF_FFFF) as usize;
			if phys + 16 > ram.len() {
				break;
			}
			let src = read_le_u32(ram, phys);
			let dst = read_le_u32(ram, phys + 4);
			// Nothing longer than IOP memory can arrive; titles send all their modules in one
			// transfer of several hundred kilobytes.
			let size = read_le_u32(ram, phys + 8).min(MAX_DESCRIPTOR);
			let src_phys = (src & 0x01FF_FFFF) as usize;
			let byte_len = size as usize;
			if byte_len == 0 || src_phys >= ram.len() {
				continue;
			}
			let copy_len = byte_len.min(ram.len() - src_phys);
			let payload = ram[src_phys..src_phys + copy_len].to_vec();

			// Always mirror into 2 MiB IOP RAM at `dst`
			let iop_off = (dst as usize) & (IOP_RAM_SIZE - 1);
			let iop_len = copy_len.min(IOP_RAM_SIZE - iop_off);
			if iop_len > 0 {
				self.iop_ram[iop_off..iop_off + iop_len].copy_from_slice(&payload[..iop_len]);
			}

			// Detect SIF system command packet (`cid` in `0x8000_0000..=0x8000_0020`) vs raw RPC data
			let cid = if payload.len() >= 12 {
				read_le_u32(&payload, 8)
			} else {
				0
			};
			let is_builtin_sys_cmd = matches!(
				cid,
				SIF_CMD_CHANGE_SADDR
					| SIF_CMD_INIT
					| SIF_CMD_SET_SREG
					| SIF_CMD_RESET
					| SIF_CMD_RDATA
					| SIF_CMD_REND
					| SIF_CMD_BIND
					| SIF_CMD_CALL
			);
			let to_cmd_buf = (dst & 0x001F_FFFF) == (self.sys_regs[0] & 0x001F_FFFF);
			if is_builtin_sys_cmd {
				self.process_sif_packet(&payload, ram);
			} else if to_cmd_buf && payload.len() >= 16 && self.iop.handles_command(cid) {
				// A module's own command (including 0x8000_0010+ system IDs registered by a driver),
				// sent to the IOP's command buffer.
				if !self.seen_cids.contains(&cid) && self.seen_cids.len() < 32 {
					self.seen_cids.push(cid);
				}
				self.iop.command(cid, &payload, &mut self.iop_ram);
			} else {
				self.last_send_payload = payload;
			}
		}
		1
	}

	/// Whether the IOP has a packet waiting to cross `SIF0`.
	#[must_use]
	pub fn has_sif0_reply(&self) -> bool {
		!self.sif0_queue.is_empty()
	}

	/// Packets waiting to cross `SIF0`.
	pub(crate) fn sif0_replies(&self) -> usize {
		self.sif0_queue.len()
	}

	/// Copies the oldest waiting packet into the EE receive buffer (`SIF_SYSREG_MAINADDR`), ready
	/// for the guest's `DMAC 5` handler. Returns `false` when nothing was waiting.
	pub fn deliver_sif0_reply(&mut self, ram: &mut [u8]) -> bool {
		let Some((packet, data)) = self.sif0_queue.pop_front() else {
			return false;
		};
		if let Some((address, bytes)) = data {
			write_ram_bytes(ram, address, &bytes);
		}
		write_ram_bytes(ram, self.sys_regs[1], &packet);
		true
	}

	fn queue_sif0(&mut self, packet: &[u8]) {
		self.queue_sif0_with_data(packet.to_vec(), None);
	}

	/// Queues a command together with the data the IOP transfers ahead of it.
	fn queue_sif0_with_data(&mut self, packet: Vec<u8>, data: Option<(u32, Vec<u8>)>) {
		let main_addr = self.sys_regs[1];
		if (0x0001_0000..0x0200_0000).contains(&(main_addr & 0x01FF_FFFF))
			&& self.sif0_queue.len() < MAX_REPLIES
		{
			self.sif0_queue.push_back((packet, data));
		}
	}

	/// Queues the `SIF_CMD_REND (0x8000_0008)` completion of an RPC request, so the guest's own
	/// handler runs `end_function`, fills the client structure and signals its semaphore.
	///
	/// Layout: 16-byte command header, then `rec_id`, `pkt_addr`, `rpc_id`, `client`, `cid`,
	/// `server`, `buf`, `cbuf`.
	fn post_sif0_rend(&mut self, pkt: &[u8], client_ptr: u32, orig_cid: u32, server_handle: u32) {
		let buffers = [IOP_RPC_BUFFER, IOP_RPC_CALLBACK_BUFFER];
		self.queue_sif0(&rend_packet(
			pkt,
			client_ptr,
			orig_cid,
			server_handle,
			buffers,
		));
	}

	/// Runs the IOP up to `cycle` of its own clock and queues what it sends to the EE.
	/// Returns whether a new packet waits for `SIF0`.
	pub(crate) fn run_iop(&mut self, cycle: u64, ram: &mut [u8]) -> bool {
		self.iop.run(
			cycle,
			&mut Env {
				ram: &mut self.iop_ram,
				ee: ram,
				disc: self.disc.as_ref(),
			},
		);
		self.disc_reads = self
			.disc_reads
			.saturating_add(std::mem::take(&mut self.iop.disc_reads));
		self.drain_iop(ram)
	}

	fn drain_iop(&mut self, ram: &mut [u8]) -> bool {
		let before = self.sif0_queue.len();
		for outbound in self.iop.take_outbox() {
			match outbound {
				Outbound::Complete { ticket, data } => {
					let buffers = self
						.iop
						.server_buffers(ticket.server, &self.iop_ram)
						.unwrap_or([IOP_RPC_BUFFER, IOP_RPC_CALLBACK_BUFFER]);
					let packet = rend_packet(
						&ticket.packet,
						ticket.client,
						ticket.command,
						ticket.server,
						buffers,
					);
					self.queue_callback(ticket.client, ram);
					let data = (!data.is_empty()).then_some((ticket.receive, data));
					self.queue_sif0_with_data(packet.to_vec(), data);
				}
				Outbound::Command { packet, data } => self.queue_sif0_with_data(packet, data),
			}
		}
		self.sif0_queue.len() > before
	}

	/// Remembers the client's `end_function` for programs without a kernel handler.
	fn queue_callback(&mut self, client_ptr: u32, ram: &[u8]) {
		let at = (client_ptr & 0x01FF_FFFF) as usize;
		if at + 0x24 <= ram.len() {
			let end_fn = read_le_u32(ram, at + 0x1C);
			let end_arg = read_le_u32(ram, at + 0x20);
			if end_fn >= 0x0001_0000 && self.pending_callbacks.len() < 16 {
				self.pending_callbacks.push((end_fn, end_arg));
			}
		}
	}

	/// Queues `SIF_CMD_CHANGE_SADDR (0x8000_0000)` so the EE records the IOP's command receive
	/// buffer (`SUBADDR`) after an IOP reset.
	fn post_sif0_change_saddr(&mut self, addr: u32) {
		let words = [24, 0, SIF_CMD_CHANGE_SADDR, 0, addr, 0];
		let mut packet = [0u8; 48];
		for (slot, word) in packet.as_chunks_mut::<4>().0.iter_mut().zip(words) {
			*slot = word.to_le_bytes();
		}
		self.queue_sif0(&packet);
	}

	/// Queues `SIF_CMD_SET_SREG (0x8000_0001)` so the guest handler updates `sreg[index]`
	/// (required by `sceSifInitCmd` after an IOP reset).
	fn post_sif0_set_sreg(&mut self, index: u32, value: u32) {
		let words = [24, 0, SIF_CMD_SET_SREG, 0, index, value];
		let mut packet = [0u8; 48];
		for (slot, word) in packet.as_chunks_mut::<4>().0.iter_mut().zip(words) {
			*slot = word.to_le_bytes();
		}
		self.queue_sif0(&packet);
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
		self.process_sif_packet(&bytes, ram);
	}

	fn process_sif_packet(&mut self, bytes: &[u8], ram: &mut [u8]) {
		if bytes.len() < 16 {
			return;
		}
		let cid = read_le_u32(bytes, 8);
		if !self.seen_cids.contains(&cid) && self.seen_cids.len() < 32 {
			self.seen_cids.push(cid);
		}
		match cid {
			SIF_CMD_CHANGE_SADDR => {
				let addr = read_le_u32(bytes, 16);
				if (0x0001_0000..0x0200_0000).contains(&(addr & 0x01FF_FFFF)) {
					self.sys_regs[1] = addr;
				}
			}
			SIF_CMD_INIT => {
				let addr = read_le_u32(bytes, 16);
				if (0x0001_0000..0x0200_0000).contains(&(addr & 0x01FF_FFFF)) {
					self.sys_regs[1] = addr;
				}
				// Ensure IOP SUBADDR & RPCINIT are live and acknowledge `sceSifInitCmd` via
				// `SIF_CMD_CHANGE_SADDR` + `SIF_CMD_SET_SREG(0, 1)` on SIF0 so EE knows the IOP
				// command buffer and `while (!sceSifGetSreg(0))` unblocks!
				if self.sys_regs[0] == 0 {
					self.sys_regs[0] = IOP_CMD_BUFFER;
				}
				self.sys_regs[2] = 1;
				self.smflag |= 0x0006_0000;
				self.post_sif0_change_saddr(self.sys_regs[0]);
				self.post_sif0_set_sreg(0, 1);
			}
			SIF_CMD_SET_SREG => {
				let idx = read_le_u32(bytes, 16);
				let val = read_le_u32(bytes, 20);
				if idx < 4 {
					self.sys_regs[idx as usize] = val;
				}
			}
			SIF_CMD_RESET => {
				// IOP rebooted cleanly: keep SMFLAG ready bits raised so sceSifSyncIop completes
				self.smflag |= 0x0006_0000;
				self.sys_regs[0] = IOP_CMD_BUFFER;
				self.sys_regs[2] = 1;
				self.iop.reset();
			}
			SIF_CMD_RDATA => self.handle_rdata(bytes, ram),
			// The EE's answer to a module that called one of its services.
			SIF_CMD_REND => {
				// The data sent ahead of it was the reply, not the arguments of the EE's
				// next call.
				self.last_send_payload.clear();
				self.iop.request_answered(bytes, &mut self.iop_ram);
			}
			SIF_CMD_BIND => self.handle_rpc_bind(bytes, ram),
			SIF_CMD_CALL => self.handle_rpc_call(bytes, ram),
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
		if let Some((server, buffer, cancel)) = self.iop.server(sid, &self.iop_ram) {
			write_ram_u32(ram, client_ptr.wrapping_add(0x24), server);
			let packet = rend_packet(pkt, client_ptr, SIF_CMD_BIND, server, [buffer, cancel]);
			self.queue_sif0(&packet);
		} else if sid == SID_SN_DEBUGGER
			|| (self.iop.busy()
				&& (!is_known_service(sid) || (is_pad_service(sid) && self.iop.has_pad_stack())))
		{
			// Absent devkit service, or a module still starting may register it: caller checks server == 0.
			write_ram_u32(ram, client_ptr.wrapping_add(0x24), 0);
			self.post_sif0_rend(pkt, client_ptr, SIF_CMD_BIND, 0);
		} else {
			let server_handle = self.next_server_handle;
			self.next_server_handle = self.next_server_handle.wrapping_add(0x0100);
			self.server_handles.insert(server_handle, sid);
			write_ram_u32(ram, client_ptr.wrapping_add(0x24), server_handle);
			self.post_sif0_rend(pkt, client_ptr, SIF_CMD_BIND, server_handle);
		}
		self.queue_callback(client_ptr, ram);
	}

	/// Copies the IOP memory `sceSifGetOtherData` asks for.
	fn handle_rdata(&mut self, pkt: &[u8], ram: &mut [u8]) {
		if pkt.len() < 44 {
			return;
		}
		let client_ptr = read_le_u32(pkt, 28);
		let source = read_le_u32(pkt, 32) as usize & (IOP_RAM_SIZE - 1);
		let destination = read_le_u32(pkt, 36);
		let size = (read_le_u32(pkt, 40) as usize).min(IOP_RAM_SIZE - source);
		let data = self.iop_ram[source..source + size].to_vec();
		let buffers = [IOP_RPC_BUFFER, IOP_RPC_CALLBACK_BUFFER];
		let packet = rend_packet(pkt, client_ptr, SIF_CMD_RDATA, 0, buffers);
		self.queue_sif0_with_data(packet.to_vec(), Some((destination, data)));
		self.queue_callback(client_ptr, ram);
	}

	#[expect(clippy::too_many_lines, reason = "one arm per service")]
	fn handle_rpc_call(&mut self, pkt: &[u8], ram: &mut [u8]) {
		if pkt.len() < 56 {
			return;
		}
		self.rpc_calls = self.rpc_calls.saturating_add(1);
		let client_ptr = read_le_u32(pkt, 28);
		let rpc_number = read_le_u32(pkt, 32);
		let recv_ptr = read_le_u32(pkt, 40);
		let recv_size = read_le_u32(pkt, 44);
		let pkt_server = read_le_u32(pkt, 52);
		let client_phys = (client_ptr & 0x01FF_FFFF) as usize;
		let raw_server = if pkt_server != 0 {
			pkt_server
		} else if client_phys + 0x28 <= ram.len() {
			read_le_u32(ram, client_phys + 0x24)
		} else {
			0
		};
		let sid = self
			.server_handles
			.get(&raw_server)
			.copied()
			.or_else(|| self.iop.server_id(raw_server))
			.unwrap_or(raw_server);
		if sid != 0 && !self.seen_sids.contains(&sid) && self.seen_sids.len() < 32 {
			self.seen_sids.push(sid);
		}
		let ticket = Ticket {
			packet: pkt[..pkt.len().min(64)].to_vec(),
			client: client_ptr,
			command: SIF_CMD_CALL,
			server: raw_server,
			receive: recv_ptr,
			receive_size: recv_size,
		};
		// Prefer the dedicated `sdd[0]` send payload if present, otherwise inline bytes after 64B header.
		let args = if !self.last_send_payload.is_empty() {
			std::mem::take(&mut self.last_send_payload)
		} else if pkt.len() > 64 {
			pkt[64..].to_vec()
		} else {
			Vec::new()
		};
		// Most recent calls, for boot tracing.
		if self.rpc_trace.len() >= 32 {
			self.rpc_trace.remove(0);
		}
		#[allow(clippy::cast_possible_truncation)]
		self.rpc_trace
			.push((sid, rpc_number, args.len() as u32, recv_size));

		// A module answers its own services, and replies when its function returns.
		if self.iop.server_id(raw_server).is_some() {
			self.iop.call(
				raw_server,
				ticket,
				rpc_number,
				read_le_u32(pkt, 36),
				&mut Env {
					ram: &mut self.iop_ram,
					ee: ram,
					disc: self.disc.as_ref(),
				},
			);
			return;
		}
		if sid == SID_LOADFILE && matches!(rpc_number, 0 | 6) {
			self.record_module_load(rpc_number, &args);
			match self.start_module(rpc_number, &args, &ticket, ram) {
				ModuleLoad::Started => return,
				ModuleLoad::NotFound => {
					self.post_sif0_rend(pkt, client_ptr, SIF_CMD_CALL, raw_server);
					self.queue_callback(client_ptr, ram);
					if recv_size >= 4 {
						write_ram_u32(ram, recv_ptr, KE_NOFILE);
					}
					if recv_size >= 8 {
						write_ram_u32(ram, recv_ptr.wrapping_add(4), 0);
					}
					return;
				}
				ModuleLoad::Answered => {}
			}
		}
		self.post_sif0_rend(pkt, client_ptr, SIF_CMD_CALL, raw_server);
		self.queue_callback(client_ptr, ram);

		match sid {
			SID_LOADFILE | SID_FILEIO if rpc_number == 0xFF => {
				// FILEIO 3.x also passes the EE buffer where asynchronous results are written.
				if sid == SID_FILEIO && args.len() >= 8 {
					self.fio_result_buffer = read_le_u32(&args, 0);
				}
				self.reply_library_version(recv_ptr, recv_size, ram);
			}
			SID_IOPHEAP => self.handle_iopheap(rpc_number, &args, recv_ptr, recv_size, ram),
			SID_LOADFILE => self.handle_loadfile(rpc_number, &args, recv_ptr, recv_size, ram),
			SID_CDVD_INIT | SID_CDVD_DISKREADY | SID_CDVD_DISKREADY_EXT => {
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 2); // SCECdComplete
				}
			}
			SID_CDVD_SCMD => {
				if rpc_number == 0x27 {
					// sceCdReadDvdDualInfo -> { result=1, on_dual, layer1_start }
					let layer1 = self.disc.as_ref().and_then(DiscImage::dvd_layer1_start);
					if recv_size >= 4 {
						write_ram_u32(ram, recv_ptr, 1);
					}
					if recv_size >= 8 {
						write_ram_u32(ram, recv_ptr.wrapping_add(4), u32::from(layer1.is_some()));
					}
					if recv_size >= 12 {
						write_ram_u32(ram, recv_ptr.wrapping_add(8), layer1.unwrap_or(0));
					}
				} else if recv_size >= 4 {
					let val = match rpc_number {
						0x03 => 0x14, // sceCdGetDiskType: SCECdPS2DVD
						0x04 => 0,    // sceCdGetError: SCECdErNO
						// sceCdStatus: SCECdStatPause, the drive at rest. 1 would mean the tray is open.
						0x0B | 0x0C => 0x0A,
						_ => 1,
					};
					write_ram_u32(ram, recv_ptr, val);
				}
			}
			SID_CDVD_NCMD => self.handle_cdvd_ncmd(rpc_number, &args, recv_ptr, recv_size, ram),
			SID_CDVD_SEARCHFILE => self.handle_cdvd_searchfile(&args, recv_ptr, recv_size, ram),
			SID_FILEIO => self.handle_fileio(rpc_number, &args, recv_ptr, recv_size, ram),
			SID_PADMAN | SID_PADMAN_OLD => {
				self.handle_padman(&args, recv_ptr, recv_size, ram);
			}
			// `libdbc` retries forever unless the module reports its own release.
			SID_DBCMAN if rpc_number == DBC_GET_VERSION => {
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, DBCMAN_VERSION);
				}
			}
			// `mcInit` reads `{result, mcserv release, mcman release}`.
			SID_MCMAN if rpc_number == MC_INIT => {
				if recv_size >= 12 {
					write_ram_u32(ram, recv_ptr, 0);
					write_ram_u32(ram, recv_ptr.wrapping_add(4), MCMAN_VERSION);
					write_ram_u32(ram, recv_ptr.wrapping_add(8), MCMAN_VERSION);
				}
			}
			_ => {
				if recv_size >= 4 {
					write_ram_u32(ram, recv_ptr, 1);
				}
			}
		}
	}

	/// Function 0xFF of the file services binds the client library to the IOP module of the same
	/// release, identified by its four-digit version text.
	fn reply_library_version(&mut self, recv_ptr: u32, recv_size: u32, ram: &mut [u8]) {
		if recv_size < 4 {
			return;
		}
		let version = *self
			.library_version
			.get_or_insert_with(|| find_library_version(ram));
		write_ram_bytes(ram, recv_ptr, &version);
		if recv_size >= 8 {
			write_ram_u32(ram, recv_ptr.wrapping_add(4), 0);
		}
	}

	fn handle_iopheap(
		&mut self,
		rpc_number: u32,
		args: &[u8],
		recv_ptr: u32,
		recv_size: u32,
		ram: &mut [u8],
	) {
		if recv_size < 4 {
			return;
		}
		let ret = match rpc_number {
			1 | 4 => self
				.iop
				.heap_allocate(read_le_u32(args, 0), Placement::Above(IOP_HEAP_START)),
			2 => {
				if self.iop.heap_free(read_le_u32(args, 0)) {
					0
				} else {
					u32::MAX
				}
			}
			// `SifLoadIopHeap`: `{address, path}`.
			3 => {
				let at = read_le_u32(args, 0) as usize & (IOP_RAM_SIZE - 1);
				match self.read_module(&extract_cstr(args, 4)) {
					Some(bytes) => {
						let length = bytes.len().min(IOP_RAM_SIZE - at);
						self.iop_ram[at..at + length].copy_from_slice(&bytes[..length]);
						self.disc_reads = self.disc_reads.saturating_add(1);
						0
					}
					None => u32::MAX,
				}
			}
			_ => 0,
		};
		write_ram_u32(ram, recv_ptr, ret);
	}

	fn handle_loadfile(
		&mut self,
		rpc_number: u32,
		args: &[u8],
		recv_ptr: u32,
		recv_size: u32,
		ram: &mut [u8],
	) {
		if rpc_number == 1 {
			// SifLoadElf: payload contains path at +8 (or +0); load ELF segments into EE RAM
			let path = {
				let p8 = extract_cstr(args, 8);
				if p8.is_empty() {
					extract_cstr(args, 0)
				} else {
					p8
				}
			};
			let clean = normalize_cdrom_path(&path);
			if let Some(disc) = &self.disc
				&& let Ok(bytes) = disc.read_file(&clean, 32 * 1024 * 1024)
				&& let Ok(elf) = ElfImage::parse(&bytes)
			{
				for seg in &elf.segments {
					let base = (seg.vaddr & 0x01FF_FFFF) as usize;
					let end = base.saturating_add(seg.data.len()).min(ram.len());
					if base < ram.len() {
						ram[base..end].copy_from_slice(&seg.data[..end - base]);
					}
				}
				self.disc_reads = self.disc_reads.saturating_add(1);
				if recv_size >= 8 {
					write_ram_u32(ram, recv_ptr, elf.entry);
					write_ram_u32(ram, recv_ptr.wrapping_add(4), 0);
				}
				return;
			}
			if recv_size >= 4 {
				write_ram_u32(ram, recv_ptr, 0);
			}
		} else {
			// SifLoadModule / SifLoadModuleBuffer: return positive synthetic module ID
			let id = self.next_mod_id;
			self.next_mod_id = self.next_mod_id.saturating_add(1);
			if recv_size >= 4 {
				write_ram_u32(ram, recv_ptr, id);
			}
			if recv_size >= 8 {
				write_ram_u32(ram, recv_ptr.wrapping_add(4), 0);
			}
		}
	}

	fn record_module_load(&mut self, rpc_number: u32, args: &[u8]) {
		if self.module_loads.len() < 64 {
			self.module_loads.push(if rpc_number == 0 {
				extract_cstr(args, 8)
			} else {
				format!("@{:08X}", read_le_u32(args, 0))
			});
		}
	}

	/// A file of the disc small enough to be a module.
	fn read_module(&self, path: &str) -> Option<Vec<u8>> {
		let disc = self.disc.as_ref()?;
		disc.read_file(&normalize_cdrom_path(path), MAX_MODULE).ok()
	}

	/// `SifLoadModule` (function 0) and `SifLoadModuleBuffer` (6): loads and starts a game's
	/// own module on the IOP. Returns [`ModuleLoad::Answered`] for `rom0:` and modules the
	/// runtime stands in for, [`ModuleLoad::NotFound`] when a file path is absent from the disc
	/// (e.g. `host0:` or DevKit overrides), and [`ModuleLoad::Started`] when queued on the IOP.
	fn start_module(
		&mut self,
		rpc_number: u32,
		args: &[u8],
		ticket: &Ticket,
		ram: &mut [u8],
	) -> ModuleLoad {
		// `{address or result, argument length, path[252], arguments[252]}`; a buffer load
		// keeps the length in the second word, a file load in the first.
		let (bytes, path, length) = if rpc_number == 0 {
			let path = extract_cstr(args, 8);
			if is_rom_module_path(&path) {
				return ModuleLoad::Answered;
			}
			if is_host_module_path(&path) {
				return ModuleLoad::NotFound;
			}
			let Some(bytes) = self.read_module(&path) else {
				return ModuleLoad::NotFound;
			};
			(bytes, path, read_le_u32(args, 0))
		} else {
			let at = read_le_u32(args, 0) as usize & (IOP_RAM_SIZE - 1);
			(
				self.iop_ram[at..].to_vec(),
				String::new(),
				read_le_u32(args, 4),
			)
		};
		let Ok(image) = IrxImage::parse(&bytes) else {
			return ModuleLoad::NotFound;
		};
		if is_answered(&image.name, &path) {
			return ModuleLoad::Answered;
		}
		let from = args.len().min(260);
		let to = from
			.saturating_add(length.min(252) as usize)
			.min(args.len());
		let id = self.next_mod_id.cast_signed();
		self.next_mod_id = self.next_mod_id.saturating_add(1);
		self.iop.load(
			image,
			id,
			path,
			args[from..to].to_vec(),
			Some(ticket.clone()),
			&mut Env {
				ram: &mut self.iop_ram,
				ee: ram,
				disc: self.disc.as_ref(),
			},
		);
		ModuleLoad::Started
	}

	fn handle_padman(&mut self, args: &[u8], recv_ptr: u32, recv_size: u32, ram: &mut [u8]) {
		// `padPortOpen` is `{command, port, slot, unused, area}`: only it names a buffer,
		// which the IOP then writes to every frame.
		if matches!(read_le_u32(args, 0), PAD_CMD_OPEN | PAD_CMD_OPEN_OLD) {
			let area = read_le_u32(args, 16);
			if (0x0001_0000..0x0200_0000).contains(&area)
				&& area.trailing_zeros() >= 6
				&& !self.pad_dma_buffers.contains(&area)
				&& self.pad_dma_buffers.len() < 4
			{
				self.pad_dma_buffers.push(area);
			}
		}
		if recv_size >= 4 {
			write_ram_u32(ram, recv_ptr, 1);
		}
		// The request buffer is also the reply buffer, with the result in its fourth word.
		let result = match read_le_u32(args, 0) {
			PAD_CMD_OPEN | PAD_CMD_OPEN_OLD | PAD_CMD_INIT => 1,
			PAD_CMD_GET_VERSION => PADMAN_VERSION,
			_ => return,
		};
		if recv_size >= 16 {
			write_ram_u32(ram, recv_ptr.wrapping_add(12), result);
		}
	}

	fn handle_cdvd_ncmd(
		&mut self,
		rpc_number: u32,
		args: &[u8],
		recv_ptr: u32,
		recv_size: u32,
		ram: &mut [u8],
	) {
		if rpc_number == 1 && args.len() >= 12 {
			let lsn = read_le_u32(args, 0);
			let sectors = read_le_u32(args, 4).min(4096);
			let dst_ptr = read_le_u32(args, 8);
			let phys = (dst_ptr & 0x01FF_FFFF) as usize;
			let byte_len = (sectors as usize).saturating_mul(2048);
			if let Some(disc) = &self.disc
				&& phys < ram.len()
				&& byte_len > 0
			{
				let end = phys.saturating_add(byte_len).min(ram.len());
				if disc.read_sectors(lsn, sectors, &mut ram[phys..end]).is_ok() {
					self.disc_reads = self.disc_reads.saturating_add(1);
				}
			}
		}
		if recv_size >= 4 {
			// 0x0E is sceCdNCmdDiskReady, which answers SCECdComplete.
			write_ram_u32(ram, recv_ptr, if rpc_number == 0x0E { 2 } else { 1 });
		}
	}

	fn handle_cdvd_searchfile(&self, args: &[u8], recv_ptr: u32, recv_size: u32, ram: &mut [u8]) {
		let request = SearchRequest::parse(args);
		let found = self.locate_disc_file(&request.path);
		if let Some((lsn, size)) = found {
			request.write_entry(lsn, size, ram);
		}
		if recv_size >= 4 {
			write_ram_u32(ram, recv_ptr, u32::from(found.is_some()));
		}
	}

	/// Runs one `FILEIO` function. A plain call answers with the function's result. Libraries of
	/// release 2.5 and later prefix the arguments with `{semaphore, result pointer, result size}`:
	/// the reply only acknowledges the request, the IOP writes the result through the pointer, and
	/// command `0x8000_0011` wakes the caller through the buffer passed to function `0xFF`.
	fn handle_fileio(
		&mut self,
		rpc_number: u32,
		args: &[u8],
		recv_ptr: u32,
		recv_size: u32,
		ram: &mut [u8],
	) {
		let asynchronous = self.fio_result_buffer != 0 && args.len() > FIO_ASYNC_HEADER;
		// The prefixed form of `open` carries `{flags, mode, path}`, the plain one `{mode, path}`.
		let (body, path_offset) = if asynchronous {
			(&args[FIO_ASYNC_HEADER..], 8)
		} else {
			(args, 4)
		};
		let result = self.run_fileio(rpc_number, body, path_offset, ram);
		if recv_size >= 4 {
			let reply = if asynchronous { 1 } else { result };
			write_ram_u32(ram, recv_ptr, reply);
		}
		if asynchronous {
			let result_ptr = read_le_u32(args, 4);
			if result_ptr != 0 && read_le_u32(args, 8) >= 4 {
				write_ram_u32(ram, result_ptr, result);
			}
			let mut data = [0u8; 20];
			data[0..12].copy_from_slice(&args[0..12]);
			data[16..20].copy_from_slice(&result.to_le_bytes());
			data[8..12].copy_from_slice(&4u32.to_le_bytes());
			let mut command = [0u8; 48];
			command[0..4].copy_from_slice(&24u32.to_le_bytes());
			command[8..12].copy_from_slice(&SIF_CMD_FILEIO_DONE.to_le_bytes());
			self.queue_sif0_with_data(
				command.to_vec(),
				Some((self.fio_result_buffer, data.to_vec())),
			);
		}
	}

	/// `open`: returns the new descriptor, or `-1` when the file does not exist or the table is
	/// full. A relative path fails, as there is no current directory to start from. One title
	/// probes with such a path and builds wrong names from it when the probe succeeds.
	fn open_file(&mut self, path: &str) -> u32 {
		if !path.contains(':') && !path.starts_with(['\\', '/']) {
			return u32::MAX;
		}
		let file = if path.starts_with("rom0:ROMVER") {
			Some(OpenFile::memory(ROM_VERSION))
		} else {
			self.locate_disc_file(path)
				.map(|(lsn, size)| OpenFile::disc(lsn, size))
		};
		let Some(file) = file else {
			return u32::MAX;
		};
		// The IOP hands out the lowest free descriptor; libraries index small tables.
		let Some(id) = (0..MAX_OPEN_FILES).find(|id| !self.open_files.contains_key(id)) else {
			return u32::MAX;
		};
		self.open_files.insert(id, file);
		id.cast_unsigned()
	}

	#[allow(clippy::cast_sign_loss, clippy::cast_possible_wrap)]
	fn run_fileio(
		&mut self,
		rpc_number: u32,
		args: &[u8],
		path_offset: usize,
		ram: &mut [u8],
	) -> u32 {
		let fd = read_le_u32(args, 0) as i32;
		match rpc_number {
			0 => {
				let path = extract_cstr(args, path_offset);
				let result = self.open_file(&path);
				if self.open_trace.len() >= 12 {
					self.open_trace.remove(0);
				}
				let name: String = path.chars().take(48).collect();
				self.open_trace
					.push(format!("{name} = {}", result.cast_signed()));
				result
			}
			1 => {
				self.open_files.remove(&fd);
				0
			}
			2 => {
				// fioRead: +0 fd, +4 dst_ptr, +8 size
				let dst = (read_le_u32(args, 4) & 0x01FF_FFFF) as usize;
				let len = read_le_u32(args, 8) as usize;
				let end = dst.saturating_add(len).min(ram.len());
				let (Some(file), Some(target)) =
					(self.open_files.get_mut(&fd), ram.get_mut(dst..end))
				else {
					return u32::MAX;
				};
				let read = file.read(self.disc.as_ref(), target);
				if read > 0 {
					self.disc_reads = self.disc_reads.saturating_add(1);
				}
				u32::try_from(read).unwrap_or(0)
			}
			// fioWrite: the disc is read-only; report the bytes as written
			3 => read_le_u32(args, 8),
			4 => {
				// fioLseek: +0 fd, +4 offset, +8 whence
				let off = read_le_u32(args, 4) as i32;
				let whence = read_le_u32(args, 8);
				let Some(file) = self.open_files.get_mut(&fd) else {
					return u32::MAX;
				};
				let base = match whence {
					1 => i64::try_from(file.cursor).unwrap_or(0),
					2 => i64::try_from(file.size).unwrap_or(0),
					_ => 0,
				};
				let next = base.saturating_add(i64::from(off)).max(0);
				file.cursor = usize::try_from(next).unwrap_or(file.size).min(file.size);
				u32::try_from(file.cursor).unwrap_or(0)
			}
			_ => 0,
		}
	}

	/// Feeds the live `DualShock 2` controller snapshot to both the IOP `SIO2` peripheral
	/// (for game-loaded `SIO2MAN`/`PADMAN`/`DBCMAN` drivers) and any HLE `PADMAN` DMA buffers.
	pub fn write_pad_state(&mut self, ram: &mut [u8], port: usize, ds2: DualShock2State) {
		self.iop.set_pad_state(port, true, ds2);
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
		write_ram_bytes(ram, buf_addr, &packet);
		write_ram_bytes(ram, buf_addr.wrapping_add(128), &packet);
	}

	/// Updates whether `port` (`0..=1`) has a `DualShock 2` attached on `SIO2` and its state.
	pub fn sync_pad_port(
		&mut self,
		ram: &mut [u8],
		port: usize,
		connected: bool,
		ds2: DualShock2State,
	) {
		self.iop.set_pad_state(port, connected, ds2);
		if connected || port == 0 {
			self.write_pad_state(ram, port, ds2);
		}
	}

	fn locate_disc_file(&self, raw_path: &str) -> Option<(u32, u32)> {
		let disc = self.disc.as_ref()?;
		let clean = normalize_cdrom_path(raw_path);
		disc.locate_file(&clean).ok()
	}
}

/// The `SIF_CMD_REND` packet that completes `request`.
///
/// Layout: 16-byte command header, then `rec_id`, `pkt_addr`, `rpc_id`, `client`, `cid`,
/// `server`, `buf`, `cbuf`.
fn rend_packet(
	request: &[u8],
	client_ptr: u32,
	command: u32,
	server: u32,
	[buffer, cancel]: [u32; 2],
) -> [u8; 48] {
	let words = [
		48,
		0,
		SIF_CMD_REND,
		0,
		read_le_u32(request, 16),
		read_le_u32(request, 20),
		read_le_u32(request, 24),
		client_ptr,
		command,
		server,
		buffer,
		cancel,
	];
	let mut rend = [0u8; 48];
	for (slot, word) in rend.as_chunks_mut::<4>().0.iter_mut().zip(words) {
		*slot = word.to_le_bytes();
	}
	rend
}

/// Services provided by the controller/SIO2 module stack (`PADMAN`, `DBCMAN`, `DS2`).
const fn is_pad_service(sid: u32) -> bool {
	matches!(sid, SID_PADMAN | SID_PADMAN_OLD | 0x8000_0101 | SID_DBCMAN)
}

/// Services the runtime answers itself, so a bind to one never has to wait for a module.
const fn is_known_service(sid: u32) -> bool {
	matches!(
		sid,
		SID_FILEIO
			| SID_IOPHEAP
			| SID_LOADFILE
			| SID_PADMAN
			| SID_PADMAN_OLD
			| 0x8000_0101
			| SID_MCMAN
			| SID_CDVD_INIT
			| SID_CDVD_SCMD
			| SID_CDVD_NCMD
			| SID_CDVD_SEARCHFILE
			| SID_CDVD_DISKREADY
			| SID_CDVD_DISKREADY_EXT
			| SID_DBCMAN
	)
}

/// `sceCdSearchFile` request: the caller's `sceCdlFILE` (`lsn`, `size`, `name[16]`, `date[8]` and,
/// in newer libraries, `flag`), a 256-byte path, then the EE address the IOP fills in.
struct SearchRequest {
	path: String,
	entry_size: usize,
	destination: u32,
}

impl SearchRequest {
	fn parse(args: &[u8]) -> Self {
		let entry_size = if args.len() >= 296 { 36 } else { 32 };
		Self {
			path: extract_cstr(args, entry_size),
			entry_size,
			destination: read_le_u32(args, entry_size + 256),
		}
	}

	fn write_entry(&self, lsn: u32, size: u32, ram: &mut [u8]) {
		if self.destination == 0 {
			return;
		}
		let file_name = self
			.path
			.rsplit(['\\', '/', ':'])
			.next()
			.unwrap_or_default();
		let name_len = file_name.len().min(15);
		let mut entry = [0u8; 36];
		entry[0..4].copy_from_slice(&lsn.to_le_bytes());
		entry[4..8].copy_from_slice(&size.to_le_bytes());
		entry[8..8 + name_len].copy_from_slice(&file_name.as_bytes()[..name_len]);
		write_ram_bytes(ram, self.destination, &entry[..self.entry_size]);
	}
}

/// Path on the disc as `reforgeon-disc` resolves it: `/`-separated, without the drive prefix or
/// the ISO 9660 version.
fn normalize_cdrom_path(raw: &str) -> String {
	let path = raw.trim();
	let stripped = ["cdrom0:", "cdrom:"]
		.iter()
		.find_map(|drive| {
			let (head, rest) = path.split_at_checked(drive.len())?;
			head.eq_ignore_ascii_case(drive).then_some(rest)
		})
		.unwrap_or(path);
	let no_ver = stripped.split(';').next().unwrap_or(stripped);
	no_ver.replace('\\', "/").trim_start_matches('/').to_owned()
}

fn is_rom_module_path(raw: &str) -> bool {
	let trimmed = raw.trim();
	trimmed
		.get(..5)
		.is_some_and(|prefix| prefix.eq_ignore_ascii_case("rom0:"))
		|| trimmed
			.get(..4)
			.is_some_and(|prefix| prefix.eq_ignore_ascii_case("rom:"))
}

fn is_host_module_path(raw: &str) -> bool {
	let trimmed = raw.trim();
	trimmed
		.get(..5)
		.is_some_and(|prefix| prefix.eq_ignore_ascii_case("host:"))
		|| trimmed
			.get(..6)
			.is_some_and(|prefix| prefix.eq_ignore_ascii_case("host0:"))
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

/// Release of the Sony libraries linked into the running program, read from the version tags they
/// embed (`PsIIlibkernl3000`, `PsIIlibcdvd 3100`). The `libkernl` tag wins when present.
fn find_library_version(ram: &[u8]) -> [u8; 4] {
	let mut fallback = None;
	for (start, _) in ram.windows(7).enumerate().filter(|(_, w)| *w == b"PsIIlib") {
		let tag = &ram[start..ram.len().min(start + 20)];
		let Some(digits) = tag
			.get(7..)
			.and_then(|rest| rest.windows(4).find(|w| w.iter().all(u8::is_ascii_digit)))
		else {
			continue;
		};
		let version = [digits[0], digits[1], digits[2], digits[3]];
		if tag.starts_with(b"PsIIlibkernl") {
			return version;
		}
		fallback.get_or_insert(version);
	}
	fallback.unwrap_or(*b"3000")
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
			normalize_cdrom_path("CDROM0:\\DATA\\MENU.BIN;1"),
			"DATA/MENU.BIN"
		);
		assert_eq!(normalize_cdrom_path("cdrom:/DATA/A.B"), "DATA/A.B");
	}

	/// An ISO 9660 image holding `DATA/MENU.BIN` with the four bytes `MENU` at sector 20.
	fn disc_with_a_subdirectory() -> Vec<u8> {
		fn both(value: u32) -> [u8; 8] {
			let mut out = [0; 8];
			out[..4].copy_from_slice(&value.to_le_bytes());
			out[4..].copy_from_slice(&value.to_be_bytes());
			out
		}
		fn record(name: &[u8], lba: u32, size: u32, flags: u8) -> Vec<u8> {
			let mut out = vec![0u8; (33 + name.len()).next_multiple_of(2)];
			out[0] = u8::try_from(out.len()).unwrap();
			out[2..10].copy_from_slice(&both(lba));
			out[10..18].copy_from_slice(&both(size));
			out[25] = flags;
			out[32] = u8::try_from(name.len()).unwrap();
			out[33..33 + name.len()].copy_from_slice(name);
			out
		}
		let mut iso = vec![0u8; 21 * 2048];
		let mut put = |sector: usize, at: usize, bytes: &[u8]| {
			iso[sector * 2048 + at..][..bytes.len()].copy_from_slice(bytes);
		};
		put(16, 0, b"\x01CD001\x01");
		put(16, 80, &both(21));
		put(16, 128, &[0, 8, 8, 0]);
		put(16, 156, &record(&[0], 18, 2048, 2));
		put(17, 0, b"\xFFCD001\x01");
		put(18, 0, &record(b"DATA", 19, 2048, 2));
		put(19, 0, &record(b"MENU.BIN;1", 20, 4, 0));
		put(20, 0, b"MENU");
		iso
	}

	#[test]
	fn files_in_subdirectories_open_and_read() {
		let path = std::env::temp_dir().join(format!("reforgeon-sif-{}.iso", std::process::id()));
		std::fs::write(&path, disc_with_a_subdirectory()).unwrap();
		let mut sif = SifState::new();
		sif.attach_disc(DiscImage::open(&path, &reforgeon_disc::DiscLimits::default()).unwrap());
		let mut ram = vec![0u8; 4096];

		let mut open = words(&[1]);
		open.extend_from_slice(b"cdrom0:\\DATA\\MENU.BIN;1\0");
		let fd = sif.run_fileio(0, &open, 4, &mut ram);
		assert_eq!(fd, 0);
		assert_eq!(sif.run_fileio(2, &words(&[fd, 0x100, 16]), 4, &mut ram), 4);
		assert_eq!(&ram[0x100..0x104], b"MENU");
		assert_eq!(sif.locate_disc_file("\\data\\menu.bin;1"), Some((20, 4)));
		// `open` also takes a rooted path without a device, but not a relative one.
		for (path, fd) in [
			(&b"\\DATA\\MENU.BIN\0"[..], 1),
			(b"DATA/MENU.BIN\0", u32::MAX),
		] {
			let mut open = words(&[1]);
			open.extend_from_slice(path);
			assert_eq!(sif.run_fileio(0, &open, 4, &mut ram), fd);
		}

		drop(sif);
		std::fs::remove_file(&path).unwrap();
	}

	#[test]
	fn search_file_fills_the_entry_the_request_points_at() {
		let mut args = vec![0u8; 300];
		args[36..50].copy_from_slice(b"\\IMAGE1.CVM;1\0");
		args[292..296].copy_from_slice(&0x0010_0000u32.to_le_bytes());
		let request = SearchRequest::parse(&args);
		assert_eq!(request.path, "\\IMAGE1.CVM;1");

		let mut ram = vec![0xAAu8; 2 * 1024 * 1024];
		request.write_entry(850_987, 4096, &mut ram);
		assert_eq!(read_le_u32(&ram, 0x0010_0000), 850_987);
		assert_eq!(read_le_u32(&ram, 0x0010_0004), 4096);
		assert_eq!(&ram[0x0010_0008..0x0010_0016], b"IMAGE1.CVM;1\0\0");
		assert_eq!(ram[0x0010_0024], 0xAA, "nothing past the structure");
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

		sif.sys_regs[1] = 0x0012_0000;
		sif.receive_ee_qwords(&qws, &mut ram);
		assert_eq!(sif.rpc_binds, 1);
		let handle = read_le_u32(&ram, 0x0010_0024);
		assert_ne!(handle, 0);

		// The reply names the client and the server where the guest's handler reads them.
		assert!(sif.deliver_sif0_reply(&mut ram));
		assert_eq!(read_le_u32(&ram, 0x0012_0008), SIF_CMD_REND);
		assert_eq!(read_le_u32(&ram, 0x0012_001C), 0x0010_0000);
		assert_eq!(read_le_u32(&ram, 0x0012_0020), SIF_CMD_BIND);
		assert_eq!(read_le_u32(&ram, 0x0012_0024), handle);
		assert!(!sif.has_sif0_reply());
	}

	#[test]
	fn only_opening_a_port_registers_the_pad_area_it_names() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		// An actuator request that happens to carry an aligned address.
		rpc(&mut sif, &mut ram, SID_PADMAN, 1, &[0x06, 0x0020_0040]);
		assert_eq!(sif.pad_dma_buffers, Vec::<u32>::new());
		let reply = rpc(
			&mut sif,
			&mut ram,
			SID_PADMAN,
			1,
			&[1, 0, 0, 0x0030_0000, 0x0020_0000],
		);
		assert_eq!(reply[3], 1);
		rpc(
			&mut sif,
			&mut ram,
			SID_PADMAN_OLD,
			1,
			&[0x8000_0100, 1, 0, 0, 0x0021_0000],
		);
		assert_eq!(sif.pad_dma_buffers, [0x0020_0000, 0x0021_0000]);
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

	fn words(values: &[u32]) -> Vec<u8> {
		values.iter().flat_map(|w| w.to_le_bytes()).collect()
	}

	#[test]
	fn asynchronous_fileio_writes_the_result_before_raising_its_command() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		sif.sys_regs[1] = 0x0012_0000;
		sif.fio_result_buffer = 0x0013_0000;
		// {semaphore 9, result pointer, size 4} then open(flags, mode, "rom0:ROMVER").
		let mut open = words(&[9, 0x0010_0000, 4, 1, 0]);
		open.extend_from_slice(b"rom0:ROMVER\0");
		ram[0x0010_0000..0x0010_0004].fill(0xAA);
		sif.handle_fileio(0, &open, 0x0014_0000, 4, &mut ram);

		assert_eq!(read_le_u32(&ram, 0x0014_0000), 1, "request accepted");
		let fd = read_le_u32(&ram, 0x0010_0000);
		assert_eq!(fd, 0, "the lowest free descriptor, through the pointer");
		assert!(sif.deliver_sif0_reply(&mut ram));
		assert_eq!(read_le_u32(&ram, 0x0012_0008), SIF_CMD_FILEIO_DONE);
		assert_eq!(read_le_u32(&ram, 0x0013_0000), 9);
		assert_eq!(read_le_u32(&ram, 0x0013_0004), 0x0010_0000);
		assert_eq!(read_le_u32(&ram, 0x0013_0010), fd);

		// Every later function takes the descriptor as its first argument after the prefix.
		let size = u32::try_from(ROM_VERSION.len()).unwrap();
		let call = |sif: &mut SifState, ram: &mut Vec<u8>, number, args: &[u32]| {
			let mut packet = words(&[9, 0x0010_0000, 4]);
			packet.extend(words(args));
			sif.handle_fileio(number, &packet, 0x0014_0000, 4, ram);
			read_le_u32(ram, 0x0010_0000)
		};
		assert_eq!(call(&mut sif, &mut ram, 4, &[fd, 0, 2]), size, "seek end");
		assert_eq!(call(&mut sif, &mut ram, 4, &[fd, 0, 0]), 0, "seek start");
		assert_eq!(call(&mut sif, &mut ram, 2, &[fd, 0x0015_0000, 16]), size);
		assert_eq!(&ram[0x0015_0000..0x0015_0006], b"0160AC");
		assert_eq!(call(&mut sif, &mut ram, 1, &[fd]), 0);
		assert!(sif.open_files.is_empty());
	}

	/// Calls function `number` of service `sid` and returns the first four words of the reply.
	fn rpc(sif: &mut SifState, ram: &mut [u8], sid: u32, number: u32, request: &[u32]) -> [u32; 4] {
		let packet = words(&[
			64,
			0,
			SIF_CMD_CALL,
			0,
			0,
			0,
			0,
			0x0010_0000,
			number,
			0,
			0x0014_0000,
			128,
			0,
			sid,
		]);
		sif.last_send_payload = words(request);
		sif.handle_rpc_call(&packet, ram);
		std::array::from_fn(|i| read_le_u32(ram, 0x0014_0000 + i * 4))
	}

	#[test]
	fn module_version_queries_report_releases_the_libraries_accept() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		assert_eq!(
			rpc(&mut sif, &mut ram, SID_DBCMAN, 0x8000_1363, &[0])[0],
			0x0310
		);
		assert_eq!(rpc(&mut sif, &mut ram, SID_PADMAN, 1, &[0x12])[3], 0x0400);
		assert_eq!(rpc(&mut sif, &mut ram, SID_PADMAN, 1, &[0x10])[3], 1);
		let [result, mcserv, mcman, _] = rpc(&mut sif, &mut ram, SID_MCMAN, 0xFE, &[0]);
		assert_eq!(result, 0);
		assert!(mcserv > 0x0205 && mcman > 0x0206, "{mcserv:X} {mcman:X}");
	}

	#[test]
	fn both_disk_ready_servers_answer_complete() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		for sid in [SID_CDVD_DISKREADY, SID_CDVD_DISKREADY_EXT] {
			ram[0x0014_0000..0x0014_0004].fill(0);
			assert_eq!(rpc(&mut sif, &mut ram, sid, 0, &[0])[0], 2, "0x{sid:08X}");
		}
	}

	#[test]
	fn drive_status_reports_a_closed_tray() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		assert_eq!(rpc(&mut sif, &mut ram, SID_CDVD_SCMD, 0x0C, &[])[0], 0x0A);
	}

	#[test]
	fn plain_fileio_answers_with_the_result() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		let mut open = words(&[1]);
		open.extend_from_slice(b"rom0:ROMVER\0");
		ram[0x0014_0000..0x0014_0004].fill(0xAA);
		sif.handle_fileio(0, &open, 0x0014_0000, 4, &mut ram);
		assert_eq!(read_le_u32(&ram, 0x0014_0000), 0);
		assert!(!sif.has_sif0_reply());
	}

	#[test]
	fn library_version_comes_from_the_program_tags_preferring_libkernl() {
		let mut ram = vec![0u8; 4096];
		assert_eq!(&find_library_version(&ram), b"3000");
		ram[100..116].copy_from_slice(b"PsIIlibcdvd 3100");
		assert_eq!(&find_library_version(&ram), b"3100");
		ram[200..216].copy_from_slice(b"PsIIlibkernl2800");
		assert_eq!(&find_library_version(&ram), b"2800");
	}

	#[test]
	fn a_large_transfer_reaches_iop_memory_whole() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		ram[0x0010_0000..0x001A_0000].fill(0x5A);
		for (offset, word) in [(0, 0x0010_0000), (4, 0x0008_0000), (8, 0x000A_0000)] {
			write_ram_u32(&mut ram, 0x1000 + offset, word);
		}
		sif.execute_sif_set_dma(0x1000, 1, &mut ram);
		assert_eq!(sif.iop_ram[0x0008_0000], 0x5A);
		assert_eq!(sif.iop_ram[0x0011_FFFF], 0x5A, "the last byte of 640 KiB");
		assert_eq!(sif.iop_ram[0x0012_0000], 0);
	}

	#[test]
	fn sif_set_dma_two_descriptor_rpc_passes_send_payload_to_iopheap() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 32 * 1024 * 1024];
		// sdd[0]: send_buf at 0x0010_0000 containing requested size 0x4000
		write_ram_u32(&mut ram, 0x0010_0000, 0x4000);
		// sdd[1]: SifRpcCallPkt_t at 0x0010_0100 calling SID_IOPHEAP rpc 1 (alloc) -> recv at 0x0010_0200
		write_ram_u32(&mut ram, 0x0010_0108, SIF_CMD_CALL);
		write_ram_u32(&mut ram, 0x0010_011C, 0x0010_0300); // client
		write_ram_u32(&mut ram, 0x0010_0120, 1); // rpc_number = 1 (alloc)
		write_ram_u32(&mut ram, 0x0010_0124, 4); // send_size
		write_ram_u32(&mut ram, 0x0010_0128, 0x0010_0200); // receive
		write_ram_u32(&mut ram, 0x0010_012C, 4); // recv_size
		write_ram_u32(&mut ram, 0x0010_0134, SID_IOPHEAP); // server (direct SID or bound handle)
		// Descriptor array at 0x0010_0400 (2 descriptors)
		write_ram_u32(&mut ram, 0x0010_0400, 0x0010_0000); // src0
		write_ram_u32(&mut ram, 0x0010_0404, 0x0002_0000); // dst0 (IOP RAM)
		write_ram_u32(&mut ram, 0x0010_0408, 16); // size0
		write_ram_u32(&mut ram, 0x0010_0410, 0x0010_0100); // src1
		write_ram_u32(&mut ram, 0x0010_0414, 0x0001_0000); // dst1
		write_ram_u32(&mut ram, 0x0010_0418, 64); // size1

		sif.execute_sif_set_dma(0x0010_0400, 2, &mut ram);
		assert_eq!(sif.rpc_calls, 1);
		let alloc_ptr = read_le_u32(&ram, 0x0010_0200);
		assert_eq!(alloc_ptr, 0x0008_0000);
		assert_eq!(read_le_u32(&sif.iop_ram, 0x0002_0000), 0x4000);
	}

	#[test]
	fn absent_non_rom_module_returns_ke_nofile_while_rom0_succeeds() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];

		let mut missing = vec![0u8; 512];
		missing[8..39].copy_from_slice(b"cdrom0:\\MODULES\\IGFILEIO.IRX;1\0");
		sif.last_send_payload = missing;
		let pkt = words(&[
			64,
			0,
			SIF_CMD_CALL,
			0,
			0,
			0,
			0,
			0x0010_0000,
			0,
			0,
			0x0014_0000,
			8,
			0,
			SID_LOADFILE,
		]);
		sif.handle_rpc_call(&pkt, &mut ram);
		assert_eq!(read_le_u32(&ram, 0x0014_0000), KE_NOFILE);

		let mut host = vec![0u8; 512];
		host[8..37].copy_from_slice(b"host0:IOPModules/SIO2MAN.IRX\0");
		sif.last_send_payload = host;
		sif.handle_rpc_call(&pkt, &mut ram);
		assert_eq!(read_le_u32(&ram, 0x0014_0000), KE_NOFILE);

		let mut rom = vec![0u8; 512];
		rom[8..21].copy_from_slice(b"rom0:SIO2MAN\0");
		sif.last_send_payload = rom;
		sif.handle_rpc_call(&pkt, &mut ram);
		assert_eq!(read_le_u32(&ram, 0x0014_0000), 1);
	}

	#[test]
	fn sn_debugger_service_reports_unbound_and_dual_info_reports_layer1() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		sif.sys_regs[1] = 0x0012_0000;
		let bind = words(&[
			48,
			0,
			SIF_CMD_BIND,
			0,
			0,
			0,
			0,
			0x0010_0000,
			SID_SN_DEBUGGER,
		]);
		sif.handle_rpc_bind(&bind, &mut ram);
		assert_eq!(read_le_u32(&ram, 0x0010_0024), 0);

		// Without a dual-layer disc attached, sceCdReadDvdDualInfo returns {1, 0, 0}.
		let reply = rpc(&mut sif, &mut ram, SID_CDVD_SCMD, 0x27, &[]);
		assert_eq!([reply[0], reply[1], reply[2]], [1, 0, 0]);
	}

	#[test]
	fn sif_reset_and_init_restore_iop_cmd_buffer_and_notify_ee_subaddr() {
		let mut sif = SifState::new();
		let mut ram = vec![0u8; 4 * 1024 * 1024];
		sif.sys_regs[0] = 0;

		let reset = words(&[24, 0, SIF_CMD_RESET, 0, 0, 0]);
		sif.process_sif_packet(&reset, &mut ram);
		assert_eq!(sif.sys_regs[0], IOP_CMD_BUFFER);

		let init = words(&[24, 0, SIF_CMD_INIT, 0, 0x0012_0000, 0]);
		sif.process_sif_packet(&init, &mut ram);
		assert_eq!(sif.sys_regs[1], 0x0012_0000);

		assert!(sif.deliver_sif0_reply(&mut ram));
		assert_eq!(read_le_u32(&ram, 0x0012_0008), SIF_CMD_CHANGE_SADDR);
		assert_eq!(read_le_u32(&ram, 0x0012_0010), IOP_CMD_BUFFER);

		assert!(sif.deliver_sif0_reply(&mut ram));
		assert_eq!(read_le_u32(&ram, 0x0012_0008), SIF_CMD_SET_SREG);
		assert_eq!(read_le_u32(&ram, 0x0012_0010), 0);
		assert_eq!(read_le_u32(&ram, 0x0012_0014), 1);
	}
}
