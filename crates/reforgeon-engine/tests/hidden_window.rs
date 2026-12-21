//! Source guard: a process started by the launcher must not open a terminal on Windows.
//!
//! The launcher becomes a graphical program (EPIC-040 `TASK-843`). A child process that it starts
//! without `CREATE_NO_WINDOW` would then open its own console window. This test reads the
//! non-test code of every crate of the project that the launcher links, as tokens, and finds
//! every use of `Command` that can start a process. Each one must be inside a `cfg` that keeps it
//! off Windows, or its function must pass the flag to `creation_flags`. A new place that is not
//! in `EXPECTED`, or a form the scan does not know, fails, so it has to be classified here.
//!
//! Limits: it reads source code, so it cannot see a process that a dependency starts, code made
//! by a macro, or which `Command` a `creation_flags` call is on. Other ways to start a process
//! need `unsafe`, which the workspace forbids.

use std::fs;
use std::path::{Path, PathBuf};

/// How a place that starts a process is allowed to pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
	/// The function sets `CREATE_NO_WINDOW` for Windows.
	Hidden,
	/// A `cfg` attribute keeps the call off Windows.
	NotWindows,
}

/// Every place that starts a process in non-test code: file under `crates/`, function, class.
const EXPECTED: [(&str, &str, Class); 11] = [
	(
		"reforgeon-app/src/covers.rs",
		"download_cover_file",
		Class::Hidden,
	),
	(
		"reforgeon-app/src/forge.rs",
		"launch_forged_game",
		Class::Hidden,
	),
	(
		"reforgeon-app/src/forge.rs",
		"open_folder_in_explorer",
		Class::Hidden,
	),
	(
		"reforgeon-app/src/forge.rs",
		"sync_github_issues_background",
		Class::Hidden,
	),
	(
		"reforgeon-app/src/updater.rs",
		"fetch_latest_release_json",
		Class::Hidden,
	),
	(
		"reforgeon-core/src/process.rs",
		"terminate",
		Class::NotWindows,
	),
	("reforgeon-engine/src/process.rs", "command", Class::Hidden),
	(
		"reforgeon-engine/src/process.rs",
		"run_utility",
		Class::Hidden,
	),
	(
		"reforgeon-engine/src/process.rs",
		"process_list",
		Class::NotWindows,
	),
	(
		"reforgeon-input/src/devices.rs",
		"discover_connected",
		Class::Hidden,
	),
	(
		"reforgeon-ps2/src/recompiler.rs",
		"recompile_iso_native",
		Class::Hidden,
	),
];

const CRATES: [&str; 7] = [
	"reforgeon-disc",
	"reforgeon-analysis",
	"reforgeon-engine",
	"reforgeon-input",
	"reforgeon-ps2",
	"reforgeon-core",
	"reforgeon-app",
];

#[derive(Debug, PartialEq, Eq)]
struct Site {
	file: String,
	function: String,
	class: Option<Class>,
}

fn crates_dir() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
	let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
	for entry in entries {
		let path = entry.map_err(|e| e.to_string())?.path();
		if path.is_dir() {
			rust_files(&path, out)?;
		} else if path.extension().is_some_and(|e| e == "rs") {
			out.push(path);
		}
	}
	Ok(())
}

/// The end of the block comment that starts at `i`; comments nest.
fn comment_end(c: &[char], mut i: usize) -> usize {
	let mut depth = 0usize;
	while i < c.len() {
		match (c[i], c.get(i + 1)) {
			('/', Some('*')) => {
				depth += 1;
				i += 2;
			}
			('*', Some('/')) => {
				depth -= 1;
				i += 2;
				if depth == 0 {
					return i;
				}
			}
			_ => i += 1,
		}
	}
	i
}

/// The end of the quoted text that starts at `i`; a backslash hides the next character.
fn quoted_end(c: &[char], i: usize) -> usize {
	let mut end = i + 1;
	while end < c.len() && c[end] != c[i] {
		end += if c[end] == '\\' { 2 } else { 1 };
	}
	(end + 1).min(c.len())
}

/// The end of the raw string whose `#` or `"` starts at `i`, when there is one.
fn raw_string_end(c: &[char], i: usize) -> Option<usize> {
	let hashes = c[i..].iter().take_while(|h| **h == '#').count();
	let mut end = i + hashes;
	if c.get(end) != Some(&'"') {
		return None;
	}
	end += 1;
	while end < c.len() {
		if c[end] == '"' && c[end + 1..].iter().take_while(|h| **h == '#').count() >= hashes {
			return Some(end + 1 + hashes);
		}
		end += 1;
	}
	Some(end)
}

/// The words and signs of Rust code. Comments are dropped, and a string or a character is one
/// token that starts with its quote, so text inside them is never read as code.
fn tokens(source: &str) -> Vec<String> {
	let c: Vec<char> = source.chars().collect();
	let mut out = Vec::new();
	let mut i = 0;
	while i < c.len() {
		let start = i;
		if c[i].is_whitespace() {
			i += 1;
			continue;
		}
		if c[i] == '/' && c.get(i + 1) == Some(&'/') {
			while i < c.len() && c[i] != '\n' {
				i += 1;
			}
			continue;
		}
		if c[i] == '/' && c.get(i + 1) == Some(&'*') {
			i = comment_end(&c, i);
			continue;
		}
		if c[i].is_alphanumeric() || c[i] == '_' {
			while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
				i += 1;
			}
			let word: String = c[start..i].iter().collect();
			if matches!(word.as_str(), "r" | "br" | "cr")
				&& let Some(end) = raw_string_end(&c, i)
			{
				out.push("\"raw".to_owned());
				i = end;
				continue;
			}
			out.push(word);
			continue;
		}
		// A quote with one character or an escape is a character; any other one is a lifetime.
		let character =
			c[i] == '\'' && (c.get(i + 1) == Some(&'\\') || c.get(i + 2) == Some(&'\''));
		i = if c[i] == '"' || character {
			quoted_end(&c, i)
		} else if c[i] == ':' && c.get(i + 1) == Some(&':') {
			i + 2
		} else {
			i + 1
		};
		out.push(c[start..i].iter().collect());
	}
	out
}

/// The position after the bracket that closes the one at `open`.
fn close(t: &[String], open: usize) -> usize {
	let mut depth = 0usize;
	for (i, token) in t.iter().enumerate().skip(open) {
		match token.as_str() {
			"(" | "[" | "{" => depth += 1,
			")" | "]" | "}" => {
				depth = depth.saturating_sub(1);
				if depth == 0 {
					return i + 1;
				}
			}
			_ => {}
		}
	}
	t.len()
}

/// The end of the item, statement or block at `start`: its first `;` or its first block.
fn item_end(t: &[String], start: usize) -> usize {
	let mut i = start;
	while i < t.len() {
		match t[i].as_str() {
			"(" | "[" => i = close(t, i),
			"{" => return close(t, i),
			";" => return i + 1,
			")" | "]" | "}" => return i,
			_ => i += 1,
		}
	}
	i
}

/// One `#[cfg(..)]` and the tokens of the item, statement or block it applies to.
struct Gate {
	cfg: String,
	range: std::ops::Range<usize>,
}

/// The `cfg` gates. Only an item, a `let` or a block counts: where an attribute on a field or an
/// expression ends is not obvious, so such a gate excuses nothing.
fn gates(t: &[String]) -> Vec<Gate> {
	const STARTS: [&str; 18] = [
		"{",
		"let",
		"pub",
		"fn",
		"mod",
		"impl",
		"use",
		"struct",
		"enum",
		"const",
		"static",
		"trait",
		"type",
		"extern",
		"unsafe",
		"async",
		"union",
		"macro_rules",
	];
	let mut out = Vec::new();
	for i in 0..t.len().saturating_sub(2) {
		if t[i] != "#" || t[i + 1] != "[" || t[i + 2] != "cfg" {
			continue;
		}
		let end = close(t, i + 1);
		let mut start = end;
		while t.get(start).is_some_and(|x| x == "#") && t.get(start + 1).is_some_and(|x| x == "[") {
			start = close(t, start + 1);
		}
		if t.get(start).is_some_and(|x| STARTS.contains(&x.as_str())) {
			out.push(Gate {
				cfg: t[i + 2..end - 1].concat(),
				range: start..item_end(t, start),
			});
		}
	}
	out
}

/// Every function: its name and the tokens from `fn` to the end of its body.
fn functions(t: &[String]) -> Vec<(String, std::ops::Range<usize>)> {
	(0..t.len().saturating_sub(1))
		.filter(|&i| t[i] == "fn" && t[i + 1] != "(")
		.map(|i| (t[i + 1].clone(), i..item_end(t, i)))
		.collect()
}

/// True when each start in `body` has its own `creation_flags` call that passes the right flag
/// and that no `cfg` other than `windows` removes.
fn sets_the_flag(t: &[String], body: &std::ops::Range<usize>, gates: &[Gate]) -> bool {
	let text = t[body.clone()].join(" ");
	let starts = text.matches("Command :: new").count();
	let calls: Vec<usize> = body.clone().filter(|&i| t[i] == "creation_flags").collect();
	let right = |&i: &usize| {
		let args = t[i + 1..close(t, i + 1)].concat();
		let passed = matches!(
			args.as_str(),
			"(CREATE_NO_WINDOW)" | "(CREATE_NEW_PROCESS_GROUP|CREATE_NO_WINDOW)"
		);
		let kept = gates
			.iter()
			.filter(|g| body.start < g.range.start && g.range.contains(&i))
			.all(|g| g.cfg == "cfg(windows)");
		passed && kept
	};
	text.contains("const CREATE_NO_WINDOW : u32 = 0x0800_0000 ;")
		&& calls.len() == starts
		&& calls.iter().all(right)
}

/// The sites of one file. Only the items that `#[cfg(test)]` is on are test code; what follows
/// them is read. A form the scan does not know (an alias, another constructor) has no class, so
/// it fails.
fn sites_in(file: &str, source: &str) -> Vec<Site> {
	const OFF_WINDOWS: [&str; 3] = ["cfg(unix)", "cfg(target_os=\"linux\")", "cfg(not(windows))"];
	let t = tokens(source);
	let gates = gates(&t);
	let functions = functions(&t);
	let at = |i: usize| t.get(i).map_or("", String::as_str);
	let mut out = Vec::new();
	for i in (0..t.len()).filter(|&i| t[i] == "Command") {
		let inside = |g: &&Gate| g.range.contains(&i);
		if gates
			.iter()
			.filter(inside)
			.any(|g| g.cfg == "cfg(test)" || g.cfg.starts_with("cfg(all(test,"))
		{
			continue;
		}
		let start = at(i + 1) == "::" && at(i + 2) == "new";
		// `type Name = ..Command`: look back to the start of the statement.
		let statement = t[..i]
			.iter()
			.rposition(|x| matches!(x.as_str(), ";" | "{" | "}"))
			.map_or(0, |p| p + 1);
		let type_alias = t[statement..i].iter().any(|x| x == "type");
		let unknown = (at(i + 1) == "::" && !start)
			|| at(i + 1) == "as"
			|| (at(i + 1) == ">" && at(i + 2) == "::")
			|| type_alias;
		if !start && !unknown {
			continue;
		}
		let function = functions
			.iter()
			.filter(|(_, range)| range.contains(&i))
			.min_by_key(|(_, range)| range.len());
		let class = if unknown {
			None
		} else if gates
			.iter()
			.filter(inside)
			.any(|g| OFF_WINDOWS.contains(&g.cfg.as_str()))
		{
			Some(Class::NotWindows)
		} else if function.is_some_and(|(_, body)| sets_the_flag(&t, body, &gates)) {
			Some(Class::Hidden)
		} else {
			None
		};
		out.push(Site {
			file: file.to_owned(),
			function: function.map_or_else(String::new, |(name, _)| name.clone()),
			class,
		});
	}
	out
}

fn all_sites() -> Result<Vec<Site>, String> {
	let mut sites = Vec::new();
	for krate in CRATES {
		let mut files = Vec::new();
		rust_files(&crates_dir().join(krate).join("src"), &mut files)?;
		files.sort();
		for path in files {
			let source = fs::read_to_string(&path).map_err(|e| e.to_string())?;
			let rel = path
				.strip_prefix(crates_dir())
				.map_err(|e| e.to_string())?
				.to_string_lossy()
				.replace('\\', "/");
			sites.extend(sites_in(&rel, &source));
		}
	}
	Ok(sites)
}

#[test]
fn hidden_window_every_process_start_is_classified() -> Result<(), String> {
	let sites = all_sites()?;
	for s in &sites {
		eprintln!(
			"hidden_window: checked {}::{} -> {:?}",
			s.file, s.function, s.class
		);
	}
	let found: Vec<(&str, &str)> = sites
		.iter()
		.map(|s| (s.file.as_str(), s.function.as_str()))
		.collect();
	let expected: Vec<(&str, &str)> = EXPECTED.iter().map(|(f, n, _)| (*f, *n)).collect();
	let mut found_sorted = found.clone();
	found_sorted.sort_unstable();
	let mut expected_sorted = expected.clone();
	expected_sorted.sort_unstable();
	if found_sorted != expected_sorted {
		return Err(format!(
			"the places that start a process changed: found {found_sorted:?}, expected {expected_sorted:?}; classify the new place in EXPECTED"
		));
	}
	Ok(())
}

#[test]
fn hidden_window_no_windows_start_without_the_flag() -> Result<(), String> {
	let sites = all_sites()?;
	let bad: Vec<String> = sites
		.iter()
		.filter(|s| s.class.is_none())
		.map(|s| format!("{}::{}", s.file, s.function))
		.collect();
	if bad.is_empty() {
		Ok(())
	} else {
		Err(format!(
			"these places start a process on Windows without CREATE_NO_WINDOW: {bad:?}"
		))
	}
}

#[test]
fn hidden_window_classes_match_the_table() -> Result<(), String> {
	let sites = all_sites()?;
	for (file, function, class) in EXPECTED {
		let site = sites
			.iter()
			.find(|s| s.file == file && s.function == function)
			.ok_or_else(|| format!("{file}::{function} not found"))?;
		if site.class != Some(class) {
			return Err(format!(
				"{file}::{function} is {:?}, expected {class:?}",
				site.class
			));
		}
	}
	Ok(())
}

#[test]
fn hidden_window_the_scanner_finds_a_start_without_the_flag() {
	let src = "fn start() {\n\tlet c = std::process::Command::new(\"x\");\n}\n";
	let sites = sites_in("x.rs", src);
	assert_eq!(sites.len(), 1);
	assert_eq!(sites[0].function, "start");
	assert_eq!(sites[0].class, None);
	let hidden = "fn start() {\n\tconst CREATE_NO_WINDOW: u32 = 0x0800_0000;\n\tlet c = Command::new(\"x\");\n\t#[cfg(windows)]\n\t{ c.creation_flags(CREATE_NO_WINDOW); }\n}\n";
	assert_eq!(sites_in("x.rs", hidden)[0].class, Some(Class::Hidden));
	let unix = "#[cfg(unix)]\nfn start() {\n\tCommand::new(\"x\");\n}\n";
	assert_eq!(sites_in("x.rs", unix)[0].class, Some(Class::NotWindows));
	let tests = "fn a() {}\n#[cfg(test)]\nmod t { fn b() { Command::new(\"x\"); } }\n";
	assert_eq!(sites_in("x.rs", tests).len(), 0);
}

/// Every way to start a process in plain sight of the compiler must be seen, and none of these
/// may pass as hidden or as "not Windows".
#[test]
fn hidden_window_the_scanner_is_not_fooled_by_the_text() {
	let unsafe_starts = [
		("a function value", "fn f() { p.map(Command::new); }"),
		("a line break", "fn f() { Command\n\t::new(\"x\"); }"),
		(
			"an alias",
			"use std::process::Command as Cmd;\nfn f() { Cmd::new(\"x\"); }",
		),
		(
			"a type alias",
			"type Cmd = std::process::Command;\nfn f() { Cmd::new(\"x\"); }",
		),
		(
			"a qualified type",
			"fn f() { <std::process::Command>::new(\"x\"); }",
		),
		(
			"after a URL in a string",
			"fn f() { g(\"http://x\"); Command::new(\"x\"); }",
		),
		(
			"after one test-only item",
			"#[cfg(test)]\nmod links;\nfn f() { Command::new(\"x\"); }",
		),
		(
			"the flag only in a comment",
			"fn f() {\n\t// CREATE_NO_WINDOW\n\tCommand::new(\"x\");\n}",
		),
		(
			"the flag only in a string",
			"fn f() { Command::new(\"CREATE_NO_WINDOW\"); }",
		),
		(
			"the flag defined and not used",
			"fn f() {\n\tconst CREATE_NO_WINDOW: u32 = 0x0800_0000;\n\tCommand::new(\"x\");\n}",
		),
		(
			"another value under the name",
			"fn f() {\n\tconst CREATE_NO_WINDOW: u32 = 0x10;\n\tlet mut c = Command::new(\"x\");\n\tc.creation_flags(CREATE_NO_WINDOW);\n}",
		),
		(
			"the flag replaced by a second call",
			"fn f() {\n\tconst CREATE_NO_WINDOW: u32 = 0x0800_0000;\n\tlet mut c = Command::new(\"x\");\n\tc.creation_flags(CREATE_NO_WINDOW);\n\tc.creation_flags(0);\n}",
		),
		(
			"the flag only in debug builds",
			"fn f() {\n\tconst CREATE_NO_WINDOW: u32 = 0x0800_0000;\n\tlet mut c = Command::new(\"x\");\n\t#[cfg(debug_assertions)]\n\t{ c.creation_flags(CREATE_NO_WINDOW); }\n}",
		),
		(
			"a Unix block before it",
			"fn f() {\n\t#[cfg(unix)]\n\t{ g(); }\n\tCommand::new(\"x\");\n}",
		),
		(
			"a Unix item before it",
			"#[cfg(unix)]\nconst A: u8 = 1;\nfn f() { Command::new(\"x\"); }",
		),
	];
	let missed: Vec<&str> = unsafe_starts
		.iter()
		.filter(|(_, src)| !sites_in("x.rs", src).iter().any(|s| s.class.is_none()))
		.map(|(name, _)| *name)
		.collect();
	assert!(missed.is_empty(), "the guard does not see: {missed:#?}");
}

#[test]
fn hidden_window_the_scanner_ignores_comments_strings_and_test_code() {
	for src in [
		"fn f() { g(\"Command::new(x)\"); }",
		"fn f() { g(r#\"a \" Command::new(x)\"#); }",
		"/* a /* nested */ Command::new(x) */ fn f<'a>(x: &'a str) -> char { '\"' }",
		"#[cfg(test)]\nmod tests { fn f() { Command::new(\"x\"); } }",
		"use std::process::{Child, Command};\nfn f(c: &mut Command) -> Command { g(c) }",
	] {
		assert_eq!(sites_in("x.rs", src), [], "{src}");
	}
}
