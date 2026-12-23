//! The dispatcher: runs one invocation against a [`Backend`], renders the outcome for the chosen
//! mode and returns the exit status. It never reads standard input and never prompts.

use std::io::{self, Write};

use serde_json::Value;

use crate::args::{Invocation, UsageError};
use crate::backend::{Backend, BackendError, ErrorKind, EventSink};
use crate::commands;
use crate::env::EnvError;
use crate::exit::ExitStatus;
use crate::handlers::Rendered;
use crate::handlers::{config, doctor, patch, saves};
use crate::render::ErrorReport;
use crate::render::events::EventWriter;
use crate::render::human::{self, Clock, Style, Throttle, Tone};
use crate::render::json;

/// The process streams and terminal facts, injected so tests capture everything.
pub struct Streams<'a> {
	pub out: &'a mut dyn Write,
	pub err: &'a mut dyn Write,
	/// Colour allowed on standard output.
	pub out_color: bool,
	/// Colour allowed on standard error.
	pub err_color: bool,
	/// Standard error is a terminal (progress redraw rate).
	pub terminal: bool,
	pub clock: &'a dyn Clock,
}

fn io_status(result: io::Result<()>) -> ExitStatus {
	result.map_or(ExitStatus::Io, |()| ExitStatus::Success)
}

/// Prints the help text; in JSON mode the same text is the `help` member of one success document
/// (SDD-050 section 5.1), so standard output stays machine-readable.
pub fn help(json: bool, streams: &mut Streams<'_>) -> ExitStatus {
	let text = commands::render_help();
	if json {
		io_status(json::write_success(
			streams.out,
			&serde_json::json!({ "help": text }),
		))
	} else {
		io_status(streams.out.write_all(text.as_bytes()))
	}
}

/// Prints the version, as a JSON document with the schema versions when `json` is set.
pub fn version(json: bool, streams: &mut Streams<'_>) -> ExitStatus {
	let version = env!("CARGO_PKG_VERSION");
	if json {
		io_status(json::write_version(streams.out, version))
	} else {
		io_status(writeln!(streams.out, "reforgeon {version}"))
	}
}

/// Renders a failure in the chosen mode: a JSON error document on standard output, or
/// `error: ...` text on standard error.
fn report_failure(report: &ErrorReport, json: bool, streams: &mut Streams<'_>) -> ExitStatus {
	let written = if json {
		json::write_error(streams.out, report)
	} else {
		let text = human::error_text(report, Style::new(streams.err_color));
		streams.err.write_all(text.as_bytes())
	};
	match io_status(written) {
		ExitStatus::Success => {
			ExitStatus::from_code(i32::from(report.exit_code)).unwrap_or(ExitStatus::Failure)
		}
		other => other,
	}
}

/// Renders a parser failure. `argv` decides the mode, because a failed parse has no flags:
/// `--json` before any `--` counts.
pub fn usage_failure(argv: &[String], error: &UsageError, streams: &mut Streams<'_>) -> ExitStatus {
	let json = argv
		.iter()
		.take_while(|a| a.as_str() != "--")
		.any(|a| a == "--json");
	let report = ErrorReport {
		code: Some(UsageError::CODE.to_owned()),
		message: error.message().to_owned(),
		hint: Some("Try 'reforgeon --help' for usage.".to_owned()),
		exit_code: ExitStatus::Usage.code(),
	};
	report_failure(&report, json, streams)
}

/// Renders an invalid environment value (`RF-CFG-002`, exit 2).
pub fn env_failure(error: &EnvError, json: bool, streams: &mut Streams<'_>) -> ExitStatus {
	let report = ErrorReport {
		code: Some(error.code.to_owned()),
		message: error.message.clone(),
		hint: None,
		exit_code: ExitStatus::Usage.code(),
	};
	report_failure(&report, json, streams)
}

/// Renders a failure to open the application (for example an unusable data directory).
pub fn backend_failure(error: &BackendError, json: bool, streams: &mut Streams<'_>) -> ExitStatus {
	let (report, status) = error_report(error);
	match report_failure(&report, json, streams) {
		ExitStatus::Io => ExitStatus::Io,
		_ => status,
	}
}

/// How the result of a job is shown to people.
#[derive(Clone)]
enum ResultText {
	/// The generic aligned value text.
	Value,
	/// The rows of `identify` (SDD-050 section 6.1); holds the image path the user typed.
	Identify(String),
	/// The row and totals of `library add` (SDD-050 section 6.3).
	LibraryAdd,
	/// The summary block of `analyze` (SDD-050 section 6.2).
	Analyze,
	/// The rows and totals of `library scan`.
	Scan,
}

impl ResultText {
	fn render(&self, result: &Value) -> String {
		match self {
			Self::Value => human::value_text(result),
			Self::Identify(image) => human::identify_text(image, result),
			Self::LibraryAdd => human::library_add_text(result),
			Self::Analyze => human::analyze_text(result),
			Self::Scan => human::scan_text(result),
		}
	}
}

enum Done {
	/// A handler result with both renderings.
	Rendered(Rendered),
	/// A job command: its events went to the sink; the final result is shown with this text.
	Job(ResultText),
}

fn execute(
	inv: &Invocation,
	backend: &dyn Backend,
	style: Style,
	sink: &mut dyn EventSink,
) -> Result<Done, BackendError> {
	let arg = |i: usize| {
		inv.args.get(i).map(String::as_str).ok_or_else(|| {
			BackendError::usage(
				format!("'{}' is missing argument {}", inv.command, i + 1),
				None,
			)
		})
	};
	match inv.command.as_str() {
		"identify" => {
			let image = arg(0)?;
			backend
				.identify(image, sink)
				.map(|()| Done::Job(ResultText::Identify(image.to_owned())))
		}
		"analyze" => backend
			.analyze(arg(0)?, sink)
			.map(|()| Done::Job(ResultText::Analyze)),
		"library add" => backend
			.library_add(arg(0)?, sink)
			.map(|()| Done::Job(ResultText::LibraryAdd)),
		"library scan" => backend
			.library_scan(sink)
			.map(|()| Done::Job(ResultText::Scan)),
		"library list" => backend.library_list().map(|data| {
			Done::Rendered(Rendered {
				text: human::library_list_text(&data),
				data,
				exit_code: 0,
			})
		}),
		"library show" => backend.library_show(arg(0)?).map(|data| {
			Done::Rendered(Rendered {
				text: human::library_show_text(&data),
				data,
				exit_code: 0,
			})
		}),
		"library remove" => {
			// `--yes` was required by the parser, before the core was opened.
			backend.library_remove(arg(0)?, inv.everything).map(|data| {
				Done::Rendered(Rendered {
					text: human::library_remove_text(&data),
					data,
					exit_code: 0,
				})
			})
		}
		"build" => backend
			.build(arg(0)?, inv.player.as_deref(), sink)
			.map(|()| Done::Job(ResultText::Value)),
		"run" => backend
			.run(arg(0)?, inv.build.as_deref(), sink)
			.map(|()| Done::Job(ResultText::Value)),
		"report" => backend
			.report(arg(0)?, sink)
			.map(|()| Done::Job(ResultText::Value)),
		"config get" => config::get(backend, arg(0)?, inv.game.as_ref()).map(Done::Rendered),
		"config set" => {
			config::set(backend, arg(0)?, arg(1)?, inv.game.as_ref()).map(Done::Rendered)
		}
		"config unset" => config::unset(backend, arg(0)?, inv.game.as_ref()).map(Done::Rendered),
		"config list" => config::list(backend, inv.game.as_ref()).map(Done::Rendered),
		"patch list" => patch::list(backend, arg(0)?).map(Done::Rendered),
		"patch show" => patch::show(backend, arg(0)?, arg(1)?).map(Done::Rendered),
		"patch add" => patch::add(
			backend,
			arg(0)?,
			arg(1)?,
			inv.description.as_deref(),
			inv.author.as_deref(),
		)
		.map(Done::Rendered),
		"patch enable" => patch::set_enabled(backend, arg(0)?, arg(1)?, true).map(Done::Rendered),
		"patch disable" => patch::set_enabled(backend, arg(0)?, arg(1)?, false).map(Done::Rendered),
		// `--yes` was required by the parser, before the core was opened.
		"patch remove" => patch::remove(backend, arg(0)?, arg(1)?).map(Done::Rendered),
		"patch export" => patch::export(backend, arg(0)?, arg(1)?, arg(2)?).map(Done::Rendered),
		"patch lookup" => patch::lookup(backend, arg(0)?, inv.yes).map(Done::Rendered),
		"saves list" => saves::list(backend, arg(0)?).map(Done::Rendered),
		"saves backup" => saves::backup(backend, arg(0)?).map(Done::Rendered),
		"saves export" => {
			saves::export(backend, arg(0)?, arg(1)?, arg(2)?, inv.overwrite).map(Done::Rendered)
		}
		"saves import" => saves::import(backend, arg(0)?, arg(1)?).map(Done::Rendered),
		// `--yes` was required by the parser, before the core was opened.
		"saves restore" => saves::restore(backend, arg(0)?, arg(1)?).map(Done::Rendered),
		"saves delete" => saves::delete(backend, arg(0)?, arg(1)?).map(Done::Rendered),
		"doctor" => doctor::run(backend, style).map(Done::Rendered),
		other => Err(BackendError::usage(
			format!("unknown command: {other}"),
			None,
		)),
	}
}

/// What a job stream told us, collected by the sink.
#[derive(Default)]
struct StreamFacts {
	terminal_seen: bool,
	cancelled: bool,
	result: Option<Value>,
	failure: Option<ErrorReport>,
	/// First problem with the stream itself (invalid event, write failure).
	problem: Option<String>,
}

enum Output<'a> {
	Json(EventWriter<&'a mut dyn Write>),
	Human {
		err: &'a mut dyn Write,
		verbose: bool,
		quiet: bool,
		throttle: Throttle,
		clock: &'a dyn Clock,
	},
}

struct JobSink<'a> {
	output: Output<'a>,
	facts: StreamFacts,
}

impl JobSink<'_> {
	fn note_terminal(&mut self, name: &str, event: &Value) {
		self.facts.terminal_seen = true;
		if name == "job.finished" {
			self.facts.cancelled = event["state"] == "cancelled";
			self.facts.result = event.get("result").filter(|r| !r.is_null()).cloned();
		} else {
			let exit = event["exit_code"]
				.as_i64()
				.and_then(|n| i32::try_from(n).ok())
				.and_then(ExitStatus::from_code)
				.filter(|s| *s != ExitStatus::Success)
				.unwrap_or(ExitStatus::Failure);
			self.facts.failure = Some(ErrorReport {
				code: event["code"].as_str().map(str::to_owned),
				message: event["message"]
					.as_str()
					.unwrap_or("the job failed")
					.to_owned(),
				hint: None,
				exit_code: exit.code(),
			});
		}
	}
}

impl EventSink for JobSink<'_> {
	fn event(&mut self, event: &Value) {
		let name = event["event"].as_str().unwrap_or_default().to_owned();
		let is_terminal = matches!(name.as_str(), "job.finished" | "job.failed");
		if self.facts.terminal_seen {
			self.facts
				.problem
				.get_or_insert_with(|| "event after the terminal event of the job".to_owned());
			return;
		}
		let written = match &mut self.output {
			Output::Json(writer) => writer.write(event).map_err(|e| e.to_string()),
			Output::Human {
				err,
				verbose,
				quiet,
				throttle,
				clock,
			} => human_event(&name, event, err, *verbose, *quiet, throttle, *clock),
		};
		match written {
			Ok(()) if is_terminal => self.note_terminal(&name, event),
			Ok(()) => {}
			Err(problem) => {
				self.facts.problem.get_or_insert(problem);
			}
		}
	}
}

/// Human rendering of the events that carry text: log lines and progress. Other events are
/// shown through the final result or error.
fn human_event(
	name: &str,
	event: &Value,
	err: &mut dyn Write,
	verbose: bool,
	quiet: bool,
	throttle: &mut Throttle,
	clock: &dyn Clock,
) -> Result<(), String> {
	let line = match name {
		"job.log" if !quiet => {
			let level = event["level"].as_str().unwrap_or("info");
			let shown = verbose || matches!(level, "error" | "warn");
			shown.then(|| {
				format!(
					"{level}: {}",
					human::sanitize(event["message"].as_str().unwrap_or_default())
				)
			})
		}
		"job.progress" if !quiet && throttle.allow(clock) => {
			let message = human::sanitize(event["message"].as_str().unwrap_or_default());
			Some(match event["percent"].as_f64() {
				Some(p) => format!("{message} ({p:.0}%)"),
				None => message,
			})
		}
		_ => None,
	};
	match line {
		Some(text) => writeln!(err, "{text}").map_err(|e| e.to_string()),
		None => Ok(()),
	}
}

fn error_report(error: &BackendError) -> (ErrorReport, ExitStatus) {
	let status = match error.kind {
		ErrorKind::Cancelled => ExitStatus::Cancelled,
		ErrorKind::Failed => ExitStatus::from_code(error.exit_code)
			.filter(|s| *s != ExitStatus::Success)
			.unwrap_or(ExitStatus::Failure),
	};
	let report = ErrorReport {
		code: error.code.clone(),
		message: error.message.clone(),
		hint: error.hint.clone(),
		exit_code: status.code(),
	};
	(report, status)
}

/// Runs one invocation and returns its exit status.
pub fn run(inv: &Invocation, backend: &dyn Backend, streams: &mut Streams<'_>) -> ExitStatus {
	let json = inv.flags.json;
	let quiet = inv.flags.quiet;
	let (result, facts) = {
		let output = if json {
			Output::Json(EventWriter::new(&mut *streams.out, quiet))
		} else {
			Output::Human {
				err: &mut *streams.err,
				verbose: inv.flags.verbose,
				quiet,
				throttle: Throttle::new(streams.terminal),
				clock: streams.clock,
			}
		};
		let mut sink = JobSink {
			output,
			facts: StreamFacts::default(),
		};
		let result = execute(inv, backend, Style::new(streams.out_color), &mut sink);
		(result, sink.facts)
	};

	// A failure the stream already reported (job.failed) is not reported twice.
	if let Some(report) = &facts.failure {
		return finish_failed_stream(report, json, streams);
	}
	match result {
		Ok(Done::Rendered(rendered)) => {
			let written = if json {
				json::write_success(streams.out, &rendered.data)
			} else {
				streams.out.write_all(rendered.text.as_bytes())
			};
			after(
				written,
				ExitStatus::from_code(i32::from(rendered.exit_code)).unwrap_or(ExitStatus::Failure),
			)
		}
		Ok(Done::Job(text)) => finish_job(&facts, json, streams, &text),
		Err(error) => {
			let (report, status) = error_report(&error);
			if json && facts.terminal_seen {
				return status;
			}
			match report_failure(&report, json, streams) {
				ExitStatus::Io => ExitStatus::Io,
				_ => status,
			}
		}
	}
}

fn finish_failed_stream(report: &ErrorReport, json: bool, streams: &mut Streams<'_>) -> ExitStatus {
	let status = ExitStatus::from_code(i32::from(report.exit_code)).unwrap_or(ExitStatus::Failure);
	if json {
		// The `job.failed` line is already on standard output.
		return status;
	}
	let text = human::error_text(report, Style::new(streams.err_color));
	match streams.err.write_all(text.as_bytes()) {
		Ok(()) => status,
		Err(_) => ExitStatus::Io,
	}
}

/// Success unless writing failed.
fn after(written: io::Result<()>, status: ExitStatus) -> ExitStatus {
	written.map_or(ExitStatus::Io, |()| status)
}

fn finish_job(
	facts: &StreamFacts,
	json: bool,
	streams: &mut Streams<'_>,
	result_text: &ResultText,
) -> ExitStatus {
	if let Some(problem) = &facts.problem {
		return after(
			writeln!(streams.err, "error: {problem}"),
			ExitStatus::Failure,
		);
	}
	if !facts.terminal_seen {
		return after(
			writeln!(streams.err, "error: the job ended without a terminal event"),
			ExitStatus::Failure,
		);
	}
	if facts.cancelled {
		let written = if json {
			Ok(())
		} else {
			let word = Style::new(streams.err_color).paint(Tone::Warn, "cancelled");
			writeln!(streams.err, "{word}")
		};
		return after(written, ExitStatus::Cancelled);
	}
	match &facts.result {
		// In JSON mode the result is already the last line of the stream.
		Some(result) if !json => {
			let text = result_text.render(result);
			after(streams.out.write_all(text.as_bytes()), ExitStatus::Success)
		}
		_ => ExitStatus::Success,
	}
}

#[cfg(test)]
mod tests;
