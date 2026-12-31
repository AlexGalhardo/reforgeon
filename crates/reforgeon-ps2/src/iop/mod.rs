//! The second processor of the console: the I/O processor that runs a game's own modules.
//!
//! The modules' code is interpreted ([`cpu`]); the kernel libraries they import are answered
//! in Rust, by library name and ordinal. An import nothing implements is recorded and reported
//! as failed, never silently accepted.

#[cfg(test)]
pub(crate) mod asm;
pub(crate) mod bus;
mod cdvd;
mod clib;
pub(crate) mod cpu;
mod intr;
pub mod irx;
pub(crate) mod memory;
mod sifcmd;
mod sio2;
mod sync;
#[cfg(test)]
pub(crate) mod test_module;
#[cfg(test)]
mod tests;
mod thread;

use std::collections::{BTreeMap, VecDeque};

use reforgeon_disc::DiscImage;
use reforgeon_input::DualShock2State;

use bus::{
	Bus, DMA_CH_SIO2_IN, DMA_CH_SIO2_OUT, DMA_CH_SPU2_CORE0, DMA_CH_SPU2_CORE1, DMA_CHANNELS, Io,
};
use cpu::{Cpu, Exit};
use irx::IrxImage;
use memory::{Allocator, Placement};

/// EE clock cycles per IOP cycle.
pub(crate) const EE_CYCLES_PER_CYCLE: u64 = 8;
/// IOP clock in Hz, the unit of the kernel's system time.
const CLOCK_HZ: u64 = 36_864_000;
/// IOP cycles per 48 kHz sample.
const CYCLES_PER_SAMPLE: u64 = CLOCK_HZ / 48_000;
/// Cycles a busy IOP is left behind the EE before it runs: about 14 microseconds.
const SLICE: u64 = 512;
/// Samples the SPU2 is advanced by at a time.
const SAMPLE_BATCH: u64 = 64;
/// Longest a module's start routine may run before the loader stops waiting for it.
const START_LIMIT: u64 = 4 * CLOCK_HZ;
/// How long after a start the module's threads may still be registering their services.
const SETTLE_TIME: u64 = CLOCK_HZ / 4;
const MAX_QUEUED_LOADS: usize = 32;
const MAX_STUBS: usize = 8192;
const MAX_MESSAGES: usize = 24;
const STACK_SIZE: u32 = 0x4000;
const START_PRIORITY: u32 = 8;

/// Return addresses in kernel memory, each holding one reserved instruction.
const TRAMPOLINES: u32 = 0x0800;
const RETURN_THREAD: u32 = 0;
const RETURN_MODULE: u32 = 1;
const RETURN_INTERRUPT: u32 = 2;
const RETURN_RPC: u32 = 3;
const RETURN_EXEC: u32 = 4;
const TRAMPOLINE_COUNT: u32 = 5;
/// Kernel entry numbers from here name a trampoline, not an import.
const TRAMPOLINE_CODE: u32 = 0x0200_0000;

const fn trampoline(which: u32) -> u32 {
	TRAMPOLINES + which * 4
}

/// Modules the runtime answers for itself, so their own code is not started.
const ANSWERED_MODULES: &[&str] = &[
	"mcman",
	"xmcman",
	"mcman_cex",
	"mcserv",
	"xmcserv",
	"mc2_d",
	"usbd",
	"usb_driver",
	"usbkb",
	"usbmouse",
	"fileio",
	"loadfile",
	"cdvdman",
	"cdvdfsv",
	"eesync",
	"iopheap",
	"sifman",
	"sifcmd",
	"dev9",
	"atad",
	"hdd",
	"pfs",
	"smap",
	"inet",
	"inetctl",
	"netcnf",
	"ilink",
];

/// Module names belonging to the controller/SIO2 stack that replace HLE pad/DBC services when loaded.
const PAD_STACK_MODULES: &[&str] = &[
	"sio2man",
	"xsio2man",
	"freesio2",
	"sio2d",
	"padman",
	"xpadman",
	"freepad",
	"mtapman",
	"xmtapman",
	"multitap_manager",
	"dbcman",
	"dbc_manager",
	"ds1_d",
	"ds2_d",
	"ds1u_d",
	"ds2u_d",
	"ds2o_d",
	"libpad2",
];

fn matches_module_list(list: &[&str], name: &str, path: &str) -> bool {
	let file = path
		.rsplit(['\\', '/', ':'])
		.next()
		.unwrap_or_default()
		.split(['.', ';'])
		.next()
		.unwrap_or_default();
	[name, file].iter().any(|candidate| {
		list.iter()
			.any(|known| candidate.eq_ignore_ascii_case(known))
	})
}

/// Whether the runtime's own services stand in for the module with this name or file name.
pub(crate) fn is_answered(name: &str, path: &str) -> bool {
	// Custom game streaming drivers sometimes use `FILEIO.IRX` as their filename while exporting
	// their own module name (e.g. `fileio_driver`): only skip Sony's system `FILEIO_service`.
	if !name.is_empty() && name.eq_ignore_ascii_case("fileio_driver") {
		return false;
	}
	matches_module_list(ANSWERED_MODULES, name, path)
}

/// Memory of both processors and the disc, for the duration of one call into the IOP.
pub(crate) struct Env<'a> {
	/// IOP RAM.
	pub ram: &'a mut [u8],
	/// EE main memory.
	pub ee: &'a mut [u8],
	pub disc: Option<&'a DiscImage>,
}

/// An RPC request of the EE that is waiting for the IOP.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ticket {
	/// The request packet, which the completion echoes.
	pub packet: Vec<u8>,
	pub client: u32,
	/// Command id of the request: bind or call.
	pub command: u32,
	pub server: u32,
	pub receive: u32,
	pub receive_size: u32,
}

/// Something the IOP sends to the EE.
#[derive(Debug, Clone)]
pub(crate) enum Outbound {
	/// A request is complete; `data` lands in EE memory ahead of the notification.
	Complete { ticket: Ticket, data: Vec<u8> },
	/// A `SIF` command packet for the EE's handler.
	Command {
		packet: Vec<u8>,
		data: Option<(u32, Vec<u8>)>,
	},
}

/// How a kernel function ends.
enum Call {
	/// Sets `v0` and returns to the caller.
	Return(u32),
	/// The function already decided where execution continues.
	Done,
	/// Nothing implements it.
	Missing,
}

/// A placed module.
#[derive(Debug, Clone)]
struct Module {
	id: i32,
	name: String,
	base: u32,
	size: u32,
	/// Global pointer of its code, for callbacks the kernel makes into it.
	gp: u32,
}

/// An import stub answered in Rust.
#[derive(Debug, Clone)]
struct Stub {
	library: String,
	ordinal: u16,
	module: String,
}

/// An import stub in memory, so that a library registered later can take it over.
#[derive(Debug, Clone)]
struct Link {
	address: u32,
	library: String,
	ordinal: u16,
	/// Index in [`Iop::stubs`].
	stub: u32,
}

#[derive(Debug, Clone)]
struct LoadRequest {
	image: IrxImage,
	id: i32,
	path: String,
	arguments: Vec<u8>,
	ticket: Option<Ticket>,
}

#[derive(Debug, Clone)]
struct Loading {
	id: i32,
	name: String,
	thread: i32,
	base: u32,
	arguments: u32,
	ticket: Option<Ticket>,
	deadline: u64,
}

/// State of the emulated I/O processor.
pub struct Iop {
	/// The context that runs: the current thread's, or an interrupt handler's.
	cpu: Cpu,
	io: Io,
	cycles: u64,
	memory: Allocator,
	modules: Vec<Module>,
	/// Libraries modules offer: entry addresses by ordinal.
	libraries: BTreeMap<String, Vec<u32>>,
	stubs: Vec<Stub>,
	links: Vec<Link>,
	threads: thread::Threads,
	sync: sync::Objects,
	intr: intr::Interrupts,
	rpc: sifcmd::Rpc,
	cdvd: cdvd::Drive,
	queued: VecDeque<LoadRequest>,
	loading: Option<Loading>,
	outbox: Vec<Outbound>,
	/// Calls nothing implements, by `(library, ordinal, calling module)`.
	unimplemented: BTreeMap<(String, u16, String), u64>,
	/// What modules printed, with repeats counted.
	messages: Vec<(String, u64)>,
	pub(crate) disc_reads: u64,
	/// SPU2 samples produced so far.
	samples: u64,
	/// A module was loaded, so the processor has something to do.
	active: bool,
	/// Cycle before which nothing happens unless the other processor or the blank says so.
	wake: u64,
	/// Cycle of the next delay, timer or transfer while running; zero to look again.
	timed: u64,
	/// Nothing was runnable when the last run ended, so its cycle count stood still.
	asleep: bool,
	/// Until this cycle a freshly started module may still register services.
	settling: u64,
	/// `SIO2out` (DMA 12) was armed before `SIO2in` (DMA 11) produced output bytes.
	sio2_out_pending: bool,
	/// Saved cursor for IOP `sysclib:35` (`strtok`).
	strtok_cursor: u32,
	/// Optional ring buffer of recent IOP kernel calls (populated only when tracing is enabled).
	recent_calls: Option<VecDeque<String>>,
}

impl Default for Iop {
	fn default() -> Self {
		Self::new()
	}
}

impl Iop {
	#[must_use]
	pub fn new() -> Self {
		Self {
			cpu: Cpu::default(),
			io: Io::default(),
			cycles: 0,
			memory: Allocator::default(),
			modules: Vec::new(),
			libraries: BTreeMap::new(),
			stubs: Vec::new(),
			links: Vec::new(),
			threads: thread::Threads::default(),
			sync: sync::Objects::default(),
			intr: intr::Interrupts::default(),
			rpc: sifcmd::Rpc::default(),
			cdvd: cdvd::Drive::default(),
			queued: VecDeque::new(),
			loading: None,
			outbox: Vec::new(),
			unimplemented: BTreeMap::new(),
			messages: Vec::new(),
			disc_reads: 0,
			samples: 0,
			active: false,
			wake: u64::MAX,
			timed: 0,
			asleep: true,
			settling: 0,
			sio2_out_pending: false,
			strtok_cursor: 0,
			recent_calls: None,
		}
	}

	/// Restarts the processor, as when the EE reboots it: modules, threads and memory are
	/// gone. Sound memory, attached controllers and what was recorded for tracing stay.
	pub(crate) fn reset(&mut self) {
		let mut fresh = Self::new();
		std::mem::swap(&mut fresh.io.spu2, &mut self.io.spu2);
		std::mem::swap(&mut fresh.io.sio2, &mut self.io.sio2);
		fresh.io.sio2.reset_keeping_pads();
		fresh.cycles = self.cycles;
		fresh.samples = self.samples;
		fresh.unimplemented = std::mem::take(&mut self.unimplemented);
		fresh.messages = std::mem::take(&mut self.messages);
		if self.recent_calls.is_some() {
			fresh.recent_calls = Some(VecDeque::with_capacity(64));
		}
		fresh.disc_reads = self.disc_reads;
		*self = fresh;
	}

	/// Feeds the latest host controller snapshot into the `SIO2` `DualShock 2` peripheral.
	pub(crate) fn set_pad_state(&mut self, port: usize, connected: bool, state: DualShock2State) {
		self.io.sio2.set_pad_state(port, connected, state);
	}

	/// Whether a game-supplied `SIO2`/`PADMAN`/`MTAPMAN`/`DBCMAN` module is resident or loading.
	pub(crate) fn has_pad_stack(&self) -> bool {
		let resident = self
			.modules
			.iter()
			.any(|m| matches_module_list(PAD_STACK_MODULES, &m.name, ""));
		let loading = self
			.loading
			.as_ref()
			.is_some_and(|l| matches_module_list(PAD_STACK_MODULES, &l.name, ""));
		let queued = self
			.queued
			.iter()
			.any(|q| matches_module_list(PAD_STACK_MODULES, &q.image.name, &q.path));
		resident || loading || queued
	}

	/// The sound processor the IOP drives.
	#[must_use]
	pub const fn spu2(&self) -> &crate::spu2::Spu2State {
		&self.io.spu2
	}

	#[must_use]
	pub const fn spu2_mut(&mut self) -> &mut crate::spu2::Spu2State {
		&mut self.io.spu2
	}

	/// `sysmem` for the EE's IOP heap service; zero when nothing fits.
	pub(crate) fn heap_allocate(&mut self, size: u32, placement: Placement) -> u32 {
		self.memory.allocate(size, placement).unwrap_or(0)
	}

	pub(crate) fn heap_free(&mut self, address: u32) -> bool {
		self.memory.free(address)
	}

	pub(crate) fn take_outbox(&mut self) -> Vec<Outbound> {
		std::mem::take(&mut self.outbox)
	}

	/// Names of the modules that are resident.
	#[must_use]
	pub fn module_names(&self) -> Vec<String> {
		self.modules
			.iter()
			.map(|m| format!("{}@{:05X}", m.name, m.base))
			.collect()
	}

	/// Calls nothing implements: library, ordinal, calling module and count.
	#[must_use]
	pub fn unimplemented(&self) -> Vec<(String, u16, String, u64)> {
		self.unimplemented
			.iter()
			.map(|((library, ordinal, module), &count)| {
				(library.clone(), *ordinal, module.clone(), count)
			})
			.collect()
	}

	/// Distinct lines the modules printed, with their counts.
	#[must_use]
	pub fn messages(&self) -> &[(String, u64)] {
		&self.messages
	}

	/// Hardware registers touched that nothing implements.
	#[must_use]
	pub fn unknown_registers(&self) -> Vec<u32> {
		self.io.unknown.iter().copied().collect()
	}

	/// Enables bounded IOP kernel-call tracing (metadata only, preserved across resets).
	pub fn enable_call_trace(&mut self) {
		if self.recent_calls.is_none() {
			self.recent_calls = Some(VecDeque::with_capacity(64));
		}
	}

	/// Recent IOP kernel calls when tracing is enabled (metadata only).
	#[must_use]
	pub fn recent_calls(&self) -> &[String] {
		self.recent_calls
			.as_ref()
			.map_or(&[], |calls| calls.as_slices().0)
	}

	/// One line per thread: identifier, priority, state and address.
	#[must_use]
	pub fn thread_states(&self) -> Vec<String> {
		self.threads.describe(&self.cpu)
	}

	fn record_missing(&mut self, library: &str, ordinal: u16, module: &str) {
		let key = (library.to_owned(), ordinal, module.to_owned());
		if self.unimplemented.len() < 256 || self.unimplemented.contains_key(&key) {
			*self.unimplemented.entry(key).or_insert(0) += 1;
		}
	}

	fn record_message(&mut self, text: &str) {
		let text: String = text
			.trim_end()
			.chars()
			.take(96)
			.map(|c| if c.is_control() { '.' } else { c })
			.collect();
		if let Some(entry) = self.messages.iter_mut().find(|m| m.0 == text) {
			entry.1 += 1;
		} else if self.messages.len() < MAX_MESSAGES {
			self.messages.push((text, 1));
		}
	}

	/// Queues a module for loading and starting. `ticket` is completed with the module's id
	/// and the value its start routine returns.
	pub(crate) fn load(
		&mut self,
		image: IrxImage,
		id: i32,
		path: String,
		arguments: Vec<u8>,
		ticket: Option<Ticket>,
		env: &mut Env<'_>,
	) {
		if !self.active {
			self.active = true;
			Self::install_trampolines(env.ram);
		}
		self.stir();
		if self.queued.len() < MAX_QUEUED_LOADS {
			self.queued.push_back(LoadRequest {
				image,
				id,
				path,
				arguments,
				ticket,
			});
		} else if let Some(ticket) = ticket {
			self.complete_load(ticket, id, 1);
		}
		self.start_next_module(env);
	}

	fn install_trampolines(ram: &mut [u8]) {
		for which in 0..TRAMPOLINE_COUNT {
			let word = (cpu::HLE_OPCODE << 26) | TRAMPOLINE_CODE | which;
			write_u32(ram, trampoline(which), word);
		}
	}

	fn complete_load(&mut self, ticket: Ticket, id: i32, result: u32) {
		let mut data = id.to_le_bytes().to_vec();
		data.extend_from_slice(&result.to_le_bytes());
		data.truncate(ticket.receive_size as usize);
		self.outbox.push(Outbound::Complete { ticket, data });
	}

	fn start_next_module(&mut self, env: &mut Env<'_>) {
		while self.loading.is_none() {
			let Some(request) = self.queued.pop_front() else {
				return;
			};
			let id = request.id;
			let ticket = request.ticket.clone();
			if let Err(reason) = self.place_and_start(request, env) {
				self.record_message(&format!("loader: {reason}"));
				if let Some(ticket) = ticket {
					// The id is still valid to the caller; the result says the start failed.
					self.complete_load(ticket, id, 1);
				}
			}
		}
	}

	fn place_and_start(&mut self, request: LoadRequest, env: &mut Env<'_>) -> Result<(), String> {
		let LoadRequest {
			image,
			id,
			path,
			arguments,
			ticket,
		} = request;
		let name = if image.name.is_empty() {
			path.rsplit(['\\', '/', ':'])
				.next()
				.unwrap_or_default()
				.to_owned()
		} else {
			image.name.clone()
		};
		let placement = image.fixed_base().map_or(Placement::Low, Placement::At);
		let base = self
			.memory
			.allocate(image.size(), placement)
			.ok_or_else(|| format!("no memory for {name}"))?;
		let bytes = match image.relocate(base) {
			Ok(bytes) => bytes,
			Err(error) => {
				self.memory.free(base);
				return Err(format!("{name}: {error}"));
			}
		};
		write_bytes(env.ram, base, &bytes);
		self.modules.push(Module {
			id,
			name: name.clone(),
			base,
			size: image.size(),
			gp: base.wrapping_add(image.gp),
		});
		for table in irx::import_tables(&bytes, base) {
			for (address, ordinal) in table.stubs {
				self.link(env.ram, address, &table.library, ordinal, &name);
			}
		}

		let argument_block = self
			.memory
			.allocate(0x200, Placement::High)
			.ok_or("no memory for arguments")?;
		let count = write_arguments(env.ram, argument_block, &path, &arguments);
		let entry = base.wrapping_add(image.entry);
		let thread = self
			.create_thread(
				entry,
				STACK_SIZE,
				START_PRIORITY,
				base.wrapping_add(image.gp),
			)
			.ok_or("no memory for the start thread")?;
		self.start_thread(
			thread,
			&[count, argument_block],
			trampoline(RETURN_MODULE),
			env.ram,
		);
		self.loading = Some(Loading {
			id,
			name,
			thread,
			base,
			arguments: argument_block,
			ticket,
			// Set once the processor runs: its clock may have stood still.
			deadline: 0,
		});
		Ok(())
	}

	/// The start routine of the module being loaded returned `result`.
	fn module_started(&mut self, result: u32, env: &mut Env<'_>) {
		let Some(loading) = self.loading.take() else {
			return;
		};
		self.settling = self.cycles + SETTLE_TIME;
		self.memory.free(loading.arguments);
		self.delete_thread_now(loading.thread);
		// `MODULE_NO_RESIDENT_END`: the module asks to be unloaded.
		if result & 3 == 1 {
			self.memory.free(loading.base);
			self.modules.retain(|m| m.id != loading.id);
		}
		if let Some(ticket) = loading.ticket {
			self.complete_load(ticket, loading.id, result);
		}
		self.start_next_module(env);
	}

	/// Points an import stub at the library that offers the function, or at the kernel.
	fn link(&mut self, ram: &mut [u8], address: u32, library: &str, ordinal: u16, module: &str) {
		let stub = u32::try_from(self.stubs.len()).unwrap_or(u32::MAX);
		if self.stubs.len() >= MAX_STUBS {
			return;
		}
		self.stubs.push(Stub {
			library: library.to_owned(),
			ordinal,
			module: module.to_owned(),
		});
		let link = Link {
			address,
			library: library.to_owned(),
			ordinal,
			stub,
		};
		self.patch(ram, &link);
		self.links.push(link);
	}

	fn patch(&self, ram: &mut [u8], link: &Link) {
		let exported = self
			.libraries
			.get(&link.library)
			.and_then(|entries| entries.get(usize::from(link.ordinal)));
		let word = match exported {
			// `j entry`; the delay slot of the stub changes nothing.
			Some(&entry) => (2 << 26) | ((entry >> 2) & 0x03FF_FFFF),
			None => (cpu::HLE_OPCODE << 26) | link.stub,
		};
		write_u32(ram, link.address, word);
	}

	/// `RegisterLibraryEntries`: a module offers the functions of the table at `address`.
	fn register_library(&mut self, ram: &mut [u8], address: u32) -> u32 {
		let Some(table) = irx::export_table(ram, address & 0x001F_FFFF) else {
			return u32::MAX;
		};
		if self.libraries.len() >= 64 {
			return u32::MAX;
		}
		let name = table.library.clone();
		self.libraries.insert(table.library, table.entries);
		for link in self.links.iter().filter(|l| l.library == name) {
			self.patch(ram, link);
		}
		0
	}

	fn release_library(&mut self, ram: &mut [u8], address: u32) -> u32 {
		let Some(table) = irx::export_table(ram, address & 0x001F_FFFF) else {
			return u32::MAX;
		};
		self.libraries.remove(&table.library);
		for link in self.links.iter().filter(|l| l.library == table.library) {
			self.patch(ram, link);
		}
		0
	}

	/// Arguments of the running kernel call: `a0..a3`, then the stack.
	fn argument(&self, ram: &[u8], index: u32) -> u32 {
		match index {
			0..4 => self.cpu.reg(4 + u8::try_from(index).unwrap_or(0)),
			_ => read_u32(ram, self.cpu.reg(29).wrapping_add(index.saturating_mul(4))),
		}
	}

	fn kernel_call(&mut self, code: u32, env: &mut Env<'_>) {
		self.cpu.settle();
		if code >= TRAMPOLINE_CODE {
			self.returned(code - TRAMPOLINE_CODE, env);
			return;
		}
		let Some(stub) = self.stubs.get(code as usize).cloned() else {
			self.fault(self.cpu.pc.wrapping_sub(4), "a stray kernel entry");
			return;
		};
		// Return first: a function that blocks or calls module code overrides it.
		let ra = self.cpu.reg(31);
		self.cpu.jump(ra);
		let tracing = self.recent_calls.is_some();
		let trace_a0 = if tracing { self.cpu.reg(4) } else { 0 };
		let trace_a1 = if tracing { self.cpu.reg(5) } else { 0 };
		let trace_tid = if tracing {
			self.threads.current().unwrap_or(0)
		} else {
			0
		};
		let result = match stub.library.as_str() {
			"sysmem" => self.sysmem(stub.ordinal, env),
			"loadcore" => self.loadcore(stub.ordinal, env),
			"intrman" => self.intrman(stub.ordinal, env),
			"dmacman" => self.dmacman(stub.ordinal, env),
			"thbase" => self.thbase(stub.ordinal, env),
			"thsemap" => self.thsemap(stub.ordinal, env),
			"thevent" => self.thevent(stub.ordinal, env),
			"thmsgbx" => self.thmsgbx(stub.ordinal, env),
			"thfpool" => self.thfpool(stub.ordinal, env),
			"vblank" => self.vblank_library(stub.ordinal, env),
			"timrman" => self.timrman(stub.ordinal, env),
			"sysclib" => self.sysclib(stub.ordinal, env),
			"stdio" => self.stdio(stub.ordinal, env),
			"sifman" => self.sifman(stub.ordinal, env),
			"sifcmd" => self.sifcmd(stub.ordinal, env),
			"cdvdman" => self.cdvdman(stub.ordinal, env),
			"ioman" | "iomanx" => self.ioman(stub.ordinal, env),
			"usbd" => Self::usbd(stub.ordinal),
			_ => Call::Missing,
		};
		if let Some(calls) = &mut self.recent_calls {
			let ret = match result {
				Call::Return(v) => format!("0x{v:X}"),
				Call::Done => "done".to_owned(),
				Call::Missing => "MISSING".to_owned(),
			};
			let entry = format!(
				"T{trace_tid} {} {}:{}({trace_a0:X},{trace_a1:X})->{ret} ra={ra:05X}",
				stub.module, stub.library, stub.ordinal
			);
			if calls.len() >= 64 {
				calls.pop_front();
			}
			calls.push_back(entry);
			calls.make_contiguous();
		}
		match result {
			Call::Return(value) => self.cpu.set(2, value),
			Call::Done => {}
			Call::Missing => {
				self.record_missing(&stub.library, stub.ordinal, &stub.module);
				// `KE_ERROR`: a caller must not take a function that did nothing as done.
				self.cpu.set(2, u32::MAX);
			}
		}
	}

	/// Module code returned to one of the kernel's return addresses.
	fn returned(&mut self, which: u32, env: &mut Env<'_>) {
		match which {
			RETURN_THREAD => self.exit_thread(false),
			RETURN_MODULE => {
				let result = self.cpu.reg(2);
				self.module_started(result, env);
			}
			RETURN_INTERRUPT => self.leave_interrupt(env),
			RETURN_RPC => self.rpc_returned(env),
			RETURN_EXEC => self.exec_returned(env),
			_ => self.fault(self.cpu.pc, "an unknown return address"),
		}
	}

	/// Stops whatever runs: module code did something the processor cannot.
	fn fault(&mut self, at: u32, what: &str) {
		let module = self
			.memory
			.block_of(at)
			.and_then(|(base, _)| self.modules.iter().find(|m| m.base == base))
			.map_or_else(
				|| format!("{at:08X}"),
				|m| format!("{}+{:X}", m.name, (at & 0x001F_FFFF) - m.base),
			);
		self.record_message(&format!("fault: {what} in {module}"));
		if self.intr.in_handler() {
			self.abandon_interrupt();
		} else {
			self.abandon_thread();
		}
	}

	fn sysmem(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2].map(|i| self.argument(env.ram, i));
		match ordinal {
			4 => {
				let placement = match a[0] {
					1 => Placement::High,
					2 => Placement::At(a[2]),
					_ => Placement::Low,
				};
				Call::Return(self.memory.allocate(a[1], placement).unwrap_or(0))
			}
			5 => Call::Return(if self.memory.free(a[0]) { 0 } else { u32::MAX }),
			6 => Call::Return(0x0020_0000),
			7 => Call::Return(self.memory.largest_free()),
			8 => Call::Return(self.memory.total_free()),
			// Top address and size of the block around an address.
			9 => Call::Return(self.memory.block_of(a[0]).map_or(u32::MAX, |b| b.0)),
			10 => Call::Return(self.memory.block_of(a[0]).map_or(u32::MAX, |b| b.1)),
			14 => {
				let text = self.format(env.ram, a[0], 1);
				self.record_message(&text);
				Call::Return(0)
			}
			_ => Call::Missing,
		}
	}

	fn loadcore(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		match ordinal {
			// Cache maintenance: nothing is cached. 27 picks what a reboot does to a library.
			4 | 5 | 27 => Call::Return(0),
			6 => {
				let table = self.argument(env.ram, 0);
				Call::Return(self.register_library(env.ram, table))
			}
			7 => {
				let table = self.argument(env.ram, 0);
				Call::Return(self.release_library(env.ram, table))
			}
			_ => Call::Missing,
		}
	}

	/// `usbd` with an empty USB bus: driver registration succeeds so USB peripheral drivers
	/// (such as wheel modules) stay resident and report zero connected devices.
	const fn usbd(ordinal: u16) -> Call {
		match ordinal {
			// Driver registration, descriptor scan and private-data queries on an empty bus:
			// Register/UnregisterLdd, ScanStaticDescriptor, Set/GetPrivateData, ClosePipe,
			// Register/UnregisterAutoloader, ChangeThreadPriority.
			4..=8 | 10 | 14..=16 => Call::Return(0),
			// OpenPipe, TransferPipe, OpenPipeAligned, GetDeviceLocation, GetReportDescriptor,
			// MultiIsochronousTransfer: invalid device/pipe on an empty bus.
			9 | 11..=13 | 17 | 18 => Call::Return(u32::MAX),
			_ => Call::Missing,
		}
	}

	/// `dmacman` (`4..=35`): IOP DMA controller channel configuration, priority and start calls.
	#[expect(clippy::too_many_lines, reason = "one arm per library function")]
	fn dmacman(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3, 4].map(|i| self.argument(env.ram, i));
		let ch = a[0] as usize;
		let value = match ordinal {
			4 => {
				if let Some(d) = self.io.dma.get_mut(ch) {
					d.madr = a[1];
				}
				0
			}
			5 => self.io.dma.get(ch).map_or(0, |d| d.madr),
			6 => {
				if let Some(d) = self.io.dma.get_mut(ch) {
					d.bcr = a[1];
				}
				0
			}
			7 => self.io.dma.get(ch).map_or(0, |d| d.bcr),
			8 => {
				if let Some(d) = self.io.dma.get_mut(ch) {
					d.chcr = a[1];
					d.started = d.chcr & bus::CHCR_BUSY != 0;
				}
				if self.io.any_dma_started() {
					self.start_dma(env);
				}
				0
			}
			9 => self.io.dma.get(ch).map_or(0, |d| d.chcr),
			10 => {
				if let Some(d) = self.io.dma.get_mut(ch) {
					d.tadr = a[1];
				}
				0
			}
			11 => self.io.dma.get(ch).map_or(0, |d| d.tadr),
			12 | 13 => 0,
			14 => {
				self.io.dpcr[0] = a[0];
				0
			}
			15 => self.io.dpcr[0],
			16 => {
				self.io.dpcr[1] = a[0];
				0
			}
			17 => self.io.dpcr[1],
			18 => {
				self.io.dpcr[2] = a[0];
				0
			}
			19 => self.io.dpcr[2],
			20 => {
				self.io.dicr[0] = a[0];
				0
			}
			21 => self.io.dicr[0],
			22 => {
				self.io.dicr[1] = a[0];
				0
			}
			23 => self.io.dicr[1],
			24 => {
				self.io.dmac_extra[1] = a[0];
				0
			}
			25 => self.io.dmac_extra[1],
			26 => {
				self.io.dmac_extra[0] = a[0];
				0
			}
			27 => self.io.dmac_extra[0],
			// `sceSetSliceDMA` / `dmac_request(ch, addr, size_words, block_count, dir)`
			28 => {
				let Some(d) = self.io.dma.get_mut(ch) else {
					return Call::Return(0);
				};
				d.madr = a[1];
				d.bcr = ((a[3] & 0xFFFF) << 16) | (a[2] & 0xFFFF);
				let dir = if a[4] != 0 { bus::CHCR_FROM_MEMORY } else { 0 };
				let extra = if ch == DMA_CH_SIO2_OUT {
					0x4000_0000
				} else {
					0
				};
				d.chcr = extra | 0x0000_0200 | dir;
				1
			}
			// `sceSetChainDMA(ch, addr, tadr, dir)`
			29 => {
				let Some(d) = self.io.dma.get_mut(ch) else {
					return Call::Return(0);
				};
				d.madr = a[1];
				d.tadr = a[2];
				let dir = if a[3] != 0 { bus::CHCR_FROM_MEMORY } else { 0 };
				d.chcr = 0x0000_0400 | dir;
				1
			}
			// `sceStartDMA` / `dmac_transfer(ch)`
			32 => {
				let Some(d) = self.io.dma.get_mut(ch) else {
					return Call::Return(0);
				};
				d.chcr |= bus::CHCR_BUSY;
				d.started = true;
				self.start_dma(env);
				1
			}
			// `sceSetDMAPriority(ch, priority)`
			33 => {
				self.update_dpcr_nibble(ch, |nibble| (nibble & 0x8) | (a[1] & 0x7));
				0
			}
			// `sceEnableDMAChannel(ch)`
			34 => {
				self.update_dpcr_nibble(ch, |nibble| nibble | 0x8);
				0
			}
			// `sceDisableDMAChannel(ch)`
			35 => {
				self.update_dpcr_nibble(ch, |nibble| nibble & !0x8);
				0
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	fn update_dpcr_nibble(&mut self, ch: usize, update: impl FnOnce(u32) -> u32) {
		let (slot, shift) = if ch < 7 {
			(0, u32::try_from(ch).unwrap_or(0) * 4)
		} else if ch < DMA_CHANNELS {
			(1, u32::try_from(ch - 7).unwrap_or(0) * 4)
		} else {
			return;
		};
		let old = (self.io.dpcr[slot] >> shift) & 0xF;
		let next = update(old) & 0xF;
		self.io.dpcr[slot] = (self.io.dpcr[slot] & !(0xF << shift)) | (next << shift);
	}

	/// Whether the running thread has interrupts off. With every thread blocked nothing does,
	/// whatever the registers the last one left behind say.
	fn interrupts_masked(&self) -> bool {
		self.threads.current().is_some() && self.cpu.status & cpu::STATUS_IEC == 0
	}

	/// Whether the processor has code to run at once.
	fn runnable(&self) -> bool {
		self.intr.in_handler()
			|| self.intr.deliverable(self.interrupts_masked())
			|| self.threads.any_ready()
	}

	/// Cycle at which the processor next does something of its own, or `None` when only the
	/// other processor or the vertical blank can give it work.
	pub(crate) const fn next_wake(&self) -> Option<u64> {
		if self.wake == u64::MAX {
			None
		} else {
			Some(self.wake)
		}
	}

	/// Something outside gave the processor work: run it at the next opportunity.
	fn stir(&mut self) {
		if self.active {
			self.wake = 0;
		}
	}

	/// Whether modules are still loading or running, so a service may yet appear.
	pub(crate) fn busy(&self) -> bool {
		let registering =
			self.cycles < self.settling && (self.runnable() || self.threads.next_delay().is_some());
		self.active && (self.loading.is_some() || !self.queued.is_empty() || registering)
	}

	fn next_timed_event(&self) -> Option<u64> {
		let spu_irq = self.io.spu2.irq_armed() && self.io.spu2.voices_active > 0;
		[
			self.threads.next_delay(),
			self.intr.next_due(),
			self.cdvd.next_due(),
			self.loading
				.as_ref()
				.map(|l| l.deadline)
				.filter(|&d| d != 0),
			spu_irq.then(|| (self.samples + SAMPLE_BATCH) * CYCLES_PER_SAMPLE),
		]
		.into_iter()
		.flatten()
		.min()
	}

	/// Raises everything whose time has come.
	fn process_timed_events(&mut self, env: &mut Env<'_>) {
		let now = self.cycles;
		self.advance_sound(now);
		self.wake_delayed(now);
		self.fire_timers(now);
		self.cdvd_events(now, env);
		if self
			.loading
			.as_ref()
			.is_some_and(|l| l.deadline != 0 && l.deadline <= now)
			&& let Some(loading) = self.loading.as_mut()
			&& let Some(ticket) = loading.ticket.take()
		{
			// The caller stops waiting; the start routine keeps running.
			loading.deadline = u64::MAX;
			let (id, name) = (loading.id, loading.name.clone());
			self.record_message(&format!("loader: {name} did not return in time"));
			self.complete_load(ticket, id, 0);
		}
	}

	fn advance_sound(&mut self, now: u64) {
		let due = now / CYCLES_PER_SAMPLE;
		let behind = due.saturating_sub(self.samples);
		if behind >= SAMPLE_BATCH {
			// After a long gap only the most recent samples are produced.
			let count = behind.min(4096);
			let _ = self.io.spu2.mix_frames(usize::try_from(count).unwrap_or(0));
			self.samples = due;
		}
		if self.io.spu2.take_irq() {
			self.raise_irq(intr::IRQ_SPU2);
		}
	}

	/// Carries out any DMA transfer a module has just started on SPU2 or SIO2 channels.
	fn start_dma(&mut self, env: &mut Env<'_>) {
		for ch in 0..DMA_CHANNELS {
			let channel = self.io.dma[ch];
			if !channel.started {
				continue;
			}
			self.io.dma[ch].started = false;
			match ch {
				DMA_CH_SPU2_CORE0 | DMA_CH_SPU2_CORE1 => {
					let core = usize::from(ch == DMA_CH_SPU2_CORE1);
					let blocks = (channel.bcr >> 16).max(1);
					let length = (channel.bcr & 0xFFFF)
						.saturating_mul(blocks)
						.saturating_mul(4)
						.min(0x0020_0000) as usize;
					let start = (channel.madr as usize & 0x001F_FFFF).min(env.ram.len());
					let end = start.saturating_add(length).min(env.ram.len());
					if channel.chcr & bus::CHCR_FROM_MEMORY != 0 {
						self.io.spu2.dma_write(core, &env.ram[start..end]);
					} else {
						self.io.spu2.dma_read(core, &mut env.ram[start..end]);
					}
					let length = u64::try_from(length).unwrap_or(0);
					// An `AutoDMA` block lasts as long as it plays: 256 stereo samples per KiB.
					let duration = if self.io.spu2.auto_dma(core) {
						length * CYCLES_PER_SAMPLE / 4
					} else {
						length / 4 + 64
					};
					self.intr.dma_done_at(ch, self.cycles + duration.max(64));
				}
				DMA_CH_SIO2_IN => {
					let block_bytes = ((channel.bcr & 0xFFFF) as usize).saturating_mul(4);
					let blocks = ((channel.bcr >> 16) as usize).max(1);
					let total = block_bytes.saturating_mul(blocks).min(0x0020_0000);
					self.io.sio2.set_dma_block_size(block_bytes);
					let start = (channel.madr as usize & 0x001F_FFFF).min(env.ram.len());
					let end = start.saturating_add(total).min(env.ram.len());
					for &byte in &env.ram[start..end] {
						self.io.sio2.write_byte(byte);
					}
					let duration = u64::try_from(total / 4).unwrap_or(0).max(16);
					self.intr.dma_done_at(ch, self.cycles + duration);
					if self.sio2_out_pending && self.io.sio2.has_output() {
						self.sio2_out_pending = false;
						self.run_sio2_out_dma(env);
					}
				}
				DMA_CH_SIO2_OUT => {
					if self.io.sio2.has_output() {
						self.run_sio2_out_dma(env);
					} else {
						// Some `sio2man` builds arm DMA12 ahead of DMA11; drain once DMA11 runs.
						self.sio2_out_pending = true;
					}
				}
				_ => {
					self.intr.dma_done_at(ch, self.cycles + 16);
				}
			}
		}
	}

	fn run_sio2_out_dma(&mut self, env: &mut Env<'_>) {
		let channel = self.io.dma[DMA_CH_SIO2_OUT];
		let block_bytes = ((channel.bcr & 0xFFFF) as usize).saturating_mul(4);
		let blocks = ((channel.bcr >> 16) as usize).max(1);
		let total = block_bytes.saturating_mul(blocks).min(0x0020_0000);
		let start = (channel.madr as usize & 0x001F_FFFF).min(env.ram.len());
		let end = start.saturating_add(total).min(env.ram.len());
		for slot in &mut env.ram[start..end] {
			*slot = self.io.sio2.read_byte();
		}
		let duration = u64::try_from(total / 4).unwrap_or(0).max(16);
		self.intr
			.dma_done_at(DMA_CH_SIO2_OUT, self.cycles + duration);
	}

	fn dma_finished(&mut self, channel: usize) {
		if let Some(d) = self.io.dma.get_mut(channel) {
			d.chcr &= !bus::CHCR_BUSY;
			d.madr = d
				.madr
				.wrapping_add((d.bcr & 0xFFFF) * (d.bcr >> 16).max(1) * 4);
		}
		self.raise_irq(intr::dma_irq(channel));
	}

	/// Runs the processor up to IOP cycle `until`, if it has anything to do by then.
	pub(crate) fn run(&mut self, until: u64, env: &mut Env<'_>) {
		if until < self.wake {
			// The sound processor catches up when it next matters.
			return;
		}
		if self.asleep {
			// Resume at the time of the event, or just behind the EE for work it sent.
			let resume = if self.wake == 0 {
				until.saturating_sub(SLICE)
			} else {
				self.wake.min(until)
			};
			self.cycles = self.cycles.max(resume);
		}
		if let Some(loading) = self.loading.as_mut()
			&& loading.deadline == 0
		{
			loading.deadline = self.cycles + START_LIMIT;
		}
		self.timed = 0;
		while self.cycles < until {
			if self.cycles >= self.timed {
				self.process_timed_events(env);
				self.timed = self.next_timed_event().unwrap_or(u64::MAX);
			}
			if !self.intr.in_handler() {
				if self.intr.deliverable(self.interrupts_masked()) {
					self.enter_interrupt();
				} else {
					self.schedule();
				}
			}
			let limit = self.timed.clamp(self.cycles + 1, until);
			if !self.intr.in_handler() && self.threads.current().is_none() {
				self.cycles = limit;
				continue;
			}
			self.interpret(limit, env);
		}
		self.process_timed_events(env);
		self.asleep = !self.runnable();
		self.wake = if self.asleep {
			self.next_timed_event().unwrap_or(u64::MAX)
		} else {
			self.cycles + SLICE
		};
	}

	/// Interprets until `limit` or until the kernel is entered.
	fn interpret(&mut self, limit: u64, env: &mut Env<'_>) {
		while self.cycles < limit {
			self.cycles += 1;
			let exit = self.cpu.step(&mut Bus {
				ram: &mut *env.ram,
				io: &mut self.io,
			});
			match exit {
				Exit::Continue => {
					if self.io.sio2.take_irq() {
						self.raise_irq(intr::IRQ_SIO2);
						self.timed = 0;
						return;
					}
					if self.io.any_dma_started() {
						self.start_dma(env);
						self.timed = 0;
						return;
					}
				}
				Exit::Kernel(code) => {
					self.kernel_call(code, env);
					// The call may have set a delay, a timer or an alarm.
					self.timed = 0;
					return;
				}
				Exit::Syscall => return self.fault(self.cpu.pc.wrapping_sub(4), "`syscall`"),
				Exit::Break => return self.fault(self.cpu.pc.wrapping_sub(4), "`break`"),
				Exit::Fault(address) => {
					let at = self.cpu.pc.wrapping_sub(4);
					let word = read_u32(env.ram, at);
					let ra = self.cpu.reg(31);
					return self.fault(
						at,
						&format!("a bad access to {address:08X} (word={word:08X} ra={ra:08X})"),
					);
				}
			}
		}
	}
}

/// Writes `path` and the NUL-separated `arguments` with their pointer table into the block at
/// `block`; returns `argc`.
fn write_arguments(ram: &mut [u8], block: u32, path: &str, arguments: &[u8]) -> u32 {
	const TABLE: u32 = 16 * 4;
	let mut strings = vec![path.as_bytes()];
	strings.extend(
		arguments
			.split(|&b| b == 0)
			.filter(|s| !s.is_empty())
			.take(14),
	);
	let mut at = block + TABLE;
	let mut count = 0;
	for string in strings {
		let length = u32::try_from(string.len()).unwrap_or(u32::MAX);
		if at.saturating_add(length) >= block + 0x1FF {
			break;
		}
		write_u32(ram, block + count * 4, at);
		write_bytes(ram, at, string);
		write_bytes(ram, at + length, &[0]);
		at += length + 1;
		count += 1;
	}
	write_u32(ram, block + count * 4, 0);
	count
}

/// The little-endian word at IOP address `address`, or zero outside RAM.
pub(crate) fn read_u32(ram: &[u8], address: u32) -> u32 {
	let at = address as usize & 0x001F_FFFF;
	ram.get(at..at + 4)
		.and_then(|b| b.try_into().ok())
		.map_or(0, u32::from_le_bytes)
}

/// Copies `bytes` to IOP address `address`, cut at the end of RAM.
pub(crate) fn write_bytes(ram: &mut [u8], address: u32, bytes: &[u8]) {
	let at = (address as usize & 0x001F_FFFF).min(ram.len());
	let length = bytes.len().min(ram.len() - at);
	ram[at..at + length].copy_from_slice(&bytes[..length]);
}

pub(crate) fn write_u32(ram: &mut [u8], address: u32, value: u32) {
	write_bytes(ram, address, &value.to_le_bytes());
}
