//! Sound output: the guest's 48 kHz stereo frames, played through `cpal`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use reforgeon_ps2::SPU2_SAMPLE_RATE;

/// Sound is held back until this much is queued, so that a late guest field does not crackle.
const PREBUFFER_FRAMES: usize = SPU2_SAMPLE_RATE as usize * 40 / 1000;
/// Older sound is dropped beyond this, which bounds the delay between picture and sound.
const MAX_QUEUED_FRAMES: usize = SPU2_SAMPLE_RATE as usize * 120 / 1000;

type StereoFrame = [f32; 2];

/// Frames waiting to be played, with the state of the conversion to the rate of the device.
struct Queue {
	frames: VecDeque<StereoFrame>,
	/// Guest frames that pass per device frame.
	step: f64,
	/// Position between the first two queued frames.
	position: f64,
	playing: bool,
}

impl Queue {
	fn new(device_rate: u32) -> Self {
		Self {
			frames: VecDeque::with_capacity(MAX_QUEUED_FRAMES),
			step: f64::from(SPU2_SAMPLE_RATE) / f64::from(device_rate.max(1)),
			position: 0.0,
			playing: false,
		}
	}

	fn push(&mut self, interleaved: &[i16]) {
		self.frames.extend(
			interleaved
				.as_chunks::<2>()
				.0
				.iter()
				.map(|frame| frame.map(|sample| f32::from(sample) / 32768.0)),
		);
		let excess = self.frames.len().saturating_sub(MAX_QUEUED_FRAMES);
		self.frames.drain(..excess);
	}

	/// The next frame at the rate of the device; silence while too little is queued.
	#[expect(
		clippy::cast_possible_truncation,
		reason = "a fraction needs no more than f32"
	)]
	fn next(&mut self) -> StereoFrame {
		if !self.playing {
			if self.frames.len() < PREBUFFER_FRAMES {
				return [0.0; 2];
			}
			self.playing = true;
		}
		let (Some(&from), Some(&to)) = (self.frames.front(), self.frames.get(1)) else {
			self.playing = false;
			return [0.0; 2];
		};
		let blend = self.position as f32;
		self.position += self.step;
		while self.position >= 1.0 {
			self.position -= 1.0;
			self.frames.pop_front();
		}
		[0, 1].map(|side| from[side] + (to[side] - from[side]) * blend)
	}
}

/// The default sound device of the host, playing until it is dropped.
pub struct AudioOutput {
	_stream: Stream,
	queue: Arc<Mutex<Queue>>,
	lost: Arc<AtomicBool>,
}

impl AudioOutput {
	/// Opens the default sound device and starts it.
	///
	/// # Errors
	///
	/// The system's error when there is no device or it cannot be opened.
	pub fn open() -> Result<Self, cpal::Error> {
		let device = cpal::default_host()
			.default_output_device()
			.ok_or(ErrorKind::DeviceNotAvailable)?;
		let supported = device.default_output_config()?;
		let format = supported.sample_format();
		let config: StreamConfig = supported.into();
		let queue = Arc::new(Mutex::new(Queue::new(config.sample_rate)));
		let lost = Arc::new(AtomicBool::new(false));
		let stream = match format {
			SampleFormat::F32 => build::<f32>(&device, config, &queue, &lost),
			SampleFormat::I32 => build::<i32>(&device, config, &queue, &lost),
			SampleFormat::I16 => build::<i16>(&device, config, &queue, &lost),
			SampleFormat::U16 => build::<u16>(&device, config, &queue, &lost),
			SampleFormat::U8 => build::<u8>(&device, config, &queue, &lost),
			_ => Err(ErrorKind::UnsupportedConfig.into()),
		}?;
		stream.play()?;
		Ok(Self {
			_stream: stream,
			queue,
			lost,
		})
	}

	/// Queues interleaved stereo frames of the guest.
	pub fn push(&self, interleaved: &[i16]) {
		self.queue
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(interleaved);
	}

	/// True once the device stopped for good, for example because it was unplugged.
	pub fn is_lost(&self) -> bool {
		self.lost.load(Ordering::Relaxed)
	}
}

fn build<T: SizedSample + FromSample<f32>>(
	device: &Device,
	config: StreamConfig,
	queue: &Arc<Mutex<Queue>>,
	lost: &Arc<AtomicBool>,
) -> Result<Stream, cpal::Error> {
	let channels = usize::from(config.channels.max(1));
	let queue = Arc::clone(queue);
	let lost = Arc::clone(lost);
	device.build_output_stream(
		config,
		move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
			let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
			for frame in out.chunks_mut(channels) {
				write_frame(frame, queue.next());
			}
		},
		move |error: cpal::Error| {
			// The stream goes on after these.
			if !matches!(
				error.kind(),
				ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
			) {
				lost.store(true, Ordering::Relaxed);
			}
		},
		None,
	)
}

/// Writes one stereo frame to a device frame: mixed on a mono device, and on the first two
/// channels, the front pair, of one with more.
fn write_frame<T: SizedSample + FromSample<f32>>(out: &mut [T], [left, right]: StereoFrame) {
	if let [mono] = out {
		*mono = T::from_sample(f32::midpoint(left, right));
		return;
	}
	for (channel, sample) in out.iter_mut().enumerate() {
		*sample = T::from_sample(match channel {
			0 => left,
			1 => right,
			_ => 0.0,
		});
	}
}

/// Counts the sound frames that belong to each video field without drifting.
#[cfg(test)]
#[derive(Default)]
struct FieldClock {
	remainder: u64,
}

#[cfg(test)]
impl FieldClock {
	/// Sound frames of the next field, which lasts `field`.
	fn frames(&mut self, field: std::time::Duration) -> usize {
		const NANOS: u64 = 1_000_000_000;
		let nanos = u64::try_from(field.as_nanos()).unwrap_or(NANOS).min(NANOS);
		let total = nanos * u64::from(SPU2_SAMPLE_RATE) + self.remainder;
		self.remainder = total % NANOS;
		usize::try_from(total / NANOS).unwrap_or(0)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn ramp(frames: usize) -> Vec<i16> {
		(0..frames)
			.flat_map(|n| {
				let sample = i16::try_from(n).unwrap();
				[sample, -sample]
			})
			.collect()
	}

	#[expect(clippy::cast_possible_truncation, reason = "small whole numbers")]
	fn left(frame: StereoFrame) -> i32 {
		(frame[0] * 32768.0).round() as i32
	}

	#[test]
	fn nothing_plays_before_the_prebuffer_is_full() {
		let mut queue = Queue::new(SPU2_SAMPLE_RATE);
		queue.push(&ramp(PREBUFFER_FRAMES - 1));
		assert!((0..10).all(|_| left(queue.next()) == 0));
		queue.push(&[500, -500]);
		assert_eq!([0, 1, 2].map(|_| left(queue.next())), [0, 1, 2]);
	}

	#[test]
	fn a_device_at_another_rate_plays_at_the_same_speed() {
		let mut queue = Queue::new(SPU2_SAMPLE_RATE * 2);
		queue.push(&ramp(PREBUFFER_FRAMES));
		for _ in 0..200 {
			queue.next();
		}
		assert_eq!(left(queue.next()), 100);
		assert_eq!(queue.frames.len(), PREBUFFER_FRAMES - 100);
	}

	#[test]
	fn an_empty_queue_is_silent_and_waits_for_the_prebuffer_again() {
		let mut queue = Queue::new(SPU2_SAMPLE_RATE);
		queue.push(&ramp(PREBUFFER_FRAMES));
		for _ in 0..PREBUFFER_FRAMES {
			queue.next();
		}
		assert!(!queue.playing);
		queue.push(&[900, 900, 900, 900]);
		assert_eq!(left(queue.next()), 0);
	}

	#[test]
	fn the_delay_of_the_sound_is_bounded() {
		let mut queue = Queue::new(SPU2_SAMPLE_RATE);
		queue.push(&ramp(MAX_QUEUED_FRAMES + 100));
		assert_eq!(queue.frames.len(), MAX_QUEUED_FRAMES);
		assert_eq!(left(queue.next()), 100);
	}

	#[test]
	fn a_frame_reaches_mono_and_surround_devices() {
		let mut mono = [0i16];
		write_frame(&mut mono, [0.5, 0.25]);
		assert_eq!(mono, [12_288]);
		let mut surround = [1i16; 6];
		write_frame(&mut surround, [0.5, 0.25]);
		assert_eq!(surround, [16_384, 8192, 0, 0, 0, 0]);
	}

	#[test]
	fn an_hour_of_fields_has_an_hour_of_sound() {
		let mut clock = FieldClock::default();
		let field = std::time::Duration::from_nanos(16_683_350);
		let fields = 3_600_000_000_000 / field.as_nanos();
		let frames: usize = (0..fields).map(|_| clock.frames(field)).sum();
		let hour = SPU2_SAMPLE_RATE as usize * 3600;
		assert!(hour - frames < 1000, "{frames} of {hour}");
	}
}
