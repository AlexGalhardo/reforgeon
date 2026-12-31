//! Modules assembled by the tests, loaded and driven the way an EE program does it.

use std::collections::BTreeMap;

use super::asm::*;
use super::test_module::ModuleBuilder;
use super::{read_u32, write_u32};
use crate::sif::{SID_LOADFILE, SifState};

const SID: u32 = 0x1234_5678;

/// Byte offset of word `index`.
fn at(index: usize) -> u32 {
	u32::try_from(index * 4).unwrap()
}
/// Offset of the modules' data, in their `bss`.
const DATA: u32 = 0x1000;
/// Where the tests stage a module in IOP memory, as `SifAllocIopHeap` would.
const STAGE: u32 = 0x0010_0000;
/// EE addresses the tests use.
const COMMAND_BUFFER: u32 = 0x0012_0000;
const CLIENT: u32 = 0x0010_0000;
const RECEIVE: u32 = 0x0014_0000;
const SEND: u32 = 0x0015_0000;
const PACKET: u32 = 0x0016_0000;
const DESCRIPTORS: u32 = 0x0017_0000;
/// IOP address the arguments of the load request go to.
const ARGUMENTS: u32 = 0x0001_0800;

/// A module under construction: its imports, then its functions, `start` last.
struct Guest {
	module: ModuleBuilder,
	stubs: BTreeMap<(&'static str, u16), u32>,
}

impl Guest {
	fn new(imports: &[(&'static str, &[u16])]) -> Self {
		let mut module = ModuleBuilder::new("guest");
		let mut stubs = BTreeMap::new();
		for &(library, ordinals) in imports {
			let offsets = module.import(library, ordinals);
			for (&ordinal, offset) in ordinals.iter().zip(offsets) {
				stubs.insert((library, ordinal), offset);
			}
		}
		module.bss(0x2000);
		Self { module, stubs }
	}

	fn emit(&mut self, words: &[u32]) -> u32 {
		self.module.code(words)
	}

	/// `register = base + offset`.
	fn address(&mut self, register: u8, offset: u32) {
		let at = self.emit(&[
			lui(register, offset.wrapping_add(0x8000) >> 16),
			addiu(
				register,
				register,
				i32::from(((offset & 0xFFFF) as u16).cast_signed()),
			),
		]);
		self.module.relocate(at, 5);
		self.module.relocate(at + 4, 6);
	}

	/// A call of an imported function, with `delay` in its delay slot.
	fn call(&mut self, library: &'static str, ordinal: u16, delay: u32) {
		let target = self.stubs[&(library, ordinal)];
		let at = self.emit(&[jal(target), delay]);
		self.module.relocate(at, 4);
	}

	fn prologue(&mut self) -> u32 {
		self.emit(&[addiu(SP, SP, -64), sw(RA, SP, 60)])
	}

	fn epilogue(&mut self, result: i32) {
		self.emit(&[
			lw(RA, SP, 60),
			addiu(V0, 0, result),
			jr(RA),
			addiu(SP, SP, 64),
		]);
	}

	/// Creates a thread running `function` at `priority` and starts it.
	fn spawn(&mut self, function: u32, priority: i32) {
		let parameters = DATA + 0x10;
		self.address(T0, parameters);
		self.address(T1, function);
		self.emit(&[
			sw(T1, T0, 8),
			addiu(T1, 0, 0x800),
			sw(T1, T0, 12),
			addiu(T1, 0, priority),
			sw(T1, T0, 16),
			addu(A0, T0, 0),
		]);
		self.call("thbase", 4, NOP);
		self.emit(&[addu(A0, V0, 0)]);
		self.call("thbase", 6, addu(A1, 0, 0));
	}

	/// Appends `tag` to the log at `DATA + 0x100`, whose length is the word before it.
	fn log(&mut self, tag: i32) {
		self.address(T0, DATA + 0xFC);
		self.emit(&[
			lw(T1, T0, 0),
			NOP,
			sll(T2, T1, 2),
			addu(T2, T2, T0),
			addiu(T3, 0, tag),
			sw(T3, T2, 4),
			addiu(T1, T1, 1),
			sw(T1, T0, 0),
		]);
	}

	fn build(mut self, entry: u32) -> Vec<u8> {
		self.module.entry(entry);
		self.module.build()
	}
}

/// The two machines seen from the EE: its memory and its side of the `SIF`.
struct Machine {
	sif: SifState,
	ram: Vec<u8>,
	cycle: u64,
}

impl Machine {
	fn new() -> Self {
		let mut sif = SifState::new();
		sif.sys_regs[1] = COMMAND_BUFFER;
		Self {
			sif,
			ram: vec![0; 4 * 1024 * 1024],
			cycle: 0,
		}
	}

	fn run(&mut self, cycles: u64) {
		self.cycle += cycles;
		self.sif.run_iop(self.cycle, &mut self.ram);
	}

	/// A word of EE memory.
	fn word(&self, address: u32) -> u32 {
		let at = address as usize;
		u32::from_le_bytes(self.ram[at..at + 4].try_into().unwrap())
	}

	/// Sends an RPC packet the way `SifSetDma` does, with `data` going to `to` first.
	fn request(&mut self, words: [u32; 14], data: &[u32], to: u32) {
		for (i, word) in data.iter().enumerate() {
			write_u32(&mut self.ram, SEND + at(i), *word);
		}
		for (i, word) in words.iter().enumerate() {
			write_u32(&mut self.ram, PACKET + at(i), *word);
		}
		let length = at(data.len());
		let descriptors = [SEND, to, length, 0, PACKET, 0x0001_0000, 64, 0];
		for (i, word) in descriptors.iter().enumerate() {
			write_u32(&mut self.ram, DESCRIPTORS + at(i), *word);
		}
		let first = u32::from(length == 0);
		self.sif
			.execute_sif_set_dma(DESCRIPTORS + first * 16, 2 - first, &mut self.ram);
	}

	fn call(&mut self, server: u32, number: u32, data: &[u32], to: u32) {
		let size = at(data.len());
		let words = [
			64,
			0,
			0x8000_000A,
			0,
			7,
			8,
			9,
			CLIENT,
			number,
			size,
			RECEIVE,
			16,
			1,
			server,
		];
		self.request(words, data, to);
	}

	/// Loads and starts `module`; returns `(module id, start result)`.
	fn load(&mut self, module: &[u8]) -> (u32, u32) {
		let at = STAGE as usize;
		self.sif.iop_ram[at..at + module.len()].copy_from_slice(module);
		write_u32(&mut self.ram, RECEIVE, 0xAAAA_AAAA);
		self.call(SID_LOADFILE, 6, &[STAGE, 0], ARGUMENTS);
		for _ in 0..100 {
			self.run(1000);
			if self.sif.has_sif0_reply() {
				break;
			}
		}
		assert!(self.sif.deliver_sif0_reply(&mut self.ram), "no load reply");
		(self.word(RECEIVE), self.word(RECEIVE + 4))
	}

	/// Binds `sid`; returns the server and its argument buffer as the reply names them.
	fn bind(&mut self, sid: u32) -> (u32, u32) {
		let words = [64, 0, 0x8000_0009, 0, 1, 2, 3, CLIENT, sid, 0, 0, 0, 0, 0];
		self.request(words, &[], 0);
		assert!(self.sif.deliver_sif0_reply(&mut self.ram), "no bind reply");
		(
			self.word(COMMAND_BUFFER + 36),
			self.word(COMMAND_BUFFER + 40),
		)
	}

	/// Words of the log the module's threads wrote.
	fn log(&self) -> Vec<u32> {
		let base = self.module_base();
		let iop = &self.sif.iop_ram;
		let length = read_u32(iop, base + DATA + 0xFC);
		(0..length.min(32))
			.map(|i| read_u32(iop, base + DATA + 0x100 + i * 4))
			.collect()
	}

	fn module_base(&self) -> u32 {
		self.sif.iop.modules.first().map_or(0, |m| m.base)
	}
}

/// A module that serves `SID`: the reply is the first argument plus the function number.
fn server_module() -> Vec<u8> {
	const QUEUE: u32 = DATA + 0x200;
	const SERVER: u32 = DATA + 0x300;
	const BUFFER: u32 = DATA + 0x400;
	const REPLY: u32 = DATA + 0x500;
	let mut guest = Guest::new(&[("thbase", &[4, 6, 20]), ("sifcmd", &[14, 17, 19, 22])]);
	let function = guest.emit(&[lw(T0, A1, 0), NOP, addu(T0, T0, A0)]);
	guest.address(V0, REPLY);
	guest.emit(&[jr(RA), sw(T0, V0, 0)]);

	let thread = guest.prologue();
	guest.call("sifcmd", 14, addu(A0, 0, 0));
	guest.call("thbase", 20, NOP);
	guest.address(A0, QUEUE);
	guest.call("sifcmd", 19, addu(A1, V0, 0));
	guest.address(A2, function);
	guest.address(A3, BUFFER);
	guest.address(T0, QUEUE);
	guest.emit(&[sw(0, SP, 16), sw(0, SP, 20), sw(T0, SP, 24)]);
	guest.address(A0, SERVER);
	guest.emit(&[lui(A1, SID >> 16)]);
	guest.call("sifcmd", 17, ori(A1, A1, SID));
	guest.address(A0, QUEUE);
	guest.call("sifcmd", 22, NOP);
	guest.epilogue(0);

	let start = guest.prologue();
	guest.spawn(thread, 30);
	guest.epilogue(0);
	guest.build(start)
}

#[test]
fn a_server_registered_by_a_module_answers_the_ee() {
	let mut machine = Machine::new();
	let (id, result) = machine.load(&server_module());
	assert_eq!((id, result), (1, 0));
	assert_eq!(machine.word(COMMAND_BUFFER + 32), 0x8000_000A, "call reply");

	machine.run(10_000);
	let (server, buffer) = machine.bind(SID);
	assert_eq!(server, machine.module_base() + DATA + 0x300);
	assert_eq!(buffer, machine.module_base() + DATA + 0x400);
	assert_eq!(machine.word(CLIENT + 0x24), server);

	// The EE writes every packet to the IOP's command buffer; no module may live there.
	let base = machine.module_base();
	let code = machine.sif.iop_ram[base as usize..][..0x100].to_vec();
	for (number, argument) in [(3, 100), (5, 200)] {
		machine.call(server, number, &[argument], buffer);
		assert!(!machine.sif.has_sif0_reply(), "the module has not run yet");
		machine.run(10_000);
		assert!(machine.sif.deliver_sif0_reply(&mut machine.ram));
		assert_eq!(machine.word(RECEIVE), argument + number);
		assert_eq!(machine.word(COMMAND_BUFFER + 36), server);
		assert!(!machine.sif.has_sif0_reply());
	}
	assert_eq!(machine.sif.iop_ram[base as usize..][..0x100], code);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn a_bind_before_the_module_registers_asks_again() {
	let mut machine = Machine::new();
	let module = server_module();
	let at = STAGE as usize;
	machine.sif.iop_ram[at..at + module.len()].copy_from_slice(&module);
	machine.call(SID_LOADFILE, 6, &[STAGE, 0], ARGUMENTS);
	let (server, _) = machine.bind(SID);
	assert_eq!(server, 0);
	// Services answered in Rust never wait for a module.
	let (handle, _) = machine.bind(SID_LOADFILE);
	assert_ne!(handle, 0);
	// An IOP reboot forgets the module and its server.
	machine.run(10_000);
	machine.sif.iop.reset();
	assert_eq!(machine.sif.iop.module_names(), Vec::<String>::new());
	let (handle, _) = machine.bind(SID);
	assert_ne!(handle, 0, "nothing runs, so the answered service takes it");
}

#[test]
fn semaphores_and_event_flags_hand_the_processor_to_the_urgent_thread() {
	let mut guest = Guest::new(&[
		("thbase", &[4, 6]),
		("thsemap", &[4, 6, 8]),
		("thevent", &[4, 6, 10]),
	]);
	let semaphore = DATA + 0x40;
	let event = DATA + 0x44;

	let urgent = guest.prologue();
	guest.address(T0, semaphore);
	guest.emit(&[lw(A0, T0, 0), NOP]);
	guest.call("thsemap", 8, NOP);
	guest.log(0x0A1);
	guest.address(T0, event);
	// Wait for bit 1, clearing: `WaitEventFlag(id, 2, 0x10, &result)`.
	guest.address(A3, DATA + 0x48);
	guest.emit(&[lw(A0, T0, 0), addiu(A1, 0, 2)]);
	guest.call("thevent", 10, addiu(A2, 0, 0x10));
	guest.log(0x0A2);
	guest.epilogue(0);

	let lazy = guest.prologue();
	guest.log(0x0B1);
	guest.address(T0, semaphore);
	guest.emit(&[lw(A0, T0, 0), NOP]);
	guest.call("thsemap", 6, NOP);
	guest.log(0x0B2);
	guest.address(T0, event);
	guest.emit(&[lw(A0, T0, 0), NOP]);
	guest.call("thevent", 6, addiu(A1, 0, 6));
	guest.log(0x0B3);
	guest.epilogue(0);

	let start = guest.prologue();
	// `{attr, option, initial 0, max 1}` and `{attr, option, bits 0}`.
	guest.address(A0, DATA + 0x60);
	guest.emit(&[addiu(T0, 0, 1)]);
	guest.call("thsemap", 4, sw(T0, A0, 12));
	guest.address(T0, semaphore);
	guest.emit(&[sw(V0, T0, 0)]);
	guest.address(A0, DATA + 0x80);
	guest.call("thevent", 4, NOP);
	guest.address(T0, event);
	guest.emit(&[sw(V0, T0, 0)]);
	guest.spawn(urgent, 20);
	guest.spawn(lazy, 30);
	guest.epilogue(0);

	let mut machine = Machine::new();
	machine.load(&guest.build(start));
	machine.run(20_000);
	assert_eq!(machine.log(), [0x0B1, 0x0A1, 0x0B2, 0x0A2, 0x0B3]);
	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + DATA + 0x48), 6);
}

#[test]
fn delays_alarms_and_the_vertical_blank_wake_on_time() {
	let mut guest = Guest::new(&[
		("thbase", &[4, 6, 33]),
		("vblank", &[4, 8]),
		("sifman", &[7]),
	]);
	// The handler copies `{source, destination 0x2000, size 4}` to the EE.
	let handler = guest.prologue();
	guest.address(A0, DATA + 0x40);
	guest.address(T0, DATA + 0x60);
	guest.emit(&[
		sw(T0, A0, 0),
		addiu(T1, 0, 0x2000),
		sw(T1, A0, 4),
		addiu(T1, 0, 4),
		sw(T1, A0, 8),
		addiu(T1, 0, 0x77),
		sw(T1, T0, 0),
	]);
	guest.call("sifman", 7, addiu(A1, 0, 1));
	guest.epilogue(1);

	let thread = guest.prologue();
	// 1000 microseconds are 36 864 cycles.
	guest.call("thbase", 33, addiu(A0, 0, 1000));
	guest.log(1);
	guest.call("vblank", 4, NOP);
	guest.log(2);
	guest.epilogue(0);

	let start = guest.prologue();
	guest.address(A2, handler);
	guest.emit(&[addiu(A0, 0, 0), addiu(A1, 0, 1)]);
	guest.call("vblank", 8, addu(A3, 0, 0));
	guest.spawn(thread, 30);
	guest.epilogue(0);

	let mut machine = Machine::new();
	machine.load(&guest.build(start));
	machine.run(20_000);
	assert_eq!(machine.log(), [0u32; 0]);
	// A thread of a fresh module that only delays may still register a service.
	assert!(machine.sif.iop.busy());
	let wake = machine.sif.iop.next_wake().unwrap();
	assert!((36_000..45_000).contains(&wake), "{wake}");
	machine.run(30_000);
	assert_eq!(machine.log(), [1]);
	assert_eq!(machine.word(0x2000), 0);
	assert_eq!(machine.sif.iop.next_wake(), None);
	machine.sif.iop.vertical_blank(false);
	machine.run(2_000);
	assert_eq!(machine.log(), [1, 2]);
	assert_eq!(machine.word(0x2000), 0x77);
}

#[test]
fn a_thread_that_blocks_with_interrupts_off_does_not_stop_the_handlers() {
	let mut guest = Guest::new(&[("thbase", &[4, 6, 24]), ("vblank", &[8]), ("intrman", &[8])]);
	let handler = guest.prologue();
	guest.log(7);
	guest.epilogue(1);
	let thread = guest.prologue();
	guest.call("intrman", 8, NOP);
	guest.call("thbase", 24, NOP);
	guest.epilogue(0);
	let start = guest.prologue();
	guest.address(A2, handler);
	guest.emit(&[addiu(A0, 0, 0), addiu(A1, 0, 1)]);
	guest.call("vblank", 8, addu(A3, 0, 0));
	guest.spawn(thread, 30);
	guest.epilogue(0);

	let mut machine = Machine::new();
	machine.load(&guest.build(start));
	machine.run(5_000);
	machine.sif.iop.vertical_blank(false);
	machine.run(5_000);
	assert_eq!(machine.log(), [7]);
}

#[test]
fn a_command_of_the_ee_reaches_its_handler_which_answers() {
	let mut guest = Guest::new(&[("sifcmd", &[10, 12])]);
	// Echoes the word after the header, incremented, as command 0x21.
	let handler = guest.prologue();
	guest.emit(&[lw(T0, A0, 16), NOP, addiu(T0, T0, 1)]);
	guest.address(A1, DATA);
	guest.emit(&[
		sw(T0, A1, 16),
		addiu(A0, 0, 0x21),
		addiu(A2, 0, 20),
		addu(A3, 0, 0),
		sw(0, SP, 16),
	]);
	guest.call("sifcmd", 12, sw(0, SP, 20));
	guest.epilogue(0);

	let start = guest.prologue();
	guest.address(A1, handler);
	guest.emit(&[addiu(A0, 0, 0x20)]);
	guest.call("sifcmd", 10, addu(A2, 0, 0));
	guest.epilogue(0);

	let mut machine = Machine::new();
	machine.load(&guest.build(start));
	for (i, word) in [20, 0, 0x20, 0, 41].into_iter().enumerate() {
		write_u32(&mut machine.ram, SEND + at(i), word);
	}
	for (i, word) in [SEND, 0x0001_0000, 20, 0x44].into_iter().enumerate() {
		write_u32(&mut machine.ram, DESCRIPTORS + at(i), word);
	}
	machine
		.sif
		.execute_sif_set_dma(DESCRIPTORS, 1, &mut machine.ram);
	machine.run(1_000);
	assert!(machine.sif.deliver_sif0_reply(&mut machine.ram));
	assert_eq!(machine.word(COMMAND_BUFFER), 20);
	assert_eq!(machine.word(COMMAND_BUFFER + 8), 0x21);
	assert_eq!(machine.word(COMMAND_BUFFER + 16), 42);
}

#[test]
fn a_module_binds_and_calls_a_server_of_the_ee() {
	const CLIENT_DATA: u32 = DATA + 0x40;
	const BUFFER: u32 = DATA + 0x80;
	let mut guest = Guest::new(&[("thbase", &[4, 6]), ("sifcmd", &[15, 16])]);
	let thread = guest.prologue();
	guest.address(A0, CLIENT_DATA);
	guest.emit(&[lui(A1, 0x8000)]);
	guest.call("sifcmd", 15, addu(A2, 0, 0));
	guest.log(1);
	// Call function 9 with four bytes, the reply landing after them.
	guest.address(T0, BUFFER);
	guest.emit(&[
		addiu(T1, 0, 0x55),
		sw(T1, T0, 0),
		addiu(T1, 0, 4),
		sw(T1, SP, 16),
	]);
	guest.emit(&[
		addiu(T2, T0, 16),
		sw(T2, SP, 20),
		sw(T1, SP, 24),
		sw(0, SP, 28),
	]);
	guest.emit(&[sw(0, SP, 32), addu(A3, T0, 0)]);
	guest.address(A0, CLIENT_DATA);
	guest.emit(&[addiu(A1, 0, 9)]);
	guest.call("sifcmd", 16, addu(A2, 0, 0));
	guest.log(2);
	guest.epilogue(0);
	let start = guest.prologue();
	guest.spawn(thread, 30);
	guest.epilogue(0);

	let mut machine = Machine::new();
	machine.load(&guest.build(start));
	machine.run(5_000);
	assert!(
		machine.sif.deliver_sif0_reply(&mut machine.ram),
		"bind sent"
	);
	assert_eq!(machine.word(COMMAND_BUFFER + 8), 0x8000_0009);
	assert_eq!(machine.word(COMMAND_BUFFER + 32), 0x8000_0000);
	let client = machine.word(COMMAND_BUFFER + 28);
	assert_eq!(machine.log(), [0u32; 0], "blocked on the answer");

	// The EE's kernel answers: server 0x0030_0000, argument buffer 0x0031_0000.
	let rend = |machine: &mut Machine, command| {
		let words = [
			48,
			0,
			0x8000_0008,
			0,
			0,
			0,
			0,
			client,
			command,
			0x0030_0000,
			0x0031_0000,
			0,
			0,
			0,
		];
		machine.request(words, &[], 0);
		machine.run(5_000);
	};
	rend(&mut machine, 0x8000_0009);
	assert_eq!(machine.log(), [1]);
	assert!(
		machine.sif.deliver_sif0_reply(&mut machine.ram),
		"call sent"
	);
	assert_eq!(machine.word(COMMAND_BUFFER + 8), 0x8000_000A);
	assert_eq!(machine.word(COMMAND_BUFFER + 32), 9);
	assert_eq!(machine.word(COMMAND_BUFFER + 52), 0x0030_0000);
	assert_eq!(
		machine.word(0x0031_0000),
		0x55,
		"arguments at the server's buffer"
	);
	rend(&mut machine, 0x8000_000A);
	assert_eq!(machine.log(), [1, 2]);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn an_import_nothing_implements_is_recorded_and_fails() {
	let mut guest = Guest::new(&[("sysmem", &[99]), ("nothing", &[4])]);
	let start = guest.prologue();
	guest.call("sysmem", 99, NOP);
	guest.address(T0, DATA);
	guest.emit(&[sw(V0, T0, 0)]);
	guest.call("nothing", 4, NOP);
	guest.epilogue(2);
	let mut machine = Machine::new();
	let (_, result) = machine.load(&guest.build(start));
	assert_eq!(result, 2);
	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + DATA), u32::MAX);
	assert_eq!(
		machine.sif.iop.unimplemented(),
		[
			("nothing".to_owned(), 4, "guest".to_owned(), 1),
			("sysmem".to_owned(), 99, "guest".to_owned(), 1),
		]
	);
}

#[test]
fn a_module_loaded_long_after_boot_still_gets_its_start_time() {
	let mut machine = Machine::new();
	machine.cycle = 10 * 36_864_000;
	// The start routine sleeps a millisecond before returning.
	let mut guest = Guest::new(&[("thbase", &[33])]);
	let start = guest.prologue();
	guest.call("thbase", 33, addiu(A0, 0, 1000));
	guest.epilogue(2);
	let module = guest.build(start);
	let at = STAGE as usize;
	machine.sif.iop_ram[at..at + module.len()].copy_from_slice(&module);
	machine.call(SID_LOADFILE, 6, &[STAGE, 0], ARGUMENTS);
	machine.run(1_000);
	assert!(!machine.sif.has_sif0_reply(), "still starting");
	machine.run(50_000);
	assert!(machine.sif.deliver_sif0_reply(&mut machine.ram));
	assert_eq!(machine.word(RECEIVE + 4), 2);
	assert_eq!(machine.sif.iop.messages(), []);
}

#[test]
fn a_start_routine_that_exits_its_thread_leaves_the_module_loaded() {
	let mut guest = Guest::new(&[("thbase", &[8])]);
	let start = guest.prologue();
	guest.call("thbase", 8, NOP);
	let mut machine = Machine::new();
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	assert_eq!(machine.sif.iop.module_names().len(), 1);
}

#[test]
fn a_crashing_module_is_stopped_and_still_answered() {
	let mut guest = Guest::new(&[]);
	let start = guest.emit(&[lui(T0, 0x7000), lw(T1, T0, 0), NOP]);
	let mut machine = Machine::new();
	let (id, result) = machine.load(&guest.build(start));
	assert_eq!((id, result), (1, 1));
	assert!(machine.sif.iop.messages()[0].0.starts_with("fault:"));
}

#[test]
fn fixed_length_pools_allocate_block_and_free_blocks() {
	const PARAM: u32 = DATA + 0x200;
	const INFO: u32 = DATA + 0x240;
	const POOL_ID: u32 = DATA + 0x280;
	const BLOCK_PTR: u32 = DATA + 0x284;
	const WAITER_PTR: u32 = DATA + 0x288;
	const POLL_EMPTY: u32 = DATA + 0x28C;

	let mut guest = Guest::new(&[("thbase", &[4, 6, 33]), ("thfpool", &[4, 5, 6, 7, 9, 11])]);

	// High-priority waiter blocks in AllocateFpl until the lower-priority thread frees the sole block.
	let waiter = guest.prologue();
	guest.address(T0, POOL_ID);
	guest.emit(&[lw(A0, T0, 0), NOP]);
	guest.call("thfpool", 6, NOP);
	guest.address(T0, WAITER_PTR);
	guest.emit(&[sw(V0, T0, 0)]);
	guest.log(2);
	guest.epilogue(0);

	// Releaser delays briefly, then frees the first block so the waiter wakes with the same pointer.
	let releaser = guest.prologue();
	guest.call("thbase", 33, addiu(A0, 0, 50));
	guest.log(1);
	guest.address(T0, POOL_ID);
	guest.address(T1, BLOCK_PTR);
	guest.emit(&[lw(A0, T0, 0), lw(A1, T1, 0), NOP]);
	guest.call("thfpool", 9, NOP);
	guest.address(T0, POOL_ID);
	guest.emit(&[lw(A0, T0, 0), NOP]);
	guest.address(A1, INFO);
	guest.call("thfpool", 11, NOP);
	guest.epilogue(0);

	let start = guest.prologue();
	// Create a 1-block pool of 32-byte blocks.
	guest.address(T0, PARAM);
	guest.emit(&[
		sw(0, T0, 0),
		addiu(T1, 0, 0x77),
		sw(T1, T0, 4),
		addiu(T1, 0, 32),
		sw(T1, T0, 8),
		addiu(T1, 0, 1),
		sw(T1, T0, 12),
		addu(A0, T0, 0),
	]);
	guest.call("thfpool", 4, NOP);
	guest.address(T0, POOL_ID);
	guest.emit(&[sw(V0, T0, 0), addu(S0, V0, 0)]);
	// First poll succeeds; second poll returns NULL because the pool is exhausted.
	guest.call("thfpool", 7, addu(A0, S0, 0));
	guest.address(T0, BLOCK_PTR);
	guest.emit(&[sw(V0, T0, 0)]);
	guest.call("thfpool", 7, addu(A0, S0, 0));
	guest.address(T0, POLL_EMPTY);
	guest.emit(&[sw(V0, T0, 0)]);
	guest.spawn(waiter, 15);
	guest.spawn(releaser, 25);
	guest.epilogue(0);

	let mut machine = Machine::new();
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	machine.run(20_000);

	let base = machine.module_base();
	let first = read_u32(&machine.sif.iop_ram, base + BLOCK_PTR);
	let empty = read_u32(&machine.sif.iop_ram, base + POLL_EMPTY);
	let woken = read_u32(&machine.sif.iop_ram, base + WAITER_PTR);
	assert_ne!(first, 0, "first pAllocateFpl returns a block");
	assert_eq!(empty, 0, "second pAllocateFpl returns NULL when empty");
	assert_eq!(woken, first, "blocked AllocateFpl receives the freed block");
	assert_eq!(machine.log(), [1, 2]);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + INFO + 8), 32);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + INFO + 12), 1);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + INFO + 16), 0);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn usbd_accepts_driver_registration_on_an_empty_bus() {
	const RESULTS: u32 = DATA + 0x200;
	let mut guest = Guest::new(&[("usbd", &[4, 5, 6, 9])]);
	let start = guest.prologue();
	guest.address(S0, RESULTS);
	guest.call("usbd", 4, addu(A0, S0, 0));
	guest.emit(&[sw(V0, S0, 0)]);
	guest.call("usbd", 6, addu(A0, 0, 0));
	guest.emit(&[sw(V0, S0, 4)]);
	guest.call("usbd", 9, addu(A0, 0, 0));
	guest.emit(&[sw(V0, S0, 8)]);
	guest.call("usbd", 5, addu(A0, S0, 0));
	guest.emit(&[sw(V0, S0, 12)]);
	guest.epilogue(0);

	let mut machine = Machine::new();
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + RESULTS), 0);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + RESULTS + 4), 0);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + RESULTS + 8), u32::MAX);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + RESULTS + 12), 0);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn dmacman_and_sio2_dma_poll_dualshock2_with_irq17() {
	const TX_BUF: u32 = DATA + 0x200;
	const RX_BUF: u32 = DATA + 0x300;
	const IRQ_FLAG: u32 = DATA + 0x400;
	let mut guest = Guest::new(&[
		("intrman", &[4, 6]),
		("dmacman", &[28, 32, 33, 34]),
		("thbase", &[4, 6, 33]),
	]);

	// IRQ 17 handler: acknowledge SIO2 ISTAT and write 1 to IRQ_FLAG.
	let irq_handler = guest.emit(&[
		lui(T0, 0x1F81),
		addiu(T1, 0, 1),
		sw(T1, T0, -0x7D80), // 0x1F80_8280 (SIO2 ISTAT)
	]);
	guest.address(T0, IRQ_FLAG);
	guest.emit(&[sw(T1, T0, 0), jr(RA), addiu(V0, 0, 1)]);

	let worker = guest.prologue();
	// Configure DMA priorities and enable channels 11 (SIO2in) and 12 (SIO2out).
	guest.emit(&[addiu(A0, 0, 11)]);
	guest.call("dmacman", 33, addiu(A1, 0, 3));
	guest.call("dmacman", 34, addiu(A0, 0, 11));
	guest.emit(&[addiu(A0, 0, 12)]);
	guest.call("dmacman", 33, addiu(A1, 0, 3));
	guest.call("dmacman", 34, addiu(A0, 0, 12));

	// Write a 5-byte digital poll command {0x01, 0x42, 0x00, 0x00, 0x00} into TX_BUF.
	guest.address(S0, TX_BUF);
	guest.emit(&[
		addiu(T0, 0, 0x4201),
		sw(T0, S0, 0),
		sw(0, S0, 4),
		// Program SIO2 CmdQueue[0] = port 0, length 5 (`5 << 8 = 0x500`), CmdQueue[1] = 0.
		lui(T0, 0x1F81),
		addiu(T1, 0, 0x0500),
		sw(T1, T0, -0x7E00), // 0x1F80_8200
		sw(0, T0, -0x7DFC),  // 0x1F80_8204
	]);

	// sceSetSliceDMA(11, TX_BUF, 4 words = 16 bytes, 1 block, dir=1 FROM_MEM)
	guest.emit(&[addiu(T0, 0, 1), sw(T0, SP, 16)]);
	guest.address(A1, TX_BUF);
	guest.emit(&[addiu(A0, 0, 11), addiu(A2, 0, 4)]);
	guest.call("dmacman", 28, addiu(A3, 0, 1));
	guest.call("dmacman", 32, addiu(A0, 0, 11));

	// Start SIO2 transfer (CTRL = 0x3BD -> raises IRQ 17).
	guest.emit(&[
		lui(T0, 0x1F81),
		addiu(T1, 0, 0x03BD),
		sw(T1, T0, -0x7D98), // 0x1F80_8268
	]);

	// sceSetSliceDMA(12, RX_BUF, 4 words = 16 bytes, 1 block, dir=0 TO_MEM)
	guest.emit(&[sw(0, SP, 16)]);
	guest.address(A1, RX_BUF);
	guest.emit(&[addiu(A0, 0, 12), addiu(A2, 0, 4)]);
	guest.call("dmacman", 28, addiu(A3, 0, 1));
	guest.call("dmacman", 32, addiu(A0, 0, 12));

	guest.call("thbase", 33, addiu(A0, 0, 500));
	guest.epilogue(0);

	let start = guest.prologue();
	guest.address(A2, irq_handler);
	guest.emit(&[addiu(A0, 0, 17), addiu(A1, 0, 0)]);
	guest.call("intrman", 4, addu(A3, 0, 0));
	guest.call("intrman", 6, addiu(A0, 0, 17));
	guest.spawn(worker, 20);
	guest.epilogue(0);

	let mut machine = Machine::new();
	let pad = reforgeon_input::PadState {
		buttons: reforgeon_input::DS2_CROSS | reforgeon_input::DS2_START,
		..reforgeon_input::PadState::default()
	};
	machine.sif.iop.set_pad_state(0, true, pad.to_dualshock2());
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	machine.run(50_000);

	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + IRQ_FLAG), 1);
	let rx_at = (base + RX_BUF) as usize;
	let rx = &machine.sif.iop_ram[rx_at..rx_at + 5];
	let expected = (!(reforgeon_input::DS2_CROSS | reforgeon_input::DS2_START)).to_le_bytes();
	assert_eq!(rx, &[0xFF, 0x41, 0x5A, expected[0], expected[1]]);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn refer_thread_status_preserves_create_thread_attr_and_option() {
	const PARAM: u32 = DATA + 0x200;
	const STATUS: u32 = DATA + 0x300;
	const OPTION_TAG: u32 = 0x0012_3456;
	let mut guest = Guest::new(&[("thbase", &[4, 6, 22])]);

	let worker = guest.prologue();
	guest.address(A1, STATUS);
	guest.call("thbase", 22, addu(A0, 0, 0));
	guest.epilogue(0);

	let start = guest.prologue();
	guest.address(T0, PARAM);
	guest.address(T1, worker);
	guest.emit(&[
		lui(T2, 0x0200),
		sw(T2, T0, 0),
		lui(T2, OPTION_TAG >> 16),
		ori(T2, T2, OPTION_TAG & 0xFFFF),
		sw(T2, T0, 4),
		sw(T1, T0, 8),
		addiu(T2, 0, 0x800),
		sw(T2, T0, 12),
		addiu(T2, 0, 20),
		sw(T2, T0, 16),
		addu(A0, T0, 0),
	]);
	guest.call("thbase", 4, NOP);
	guest.emit(&[addu(A0, V0, 0)]);
	guest.call("thbase", 6, addu(A1, 0, 0));
	guest.epilogue(0);

	let mut machine = Machine::new();
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	machine.run(20_000);

	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + STATUS), 0x0200_0000);
	assert_eq!(
		read_u32(&machine.sif.iop_ram, base + STATUS + 4),
		OPTION_TAG
	);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn sysclib_strtok_splits_delimited_string_and_stops_at_end() {
	const INPUT: u32 = DATA + 0x100;
	const DELIM: u32 = DATA + 0x140;
	const OUT: u32 = DATA + 0x180;
	let mut guest = Guest::new(&[("sysclib", &[35])]);

	let start = guest.prologue();
	// Write "wad/,sound/\0" at INPUT and ",\0" at DELIM.
	guest.address(T0, INPUT);
	guest.emit(&[
		lui(T1, 0x2F64),
		ori(T1, T1, 0x6177), // "wad/"
		sw(T1, T0, 0),
		lui(T1, 0x756F),
		ori(T1, T1, 0x732C), // ",sou"
		sw(T1, T0, 4),
		lui(T1, 0x002F),
		ori(T1, T1, 0x646E), // "nd/\0"
		sw(T1, T0, 8),
	]);
	guest.address(T1, DELIM);
	guest.emit(&[addiu(T2, 0, 0x2C), sw(T2, T1, 0)]);

	// First call: strtok(INPUT, DELIM) -> OUT[0]
	guest.address(A0, INPUT);
	guest.address(A1, DELIM);
	guest.call("sysclib", 35, NOP);
	guest.address(T0, OUT);
	guest.emit(&[sw(V0, T0, 0)]);

	// Second call: strtok(NULL, DELIM) -> OUT[1]
	guest.address(A1, DELIM);
	guest.call("sysclib", 35, addu(A0, 0, 0));
	guest.address(T0, OUT);
	guest.emit(&[sw(V0, T0, 4)]);

	// Third call: strtok(NULL, DELIM) -> OUT[2] (NULL)
	guest.address(A1, DELIM);
	guest.call("sysclib", 35, addu(A0, 0, 0));
	guest.address(T0, OUT);
	guest.emit(&[sw(V0, T0, 8)]);

	guest.epilogue(0);

	let mut machine = Machine::new();
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + OUT), base + INPUT);
	assert_eq!(
		read_u32(&machine.sif.iop_ram, base + OUT + 4),
		base + INPUT + 5
	);
	assert_eq!(read_u32(&machine.sif.iop_ram, base + OUT + 8), 0);
	assert_eq!(machine.sif.iop_ram[(base + INPUT + 4) as usize], 0);
	assert_eq!(machine.sif.iop.unimplemented(), []);
}

#[test]
fn is_answered_keeps_custom_fileio_driver_and_skips_system_fileio() {
	assert!(
		!super::is_answered("fileio_driver", "cdrom0:\\IOP\\FILEIO.IRX"),
		"custom fileio_driver must execute on the IOP"
	);
	assert!(super::is_answered(
		"FILEIO_service",
		"cdrom0:\\IOP\\FILEIO.IRX"
	));
	assert!(super::is_answered("", "cdrom0:\\IOP\\FILEIO.IRX"));
}

#[test]
fn sif_set_dma_routes_iop_registered_system_range_command() {
	const MARK: u32 = DATA + 0x100;
	const CMD_ID: u32 = 0x8000_0014;
	let mut guest = Guest::new(&[("sifcmd", &[10])]);

	let handler = guest.prologue();
	guest.address(T0, MARK);
	guest.emit(&[lw(T1, A0, 16), NOP, sw(T1, T0, 0)]);
	guest.epilogue(0);

	let start = guest.prologue();
	guest.address(A1, handler);
	guest.emit(&[lui(A0, CMD_ID >> 16), ori(A0, A0, CMD_ID & 0xFFFF)]);
	guest.call("sifcmd", 10, addu(A2, 0, 0));
	guest.epilogue(0);

	let mut machine = Machine::new();
	assert_eq!(machine.load(&guest.build(start)), (1, 0));
	assert_eq!(machine.sif.iop.command_ids(), vec![CMD_ID]);

	// Build a 1-descriptor SifSetDma transferring a 0x8000_0014 packet to IOP_CMD_BUFFER.
	let pkt_addr = 0x0011_0000u32;
	write_u32(&mut machine.ram, pkt_addr, 24);
	write_u32(&mut machine.ram, pkt_addr + 8, CMD_ID);
	write_u32(&mut machine.ram, pkt_addr + 16, 0xDEAD_BEEF);
	write_u32(&mut machine.ram, DESCRIPTORS, pkt_addr);
	write_u32(&mut machine.ram, DESCRIPTORS + 4, machine.sif.sys_regs[0]);
	write_u32(&mut machine.ram, DESCRIPTORS + 8, 24);
	write_u32(&mut machine.ram, DESCRIPTORS + 12, 0);

	machine
		.sif
		.execute_sif_set_dma(DESCRIPTORS, 1, &mut machine.ram);
	machine.run(20_000);

	let base = machine.module_base();
	assert_eq!(read_u32(&machine.sif.iop_ram, base + MARK), 0xDEAD_BEEF);
}
