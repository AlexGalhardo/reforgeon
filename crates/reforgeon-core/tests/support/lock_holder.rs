//! Test helper: takes one lock, reports it on stdout, and holds it until stdin closes.
//!
//! Usage: `lock_holder <data_dir> <settings|library|game-AAAA-NNNNN> [timeout_ms]`.
//! Exit status 0 after a normal release, 3 when the lock could not be taken, 2 on bad usage.

use std::io::{Read, Write};
use std::process::ExitCode;
use std::time::Duration;

use reforgeon_core::{DataDirLayout, GameId, LockManager, LockName};

fn parse_name(text: &str) -> Option<LockName> {
	match text {
		"settings" => Some(LockName::Settings),
		"library" => Some(LockName::Library),
		other => other
			.strip_prefix("game-")
			.and_then(|id| GameId::new(id).ok())
			.map(LockName::Game),
	}
}

fn main() -> ExitCode {
	let args: Vec<String> = std::env::args().collect();
	let (Some(dir), Some(name)) = (args.get(1), args.get(2).and_then(|n| parse_name(n))) else {
		return ExitCode::from(2);
	};
	let timeout = args
		.get(3)
		.and_then(|t| t.parse::<u64>().ok())
		.map_or(Duration::from_secs(5), Duration::from_millis);

	let manager = LockManager::new(&DataDirLayout::new(dir)).with_timeout(timeout);
	let Ok(guard) = manager.acquire(&name) else {
		return ExitCode::from(3);
	};
	let mut out = std::io::stdout();
	if writeln!(out, "locked").and_then(|()| out.flush()).is_err() {
		return ExitCode::from(2);
	}
	let mut sink = Vec::new();
	let _ = std::io::stdin().read_to_end(&mut sink);
	drop(guard);
	ExitCode::SUCCESS
}
