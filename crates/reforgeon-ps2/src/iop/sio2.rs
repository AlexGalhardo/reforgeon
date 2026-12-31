//! PlayStation 2 Serial I/O 2 (`SIO2`) controller and `DualShock 2` serial protocol.
//!
//! `SIO2` sits on the IOP bus at `0x1F80_8200..=0x1F80_8280`, raises IOP IRQ 17 when a
//! queued transfer starts, and pairs with IOP DMA channels 11 (`SIO2in`) and 12 (`SIO2out`).

use std::collections::VecDeque;

use reforgeon_input::{
	DS2_CIRCLE, DS2_CROSS, DS2_DOWN, DS2_L1, DS2_L2, DS2_LEFT, DS2_R1, DS2_R2, DS2_RIGHT,
	DS2_SQUARE, DS2_TRIANGLE, DS2_UP, DualShock2State,
};

/// Base physical address of the `SIO2` register block on the IOP bus.
pub(crate) const SIO2_BASE: u32 = 0x1F80_8200;
/// Size in bytes of the `SIO2` register block (`0x1F80_8200..=0x1F80_8283`).
pub(crate) const SIO2_SIZE: u32 = 0x84;

const CTRL_START_TRANSFER: u32 = 0x0000_0001;
const CTRL_RESET_VALUE: u32 = 0x0000_03BC;

const CMD_STAT_DISCONNECTED: u32 = 0x0001_D100;
const CMD_STAT_NO_DEVICES_MISSING: u32 = 0x0000_1000;
const CMD_STAT_PORT_1_MISSING: u32 = 0x0001_D000;
const CMD_STAT_PORT_2_MISSING: u32 = 0x0002_D000;
const CMD_STAT_ONE_PORT_OPEN: u32 = 0x0000_0100;
const CMD_STAT_TWO_PORTS_OPEN: u32 = 0x0000_0200;

const PORT_STAT_DEFAULT: u32 = 0x0000_000F;

const SIO_MODE_PAD: u8 = 0x01;
const SIO_MODE_MULTITAP: u8 = 0x21;
const SIO_MODE_INFRARED: u8 = 0x61;
const SIO_MODE_MEMCARD: u8 = 0x81;

const MAX_FIFO_BYTES: usize = 4096;

/// Operating mode reported by a `DualShock 2` controller on byte 1 of each packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum PadMode {
	Digital = 0x41,
	Analog = 0x73,
	DualShock2 = 0x79,
}

/// State of the controller's analog mode LED and physical mode-button lock (`0x44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnalogLed {
	Off,
	On,
	Locked,
}

impl AnalogLed {
	const fn is_on(self) -> bool {
		!matches!(self, Self::Off)
	}
}

/// Clean-room `DualShock 2` serial peripheral state machine (commands `0x40..=0x4F`).
#[derive(Debug, Clone)]
struct DualShock2 {
	connected: bool,
	state: DualShock2State,
	mode: PadMode,
	in_config: bool,
	analog_led: AnalogLed,
	response_mask: u32,
	small_motor_slot: u8,
	large_motor_slot: u8,
	cmd: u8,
	byte_index: usize,
	cmd_stage: bool,
}

impl DualShock2 {
	fn new(connected: bool) -> Self {
		Self {
			connected,
			state: DualShock2State::default(),
			mode: PadMode::Digital,
			in_config: false,
			analog_led: AnalogLed::Off,
			response_mask: 0,
			small_motor_slot: 0xFF,
			large_motor_slot: 0xFF,
			cmd: 0,
			byte_index: 1,
			cmd_stage: false,
		}
	}

	/// Resets per-packet framing at the start of a new `SIO2` pad command.
	const fn start_packet(&mut self) {
		self.byte_index = 1;
		self.cmd = 0;
		self.cmd_stage = false;
	}

	fn button_pressure(&self, mask: u16) -> u8 {
		if self.state.buttons_active_low & mask == 0 {
			0xFF
		} else {
			0x00
		}
	}

	fn trigger_pressure(&self, mask: u16, analog: u8) -> u8 {
		if analog != 0 {
			analog
		} else {
			self.button_pressure(mask)
		}
	}

	/// Processes one incoming serial byte (after the `0x01` pad select byte) and returns the
	/// response byte shifted out simultaneously.
	fn transfer_byte(&mut self, byte: u8) -> u8 {
		let index = self.byte_index;
		self.byte_index = self.byte_index.saturating_add(1);
		match index {
			1 => {
				self.cmd = byte;
				if self.in_config {
					0xF3
				} else {
					self.mode as u8
				}
			}
			2 => 0x5A,
			_ => self.transfer_payload(index, byte),
		}
	}

	fn transfer_payload(&mut self, index: usize, byte: u8) -> u8 {
		match self.cmd {
			// Pressure initialization query.
			0x40 => match index {
				5 => 0x02,
				8 => 0x5A,
				_ => 0x00,
			},
			// Query supported button bitmask.
			0x41 => match self.mode {
				PadMode::Analog | PadMode::DualShock2 => match index {
					3 | 4 => 0xFF,
					5 => 0x03,
					8 => 0x5A,
					_ => 0x00,
				},
				PadMode::Digital => 0x00,
			},
			// Main poll (buttons, sticks, and optional 12 pressure bytes).
			0x42 => self.poll_byte(index),
			// Enter or exit configuration mode.
			0x43 => {
				if index == 3 {
					self.in_config = byte != 0;
				}
				0x00
			}
			// Switch between digital and analog mode, and optionally lock the mode button.
			0x44 => {
				match index {
					3 => {
						self.analog_led = if byte != 0 {
							AnalogLed::On
						} else {
							AnalogLed::Off
						};
						self.mode = if byte != 0 {
							PadMode::Analog
						} else {
							PadMode::Digital
						};
					}
					4 if byte == 0x03 && self.analog_led.is_on() => {
						self.analog_led = AnalogLed::Locked;
					}
					_ => {}
				}
				0x00
			}
			// Controller status / physical type (`0x03` = standard DualShock 2).
			0x45 => match index {
				3 => 0x03,
				4 | 6 => 0x02,
				5 => u8::from(self.analog_led.is_on()),
				7 => 0x01,
				_ => 0x00,
			},
			// Constant descriptors `0x46`, `0x47`, `0x4C`.
			0x46 | 0x47 | 0x4C => self.const_descriptor_byte(index, byte),
			// Actuator (vibration motor) byte mapping.
			0x4D => match index {
				3 => std::mem::replace(&mut self.small_motor_slot, byte),
				4 => std::mem::replace(&mut self.large_motor_slot, byte),
				_ => 0xFF,
			},
			// Configure poll response byte mask (`0x3F` = analog, `0x3FFFF` = DS2 pressure).
			0x4F => self.response_mask_byte(index, byte),
			_ => 0x00,
		}
	}

	fn const_descriptor_byte(&mut self, index: usize, byte: u8) -> u8 {
		match self.cmd {
			0x46 => match index {
				3 => {
					self.cmd_stage = byte != 0;
					0x00
				}
				5 => 0x01,
				6 => {
					if self.cmd_stage {
						0x01
					} else {
						0x02
					}
				}
				7 => u8::from(self.cmd_stage),
				8 => {
					if self.cmd_stage {
						0x14
					} else {
						0x0A
					}
				}
				_ => 0x00,
			},
			0x47 => match index {
				5 => 0x02,
				7 => 0x01,
				_ => 0x00,
			},
			0x4C => match index {
				3 => {
					self.cmd_stage = byte != 0;
					0x00
				}
				6 => {
					if self.cmd_stage {
						0x07
					} else {
						0x04
					}
				}
				_ => 0x00,
			},
			_ => 0x00,
		}
	}

	fn response_mask_byte(&mut self, index: usize, byte: u8) -> u8 {
		match index {
			3 => {
				self.response_mask = u32::from(byte);
				0x00
			}
			4 => {
				self.response_mask |= u32::from(byte) << 8;
				0x00
			}
			5 => {
				self.response_mask |= u32::from(byte) << 16;
				match self.response_mask {
					0x0003_FFFF => {
						self.analog_led = AnalogLed::On;
						self.mode = PadMode::DualShock2;
					}
					0x0000_003F => {
						self.analog_led = AnalogLed::On;
						self.mode = PadMode::Analog;
					}
					_ => {
						self.analog_led = AnalogLed::Off;
						self.mode = PadMode::Digital;
					}
				}
				0x00
			}
			8 => 0x5A,
			_ => 0x00,
		}
	}

	fn poll_byte(&self, index: usize) -> u8 {
		let [lo, hi] = self.state.buttons_active_low.to_le_bytes();
		match index {
			3 => lo,
			4 => hi,
			5 => self.state.rx,
			6 => self.state.ry,
			7 => self.state.lx,
			8 => self.state.ly,
			9 => self.button_pressure(DS2_RIGHT),
			10 => self.button_pressure(DS2_LEFT),
			11 => self.button_pressure(DS2_UP),
			12 => self.button_pressure(DS2_DOWN),
			13 => self.button_pressure(DS2_TRIANGLE),
			14 => self.button_pressure(DS2_CIRCLE),
			15 => self.button_pressure(DS2_CROSS),
			16 => self.button_pressure(DS2_SQUARE),
			17 => self.button_pressure(DS2_L1),
			18 => self.button_pressure(DS2_R1),
			19 => self.trigger_pressure(DS2_L2, self.state.l2_pressure),
			20 => self.trigger_pressure(DS2_R2, self.state.r2_pressure),
			_ => 0x00,
		}
	}
}

/// PlayStation 2 `SIO2` hardware register block, FIFOs and attached `DualShock 2` ports.
#[derive(Debug, Clone)]
pub(crate) struct Sio2 {
	cmd_queue: [u32; 16],
	port_ctrl0: [u32; 4],
	port_ctrl1: [u32; 4],
	ctrl: u32,
	cmd_stat: u32,
	port_stat: u32,
	fifo_stat: u32,
	tx_pos: u32,
	rx_pos: u32,
	istat: u32,
	irq_pending: bool,
	fifo_in: VecDeque<u8>,
	fifo_out: VecDeque<u8>,
	queue_read: bool,
	queue_pos: usize,
	cmd_len: usize,
	dma_block_size: usize,
	queue_complete: bool,
	current_port: usize,
	pads: [DualShock2; 2],
}

impl Default for Sio2 {
	fn default() -> Self {
		Self::new()
	}
}

impl Sio2 {
	#[must_use]
	pub(crate) fn new() -> Self {
		Self {
			cmd_queue: [0; 16],
			port_ctrl0: [0; 4],
			port_ctrl1: [0; 4],
			ctrl: CTRL_RESET_VALUE,
			cmd_stat: CMD_STAT_DISCONNECTED,
			port_stat: PORT_STAT_DEFAULT,
			fifo_stat: 0,
			tx_pos: 0,
			rx_pos: 0,
			istat: 0,
			irq_pending: false,
			fifo_in: VecDeque::new(),
			fifo_out: VecDeque::new(),
			queue_read: false,
			queue_pos: 0,
			cmd_len: 0,
			dma_block_size: 0,
			queue_complete: false,
			current_port: 0,
			// Port 1 starts with a DualShock 2 attached; port 2 attaches when a second pad reports.
			pads: [DualShock2::new(true), DualShock2::new(false)],
		}
	}

	/// Resets `SIO2` registers across an IOP reboot while keeping the plugged-in controller states.
	pub(crate) fn reset_keeping_pads(&mut self) {
		let pads = self.pads.clone();
		*self = Self::new();
		for (slot, old) in self.pads.iter_mut().zip(pads) {
			slot.connected = old.connected;
			slot.state = old.state;
		}
	}

	/// Updates the live controller snapshot for direct port `port` (`0` or `1`).
	pub(crate) fn set_pad_state(&mut self, port: usize, connected: bool, state: DualShock2State) {
		if let Some(pad) = self.pads.get_mut(port) {
			// Port 0 stays connected so single-player games never prompt for a controller.
			pad.connected = port == 0 || connected;
			pad.state = state;
		}
	}

	/// Sets the block size in bytes for an incoming `SIO2in` (DMA 11) transfer.
	pub(crate) const fn set_dma_block_size(&mut self, bytes: usize) {
		self.dma_block_size = bytes;
	}

	/// Whether response bytes are ready in `DATAOUT` for `SIO2out` (DMA 12) or PIO reads.
	pub(crate) fn has_output(&self) -> bool {
		!self.fifo_out.is_empty()
	}

	/// Consumes the pending `SIO2` interrupt flag (IOP IRQ 17).
	pub(crate) const fn take_irq(&mut self) -> bool {
		let pending = self.irq_pending;
		self.irq_pending = false;
		pending
	}

	fn soft_reset(&mut self) {
		self.queue_read = false;
		self.queue_pos = 0;
		self.cmd_len = 0;
		self.dma_block_size = 0;
		self.queue_complete = false;
		self.fifo_in.clear();
		self.fifo_out.clear();
		self.cmd_stat = 0;
	}

	/// Reads a register at byte offset `offset` from [`SIO2_BASE`].
	pub(crate) fn read(&mut self, offset: u32, size: u32) -> u32 {
		let aligned = offset & !3;
		if aligned == 0x64 {
			return u32::from(self.read_byte());
		}
		let word = match aligned {
			0x00..=0x3C => self.cmd_queue[(aligned / 4) as usize],
			0x40..=0x5C => {
				let index = ((aligned - 0x40) / 8) as usize;
				if aligned & 4 == 0 {
					self.port_ctrl0[index]
				} else {
					self.port_ctrl1[index]
				}
			}
			0x68 => self.ctrl,
			0x6C => self.cmd_stat,
			0x70 => self.port_stat,
			0x74 => self.fifo_stat,
			0x78 => self.tx_pos,
			0x7C => self.rx_pos,
			0x80 => self.istat,
			_ => 0,
		};
		let shift = (offset & 3) * 8;
		let mask = match size {
			1 => 0xFF,
			2 => 0xFFFF,
			_ => u32::MAX,
		};
		(word >> shift) & mask
	}

	/// Writes a register at byte offset `offset` from [`SIO2_BASE`].
	pub(crate) fn write(&mut self, offset: u32, size: u32, value: u32) {
		let aligned = offset & !3;
		if aligned == 0x60 {
			let count = size.clamp(1, 4);
			for byte in 0..count {
				self.write_byte(((value >> (byte * 8)) & 0xFF) as u8);
			}
			return;
		}
		match aligned {
			0x00..=0x3C => {
				let index = (aligned / 4) as usize;
				self.cmd_queue[index] = value;
				if index == 0 {
					self.soft_reset();
				}
			}
			0x40..=0x5C => {
				let index = ((aligned - 0x40) / 8) as usize;
				if aligned & 4 == 0 {
					self.port_ctrl0[index] = value;
				} else {
					self.port_ctrl1[index] = value;
				}
			}
			0x68 => {
				self.ctrl = value;
				if value & CTRL_START_TRANSFER != 0 {
					if self.istat & 1 == 0 {
						self.irq_pending = true;
					}
					self.istat |= 1;
				}
			}
			0x6C => self.cmd_stat = value,
			0x70 => self.port_stat = value,
			0x74 => self.fifo_stat = value,
			0x78 => self.tx_pos = value,
			0x7C => self.rx_pos = value,
			0x80 => self.istat &= !value,
			_ => {}
		}
	}

	/// Pushes one byte into the `SIO2` input FIFO (either from PIO `DATAIN` or DMA 11).
	pub(crate) fn write_byte(&mut self, byte: u8) {
		if !self.queue_read {
			let Some(&cmd) = self.cmd_queue.get(self.queue_pos) else {
				return;
			};
			self.current_port = (cmd & 1) as usize;
			self.cmd_len = ((cmd >> 8) & 0x1FF) as usize;
			self.queue_read = true;
			self.fifo_in.clear();
			if self.cmd_len == 0 {
				self.queue_complete = true;
			}
		}
		if self.queue_complete {
			return;
		}
		if self.fifo_in.len() < MAX_FIFO_BYTES {
			self.fifo_in.push_back(byte);
		}
		let expected = if self.dma_block_size == 0 {
			self.cmd_len
		} else {
			self.cmd_len.div_ceil(self.dma_block_size) * self.dma_block_size
		};
		if self.fifo_in.len() >= expected {
			self.execute_queued_command();
		}
	}

	/// Pops one response byte from the `SIO2` output FIFO (PIO `DATAOUT` or DMA 12).
	pub(crate) fn read_byte(&mut self) -> u8 {
		self.fifo_out.pop_front().unwrap_or(0xFF)
	}

	fn push_out(&mut self, byte: u8) {
		if self.fifo_out.len() < MAX_FIFO_BYTES {
			self.fifo_out.push_back(byte);
		}
	}

	fn note_port_opened(&mut self) {
		if self.cmd_stat & CMD_STAT_ONE_PORT_OPEN != 0 {
			self.cmd_stat &= !CMD_STAT_ONE_PORT_OPEN;
			self.cmd_stat |= CMD_STAT_TWO_PORTS_OPEN;
		} else {
			self.cmd_stat |= CMD_STAT_ONE_PORT_OPEN;
		}
		self.cmd_stat |= CMD_STAT_NO_DEVICES_MISSING;
	}

	fn execute_queued_command(&mut self) {
		self.queue_read = false;
		self.queue_pos += 1;
		let before_out = self.fifo_out.len();
		let Some(mode) = self.fifo_in.pop_front() else {
			return;
		};
		let payload_len = self.cmd_len.saturating_sub(1);
		match mode {
			SIO_MODE_PAD => self.handle_pad_command(payload_len),
			SIO_MODE_MULTITAP => {
				self.note_port_opened();
				// No multitap is attached; `MTAPMAN` inspects the port-1 missing bit for all ports.
				self.cmd_stat |= CMD_STAT_PORT_1_MISSING;
				for _ in 0..self.cmd_len {
					self.push_out(0xFF);
				}
			}
			SIO_MODE_INFRARED | SIO_MODE_MEMCARD => {
				self.cmd_stat = CMD_STAT_DISCONNECTED;
				for _ in 0..self.cmd_len {
					self.push_out(0xFF);
				}
			}
			_ => {
				self.cmd_stat = CMD_STAT_DISCONNECTED;
				self.push_out(0xFF);
			}
		}
		self.fifo_in.clear();
		if self.dma_block_size > 0 {
			let produced = self.fifo_out.len() - before_out;
			let rem = produced % self.dma_block_size;
			if rem > 0 {
				for _ in 0..(self.dma_block_size - rem) {
					self.push_out(0x00);
				}
			}
		}
	}

	fn handle_pad_command(&mut self, payload_len: usize) {
		self.note_port_opened();
		let port = self.current_port.min(1);
		let connected = self.pads[port].connected;
		if !connected {
			self.cmd_stat |= if port == 0 {
				CMD_STAT_PORT_1_MISSING
			} else {
				CMD_STAT_PORT_2_MISSING
			};
			for _ in 0..self.cmd_len {
				self.push_out(0xFF);
			}
			return;
		}
		self.push_out(0xFF);
		self.pads[port].start_packet();
		for _ in 0..payload_len {
			let byte = self.fifo_in.pop_front().unwrap_or(0x00);
			let reply = self.pads[port].transfer_byte(byte);
			self.push_out(reply);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use reforgeon_input::{DS2_CROSS, DS2_START, PadState};

	fn send_pio_packet(sio2: &mut Sio2, port: u32, bytes: &[u8]) -> Vec<u8> {
		let cmd = (port & 1) | ((u32::try_from(bytes.len()).unwrap() & 0x1FF) << 8);
		sio2.write(0x00, 4, cmd);
		sio2.write(0x04, 4, 0);
		for &b in bytes {
			sio2.write(0x60, 1, u32::from(b));
		}
		sio2.write(0x68, 4, CTRL_RESET_VALUE | CTRL_START_TRANSFER);
		assert!(sio2.take_irq(), "SIO2 transfer must raise IRQ 17");
		sio2.write(0x80, 4, 1);
		(0..bytes.len())
			.map(|_| u8::try_from(sio2.read(0x64, 1)).unwrap())
			.collect()
	}

	#[test]
	fn dualshock2_config_and_pressure_poll_report_live_state() {
		let mut sio2 = Sio2::new();
		let pad = PadState {
			buttons: DS2_CROSS | DS2_START,
			lx: 0x20,
			ly: 0xE0,
			rx: 0x40,
			ry: 0xC0,
			l2_analog: 180,
			r2_analog: 240,
			..PadState::default()
		};
		sio2.set_pad_state(0, true, pad.to_dualshock2());

		// Enter config mode (`0x43 0x01`), switch to DS2 pressure mode (`0x4F`), exit config.
		let enter = send_pio_packet(&mut sio2, 0, &[0x01, 0x43, 0x00, 0x01, 0x00]);
		assert_eq!(&enter[..3], &[0xFF, 0x41, 0x5A]);
		assert_eq!(
			sio2.read(0x6C, 4),
			CMD_STAT_NO_DEVICES_MISSING | CMD_STAT_ONE_PORT_OPEN
		);

		let resp_mask = send_pio_packet(
			&mut sio2,
			0,
			&[0x01, 0x4F, 0x00, 0xFF, 0xFF, 0x03, 0x00, 0x00, 0x00],
		);
		assert_eq!(&resp_mask[..3], &[0xFF, 0xF3, 0x5A]);
		assert_eq!(resp_mask[8], 0x5A);

		let exit = send_pio_packet(
			&mut sio2,
			0,
			&[0x01, 0x43, 0x00, 0x00, 0x5A, 0x5A, 0x5A, 0x5A, 0x5A],
		);
		assert_eq!(&exit[..3], &[0xFF, 0xF3, 0x5A]);

		// Poll in DualShock 2 mode (`0x79`) returns 21 bytes: header, buttons, sticks, pressures.
		let mut poll_req = [0u8; 21];
		poll_req[0] = 0x01;
		poll_req[1] = 0x42;
		let poll = send_pio_packet(&mut sio2, 0, &poll_req);
		assert_eq!(&poll[..3], &[0xFF, 0x79, 0x5A]);
		let btns = u16::from_le_bytes([poll[3], poll[4]]);
		assert_eq!(btns, !(DS2_CROSS | DS2_START));
		assert_eq!(&poll[5..9], &[0x40, 0xC0, 0x20, 0xE0]);
		assert_eq!(poll[15], 0xFF, "Cross pressure");
		assert_eq!(poll[19], 180, "L2 pressure");
		assert_eq!(poll[20], 240, "R2 pressure");
	}

	#[test]
	fn disconnected_port_and_multitap_report_missing_status() {
		let mut sio2 = Sio2::new();
		let p2 = send_pio_packet(&mut sio2, 1, &[0x01, 0x42, 0x00, 0x00, 0x00]);
		assert_eq!(p2, [0xFF; 5]);
		assert_eq!(
			sio2.read(0x6C, 4),
			CMD_STAT_NO_DEVICES_MISSING | CMD_STAT_ONE_PORT_OPEN | CMD_STAT_PORT_2_MISSING
		);

		let mtap = send_pio_packet(&mut sio2, 1, &[0x21, 0x12, 0x00, 0x00, 0x00, 0x00]);
		assert_eq!(mtap, [0xFF; 6]);
		assert_eq!(
			sio2.read(0x6C, 4),
			CMD_STAT_NO_DEVICES_MISSING | CMD_STAT_ONE_PORT_OPEN | CMD_STAT_PORT_1_MISSING
		);
	}
}
