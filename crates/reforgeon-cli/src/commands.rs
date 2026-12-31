//! The command tree as data: help text and the command reference are rendered from it, and the
//! parser reads arity and allowed flags from it.

use std::fmt::Write as _;

/// How the parser validates a positional argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
	/// Taken as given; the backend decides what it means.
	Text,
	/// Must parse as a `GameId`.
	GameId,
}

/// One positional argument.
#[derive(Debug, Clone, Copy)]
pub struct Arg {
	pub name: &'static str,
	pub kind: ArgKind,
}

/// A flag accepted by some commands only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandFlag {
	pub long: &'static str,
	/// Placeholder of the value, `None` for a switch.
	pub value: Option<&'static str>,
	pub help: &'static str,
}

/// `run --build <BuildId>`.
pub const FLAG_BUILD: CommandFlag = CommandFlag {
	long: "--build",
	value: Some("BuildId"),
	help: "Run this build instead of the latest successful one",
};

/// `build --player <path>`.
pub const FLAG_PLAYER: CommandFlag = CommandFlag {
	long: "--player",
	value: Some("path"),
	help: "Copy this game player instead of the one next to reforgeon",
};

/// `config get|set|unset|list --game <GameId>`.
pub const FLAG_GAME: CommandFlag = CommandFlag {
	long: "--game",
	value: Some("GameId"),
	help: "Use the per-game scope",
};

/// `library remove --yes`.
pub const FLAG_YES: CommandFlag = CommandFlag {
	long: "--yes",
	value: None,
	help: "Confirm the removal; the CLI never prompts",
};

/// `patch remove --yes`.
pub const FLAG_YES_PATCH_REMOVE: CommandFlag = CommandFlag {
	long: "--yes",
	value: None,
	help: "Confirm deleting the stored patch",
};

/// `patch lookup --yes`.
pub const FLAG_YES_PATCH_LOOKUP: CommandFlag = CommandFlag {
	long: "--yes",
	value: None,
	help: "Confirm sending the game serial and executable CRC to the provider named in the disclosure",
};

/// `saves restore --yes`.
pub const FLAG_YES_SAVES_RESTORE: CommandFlag = CommandFlag {
	long: "--yes",
	value: None,
	help: "Confirm the restore; the current files are backed up first",
};

/// `saves delete --yes`.
pub const FLAG_YES_SAVES_DELETE: CommandFlag = CommandFlag {
	long: "--yes",
	value: None,
	help: "Confirm deleting the save file or backup; a save file is backed up first",
};

/// `saves export --overwrite`.
pub const FLAG_OVERWRITE: CommandFlag = CommandFlag {
	long: "--overwrite",
	value: None,
	help: "Replace an existing destination file",
};

/// `library remove --everything`.
pub const FLAG_EVERYTHING: CommandFlag = CommandFlag {
	long: "--everything",
	value: None,
	help: "Also delete the game's saves, patches, mods, settings and reports; needs --yes",
};

/// `patch add --description <text>`.
pub const FLAG_DESCRIPTION: CommandFlag = CommandFlag {
	long: "--description",
	value: Some("text"),
	help: "Plain-text description stored with the patch (at most 200 characters)",
};

/// `patch add --author <text>`.
pub const FLAG_AUTHOR: CommandFlag = CommandFlag {
	long: "--author",
	value: Some("text"),
	help: "Plain-text author stored with the patch (at most 100 characters)",
};

/// A command or subcommand that takes arguments and runs.
#[derive(Debug, Clone, Copy)]
pub struct Leaf {
	pub args: &'static [Arg],
	pub flags: &'static [CommandFlag],
	pub summary: &'static str,
	/// Set when the command needs `--yes`: the usage error shown without it. The parser checks
	/// it before the data directory is opened, so a refused command leaves the disk untouched.
	pub confirm: Option<&'static str>,
}

/// Either a command that runs, or a group of subcommands.
#[derive(Debug, Clone, Copy)]
pub enum Shape {
	Leaf(Leaf),
	Group(&'static [(&'static str, Leaf)]),
}

/// A top-level command.
#[derive(Debug, Clone, Copy)]
pub struct Command {
	pub name: &'static str,
	/// The line shown in `--help`.
	pub summary: &'static str,
	pub shape: Shape,
}

const fn text(name: &'static str) -> Arg {
	Arg {
		name,
		kind: ArgKind::Text,
	}
}

const fn game_id() -> Arg {
	Arg {
		name: "GameId",
		kind: ArgKind::GameId,
	}
}

const fn leaf(args: &'static [Arg], summary: &'static str) -> Leaf {
	Leaf {
		args,
		flags: &[],
		summary,
		confirm: None,
	}
}

const fn leaf_with(
	args: &'static [Arg],
	flags: &'static [CommandFlag],
	summary: &'static str,
) -> Leaf {
	Leaf {
		args,
		flags,
		summary,
		confirm: None,
	}
}

const fn leaf_confirmed(
	args: &'static [Arg],
	flags: &'static [CommandFlag],
	summary: &'static str,
	confirm: &'static str,
) -> Leaf {
	Leaf {
		args,
		flags,
		summary,
		confirm: Some(confirm),
	}
}

/// Every command of the command-line interface (SDD-000 section 6.2) and nothing else.
pub const COMMANDS: &[Command] = &[
	Command {
		name: "identify",
		summary: "Print serial, region, version, boot executable and image hash",
		shape: Shape::Leaf(leaf(
			&[text("image")],
			"Read the disc and print its identity; writes nothing",
		)),
	},
	Command {
		name: "analyze",
		summary: "Produce analysis.json (level C2 evidence)",
		shape: Shape::Leaf(leaf(
			&[text("image|GameId")],
			"Produce analysis.json for a game in the library",
		)),
	},
	Command {
		name: "library",
		summary: "Manage the library",
		shape: Shape::Group(&[
			(
				"add",
				leaf(&[text("image")], "Identify a disc image and add the game"),
			),
			(
				"list",
				leaf(&[], "List games with state and compatibility level"),
			),
			("show", leaf(&[text("GameId")], "Show one entry")),
			(
				"remove",
				leaf_confirmed(
					&[text("GameId")],
					&[FLAG_YES, FLAG_EVERYTHING],
					"Remove the game from the library; needs --yes",
					"'library remove' needs --yes to confirm the removal (the image file is never touched)",
				),
			),
			(
				"scan",
				leaf(
					&[],
					"Add the disc images found in paths.library_dirs; writes nothing there",
				),
			),
		]),
	},
	Command {
		name: "build",
		summary: "Make the executable of a game",
		shape: Shape::Leaf(leaf_with(
			&[game_id()],
			&[FLAG_PLAYER],
			"Copy the game player under the game's title; no compiler is used",
		)),
	},
	Command {
		name: "run",
		summary: "Start the built game",
		shape: Shape::Leaf(Leaf {
			args: &[game_id()],
			flags: &[FLAG_BUILD],
			summary: "Start the latest successful build, or the one named by --build",
			confirm: None,
		}),
	},
	Command {
		name: "report",
		summary: "Write the compatibility report",
		shape: Shape::Leaf(leaf(
			&[game_id()],
			"Write the compatibility report from the recorded evidence",
		)),
	},
	Command {
		name: "config",
		summary: "Settings",
		shape: Shape::Group(&[
			(
				"get",
				leaf_with(&[text("key")], &[FLAG_GAME], "Print one setting"),
			),
			(
				"set",
				leaf_with(
					&[text("key"), text("value")],
					&[FLAG_GAME],
					"Validate and store a setting",
				),
			),
			(
				"unset",
				leaf_with(
					&[text("key")],
					&[FLAG_GAME],
					"Remove a stored setting so it resolves from the next level",
				),
			),
			(
				"list",
				leaf_with(
					&[],
					&[FLAG_GAME],
					"Print all settings with defaults and sources",
				),
			),
		]),
	},
	Command {
		name: "patch",
		summary: "Manage the patch files of a game",
		shape: Shape::Group(&[
			(
				"list",
				leaf(
					&[game_id()],
					"List the game's patches with status, and unregistered files",
				),
			),
			("show", leaf(&[game_id(), text("name")], "Show one patch")),
			(
				"add",
				leaf_with(
					&[game_id(), text("file")],
					&[FLAG_DESCRIPTION, FLAG_AUTHOR],
					"Validate a text file and store a copy, disabled",
				),
			),
			(
				"enable",
				leaf(&[game_id(), text("name")], "Enable a patch for the game"),
			),
			(
				"disable",
				leaf(&[game_id(), text("name")], "Disable a patch for the game"),
			),
			(
				"remove",
				leaf_confirmed(
					&[game_id(), text("name")],
					&[FLAG_YES_PATCH_REMOVE],
					"Delete a stored patch and its record; needs --yes",
					"'patch remove' needs --yes to confirm deleting the stored patch",
				),
			),
			(
				"export",
				leaf(
					&[game_id(), text("name"), text("destination")],
					"Copy a stored patch to a new file; never overwrites",
				),
			),
			(
				"lookup",
				leaf_with(
					&[game_id()],
					&[FLAG_YES_PATCH_LOOKUP],
					"Ask the patch provider for candidates; needs both opt-ins and --yes",
				),
			),
		]),
	},
	Command {
		name: "saves",
		summary: "Back up, export, import, restore and delete saves",
		shape: Shape::Group(&[
			(
				"list",
				leaf(
					&[game_id()],
					"List the card, other save files and backups with size and time",
				),
			),
			("backup", leaf(&[game_id()], "Back up every save file now")),
			(
				"export",
				leaf_with(
					&[game_id(), text("name"), text("destination")],
					&[FLAG_OVERWRITE],
					"Copy one save file out to a path you chose",
				),
			),
			(
				"import",
				leaf(
					&[game_id(), text("source")],
					"Replace the card with a file you chose, after a backup",
				),
			),
			(
				"restore",
				leaf_confirmed(
					&[game_id(), text("BackupId")],
					&[FLAG_YES_SAVES_RESTORE],
					"Restore a backup over the current files; needs --yes",
					"'saves restore' needs --yes to confirm the restore (the current files are backed up first)",
				),
			),
			(
				"delete",
				leaf_confirmed(
					&[game_id(), text("name")],
					&[FLAG_YES_SAVES_DELETE],
					"Delete one save file or one backup; needs --yes",
					"'saves delete' needs --yes to confirm deleting the save file or backup",
				),
			),
		]),
	},
	Command {
		name: "doctor",
		summary: "Environment diagnosis and local diagnostic bundle",
		shape: Shape::Leaf(leaf(&[], "Diagnose the environment")),
	},
];

/// A global flag, accepted by every command.
#[derive(Debug, Clone, Copy)]
pub struct GlobalFlag {
	pub long: &'static str,
	pub short: Option<&'static str>,
	pub value: Option<&'static str>,
	pub help: &'static str,
}

/// Global flags (SDD-000 section 6.1).
pub const GLOBAL_FLAGS: &[GlobalFlag] = &[
	GlobalFlag {
		long: "--json",
		short: None,
		value: None,
		help: "Machine-readable output (JSON Lines for events)",
	},
	GlobalFlag {
		long: "--data-dir",
		short: None,
		value: Some("path"),
		help: "Data directory",
	},
	GlobalFlag {
		long: "--offline",
		short: None,
		value: None,
		help: "Never use the network",
	},
	GlobalFlag {
		long: "--verbose",
		short: None,
		value: None,
		help: "More output",
	},
	GlobalFlag {
		long: "--quiet",
		short: None,
		value: None,
		help: "Less output",
	},
	GlobalFlag {
		long: "--help",
		short: Some("-h"),
		value: None,
		help: "Print this help",
	},
	GlobalFlag {
		long: "--version",
		short: Some("-V"),
		value: None,
		help: "Print the version",
	},
];

/// Exit codes (SDD-000 section 6.3) with their meaning.
pub const EXIT_CODES: &[(u8, &str)] = &[
	(0, "success"),
	(1, "failure"),
	(2, "usage error"),
	(10, "invalid image"),
	(11, "unsupported image format"),
	(12, "not a PS2 disc"),
	(20, "game player missing"),
	(21, "game build failed"),
	(22, "game run failed"),
	(30, "I/O error"),
	(40, "cancelled"),
	(50, "network needed but disabled"),
];

/// Finds a top-level command by name.
#[must_use]
pub fn find(name: &str) -> Option<&'static Command> {
	COMMANDS.iter().find(|c| c.name == name)
}

/// Placeholder syntax of a leaf: `<a> <b> [--flag <v>]`.
fn leaf_syntax(leaf: &Leaf) -> String {
	let mut out = String::new();
	for arg in leaf.args {
		let _ = write!(out, " <{}>", arg.name);
	}
	for flag in leaf.flags {
		match flag.value {
			Some(v) => {
				let _ = write!(out, " [{} <{v}>]", flag.long);
			}
			None => {
				let _ = write!(out, " [{}]", flag.long);
			}
		}
	}
	out
}

/// Usage text of a command as shown in `--help`, for example `library add|list|show|remove`.
fn help_usage(command: &Command) -> String {
	match command.shape {
		Shape::Leaf(l) => format!("{}{}", command.name, leaf_syntax(&l)),
		Shape::Group(subs) => {
			let names: Vec<&str> = subs.iter().map(|(n, _)| *n).collect();
			format!("{} {}", command.name, names.join("|"))
		}
	}
}

/// Every flag of every leaf, with the command path it belongs to.
fn command_flags() -> Vec<(String, CommandFlag)> {
	let mut found = Vec::new();
	for command in COMMANDS {
		match command.shape {
			Shape::Leaf(l) => {
				found.extend(l.flags.iter().map(|f| (command.name.to_owned(), *f)));
			}
			Shape::Group(subs) => {
				for (sub, l) in subs {
					found.extend(
						l.flags
							.iter()
							.map(|f| (format!("{} {sub}", command.name), *f)),
					);
				}
			}
		}
	}
	found
}

fn flag_syntax(flag: &CommandFlag) -> String {
	match flag.value {
		Some(v) => format!("{} <{v}>", flag.long),
		None => flag.long.to_owned(),
	}
}

fn flag_label(flag: &GlobalFlag) -> String {
	let mut label = match flag.short {
		Some(short) => format!("{short}, {}", flag.long),
		None => flag.long.to_owned(),
	};
	if let Some(v) = flag.value {
		let _ = write!(label, " <{v}>");
	}
	label
}

fn wrapped_exit_codes() -> String {
	const WIDTH: usize = 92;
	let mut out = String::new();
	let mut line = String::from("   ");
	for (i, (code, meaning)) in EXIT_CODES.iter().enumerate() {
		let sep = if i + 1 == EXIT_CODES.len() { "" } else { "," };
		let item = format!(" {code} {meaning}{sep}");
		if line.len() + item.len() > WIDTH {
			out.push_str(&line);
			out.push('\n');
			line = String::from("   ");
		}
		line.push_str(&item);
	}
	out.push_str(&line);
	out.push('\n');
	out
}

/// Renders the text printed by `--help`.
#[must_use]
pub fn render_help() -> String {
	let mut out = String::from(
		"reforgeon - turn a PlayStation 2 disc image you own into a native program\n\n\
		 USAGE:\n    reforgeon [GLOBAL FLAGS] <COMMAND>\n\nCOMMANDS:\n",
	);
	for command in COMMANDS {
		let usage = help_usage(command);
		if usage.len() >= 38 {
			// Too wide for the summary column: the summary goes on the next line.
			let _ = writeln!(out, "    {usage}\n    {:<38}{}", "", command.summary);
		} else {
			let _ = writeln!(out, "    {usage:<38}{}", command.summary);
		}
	}
	out.push_str("\nCOMMAND FLAGS:\n");
	for (path, flag) in command_flags() {
		let _ = writeln!(out, "    {path} {}", flag_syntax(&flag));
		let _ = writeln!(out, "        {}", flag.help);
	}
	out.push_str("\nGLOBAL FLAGS:\n");
	for flag in GLOBAL_FLAGS {
		let _ = writeln!(out, "    {:<23}{}", flag_label(flag), flag.help);
	}
	out.push_str("\nEXIT CODES:\n");
	out.push_str(&wrapped_exit_codes());
	out
}

/// Renders the command reference as Markdown, generated from the same table as `--help`.
#[must_use]
pub fn reference_markdown() -> String {
	let mut out = String::from("# Command reference\n\n## Commands\n\n");
	out.push_str("| Command | Purpose |\n| --- | --- |\n");
	for command in COMMANDS {
		match command.shape {
			Shape::Leaf(l) => {
				let _ = writeln!(
					out,
					"| `reforgeon {}{}` | {} |",
					command.name,
					leaf_syntax(&l),
					l.summary
				);
			}
			Shape::Group(subs) => {
				for (sub, l) in subs {
					let _ = writeln!(
						out,
						"| `reforgeon {} {sub}{}` | {} |",
						command.name,
						leaf_syntax(l),
						l.summary
					);
				}
			}
		}
	}
	out.push_str("\n## Command flags\n\n| Command | Flag | Meaning |\n| --- | --- | --- |\n");
	for (path, flag) in command_flags() {
		let _ = writeln!(
			out,
			"| `reforgeon {path}` | `{}` | {} |",
			flag_syntax(&flag),
			flag.help
		);
	}
	out.push_str("\n## Global flags\n\n| Flag | Meaning |\n| --- | --- |\n");
	for flag in GLOBAL_FLAGS {
		let _ = writeln!(out, "| `{}` | {} |", flag_label(flag), flag.help);
	}
	out.push_str("\n## Exit codes\n\n| Code | Meaning |\n| --- | --- |\n");
	for (code, meaning) in EXIT_CODES {
		let _ = writeln!(out, "| {code} | {meaning} |");
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn paths() -> Vec<String> {
		let mut v = Vec::new();
		for c in COMMANDS {
			match c.shape {
				Shape::Leaf(_) => v.push(c.name.to_owned()),
				Shape::Group(subs) => {
					v.extend(subs.iter().map(|(s, _)| format!("{} {s}", c.name)));
				}
			}
		}
		v
	}

	#[test]
	fn commands_match_sdd_000_section_6_2_exactly() {
		let expected = [
			"identify",
			"analyze",
			"library add",
			"library list",
			"library show",
			"library remove",
			"library scan",
			"build",
			"run",
			"report",
			"config get",
			"config set",
			"config unset",
			"config list",
			"patch list",
			"patch show",
			"patch add",
			"patch enable",
			"patch disable",
			"patch remove",
			"patch export",
			"patch lookup",
			"saves list",
			"saves backup",
			"saves export",
			"saves import",
			"saves restore",
			"saves delete",
			"doctor",
		];
		assert_eq!(paths(), expected);
	}

	#[test]
	fn command_flags_are_exactly_the_registered_ones() {
		let mut found = Vec::new();
		for c in COMMANDS {
			let leaves: Vec<(String, Leaf)> = match c.shape {
				Shape::Leaf(l) => vec![(c.name.to_owned(), l)],
				Shape::Group(subs) => subs
					.iter()
					.map(|(s, l)| (format!("{} {s}", c.name), *l))
					.collect(),
			};
			for (path, l) in leaves {
				for f in l.flags {
					found.push(format!("{path}:{}", f.long));
				}
			}
		}
		assert_eq!(
			found,
			[
				"library remove:--yes",
				"library remove:--everything",
				"build:--player",
				"run:--build",
				"config get:--game",
				"config set:--game",
				"config unset:--game",
				"config list:--game",
				"patch add:--description",
				"patch add:--author",
				"patch remove:--yes",
				"patch lookup:--yes",
				"saves export:--overwrite",
				"saves restore:--yes",
				"saves delete:--yes",
			]
		);
	}

	#[test]
	fn help_contains_every_command_global_flag_and_exit_code() {
		let help = render_help();
		for p in paths() {
			let first = p.split(' ').next().unwrap_or_default();
			assert!(help.contains(first), "help is missing {first}");
		}
		for flag in GLOBAL_FLAGS {
			assert!(help.contains(flag.long), "help is missing {}", flag.long);
			if let Some(short) = flag.short {
				assert!(help.contains(short));
			}
		}
		for (code, meaning) in EXIT_CODES {
			assert!(help.contains(&format!("{code} {meaning}")), "{code}");
		}
		assert!(help.contains("run <GameId> [--build <BuildId>]"));
		assert!(help.contains("library add|list|show|remove|scan"));
		assert!(help.contains("config get|set|unset|list"));
		assert!(help.contains("patch list|show|add|enable|disable|remove|export|lookup"));
		assert!(help.contains("saves list|backup|export|import|restore|delete"));
		assert!(help.contains("Confirm deleting the stored patch"));
		assert!(help.contains(
			"Confirm sending the game serial and executable CRC to the provider named in the disclosure"
		));
	}

	#[test]
	fn help_lines_stay_within_104_columns() {
		for line in render_help().lines() {
			assert!(line.len() <= 104, "{line}");
		}
	}

	#[test]
	fn exit_codes_are_the_twelve_fixed_values() {
		let codes: Vec<u8> = EXIT_CODES.iter().map(|(c, _)| *c).collect();
		assert_eq!(codes, [0, 1, 2, 10, 11, 12, 20, 21, 22, 30, 40, 50]);
	}

	#[test]
	fn reference_lists_every_command_flag_and_code() {
		let md = reference_markdown();
		for p in paths() {
			assert!(md.contains(&format!("`reforgeon {p}")), "{p}");
		}
		for flag in GLOBAL_FLAGS {
			assert!(md.contains(flag.long));
		}
		assert!(md.contains("| 50 | network needed but disabled |"));
		assert!(md.contains("`reforgeon run <GameId> [--build <BuildId>]`"));
	}

	#[test]
	fn no_unregistered_flag_appears_anywhere() {
		let all = format!("{}{}", render_help(), reference_markdown());
		for proposed in [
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
			assert!(!all.contains(proposed), "{proposed}");
		}
	}
}
