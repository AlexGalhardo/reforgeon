// Release builds on Windows open no console window; debug builds keep stderr/stdout attached.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::Arc;

use reforgeon_app::app::run_launcher;
use reforgeon_app::args;
use reforgeon_core::data_dir::{self, Location};
use reforgeon_core::{Core, CoreOptions};

fn say(stream: &mut dyn Write, line: &str) -> bool {
	writeln!(stream, "{line}").is_ok()
}

fn main() -> ExitCode {
	let raw = match args::to_text(std::env::args_os().skip(1)) {
		Ok(raw) => raw,
		Err(e) => {
			let _ = say(&mut io::stderr(), &format!("reforgeon-app: {e}"));
			return ExitCode::from(2);
		}
	};
	if args::is_version_request(&raw) {
		return if say(&mut io::stdout(), &args::version_line()) {
			ExitCode::SUCCESS
		} else {
			ExitCode::FAILURE
		};
	}
	let args = match args::parse(raw, |k| std::env::var(k).ok()) {
		Ok(a) => a,
		Err(e) => {
			let _ = say(&mut io::stderr(), &format!("reforgeon-app: {e}"));
			return ExitCode::from(2);
		}
	};
	for warning in &args.warnings {
		let _ = say(
			&mut io::stderr(),
			&format!("reforgeon-app: warning: {warning}"),
		);
	}
	let moved = data_dir::migrate(&Location {
		path: args.data_dir.clone(),
		explicit: args.data_dir_explicit,
		warnings: Vec::new(),
	});
	if let Some(notice) = moved.migration.notice() {
		let _ = say(&mut io::stderr(), &format!("reforgeon-app: {notice}"));
	}
	let _in_use = moved.in_use;
	let data_dir = moved.path.clone();
	let core = match Core::open(CoreOptions {
		data_dir: moved.path,
		offline: args.offline,
	}) {
		Ok(core) => Arc::new(core),
		Err(e) => {
			let _ = say(&mut io::stderr(), &format!("reforgeon-app: {e}"));
			return ExitCode::FAILURE;
		}
	};

	run_launcher(core, data_dir, args.offline);
	ExitCode::SUCCESS
}
