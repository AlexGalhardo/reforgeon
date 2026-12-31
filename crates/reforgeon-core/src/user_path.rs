//! Screening of a path the user typed, before any access to it (EPIC-011 section 6.4, with
//! the reinforced rules of EPIC-010 D-23). One function serves every feature that opens or
//! creates a file named by the user: patches now, saves and mods later.
//!
//! On Windows the steps run in this order:
//!
//! 1. On the raw path, before any resolution, refuse `RootDir` followed by `??` or `?`: the NT
//!    forms (`\??\UNC\server\share`) are not parsed by std as a prefix, and after
//!    `std::path::absolute` they would hide as `C:\??\...`.
//! 2. Resolve with `std::path::absolute` (no file-system access).
//! 3. Shape: exactly `Prefix(Disk | VerbatimDisk)`, `RootDir`, one or more `Normal` and
//!    nothing else (no `..`, no `.`), so `\\?\C:`, `\\?\C:\` and `\\?\C:\a\..\b` are refused.
//!    UNC, verbatim UNC, device-namespace and other verbatim prefixes are refused here.
//! 4. No `?`, `*` or `:` in any component (`:` would name an NTFS alternate data stream).
//! 5. A device name (`CON`, `NUL`, `COM1`, ...) in the last component of a non-verbatim path.
//!    A path created with `Create` on a verbatim path also refuses a trailing dot or space.
//! 6. The caller uses the returned absolute path, and only it, for every later call.
//!
//! On other systems the path is only made absolute: a name with backslashes is an ordinary
//! file name there. Residual, documented by the callers: a drive letter mapped to a network
//! share and a Unix network mount look like local paths and are not detected.

use std::path::{Path, PathBuf};

use crate::error::{CoreError, ErrorCode};

/// What the screened path is for; a path to create gets one extra rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathUse {
	/// A file that is read.
	Read,
	/// A file that is created.
	Create,
}

/// Why a path was refused. Fixed sentences: they never repeat the path.
/// Only `Unresolvable` exists off Windows; the other variants are Windows path forms and are
/// compiled only there, so callers must not match them by name in portable code (the enum is
/// `non_exhaustive`: use a wildcard arm and [`PathRefusal::as_str`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathRefusal {
	#[cfg(windows)]
	/// An NT namespace form (`\??\...`) that std does not parse as a prefix.
	NtNamespace,
	/// The path could not be made absolute.
	Unresolvable,
	#[cfg(windows)]
	/// A network, device or verbatim non-disk prefix, or no drive at all.
	NotLocalDisk,
	#[cfg(windows)]
	/// Not `drive`, root and one or more plain names (for example `\\?\C:` or a `..`).
	BadShape,
	#[cfg(windows)]
	/// `?` or `*` in a component.
	Wildcard,
	#[cfg(windows)]
	/// `:` in a component: an NTFS alternate data stream.
	StreamName,
	#[cfg(windows)]
	/// A Windows device name as the file name.
	DeviceName,
	#[cfg(windows)]
	/// A trailing dot or space in the name of a verbatim path to create.
	TrailingDotOrSpace,
}

impl PathRefusal {
	/// The fixed sentence for this refusal; it never repeats the path.
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			#[cfg(windows)]
			Self::NtNamespace => "an NT namespace path is not accepted",
			Self::Unresolvable => "the path cannot be made absolute",
			#[cfg(windows)]
			Self::NotLocalDisk => {
				"only a path on a local drive letter is accepted, not a network or device path"
			}
			#[cfg(windows)]
			Self::BadShape => "the path must name a file under a drive, without . or ..",
			#[cfg(windows)]
			Self::Wildcard => "a path must not contain ? or *",
			#[cfg(windows)]
			Self::StreamName => "a path must not contain a colon after the drive",
			#[cfg(windows)]
			Self::DeviceName => "a file name must not be a Windows device name",
			#[cfg(windows)]
			Self::TrailingDotOrSpace => "a file name must not end in a dot or a space",
		}
	}
}

/// [`check`] with the refusal turned into a core error carrying `code`.
///
/// # Errors
/// A `RF-*` error with `code` and the refusal sentence as its detail.
pub(crate) fn screen(raw: &Path, usage: PathUse, code: ErrorCode) -> Result<PathBuf, CoreError> {
	check(raw, usage)
		.map_err(|why| CoreError::library(code, "the path is refused").with_detail(why.as_str()))
}

/// Screens `raw` and returns the absolute path to use from now on.
///
/// # Errors
/// The [`PathRefusal`] that applies.
pub(crate) fn check(raw: &Path, usage: PathUse) -> Result<PathBuf, PathRefusal> {
	#[cfg(windows)]
	{
		check_windows(raw, usage)
	}
	#[cfg(not(windows))]
	{
		let _ = usage;
		std::path::absolute(raw).map_err(|_| PathRefusal::Unresolvable)
	}
}

/// Public entry point for the features that open or create a file named by the user (the
/// patches, saves and mods of the core, and the MCP server and extensions outside it). It is
/// [`check`] with no change of behaviour: same rules, same order, and the caller uses the
/// returned absolute path, and only it, for every later call.
///
/// # Errors
/// The [`PathRefusal`] that applies; its [`as_str`](PathRefusal::as_str) never repeats the path.
///
/// # Examples
/// ```
/// use reforgeon_core::{PathUse, screen_user_path};
/// let path = screen_user_path(std::path::Path::new("notes.txt"), PathUse::Read)
///     .expect("a relative file name is made absolute");
/// assert!(path.is_absolute());
/// ```
pub fn screen_user_path(raw: &Path, usage: PathUse) -> Result<PathBuf, PathRefusal> {
	check(raw, usage)
}

/// True when `name` is a Windows device name (`CON`, `NUL`, `COM1`, ...), whatever the
/// extension or trailing dots and spaces. It is the single device-name table of the core,
/// shared instead of copied.
///
/// # Examples
/// ```
/// assert!(reforgeon_core::is_reserved_device_name("nul.txt"));
/// assert!(!reforgeon_core::is_reserved_device_name("console.txt"));
/// ```
#[must_use]
pub fn is_reserved_device_name(name: &str) -> bool {
	is_device_name(name)
}

#[cfg(windows)]
fn check_windows(raw: &Path, usage: PathUse) -> Result<PathBuf, PathRefusal> {
	use std::path::{Component, Prefix};

	if is_nt_namespace(raw) {
		return Err(PathRefusal::NtNamespace);
	}
	let absolute = std::path::absolute(raw).map_err(|_| PathRefusal::Unresolvable)?;
	let mut components = absolute.components();
	let verbatim = match components.next() {
		Some(Component::Prefix(p)) => match p.kind() {
			Prefix::Disk(_) => false,
			Prefix::VerbatimDisk(_) => true,
			_ => return Err(PathRefusal::NotLocalDisk),
		},
		_ => return Err(PathRefusal::NotLocalDisk),
	};
	if !matches!(components.next(), Some(Component::RootDir)) {
		return Err(PathRefusal::BadShape);
	}
	let mut last: Option<String> = None;
	for component in components {
		let Component::Normal(part) = component else {
			return Err(PathRefusal::BadShape);
		};
		let text = part.to_string_lossy();
		// A verbatim path keeps `.` and `..` as ordinary-looking names.
		if text == "." || text == ".." {
			return Err(PathRefusal::BadShape);
		}
		if text.contains(['?', '*']) {
			return Err(PathRefusal::Wildcard);
		}
		if text.contains(':') {
			return Err(PathRefusal::StreamName);
		}
		last = Some(text.into_owned());
	}
	let Some(name) = last else {
		return Err(PathRefusal::BadShape);
	};
	if !verbatim && is_device_name(&name) {
		return Err(PathRefusal::DeviceName);
	}
	if usage == PathUse::Create && verbatim && name.ends_with(['.', ' ']) {
		return Err(PathRefusal::TrailingDotOrSpace);
	}
	Ok(absolute)
}

/// True when the raw path starts with `RootDir` and then `??` or `?`. A textual pass with `/`
/// read as `\` backs the component check, so the answer does not depend on how std splits a
/// mixed-separator path.
#[cfg(windows)]
fn is_nt_namespace(path: &Path) -> bool {
	use std::path::Component;

	let mut components = path.components();
	if matches!(components.next(), Some(Component::RootDir))
		&& matches!(
			components.next(),
			Some(Component::Normal(n)) if n == "??" || n == "?"
		) {
		return true;
	}
	let text = path.to_string_lossy().replace('/', "\u{5c}");
	let mut chars = text.chars();
	if chars.next() != Some('\u{5c}') {
		return false;
	}
	let rest = chars.as_str();
	if rest.starts_with('\u{5c}') {
		return false;
	}
	let first = rest.split('\u{5c}').next().unwrap_or_default();
	first == "??" || first == "?"
}

/// The path screening for a folder the user names (`paths.output_dir`). What must pass it is a
/// new folder inside, so the root of a drive, which names no file, is accepted. Two rules are
/// added on Windows: a verbatim drive path (`\\?\C:\x`) is refused even though it names a local
/// drive, because only a plain drive path is taken as typed, and no folder of the path may have
/// a device name. The result is the absolute path.
pub(crate) fn screen_folder(raw: &Path) -> Result<PathBuf, ()> {
	if raw.as_os_str().is_empty() {
		return Err(());
	}
	let screened = screen_user_path(raw, PathUse::Create).or_else(|_| {
		let inside = screen_user_path(&raw.join("x"), PathUse::Create).map_err(|_| ())?;
		match inside.parent() {
			Some(root) if root.parent().is_none() => Ok(root.to_path_buf()),
			_ => Err(()),
		}
	})?;
	#[cfg(windows)]
	{
		use std::path::{Component, Prefix};
		for component in screened.components() {
			let refused = match component {
				Component::Prefix(prefix) => matches!(prefix.kind(), Prefix::VerbatimDisk(_)),
				Component::Normal(name) => is_device_name(&name.to_string_lossy()),
				_ => false,
			};
			if refused {
				return Err(());
			}
		}
	}
	Ok(screened)
}

/// True for the Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`,
/// `CLOCK$`, `COM0`-`COM9`, `LPT0`-`LPT9`, including the superscript digits Windows also
/// treats as devices), whatever the extension and whatever trailing dots or spaces follow the
/// stem. This is the one device-name table of reforgeon-core: the patch name rule uses it, and
/// saves and mods shall use it too instead of a copy of their own. It mirrors
/// `is_reserved_device_name` in reforgeon-disc (the crates share no code); both are checked
/// against one fixed table.
pub(crate) fn is_device_name(component: &str) -> bool {
	let stem = component
		.split('.')
		.next()
		.unwrap_or_default()
		.trim_end_matches([' ', '.'])
		.to_ascii_uppercase();
	matches!(
		stem.as_str(),
		"CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
	) || stem
		.strip_prefix("COM")
		.or_else(|| stem.strip_prefix("LPT"))
		.is_some_and(|n| {
			let mut it = n.chars();
			matches!(
				(it.next(), it.next()),
				(Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
			)
		})
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Keep byte-identical with the same table in reforgeon-disc `iso9660.rs`.
	const DEVICE_NAME_TABLE: &[(&str, bool)] = &[
		("CON", true),
		("con", true),
		("Prn.txt", true),
		("AUX.tar.gz", true),
		("NUL", true),
		("nul.", true),
		("CON .TXT", true),
		("CON  ", true),
		("CON. .", true),
		("CONIN$", true),
		("conout$.x", true),
		("CLOCK$", true),
		("COM0", true),
		("COM1", true),
		("COM9.BIN", true),
		("LPT0", true),
		("lpt9.txt", true),
		("COM\u{b9}", true),
		("LPT\u{b2}.TXT", true),
		("COM\u{b3}", true),
		("CONSOLE", false),
		("COM10", false),
		("COM\u{b9}\u{b2}", false),
		("COM", false),
		("LPT", false),
		("COMA", false),
		("NULL.TXT", false),
		("A.CON", false),
		("PRNT", false),
		("AUXILIARY", false),
		("CONIN", false),
		("CLOCK", false),
		(".CON", false),
		("", false),
	];

	#[test]
	fn device_name_rules_match_the_shared_table() {
		for (name, reserved) in DEVICE_NAME_TABLE {
			assert_eq!(is_device_name(name), *reserved, "{name:?}");
		}
	}

	/// reforgeon-core keeps one device-name table, this one: no other source file of the crate
	/// may spell a device-name list of its own.
	#[test]
	fn no_other_core_module_holds_a_device_name_list() {
		fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
			for entry in std::fs::read_dir(dir).expect("read src") {
				let path = entry.expect("entry").path();
				if path.is_dir() {
					walk(&path, found);
				} else if path.extension().is_some_and(|e| e == "rs") {
					found.push(path);
				}
			}
		}
		let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
		let mut files = Vec::new();
		walk(&src, &mut files);
		let needle = ["\"PRN\"", "\"CONOUT$\""];
		for file in files {
			if file.file_name().is_some_and(|n| n == "user_path.rs") {
				continue;
			}
			let text = std::fs::read_to_string(&file).expect("read");
			for n in needle {
				assert!(
					!text.contains(n),
					"{} holds a device-name list",
					file.display()
				);
			}
		}
	}

	/// Test paths write a backslash as `~` so no escape sequence has to survive an editor.
	#[cfg(windows)]
	fn bs(text: &str) -> PathBuf {
		PathBuf::from(text.replace('~', "\u{5c}"))
	}

	#[cfg(windows)]
	fn refused(text: &str, usage: PathUse) -> Option<PathRefusal> {
		check(&bs(text), usage).err()
	}

	#[cfg(windows)]
	#[test]
	fn the_windows_corpus_is_refused_for_reading_and_creating() {
		let corpus = [
			"~??~C:~x",
			"~~??~C:~x",
			"~??~UNC~h~s~x",
			"~~?~UNC~h~s~x",
			"//?/UNC/h/s/x",
			"~/?~UNC~h~s",
			"~~?~GLOBALROOT~Device~Mup~h~s~x",
			"~~.~C:~x",
			"~~.~pipe~x",
			"~~h~s~x",
			"NUL",
			"C:~dir~a?b.pnach",
			"C:~di*r~a.pnach",
			"C:~dir~existing.txt:s",
			"~??",
			"~?",
			"~~?~C:",
			"~~?~C:~",
			"~~?~C:~a~..~b",
			"~~?~C:~.~x",
			"C:~dir~CON",
			"C:~dir~nul.txt",
			"C:~di:r~x",
		];
		for text in corpus {
			for usage in [PathUse::Read, PathUse::Create] {
				assert!(refused(text, usage).is_some(), "{text} must be refused");
			}
		}
	}

	#[cfg(windows)]
	#[test]
	fn each_extra_rule_gives_its_own_refusal() {
		assert_eq!(
			refused("~~?~C:", PathUse::Read),
			Some(PathRefusal::BadShape)
		);
		assert_eq!(
			refused("~~?~C:~", PathUse::Read),
			Some(PathRefusal::BadShape)
		);
		assert_eq!(
			refused("~~?~C:~a~..~b", PathUse::Read),
			Some(PathRefusal::BadShape)
		);
		assert_eq!(
			refused("~~?~C:~.~x", PathUse::Read),
			Some(PathRefusal::BadShape)
		);
		assert_eq!(
			refused("C:~dir~CON", PathUse::Read),
			Some(PathRefusal::DeviceName)
		);
		assert_eq!(
			refused("C:~dir~nul.txt", PathUse::Read),
			Some(PathRefusal::DeviceName)
		);
		assert_eq!(
			refused("C:~di:r~x", PathUse::Read),
			Some(PathRefusal::StreamName)
		);
		assert_eq!(
			refused("~??~C:~x", PathUse::Read),
			Some(PathRefusal::NtNamespace)
		);
		assert_eq!(
			refused("~~h~s~x", PathUse::Read),
			Some(PathRefusal::NotLocalDisk)
		);
	}

	#[cfg(windows)]
	#[test]
	fn the_raw_nt_check_runs_before_resolution() {
		// After `absolute` the NT form hides as an ordinary path, the proof that the raw check
		// cannot be moved after the resolution.
		let hidden = std::path::absolute(bs("~??~C:~a")).expect("absolute");
		assert!(
			hidden.to_string_lossy().contains("??"),
			"absolute keeps the NT form as ordinary components"
		);
		assert_eq!(
			refused("~??~C:~a", PathUse::Read),
			Some(PathRefusal::NtNamespace)
		);
	}

	#[cfg(windows)]
	#[test]
	fn local_drive_paths_pass_the_screen() {
		for text in [
			"C:~games~x.iso",
			"~~?~C:~games~x.iso",
			"//?/C:/x",
			"Z:~a~b.pnach",
			"C:~dir~console.txt",
		] {
			let ok = check(&bs(text), PathUse::Read);
			assert!(ok.is_ok(), "{text} must pass: {ok:?}");
			assert!(ok.expect("ok").is_absolute());
		}
		assert!(check(Path::new("relative.pnach"), PathUse::Read).is_ok());
	}

	#[cfg(windows)]
	#[test]
	fn a_verbatim_path_to_create_refuses_a_trailing_dot_or_space() {
		for text in ["~~?~C:~x~name.pnach.", "~~?~C:~x~name.pnach "] {
			assert_eq!(
				refused(text, PathUse::Create),
				Some(PathRefusal::TrailingDotOrSpace),
				"{text}"
			);
		}
		assert!(check(&bs("~~?~C:~x~name.pnach"), PathUse::Create).is_ok());
		assert!(check(&bs("~~?~C:~x~name.pnach."), PathUse::Read).is_ok());
	}

	#[cfg(windows)]
	#[test]
	fn a_verbatim_path_may_hold_a_device_looking_name() {
		// Verbatim paths bypass the device lookup, so only the non-verbatim form is refused.
		assert!(check(&bs("~~?~C:~dir~CON"), PathUse::Read).is_ok());
	}

	#[test]
	fn the_public_names_call_the_same_code() {
		for name in ["CON", "nul.txt", "console", "COM10", ""] {
			assert_eq!(
				is_reserved_device_name(name),
				is_device_name(name),
				"{name:?}"
			);
		}
		for raw in ["x", "dir/file.txt", "NUL"] {
			for usage in [PathUse::Read, PathUse::Create] {
				assert_eq!(
					crate::screen_user_path(Path::new(raw), usage),
					check(Path::new(raw), usage),
					"{raw}"
				);
			}
		}
		assert_ne!(PathRefusal::Unresolvable.as_str(), "");
		assert!(crate::is_reserved_device_name("AUX"));
	}

	#[test]
	fn the_core_error_carries_the_caller_code_and_no_path() {
		let e = screen(Path::new("x"), PathUse::Read, ErrorCode::PATCH_REJECTED);
		assert!(e.is_ok());
		#[cfg(windows)]
		{
			use crate::HasErrorCode;
			let e = screen(
				&bs("~~h~s~secret"),
				PathUse::Create,
				ErrorCode::PATCH_EXPORT_EXISTS,
			)
			.expect_err("refused");
			assert_eq!(e.code(), Some("RF-PATCH-005"));
			assert!(!e.to_string().contains("secret"));
		}
	}
}
