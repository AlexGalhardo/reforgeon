//! Shared rig of the exit-code matrix and the goldens.
//!
//! Two ways to run a command, and every test says which one it uses:
//! - `Rig::cli` runs the dispatcher in process over a `CoreBackend` in the rig's data directory.
//!   A `build` without `--player` copies the fake player of the tests;
//! - `Rig::binary` spawns the real `reforgeon` binary against the same data directory. A `build`
//!   there must name its player.
//!
//! The including test file declares the modules `iso` and `elf` of this directory next to
//! `harness`. Every wait here has a deadline that fails loudly.

#![expect(
	clippy::expect_used,
	clippy::panic,
	reason = "test helpers fail loudly by design"
)]

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use reforgeon_cli::app::{self, Streams};
use reforgeon_cli::args::{Action, parse};
use reforgeon_cli::core_backend::CoreBackend;
use reforgeon_cli::render::human::SystemClock;
use reforgeon_core::{Core, CoreOptions};
use serde_json::Value;

/// The longest any single command may take before the test fails.
pub const DEADLINE: Duration = Duration::from_secs(60);

/// The game of the synthetic disc.
pub const GAME: &str = "SLUS-21672";

/// The program a test build copies (`reforgeon-core/tests/support/fake_player.rs`).
pub fn fake_player() -> PathBuf {
	PathBuf::from(env!("CARGO_BIN_EXE_cli_fake_player"))
}

/// What one command did.
pub struct Run {
	pub code: u8,
	pub stdout: String,
	pub stderr: String,
}

impl Run {
	/// The JSON lines of standard output.
	pub fn lines(&self) -> Vec<Value> {
		self.stdout
			.lines()
			.map(|l| serde_json::from_str(l).expect("one JSON value per line"))
			.collect()
	}

	/// The last JSON line.
	pub fn last(&self) -> Value {
		self.lines().pop().expect("at least one JSON line")
	}

	/// The `RF-` code carried by the JSON output: an error document or a terminal event.
	pub fn json_code(&self) -> Option<String> {
		let last = self.last();
		last["error"]["code"]
			.as_str()
			.or_else(|| last["code"].as_str())
			.map(str::to_owned)
	}
}

pub struct Rig {
	pub dir: tempfile::TempDir,
	backend: CoreBackend,
}

impl Rig {
	/// A fresh data directory, online or offline.
	pub fn new(offline: bool) -> Self {
		let dir = tempfile::tempdir().expect("temp dir");
		let core = Core::open(CoreOptions {
			data_dir: dir.path().join("data"),
			offline,
		})
		.expect("open");
		Self {
			dir,
			backend: CoreBackend::with_core(core),
		}
	}

	pub fn data(&self) -> PathBuf {
		self.dir.path().join("data")
	}

	/// Writes `bytes` as a file of the rig's temporary directory and returns its path text.
	pub fn image(&self, name: &str, bytes: &[u8]) -> String {
		let path = self.dir.path().join(name);
		fs::write(&path, bytes).expect("image");
		path.to_str().expect("utf-8 path").to_owned()
	}

	/// The synthetic disc whose boot file is a real, analysable MIPS executable.
	pub fn game_image(&self) -> String {
		let boot = crate::elf::minimal_mips_elf();
		self.image("game.iso", &crate::iso::iso("SLUS_216.72", &boot, true))
	}

	/// What the built game of `game.iso` does when run: `exit <code>`, `gate` or `hang`.
	pub fn script_game(&self, line: &str) {
		fs::write(self.dir.path().join("game.iso.player"), line).expect("script");
	}

	/// Runs a command in process. Panics when `args` is not a command.
	pub fn cli(&self, args: &[&str]) -> Run {
		let mut sink = Vec::new();
		let (code, stderr) = self.dispatch(args, &mut sink);
		Run {
			code,
			stdout: String::from_utf8(sink).expect("utf-8"),
			stderr,
		}
	}

	/// Runs a job command in process and cancels it through the core's cancel marker: a watcher
	/// waits for the new job log to appear in `logs/` and creates `cache/locks/<job>.cancel`,
	/// the file another process would create. The watcher gives up after `DEADLINE`, and the
	/// run then fails loudly instead of hanging.
	pub fn cli_cancelled(&self, args: &[&str]) -> Run {
		let (logs, locks) = (self.data().join("logs"), self.data().join("cache/locks"));
		let before = job_logs(&logs);
		let finished = AtomicBool::new(false);
		let timed_out = AtomicBool::new(false);
		let run = thread::scope(|scope| {
			let (finished, timed_out) = (&finished, &timed_out);
			let watcher = scope.spawn(move || {
				let begin = Instant::now();
				while !finished.load(Ordering::SeqCst) {
					if let Some(id) = job_logs(&logs).into_iter().find(|id| !before.contains(id)) {
						write_marker(&locks, &id);
						return;
					}
					if begin.elapsed() > DEADLINE {
						timed_out.store(true, Ordering::SeqCst);
						return;
					}
					thread::sleep(Duration::from_millis(2));
				}
			});
			let mut out = Vec::new();
			let (code, stderr) = self.dispatch(args, &mut out);
			finished.store(true, Ordering::SeqCst);
			watcher.join().expect("watcher");
			Run {
				code,
				stdout: String::from_utf8(out).expect("utf-8"),
				stderr,
			}
		});
		assert!(
			!timed_out.load(Ordering::SeqCst),
			"no job started within {DEADLINE:?}"
		);
		run
	}

	fn dispatch(&self, args: &[&str], out: &mut dyn Write) -> (u8, String) {
		let words: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
		let mut invocation = match parse(&words) {
			Ok(Action::Command(invocation)) => Some(invocation),
			_ => None,
		}
		.expect("a command");
		if invocation.command == "build" {
			invocation.player.get_or_insert_with(fake_player);
		}
		let mut err = Vec::new();
		let clock = SystemClock::start();
		let mut streams = Streams {
			out,
			err: &mut err,
			out_color: false,
			err_color: false,
			terminal: false,
			clock: &clock,
		};
		let status = app::run(&invocation, &self.backend, &mut streams);
		(status.code(), String::from_utf8(err).expect("utf-8"))
	}

	/// Runs the real binary against this rig's data directory.
	pub fn binary(&self, args: &[&str]) -> Run {
		spawn(args, Some(&self.data()), &[])
	}
}

fn write_marker(locks: &Path, job: &str) {
	fs::create_dir_all(locks).expect("locks dir");
	fs::write(locks.join(format!("{job}.cancel")), b"").expect("cancel marker");
}

/// The ids of the job logs in `logs`.
fn job_logs(logs: &Path) -> Vec<String> {
	fs::read_dir(logs).map_or_default(|entries| {
		entries
			.filter_map(Result::ok)
			.filter_map(|e| {
				let name = e.file_name().into_string().ok()?;
				name.strip_suffix(".jsonl").map(str::to_owned)
			})
			.collect()
	})
}

/// Runs the real binary with closed input and a clean `REFORGEON_*` environment. With `data` the
/// data directory is passed as a flag; without it the binary falls back to the platform default
/// only when `env` says otherwise, so callers always pass one of the two.
pub fn spawn(args: &[&str], data: Option<&Path>, env: &[(&str, &str)]) -> Run {
	spawn_program(Path::new(env!("CARGO_BIN_EXE_reforgeon")), args, data, env)
}

/// [`spawn`] for a copy of the binary at another place.
pub fn spawn_program(
	program: &Path,
	args: &[&str],
	data: Option<&Path>,
	env: &[(&str, &str)],
) -> Run {
	let mut command = Command::new(program);
	if let Some(data) = data {
		command.arg("--data-dir").arg(data);
	}
	command
		.args(args)
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.env_remove("REFORGEON_DATA_DIR")
		.env_remove("REFORGE_DATA_DIR")
		.env_remove("REFORGEON_OFFLINE")
		.env_remove("REFORGE_OFFLINE")
		.env_remove("REFORGEON_LOG")
		.env_remove("REFORGE_LOG")
		.env_remove("NO_COLOR");
	for (key, value) in env {
		command.env(key, value);
	}
	let mut child = command.spawn().expect("spawn reforgeon");
	let drain = |mut pipe: Box<dyn Read + Send>| {
		thread::spawn(move || {
			let mut bytes = Vec::new();
			// A killed child closes its pipes; a read error only ends the capture.
			let _ = pipe.read_to_end(&mut bytes);
			bytes
		})
	};
	let stdout = drain(Box::new(child.stdout.take().expect("piped stdout")));
	let stderr = drain(Box::new(child.stderr.take().expect("piped stderr")));
	let begin = Instant::now();
	let status = loop {
		if let Some(status) = child.try_wait().expect("wait") {
			break status;
		}
		if begin.elapsed() > DEADLINE {
			// The child may have exited between the check and the kill.
			let _ = child.kill();
			let _ = child.wait();
			panic!("reforgeon {args:?} did not end within {DEADLINE:?}");
		}
		thread::sleep(Duration::from_millis(5));
	};
	Run {
		code: u8::try_from(status.code().expect("an exit code")).expect("a small exit code"),
		stdout: String::from_utf8(stdout.join().expect("stdout")).expect("utf-8"),
		stderr: String::from_utf8(stderr.join().expect("stderr")).expect("utf-8"),
	}
}
