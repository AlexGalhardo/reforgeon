//! The IOP side of the `SIF`: DMA to the EE (`sifman`), command packets and RPC servers
//! (`sifcmd`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::intr::{Handler, Source};
use super::thread::{KE_ERROR, State, Wait};
use super::{
	Call, Env, Iop, Outbound, RETURN_EXEC, RETURN_RPC, Ticket, read_u32, trampoline, write_bytes,
	write_u32,
};

/// `SifRpcClientData_t` offsets.
const CD_BUFFER: u32 = 0x14;
const CD_CANCEL_BUFFER: u32 = 0x18;
const CD_END_FUNCTION: u32 = 0x1C;
const CD_END_ARGUMENT: u32 = 0x20;
const CD_SERVER: u32 = 0x24;
const COMMAND_BIND: u32 = 0x8000_0009;
const COMMAND_CALL: u32 = 0x8000_000A;
/// Mode bit of a bind or call that returns at once.
const NO_WAIT: u32 = 1;
const MAX_CLIENTS: usize = 64;
/// `SifRpcServerData_t` offsets.
const SD_FUNCTION: u32 = 0x04;
const SD_BUFFER: u32 = 0x08;
const SD_SIZE: u32 = 0x0C;
const SD_CANCEL_BUFFER: u32 = 0x14;
const SD_CLIENT: u32 = 0x1C;
const SD_NUMBER: u32 = 0x24;
const SD_RECEIVE: u32 = 0x28;
const SD_RECEIVE_SIZE: u32 = 0x2C;
const SD_QUEUE: u32 = 0x40;
/// Buffers in kernel memory that hold command packets from the EE.
const COMMAND_BUFFERS: u32 = 0x0200;
const COMMAND_SLOTS: u32 = 8;
/// Longest command packet, header included.
pub(crate) const MAX_PACKET: usize = 112;
const PACKET_BYTES: u32 = 112;
const MAX_SERVERS: usize = 32;
const MAX_REQUESTS: usize = 16;
/// Largest block moved between the processors in one descriptor.
const MAX_TRANSFER: u32 = 0x0020_0000;

#[derive(Debug, Clone)]
struct Queue {
	thread: i32,
	/// Server data addresses with a request waiting.
	pending: VecDeque<u32>,
}

#[derive(Debug, Clone)]
struct Request {
	ticket: Ticket,
	number: u32,
	size: u32,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Rpc {
	queues: BTreeMap<u32, Queue>,
	/// Server data address of each registered service id.
	servers: BTreeMap<u32, u32>,
	requests: BTreeMap<u32, VecDeque<Request>>,
	/// `(handler, argument, gp)` of each command id.
	commands: BTreeMap<u32, (u32, u32, u32)>,
	registers: [u32; 32],
	next_buffer: u32,
	next_transfer: u32,
	/// Client structures whose bind or call the EE has not answered.
	waiting: BTreeSet<u32>,
	next_request: u32,
}

impl Iop {
	/// The server a module registered under `sid`: its data address, argument buffer and
	/// cancel buffer.
	pub(crate) fn server(&self, sid: u32, ram: &[u8]) -> Option<(u32, u32, u32)> {
		let &data = self.rpc.servers.get(&sid)?;
		Some((
			data,
			read_u32(ram, data + SD_BUFFER),
			read_u32(ram, data + SD_CANCEL_BUFFER),
		))
	}

	/// The buffers of the server whose data is at `address`.
	pub(crate) fn server_buffers(&self, address: u32, ram: &[u8]) -> Option<[u32; 2]> {
		self.server_id(address).map(|_| {
			[
				read_u32(ram, address + SD_BUFFER),
				read_u32(ram, address + SD_CANCEL_BUFFER),
			]
		})
	}

	/// The service id of the server whose data is at `address`.
	pub(crate) fn server_id(&self, address: u32) -> Option<u32> {
		self.rpc
			.servers
			.iter()
			.find(|&(_, &data)| data == address)
			.map(|(&sid, _)| sid)
	}

	/// Hands an EE call to the module server at `data`. `size` bytes of arguments are already
	/// in the server's buffer.
	pub(crate) fn call(
		&mut self,
		data: u32,
		ticket: Ticket,
		number: u32,
		size: u32,
		env: &mut Env<'_>,
	) {
		self.stir();
		let queue_address = read_u32(env.ram, data + SD_QUEUE);
		let requests = self.rpc.requests.entry(data).or_default();
		let Some(queue) = self.rpc.queues.get_mut(&queue_address) else {
			return;
		};
		if requests.len() >= MAX_REQUESTS {
			return;
		}
		requests.push_back(Request {
			ticket,
			number,
			size,
		});
		queue.pending.push_back(data);
		let thread = queue.thread;
		match self.threads.all.get(&thread).map(|t| t.state) {
			Some(State::Waiting(Wait::Rpc(q))) if q == queue_address => {
				if let Some(next) = self.next_request(queue_address)
					&& let Some(t) = self.threads.all.get_mut(&thread)
				{
					t.serving = Some((next, queue_address));
					let mut cpu = std::mem::take(&mut t.cpu);
					self.enter_server(&mut cpu, next, env.ram);
					if let Some(t) = self.threads.all.get_mut(&thread) {
						t.cpu = cpu;
					}
					self.threads.ready(thread);
				}
			}
			// A thread with its own loop sleeps between requests.
			Some(State::Waiting(Wait::Sleep)) => self.wake(thread, 0),
			_ => {}
		}
	}

	fn next_request(&mut self, queue: u32) -> Option<u32> {
		self.rpc.queues.get_mut(&queue)?.pending.pop_front()
	}

	/// Points `cpu` at the function of the server at `data`, for its oldest request.
	fn enter_server(&self, cpu: &mut super::cpu::Cpu, data: u32, ram: &mut [u8]) {
		let Some(request) = self.rpc.requests.get(&data).and_then(VecDeque::front) else {
			return;
		};
		let buffer = read_u32(ram, data + SD_BUFFER);
		write_u32(ram, data + SD_SIZE, request.size);
		write_u32(ram, data + SD_CLIENT, request.ticket.client);
		write_u32(ram, data + SD_NUMBER, request.number);
		write_u32(ram, data + SD_RECEIVE, request.ticket.receive);
		write_u32(ram, data + SD_RECEIVE_SIZE, request.ticket.receive_size);
		cpu.jump(read_u32(ram, data + SD_FUNCTION));
		cpu.set(4, request.number);
		cpu.set(5, buffer);
		cpu.set(6, request.size);
		cpu.set(31, trampoline(RETURN_RPC));
	}

	/// Completes the oldest request of `data` with the reply its function returned.
	fn finish_request(&mut self, data: u32, result: u32, ram: &[u8]) {
		let Some(request) = self
			.rpc
			.requests
			.get_mut(&data)
			.and_then(VecDeque::pop_front)
		else {
			return;
		};
		let size = request.ticket.receive_size.min(MAX_TRANSFER) as usize;
		let reply = if result == 0 {
			Vec::new()
		} else {
			let at = (result as usize & 0x001F_FFFF).min(ram.len());
			ram[at..at.saturating_add(size).min(ram.len())].to_vec()
		};
		self.outbox.push(Outbound::Complete {
			ticket: request.ticket,
			data: reply,
		});
	}

	/// A server function called by `sceSifRpcLoop` returned.
	pub(super) fn rpc_returned(&mut self, env: &mut Env<'_>) {
		let result = self.cpu.reg(2);
		let serving = self
			.threads
			.current()
			.and_then(|id| self.threads.all.get_mut(&id))
			.and_then(|t| t.serving.take());
		let Some((data, queue)) = serving else {
			return self.exit_thread(false);
		};
		self.finish_request(data, result, env.ram);
		self.serve(queue, env);
	}

	/// Runs the next request of `queue` on the current thread, or waits for one.
	fn serve(&mut self, queue: u32, env: &mut Env<'_>) {
		if let Some(next) = self.next_request(queue) {
			if let Some(t) = self
				.threads
				.current()
				.and_then(|id| self.threads.all.get_mut(&id))
			{
				t.serving = Some((next, queue));
			}
			let mut cpu = std::mem::take(&mut self.cpu);
			self.enter_server(&mut cpu, next, env.ram);
			self.cpu = cpu;
		} else {
			let _ = self.block(Wait::Rpc(queue));
		}
	}

	/// A function called by `sceSifExecRequest` returned.
	pub(super) fn exec_returned(&mut self, env: &mut Env<'_>) {
		let result = self.cpu.reg(2);
		let executing = self
			.threads
			.current()
			.and_then(|id| self.threads.all.get_mut(&id))
			.and_then(|t| t.executing.take());
		let Some((data, ra)) = executing else {
			return self.exit_thread(false);
		};
		self.finish_request(data, result, env.ram);
		self.cpu.jump(ra);
		self.cpu.set(2, 0);
	}

	/// Whether a module handles command `id`.
	pub(crate) fn handles_command(&self, id: u32) -> bool {
		self.rpc.commands.contains_key(&id)
	}

	/// Command IDs registered by loaded IOP modules via `sceSifAddCmdHandler`.
	#[must_use]
	pub fn command_ids(&self) -> Vec<u32> {
		self.rpc.commands.keys().copied().collect()
	}

	/// Delivers a command packet of the EE to the module handler for it.
	pub(crate) fn command(&mut self, id: u32, packet: &[u8], ram: &mut [u8]) {
		let Some(&(entry, argument, gp)) = self.rpc.commands.get(&id) else {
			return;
		};
		let buffer = COMMAND_BUFFERS + (self.rpc.next_buffer % COMMAND_SLOTS) * PACKET_BYTES;
		self.rpc.next_buffer = self.rpc.next_buffer.wrapping_add(1);
		let length = packet.len().min(MAX_PACKET);
		write_bytes(ram, buffer, &packet[..length]);
		self.stir();
		self.intr.queue(Handler {
			entry,
			arguments: [buffer, argument],
			gp,
			source: Source::Plain,
		});
	}

	/// Queues a request of the IOP for a server of the EE. `tail` follows the client address.
	fn request(&mut self, command: u32, client: u32, tail: &[u32], data: Option<(u32, Vec<u8>)>) {
		self.rpc.next_request = self.rpc.next_request.wrapping_add(1);
		// Header, then `rec_id`, `pkt_addr`, `rpc_id` and `client`.
		let mut words = vec![64, 0, command, 0, 0, 0, self.rpc.next_request, client];
		words.extend_from_slice(tail);
		words.resize(16, 0);
		self.outbox.push(Outbound::Command {
			packet: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
			data,
		});
		self.rpc.waiting.insert(client);
	}

	/// Returns at once or blocks until the EE answers, as `mode` asks.
	fn await_reply(&mut self, client: u32, mode: u32) -> Call {
		if mode & NO_WAIT != 0 || self.intr.in_handler() {
			Call::Return(0)
		} else {
			self.block(Wait::Reply(client))
		}
	}

	/// `sceSifBindRpc(client, sid, mode)`: the reply fills the client's server and buffers.
	fn bind_server(&mut self, ram: &mut [u8], client: u32, sid: u32, mode: u32) -> Call {
		if self.rpc.waiting.len() >= MAX_CLIENTS {
			return Call::Return(KE_ERROR);
		}
		write_u32(ram, client.wrapping_add(CD_SERVER), 0);
		write_u32(ram, client.wrapping_add(CD_END_FUNCTION), 0);
		self.request(COMMAND_BIND, client, &[sid], None);
		self.await_reply(client, mode)
	}

	/// `sceSifCallRpc(client, number, mode, send, send size, receive, receive size, function,
	/// argument)`.
	fn call_server(&mut self, env: &mut Env<'_>) -> Call {
		let [
			client,
			number,
			mode,
			send,
			size,
			receive,
			receive_size,
			function,
			argument,
		] = [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|i| self.argument(env.ram, i));
		let server = read_u32(env.ram, client.wrapping_add(CD_SERVER));
		if server == 0 || self.rpc.waiting.len() >= MAX_CLIENTS {
			return Call::Return(KE_ERROR);
		}
		write_u32(env.ram, client.wrapping_add(CD_END_FUNCTION), function);
		write_u32(env.ram, client.wrapping_add(CD_END_ARGUMENT), argument);
		let from = (send as usize & 0x001F_FFFF).min(env.ram.len());
		let to = from
			.saturating_add(size.min(MAX_TRANSFER) as usize)
			.min(env.ram.len());
		let buffer = read_u32(env.ram, client.wrapping_add(CD_BUFFER));
		let data = (to > from).then(|| (buffer, env.ram[from..to].to_vec()));
		// `{number, send size, receive, receive size, notify, server}`
		let tail = [number, size, receive, receive_size, 1, server];
		self.request(COMMAND_CALL, client, &tail, data);
		self.await_reply(client, mode)
	}

	/// The EE answered a request of the IOP (`SIF_CMD_REND` sent over `SIF1`).
	pub(crate) fn request_answered(&mut self, packet: &[u8], ram: &mut [u8]) {
		let word = |index: usize| {
			packet
				.get(index * 4..index * 4 + 4)
				.and_then(|b| b.try_into().ok())
				.map_or(0, u32::from_le_bytes)
		};
		let (client, command) = (word(7), word(8));
		if !self.rpc.waiting.remove(&client) {
			return;
		}
		self.stir();
		if command == COMMAND_BIND {
			write_u32(ram, client.wrapping_add(CD_SERVER), word(9));
			write_u32(ram, client.wrapping_add(CD_BUFFER), word(10));
			write_u32(ram, client.wrapping_add(CD_CANCEL_BUFFER), word(11));
		} else {
			let function = read_u32(ram, client.wrapping_add(CD_END_FUNCTION));
			if function != 0 {
				let argument = read_u32(ram, client.wrapping_add(CD_END_ARGUMENT));
				let gp = self
					.modules
					.iter()
					.find(|m| (m.base..m.base + m.size).contains(&(function & 0x001F_FFFF)))
					.map_or(0, |m| m.gp);
				self.intr.queue(Handler {
					entry: function,
					arguments: [argument, 0],
					gp,
					source: Source::Plain,
				});
			}
		}
		for (id, _) in self.threads.waiting(|w| w == Wait::Reply(client)) {
			self.wake(id, 0);
		}
	}

	/// Copies each `{source, destination, size, attribute}` descriptor to EE memory.
	fn transfer(&mut self, descriptors: u32, count: u32, env: &mut Env<'_>) -> u32 {
		for index in 0..count.min(32) {
			let at = descriptors.wrapping_add(index * 16);
			let source = read_u32(env.ram, at) as usize & 0x001F_FFFF;
			let destination = read_u32(env.ram, at + 4) as usize & 0x01FF_FFFF;
			let size = read_u32(env.ram, at + 8).min(MAX_TRANSFER) as usize;
			let length = size
				.min(env.ram.len().saturating_sub(source))
				.min(env.ee.len().saturating_sub(destination));
			if length > 0 {
				env.ee[destination..destination + length]
					.copy_from_slice(&env.ram[source..source + length]);
			}
		}
		self.rpc.next_transfer = self.rpc.next_transfer.wrapping_add(1).max(1);
		self.rpc.next_transfer
	}

	pub(super) fn sifman(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let value = match ordinal {
			// `sceSifInit`, `sceSifSetDChain`
			5 | 6 => 0,
			7 => self.transfer(a[0], a[1], env),
			// `sceSifDmaStat`: transfers complete at once.
			8 => u32::MAX,
			29 => 1,
			// `sceSifSetDmaIntr(descriptors, count, function, argument)`
			32 => {
				let id = self.transfer(a[0], a[1], env);
				if a[2] != 0 {
					let gp = self.cpu.reg(28);
					self.intr.queue(Handler {
						entry: a[2],
						arguments: [a[3], 0],
						gp,
						source: Source::Plain,
					});
				}
				id
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}

	/// `sceSifSendCmd(id, packet, size, source, destination, extra)`.
	fn send_command(&mut self, env: &mut Env<'_>) -> u32 {
		let a = [0, 1, 2, 3, 4, 5].map(|i| self.argument(env.ram, i));
		let [id, packet, size, source, destination, extra] = a;
		let size = (size as usize).clamp(16, MAX_PACKET);
		let extra = extra.min(MAX_TRANSFER);
		let at = (packet as usize & 0x001F_FFFF).min(env.ram.len());
		let mut bytes = vec![0; size];
		let available = size.min(env.ram.len() - at);
		bytes[..available].copy_from_slice(&env.ram[at..at + available]);
		// `{size:8, extra size:24, extra destination, command id, option}`
		let header = [
			u32::try_from(size).unwrap_or(16) | (extra << 8),
			if extra > 0 { destination } else { 0 },
			id,
		];
		for (slot, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(header) {
			*slot = word.to_le_bytes();
		}
		let data = (extra > 0).then(|| {
			let from = (source as usize & 0x001F_FFFF).min(env.ram.len());
			let to = from.saturating_add(extra as usize).min(env.ram.len());
			(destination, env.ram[from..to].to_vec())
		});
		self.outbox.push(Outbound::Command {
			packet: bytes,
			data,
		});
		self.rpc.next_transfer = self.rpc.next_transfer.wrapping_add(1).max(1);
		self.rpc.next_transfer
	}

	#[expect(clippy::too_many_lines, reason = "one arm per library function")]
	pub(super) fn sifcmd(&mut self, ordinal: u16, env: &mut Env<'_>) -> Call {
		let a = [0, 1, 2, 3].map(|i| self.argument(env.ram, i));
		let value = match ordinal {
			// Initialisation and the buffers the handler tables would live in.
			4 | 5 | 8 | 9 | 14 => 0,
			15 => return self.bind_server(env.ram, a[0], a[1], a[2]),
			16 => return self.call_server(env),
			// `sceSifCheckStatRpc`: whether the request is still being served.
			18 => u32::from(self.rpc.waiting.contains(&a[0])),
			6 => self.rpc.registers[(a[0] & 31) as usize],
			7 => {
				self.rpc.registers[(a[0] & 31) as usize] = a[1];
				0
			}
			// `sceSifAddCmdHandler(id, handler, argument)`
			10 => {
				if self.rpc.commands.len() < 64 {
					let gp = self.cpu.reg(28);
					self.rpc.commands.insert(a[0], (a[1], a[2], gp));
				}
				0
			}
			11 => {
				self.rpc.commands.remove(&a[0]);
				0
			}
			12 | 13 => self.send_command(env),
			// `sceSifSendCmdIntr(..., function, argument)`
			28 | 29 => {
				let (function, argument) =
					super::intr::read_pair(env.ram, self.cpu.reg(29).wrapping_add(24));
				let id = self.send_command(env);
				if function != 0 {
					let gp = self.cpu.reg(28);
					self.intr.queue(Handler {
						entry: function,
						arguments: [argument, 0],
						gp,
						source: Source::Plain,
					});
				}
				id
			}
			// `sceSifRegisterRpc(data, sid, function, buffer, cancel, cancel buffer, queue)`
			17 => {
				let data = a[0];
				let [cancel, cancel_buffer, queue] = [4, 5, 6].map(|i| self.argument(env.ram, i));
				if data != 0 && self.rpc.servers.len() < MAX_SERVERS {
					for (offset, word) in [
						(0, a[1]),
						(SD_FUNCTION, a[2]),
						(SD_BUFFER, a[3]),
						(0x10, cancel),
						(SD_CANCEL_BUFFER, cancel_buffer),
						(SD_QUEUE, queue),
					] {
						write_u32(env.ram, data.wrapping_add(offset), word);
					}
					self.rpc.servers.insert(a[1], data);
				}
				data
			}
			// `sceSifSetRpcQueue(queue, thread)`
			19 => {
				if self.rpc.queues.len() < MAX_SERVERS {
					write_u32(env.ram, a[0], a[1]);
					self.rpc.queues.insert(
						a[0],
						Queue {
							thread: a[1].cast_signed(),
							pending: VecDeque::new(),
						},
					);
				}
				0
			}
			20 => self.next_request(a[0]).unwrap_or(0),
			21 => {
				let ra = self.cpu.reg(31);
				let Some(id) = self.threads.current() else {
					return Call::Return(KE_ERROR);
				};
				let waiting = self.rpc.requests.get(&a[0]).is_some_and(|r| !r.is_empty());
				if !waiting || self.intr.in_handler() {
					return Call::Return(KE_ERROR);
				}
				if let Some(t) = self.threads.all.get_mut(&id) {
					t.executing = Some((a[0], ra));
				}
				let mut cpu = std::mem::take(&mut self.cpu);
				self.enter_server(&mut cpu, a[0], env.ram);
				cpu.set(31, trampoline(RETURN_EXEC));
				self.cpu = cpu;
				return Call::Done;
			}
			22 => {
				if self.intr.in_handler() {
					return Call::Return(KE_ERROR);
				}
				self.serve(a[0], env);
				return Call::Done;
			}
			// `sceSifGetOtherData(receive, source in EE memory, destination, size, mode)`
			23 => {
				let size = self.argument(env.ram, 3).min(MAX_TRANSFER) as usize;
				let from = (a[1] as usize & 0x01FF_FFFF).min(env.ee.len());
				let to = from.saturating_add(size).min(env.ee.len());
				write_bytes(env.ram, a[2], &env.ee[from..to]);
				0
			}
			24 => {
				self.rpc.servers.retain(|_, data| *data != a[0]);
				self.rpc.requests.remove(&a[0]);
				a[0]
			}
			25 => {
				self.rpc.queues.remove(&a[0]);
				a[0]
			}
			_ => return Call::Missing,
		};
		Call::Return(value)
	}
}
