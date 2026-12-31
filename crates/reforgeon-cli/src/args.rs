//! Command-line parsing: global flags and the command tree.

use std::fmt;
use std::path::PathBuf;

use reforgeon_core::GameId;

use crate::commands::{self, ArgKind, CommandFlag, Leaf, Shape};

#[derive(Debug, Default, PartialEq, Eq)]
// Independent on/off switches mirroring the CLI flags; an enum per flag would add nothing.
#[allow(clippy::struct_excessive_bools)]
pub struct GlobalFlags {
	pub json: bool,
	pub data_dir: Option<PathBuf>,
	pub offline: bool,
	pub verbose: bool,
	pub quiet: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Invocation {
	/// Command path, for example `library add`.
	pub command: String,
	pub args: Vec<String>,
	pub build: Option<String>,
	/// `--player`, accepted by `build` only.
	pub player: Option<PathBuf>,
	/// `--game`, accepted by `config` only.
	pub game: Option<GameId>,
	/// `--yes`, accepted by every command whose table row lists it: `library remove`,
	/// `patch remove`, `patch lookup`, `saves restore` and `saves delete`.
	pub yes: bool,
	/// `--overwrite`, accepted by `saves export` only.
	pub overwrite: bool,
	/// `--everything`, accepted by `library remove` only.
	pub everything: bool,
	/// `--description`, accepted by `patch add` only.
	pub description: Option<String>,
	/// `--author`, accepted by `patch add` only.
	pub author: Option<String>,
	pub flags: GlobalFlags,
}

#[derive(Debug, PartialEq, Eq)]
#[expect(
	clippy::large_enum_variant,
	reason = "one value per process, so boxing the invocation would save nothing"
)]
pub enum Action {
	/// `--version`; `json` is true when `--json` appears anywhere.
	Version {
		json: bool,
	},
	/// `--help`; `json` is true when `--json` appears anywhere before a `--`.
	Help {
		json: bool,
	},
	Command(Invocation),
}

#[derive(Debug, PartialEq, Eq)]
pub struct UsageError(String);

impl UsageError {
	/// Stable error code of every usage error (SDD-000 registry; EPIC-005 decision D-5).
	pub const CODE: &'static str = "RF-CFG-004";

	/// A command-line argument that is not valid Unicode (BUG-006). Arguments are kept as UTF-8
	/// strings throughout, so such a path is refused instead of being converted lossily.
	#[must_use]
	pub fn non_unicode_argument() -> Self {
		Self("an argument is not valid Unicode".to_owned())
	}

	/// Human message without the code.
	#[must_use]
	pub fn message(&self) -> &str {
		&self.0
	}
}

impl fmt::Display for UsageError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.0)
	}
}

fn usage<T>(msg: impl Into<String>) -> Result<T, UsageError> {
	Err(UsageError(msg.into()))
}

/// Flags that only some commands accept; collected first, checked once the command is known.
#[derive(Default)]
struct Given {
	build: Option<String>,
	game: Option<String>,
	yes: bool,
	overwrite: bool,
	everything: bool,
	description: Option<String>,
	author: Option<String>,
	player: Option<PathBuf>,
}

/// Splits `--flag=value` into the flag and its inline value.
fn split_inline(arg: &str) -> (&str, Option<&str>) {
	if arg.starts_with("--")
		&& let Some((flag, value)) = arg.split_once('=')
	{
		return (flag, Some(value));
	}
	(arg, None)
}

/// `-` followed by digits only: a negative number, not a flag.
fn is_negative_number(arg: &str) -> bool {
	arg.strip_prefix('-')
		.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// Value of a flag that takes one: the inline value or the next argument.
fn take_value<'a>(
	flag: &str,
	inline: Option<&'a str>,
	it: &mut impl Iterator<Item = &'a String>,
) -> Result<&'a str, UsageError> {
	match inline {
		Some(v) => Ok(v),
		None => match it.next() {
			Some(v) => Ok(v.as_str()),
			None => usage(format!("{flag} requires a value")),
		},
	}
}

/// After `--help` or `--version` the rest is only scanned for `--json`.
fn json_in_rest<'a>(mut it: impl Iterator<Item = &'a String>) -> bool {
	it.by_ref()
		.take_while(|a| a.as_str() != "--")
		.any(|a| a == "--json")
}

/// The `--help` or `--version` action; either is a JSON document when `--json` was given.
fn early_exit<'a>(
	version: bool,
	flags: &GlobalFlags,
	rest: impl Iterator<Item = &'a String>,
) -> Action {
	let json = flags.json || json_in_rest(rest);
	if version {
		Action::Version { json }
	} else {
		Action::Help { json }
	}
}

/// Parses the arguments after the program name.
///
/// # Errors
/// A [`UsageError`] (`RF-CFG-004`) for any malformed command line.
pub fn parse(argv: &[String]) -> Result<Action, UsageError> {
	let mut flags = GlobalFlags::default();
	let mut given = Given::default();
	let mut positional: Vec<&str> = Vec::new();
	// Positions in `positional` of words like `-1`, kept only as the value of `config set`.
	let mut negatives: Vec<usize> = Vec::new();
	let mut it = argv.iter();
	while let Some(arg) = it.next() {
		if arg == "--" {
			positional.extend(it.by_ref().map(String::as_str));
			break;
		}
		let (flag, inline) = split_inline(arg);
		match flag {
			"-h" | "--help" => return Ok(early_exit(false, &flags, it)),
			"-V" | "--version" => return Ok(early_exit(true, &flags, it)),
			"--json" | "--offline" | "--verbose" | "--quiet" | "--yes" | "--overwrite"
			| "--everything" => {
				if inline.is_some() {
					return usage(format!("{flag} does not take a value"));
				}
				match flag {
					"--json" => flags.json = true,
					"--offline" => flags.offline = true,
					"--verbose" => flags.verbose = true,
					"--quiet" => flags.quiet = true,
					"--overwrite" => given.overwrite = true,
					"--everything" => given.everything = true,
					_ => given.yes = true,
				}
			}
			"--data-dir" => {
				flags.data_dir = Some(PathBuf::from(take_value(flag, inline, &mut it)?));
			}
			"--build" => {
				let v = take_value(flag, inline, &mut it)?;
				if v.is_empty() {
					return usage("--build requires a non-empty value");
				}
				given.build = Some(v.to_owned());
			}
			"--player" => {
				let v = take_value(flag, inline, &mut it)?;
				if v.is_empty() {
					return usage("--player requires a non-empty value");
				}
				given.player = Some(PathBuf::from(v));
			}
			"--game" => given.game = Some(take_value(flag, inline, &mut it)?.to_owned()),
			"--description" => {
				given.description = Some(take_value(flag, inline, &mut it)?.to_owned());
			}
			"--author" => given.author = Some(take_value(flag, inline, &mut it)?.to_owned()),
			other if is_negative_number(other) => {
				negatives.push(positional.len());
				positional.push(arg);
			}
			other if other.starts_with('-') && other.len() > 1 => {
				return usage(format!("unknown flag: {other}"));
			}
			_ => positional.push(arg),
		}
	}

	if flags.verbose && flags.quiet {
		return usage("--verbose and --quiet cannot be used together");
	}
	let Some((&name, rest)) = positional.split_first() else {
		return usage("no command given");
	};
	let Some(command) = commands::find(name) else {
		return usage(format!("unknown command: {name}"));
	};
	let (path, leaf, cmd_args) = match command.shape {
		Shape::Leaf(leaf) => (name.to_owned(), leaf, rest),
		Shape::Group(subs) => subcommand(name, rest, subs)?,
	};
	// `config set <key> <value>`: the value is the fourth word, after `config` and `set`.
	let value_position = if path == "config set" { Some(3) } else { None };
	if let Some(&bad) = negatives.iter().find(|&&i| Some(i) != value_position) {
		return usage(format!(
			"unknown flag: {}",
			positional.get(bad).copied().unwrap_or("-")
		));
	}
	check_flags_allowed(&path, &leaf, &given)?;
	check_arity(&path, cmd_args, leaf.args.len())?;
	// FR-CLI-006: the CLI never prompts, so a destructive command needs its explicit flag.
	// Checked here, before the data directory is opened, so a refused command leaves the disk
	// untouched.
	require_confirmation(&leaf, &given)?;
	for (arg, value) in leaf.args.iter().zip(cmd_args) {
		if arg.kind == ArgKind::GameId {
			validate_game_id(value)?;
		}
	}
	invocation(path, cmd_args, given, flags).map(Action::Command)
}

/// The checked flags and arguments of one command, as the dispatcher reads them.
fn invocation(
	path: String,
	cmd_args: &[&str],
	given: Given,
	flags: GlobalFlags,
) -> Result<Invocation, UsageError> {
	let game = match &given.game {
		Some(raw) => Some(raw.parse::<GameId>().or_else(|e| {
			usage(format!(
				"--game: {e} (expected a GameId such as SLUS-21672)"
			))
		})?),
		None => None,
	};
	Ok(Invocation {
		command: path,
		args: cmd_args.iter().map(|s| (*s).to_owned()).collect(),
		build: given.build,
		player: given.player,
		game,
		yes: given.yes,
		overwrite: given.overwrite,
		everything: given.everything,
		description: given.description,
		author: given.author,
		flags,
	})
}

/// FR-CLI-006: a command that destroys or replaces data needs its explicit `--yes`, which the
/// command table names through [`Leaf::confirm`].
fn require_confirmation(leaf: &Leaf, given: &Given) -> Result<(), UsageError> {
	match leaf.confirm {
		Some(message) if !given.yes => {
			if given.everything {
				usage(format!(
					"{message}; --everything also deletes the saves, patches, mods, settings and reports"
				))
			} else {
				usage(message)
			}
		}
		_ => Ok(()),
	}
}

fn check_flags_allowed(path: &str, leaf: &Leaf, given: &Given) -> Result<(), UsageError> {
	let used = [
		(given.build.is_some(), "--build"),
		(given.player.is_some(), "--player"),
		(given.game.is_some(), "--game"),
		(given.yes, "--yes"),
		(given.overwrite, "--overwrite"),
		(given.everything, "--everything"),
		(given.description.is_some(), "--description"),
		(given.author.is_some(), "--author"),
	];
	for (present, name) in used {
		if present && !leaf.flags.iter().any(|f: &CommandFlag| f.long == name) {
			return usage(format!("{name} is not valid for '{path}'"));
		}
	}
	Ok(())
}

fn check_arity(command: &str, args: &[&str], want: usize) -> Result<(), UsageError> {
	if args.len() == want {
		Ok(())
	} else {
		usage(format!(
			"'{command}' takes {want} argument(s), got {}",
			args.len()
		))
	}
}

fn validate_game_id(raw: &str) -> Result<(), UsageError> {
	raw.parse::<GameId>()
		.map(drop)
		.or_else(|e| usage(format!("{e} (expected a GameId such as SLUS-21672)")))
}

fn subcommand<'a>(
	name: &str,
	rest: &'a [&'a str],
	table: &'static [(&'static str, Leaf)],
) -> Result<(String, Leaf, &'a [&'a str]), UsageError> {
	let names = table.iter().map(|(n, _)| *n).collect::<Vec<_>>().join("|");
	let Some((&sub, args)) = rest.split_first() else {
		return usage(format!("'{name}' needs a subcommand: {names}"));
	};
	let Some(&(_, leaf)) = table.iter().find(|(n, _)| *n == sub) else {
		return usage(format!(
			"unknown subcommand '{name} {sub}': expected {names}"
		));
	};
	Ok((format!("{name} {sub}"), leaf, args))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn p(args: &[&str]) -> Result<Action, UsageError> {
		parse(&args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
	}

	fn command(args: &[&str]) -> Invocation {
		match p(args).unwrap() {
			Action::Command(i) => i,
			other => panic!("expected command, got {other:?}"),
		}
	}

	fn rejected(args: &[&str]) -> String {
		p(args).unwrap_err().to_string()
	}

	#[test]
	fn version_and_help() {
		assert_eq!(p(&["--version"]), Ok(Action::Version { json: false }));
		assert_eq!(p(&["-V"]), Ok(Action::Version { json: false }));
		assert_eq!(p(&["--help"]), Ok(Action::Help { json: false }));
		assert_eq!(p(&["build", "-h"]), Ok(Action::Help { json: false }));
	}

	#[test]
	fn help_and_version_see_json_wherever_it_appears() {
		for args in [
			&["--json", "--version"][..],
			&["--version", "--json"],
			&["build", "--json", "-V"],
			&["-V", "x", "--json"],
		] {
			assert_eq!(p(args), Ok(Action::Version { json: true }), "{args:?}");
		}
		assert_eq!(p(&["--json", "--help"]), Ok(Action::Help { json: true }));
		assert_eq!(p(&["--help", "--json"]), Ok(Action::Help { json: true }));
		assert_eq!(
			p(&["--help", "--", "--json"]),
			Ok(Action::Help { json: false })
		);
		// Only arguments before `--` count.
		assert_eq!(
			p(&["--version", "--", "--json"]),
			Ok(Action::Version { json: false })
		);
	}

	#[test]
	fn whole_command_tree_parses() {
		for (args, name) in [
			(&["identify", "disc.iso"][..], "identify"),
			(&["analyze", "SLUS-21672"], "analyze"),
			(&["library", "add", "disc.iso"], "library add"),
			(&["library", "list"], "library list"),
			(&["library", "show", "SLUS-21672"], "library show"),
			(
				&["library", "remove", "SLUS-21672", "--yes"],
				"library remove",
			),
			(&["library", "scan"], "library scan"),
			(&["build", "SLUS-21672"], "build"),
			(&["run", "SLUS-21672"], "run"),
			(&["report", "SLUS-21672"], "report"),
			(&["config", "get", "run.scale"], "config get"),
			(&["config", "set", "run.scale", "2"], "config set"),
			(&["config", "unset", "run.scale"], "config unset"),
			(&["config", "list"], "config list"),
			(&["doctor"], "doctor"),
		] {
			assert_eq!(command(args).command, name);
		}
	}

	#[test]
	fn global_flags_anywhere() {
		let i = command(&[
			"--json",
			"run",
			"SLUS-21672",
			"--build",
			"bld-1",
			"--offline",
			"--data-dir",
			"d",
		]);
		assert!(i.flags.json && i.flags.offline && !i.flags.quiet);
		assert_eq!(i.flags.data_dir, Some(PathBuf::from("d")));
		assert_eq!(i.build.as_deref(), Some("bld-1"));
	}

	#[test]
	fn build_value_is_not_validated_beyond_non_empty() {
		assert_eq!(
			command(&["run", "SLUS-21672", "--build", "bld-x"])
				.build
				.as_deref(),
			Some("bld-x")
		);
		assert!(p(&["run", "SLUS-21672", "--build="]).is_err());
	}

	#[test]
	fn game_flag_is_accepted_by_config_only() {
		for args in [
			&["config", "get", "run.scale", "--game", "SLUS-21672"][..],
			&["config", "set", "run.scale", "2", "--game", "SLUS-21672"],
			&["config", "unset", "run.scale", "--game", "SLUS-21672"],
			&["--game", "SLUS-21672", "config", "list"],
		] {
			assert_eq!(
				command(args).game.map(|g| g.to_string()),
				Some("SLUS-21672".to_owned())
			);
		}
		assert_eq!(command(&["config", "list"]).game, None);
		for args in [
			&["build", "SLUS-21672", "--game", "SLUS-21672"][..],
			&["doctor", "--game", "SLUS-21672"],
			&["library", "list", "--game", "SLUS-21672"],
			&["library", "scan", "--game", "SLUS-21672"],
		] {
			assert!(rejected(args).contains("--game is not valid"), "{args:?}");
		}
		assert!(p(&["config", "list", "--game", "bad-id"]).is_err());
		assert!(p(&["config", "list", "--game"]).is_err());
	}

	#[test]
	fn yes_flag_is_accepted_by_the_commands_that_list_it() {
		let i = command(&["library", "remove", "SLUS-21672", "--yes"]);
		assert!(i.yes);
		assert!(rejected(&["library", "remove", "SLUS-21672"]).contains("needs --yes"));
		for args in [
			&["run", "SLUS-21672", "--yes"][..],
			&["library", "list", "--yes"],
			&["build", "SLUS-21672", "--yes"],
		] {
			assert!(rejected(args).contains("--yes is not valid"), "{args:?}");
		}
		assert!(p(&["library", "remove", "SLUS-21672", "--yes=1"]).is_err());
	}

	#[test]
	fn build_flag_is_rejected_outside_run() {
		assert!(
			rejected(&["build", "SLUS-21672", "--build", "x"]).contains("--build is not valid")
		);
	}

	#[test]
	fn player_flag_is_accepted_by_build_only() {
		let i = command(&["build", "SLUS-21672", "--player", "some/player.exe"]);
		assert_eq!(i.player, Some(PathBuf::from("some/player.exe")));
		assert_eq!(command(&["build", "SLUS-21672"]).player, None);
		assert!(
			rejected(&["run", "SLUS-21672", "--player", "p"]).contains("--player is not valid")
		);
		assert!(rejected(&["build", "SLUS-21672", "--player="]).contains("non-empty"));
		assert!(rejected(&["build", "SLUS-21672", "--player"]).contains("requires a value"));
	}

	#[test]
	fn equals_form_matches_the_separate_form() {
		assert_eq!(
			command(&["run", "SLUS-21672", "--build=b1", "--data-dir=some/dir"]),
			command(&[
				"run",
				"SLUS-21672",
				"--build",
				"b1",
				"--data-dir",
				"some/dir"
			])
		);
		// The value may itself contain `=`.
		assert_eq!(
			command(&["doctor", "--data-dir=a=b"]).flags.data_dir,
			Some(PathBuf::from("a=b"))
		);
		assert_eq!(
			command(&["doctor", "--data-dir="]).flags.data_dir,
			Some(PathBuf::new())
		);
	}

	#[test]
	fn switches_reject_inline_values() {
		for arg in ["--json=1", "--offline=true", "--verbose=x", "--quiet=0"] {
			assert!(rejected(&["doctor", arg]).contains("does not take a value"));
		}
	}

	#[test]
	fn double_dash_ends_flag_parsing() {
		let i = command(&["identify", "--", "--weird-name.iso"]);
		assert_eq!(i.args, ["--weird-name.iso"]);
		let i = command(&["--json", "--", "identify", "-x"]);
		assert_eq!(i.args, ["-x"]);
		assert!(i.flags.json);
		assert!(p(&["identify", "--weird-name.iso"]).is_err());
		// A flag after the terminator is a positional, so arity fails.
		assert!(p(&["doctor", "--", "--json"]).is_err());
		assert!(p(&["--"]).is_err());
	}

	#[test]
	fn verbose_with_quiet_is_a_usage_error_with_the_registry_code() {
		for args in [
			&["--verbose", "--quiet", "doctor"][..],
			&["doctor", "--quiet", "--verbose"],
		] {
			let e = p(args).unwrap_err();
			assert_eq!(UsageError::CODE, "RF-CFG-004");
			assert!(e.message().contains("--verbose"));
		}
	}

	#[test]
	fn repeated_flags_keep_the_last_value() {
		let i = command(&["doctor", "--data-dir", "a", "--data-dir=b"]);
		assert_eq!(i.flags.data_dir, Some(PathBuf::from("b")));
		let i = command(&["run", "SLUS-21672", "--build", "x", "--build", "y"]);
		assert_eq!(i.build.as_deref(), Some("y"));
	}

	#[test]
	fn missing_values_are_usage_errors() {
		for args in [
			&["doctor", "--data-dir"][..],
			&["run", "SLUS-21672", "--build"],
			&["config", "list", "--game"],
		] {
			assert!(rejected(args).contains("requires a value"), "{args:?}");
		}
	}

	#[test]
	fn usage_errors() {
		for args in [
			&[][..],
			&["frobnicate"],
			&["identify"],
			&["identify", "a", "b"],
			&["build", "not-an-id"],
			&["build", "slus-21672"],
			&["library"],
			&["library", "nope"],
			&["library", "scan", "extra"],
			&["library", "add"],
			&["engine", "status"],
			&["config", "set", "only-key"],
			&["config", "unset"],
			&["config", "unset", "a", "b"],
			&["doctor", "extra"],
			&["--bogus"],
			&["--data-dir"],
			&["build", "SLUS-21672", "--build", "x"],
			&["run", "SLUS-21672", "--build"],
		] {
			assert!(p(args).is_err(), "{args:?}");
		}
	}

	#[test]
	fn proposed_flags_are_unknown() {
		for flag in [
			"--recursive",
			"--state",
			"--jobs",
			"--rounds",
			"--frames",
			"--no-explore",
			"--attest",
			"--note",
			"--include-image-hash",
			"--bundle",
		] {
			assert!(
				rejected(&["doctor", flag]).contains("unknown flag"),
				"{flag}"
			);
		}
	}
	#[test]
	fn patch_flags_are_accepted_only_where_registered() {
		let add = command(&[
			"patch",
			"add",
			"SLUS-21672",
			"file.pnach",
			"--description",
			"d",
			"--author=a",
		]);
		assert_eq!(add.command, "patch add");
		assert_eq!(add.description.as_deref(), Some("d"));
		assert_eq!(add.author.as_deref(), Some("a"));
		assert!(
			rejected(&["patch", "list", "SLUS-21672", "--description", "d"])
				.contains("--description is not valid")
		);
		assert!(rejected(&["library", "list", "--author", "a"]).contains("--author is not valid"));
		assert!(
			rejected(&["patch", "add", "SLUS-21672", "f.pnach", "--description"])
				.contains("requires a value")
		);
	}

	const GAME: &str = "SLUS-21672";
	const BACKUP: &str = "20261128T120000Z";

	#[test]
	fn the_five_saves_commands_parse_with_their_arguments() {
		for (args, command_path, count) in [
			(&["saves", "list", GAME][..], "saves list", 1),
			(&["saves", "backup", GAME], "saves backup", 1),
			(
				&["saves", "export", GAME, "card.ps2", "out.ps2"],
				"saves export",
				3,
			),
			(&["saves", "import", GAME, "in.ps2"], "saves import", 2),
			(
				&["saves", "restore", GAME, BACKUP, "--yes"],
				"saves restore",
				2,
			),
			(
				&["saves", "delete", GAME, "card.ps2", "--yes"],
				"saves delete",
				2,
			),
		] {
			let i = command(args);
			assert_eq!(i.command, command_path);
			assert_eq!(i.args.len(), count, "{args:?}");
		}
		assert!(command(&["saves", "export", GAME, "c", "d", "--overwrite"]).overwrite);
		assert!(!command(&["saves", "export", GAME, "c", "d"]).overwrite);
	}

	#[test]
	fn saves_commands_check_their_arity_and_their_game_id() {
		for args in [
			&["saves", "list"][..],
			&["saves", "list", GAME, "extra"],
			&["saves", "export", GAME, "card.ps2"],
			&["saves", "import", GAME],
			&["saves", "restore", GAME, "--yes"],
			&["saves", "delete", GAME, "--yes"],
		] {
			assert!(rejected(args).contains("argument"), "{args:?}");
		}
		assert!(rejected(&["saves"]).contains("needs a subcommand"));
		assert!(rejected(&["saves", "nope", GAME]).contains("unknown subcommand"));
		for args in [
			&["saves", "list", "not-an-id"][..],
			&["saves", "restore", "slus-1", BACKUP, "--yes"],
		] {
			assert!(rejected(args).contains("GameId"), "{args:?}");
		}
	}

	#[test]
	fn restore_and_delete_need_yes_and_name_the_flag() {
		for args in [
			&["saves", "restore", GAME, BACKUP][..],
			&["saves", "delete", GAME, "card.ps2"],
		] {
			let message = rejected(args);
			assert!(message.contains("needs --yes"), "{message}");
		}
		for args in [
			&["saves", "list", GAME, "--yes"][..],
			&["saves", "backup", GAME, "--yes"],
			&["saves", "export", GAME, "c", "d", "--yes"],
			&["saves", "import", GAME, "f", "--yes"],
		] {
			assert!(rejected(args).contains("--yes is not valid"), "{args:?}");
		}
	}

	#[test]
	fn overwrite_is_valid_for_export_only_and_everything_for_library_remove_only() {
		for args in [
			&["saves", "import", GAME, "f", "--overwrite"][..],
			&["saves", "restore", GAME, BACKUP, "--yes", "--overwrite"],
			&["library", "remove", GAME, "--yes", "--overwrite"],
			&["patch", "export", GAME, "a.pnach", "d", "--overwrite"],
		] {
			assert!(
				rejected(args).contains("--overwrite is not valid"),
				"{args:?}"
			);
		}
		let i = command(&["library", "remove", GAME, "--everything", "--yes"]);
		assert!(i.everything && i.yes);
		assert!(!command(&["library", "remove", GAME, "--yes"]).everything);
		for args in [
			&["saves", "delete", GAME, "card.ps2", "--yes", "--everything"][..],
			&["library", "list", "--everything"],
			&["patch", "remove", GAME, "a.pnach", "--yes", "--everything"],
		] {
			assert!(
				rejected(args).contains("--everything is not valid"),
				"{args:?}"
			);
		}
		assert!(p(&["saves", "export", GAME, "c", "d", "--overwrite=1"]).is_err());
		assert!(p(&["library", "remove", GAME, "--yes", "--everything=1"]).is_err());
	}

	#[test]
	fn everything_without_yes_is_refused_before_the_core_opens() {
		let message = rejected(&["library", "remove", GAME, "--everything"]);
		assert!(message.contains("needs --yes"), "{message}");
		assert!(message.contains("--everything"), "{message}");
	}

	#[test]
	fn patch_remove_needs_yes_and_lookup_reads_it() {
		assert!(rejected(&["patch", "remove", "SLUS-21672", "a.pnach"]).contains("needs --yes"));
		assert!(command(&["patch", "remove", "SLUS-21672", "a.pnach", "--yes"]).yes);
		assert!(command(&["patch", "lookup", "SLUS-21672", "--yes"]).yes);
		assert!(!command(&["patch", "lookup", "SLUS-21672"]).yes);
		assert!(
			rejected(&["patch", "enable", "SLUS-21672", "a.pnach", "--yes"]).contains("not valid")
		);
		assert!(rejected(&["patch", "export", "SLUS-21672", "a.pnach"]).contains("takes 3"));
		assert!(rejected(&["patch", "list", "not-a-game"]).contains("GameId"));
	}
}
