//! Makes command output comparable across runs and machines: timestamps, job and build ids,
//! durations, the platform line of `doctor`, the version and the temporary directory are replaced
//! by fixed placeholders. Hand-written scanners keep the test crate free of a regex dependency.

use std::path::Path;

use crate::harness::Rig;

/// A rule recognises its pattern at the start of the slice and returns the length matched and
/// the replacement.
type Rule = fn(&[u8]) -> Option<(usize, String)>;

fn digits(b: &[u8], n: usize) -> bool {
	b.len() >= n && b[..n].iter().all(u8::is_ascii_digit)
}

fn timestamp(b: &[u8]) -> Option<(usize, String)> {
	let shape = b"dddd-dd-ddTdd:dd:dd";
	if b.len() < shape.len() {
		return None;
	}
	for (i, s) in shape.iter().enumerate() {
		let ok = if *s == b'd' {
			b[i].is_ascii_digit()
		} else {
			b[i] == *s
		};
		if !ok {
			return None;
		}
	}
	let mut end = shape.len();
	if b.get(end) == Some(&b'.') {
		let frac = b[end + 1..]
			.iter()
			.take_while(|c| c.is_ascii_digit())
			.count();
		if frac > 0 {
			end += 1 + frac;
		}
	}
	if b.get(end) == Some(&b'Z') {
		end += 1;
	}
	Some((end, "<TS>".to_owned()))
}

/// A backup identifier, `YYYYMMDDTHHMMSSZ` with an optional `-N`: its time is the time of the
/// run, so it is replaced.
fn backup_id(b: &[u8]) -> Option<(usize, String)> {
	if !digits(b, 8) || b.get(8) != Some(&b'T') || !digits(&b[9..], 6) || b.get(15) != Some(&b'Z') {
		return None;
	}
	let mut end = 16;
	if b.get(end) == Some(&b'-') {
		let n = b[end + 1..]
			.iter()
			.take_while(|c| c.is_ascii_digit())
			.count();
		if n > 0 {
			end += 1 + n;
		}
	}
	Some((end, "<BACKUP>".to_owned()))
}

fn job_id(b: &[u8]) -> Option<(usize, String)> {
	let rest = b.strip_prefix(b"job-")?;
	let id = rest
		.iter()
		.take_while(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
		.count();
	(id == 26).then(|| (4 + id, "<JOB>".to_owned()))
}

fn build_id(b: &[u8]) -> Option<(usize, String)> {
	let rest = b.strip_prefix(b"bld-")?;
	if !digits(rest, 8) || rest.get(8) != Some(&b'T') || !digits(&rest[9..], 6) {
		return None;
	}
	let tail = rest.get(15..)?.strip_prefix(b"Z-")?;
	let hex = tail.iter().take_while(|c| c.is_ascii_hexdigit()).count();
	(hex > 0).then(|| (4 + 17 + hex, "<BUILD>".to_owned()))
}

/// `duration_ms` followed by `":` (JSON) or spaces (human table) and a number.
fn duration(b: &[u8]) -> Option<(usize, String)> {
	const KEY: usize = 11;
	let rest = b.strip_prefix(b"duration_ms")?;
	let sep = if rest.starts_with(b"\":") {
		2
	} else {
		rest.iter().take_while(|c| **c == b' ').count()
	};
	if sep == 0 {
		return None;
	}
	let n = rest[sep..]
		.iter()
		.take_while(|c| c.is_ascii_digit())
		.count();
	(n > 0).then(|| {
		let kept = String::from_utf8_lossy(&b[..KEY + sep]).into_owned();
		(KEY + sep + n, format!("{kept}<MS>"))
	})
}

/// The hash of the player a build copied, which differs on every machine.
fn player_hash(b: &[u8]) -> Option<(usize, String)> {
	const KEY: &str = "player_sha256\":\"";
	let rest = b.strip_prefix(KEY.as_bytes())?;
	let hex = rest.iter().take_while(|c| c.is_ascii_hexdigit()).count();
	(hex == 64).then(|| (KEY.len() + hex, format!("{KEY}<SHA>")))
}

/// The name of the built program, `game` with the platform's suffix, after the word
/// `executable` and either `":"` (JSON) or spaces (human table).
fn executable(b: &[u8]) -> Option<(usize, String)> {
	const KEY: &[u8] = b"executable";
	let rest = b.strip_prefix(KEY)?;
	let sep = if rest.starts_with(b"\":\"") {
		3
	} else {
		rest.iter().take_while(|c| **c == b' ').count()
	};
	if sep == 0 {
		return None;
	}
	let name = rest[sep..].strip_prefix(b"game")?;
	let suffix = if name.starts_with(b".exe") { 4 } else { 0 };
	let kept = String::from_utf8_lossy(&b[..KEY.len() + sep]).into_owned();
	Some((KEY.len() + sep + 4 + suffix, format!("{kept}<EXE>")))
}

/// The process id of the started game.
fn pid(b: &[u8]) -> Option<(usize, String)> {
	const KEY: &str = "\"pid\":";
	let rest = b.strip_prefix(KEY.as_bytes())?;
	let n = rest.iter().take_while(|c| c.is_ascii_digit()).count();
	(n > 0).then(|| (KEY.len() + n, format!("{KEY}<PID>")))
}

/// The platform line of `doctor`.
fn platform(b: &[u8]) -> Option<(usize, String)> {
	let rest = b.strip_prefix(b"os=")?;
	let os = rest
		.iter()
		.take_while(|c| c.is_ascii_alphanumeric())
		.count();
	let after = rest[os..].strip_prefix(b" arch=")?;
	let arch = after
		.iter()
		.take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
		.count();
	(os > 0 && arch > 0).then(|| (3 + os + 6 + arch, "os=<OS> arch=<ARCH>".to_owned()))
}

fn scan(text: &str, rules: &[Rule]) -> String {
	let bytes = text.as_bytes();
	let mut out = String::with_capacity(text.len());
	let mut i = 0;
	while i < bytes.len() {
		if let Some((len, replacement)) = rules.iter().find_map(|r| r(&bytes[i..])) {
			out.push_str(&replacement);
			i += len;
		} else if let Some(c) = text[i..].chars().next() {
			out.push(c);
			i += c.len_utf8();
		} else {
			break;
		}
	}
	out
}

/// A path as it may appear in output: as given, JSON-escaped, with forward slashes, and with
/// the Windows extended-length prefix. Longest first, so a longer form is replaced before a
/// shorter one that it contains.
pub fn path_forms(path: &Path) -> Vec<String> {
	let plain = path.to_string_lossy().into_owned();
	let mut forms = Vec::new();
	for base in [plain.clone(), plain.trim_start_matches(r"\\?\").to_owned()] {
		forms.push(format!(r"\\?\{base}").replace('\\', r"\\"));
		forms.push(format!(r"\\?\{base}"));
		forms.push(base.replace('\\', r"\\"));
		forms.push(base.replace('\\', "/"));
		forms.push(base);
	}
	forms.sort();
	forms.dedup();
	forms.sort_by_key(|f| std::cmp::Reverse(f.len()));
	forms
}

/// `raw` with the temporary directory, the ids, timestamps, durations and what else differs
/// between runs replaced.
pub fn text(rig: &Rig, raw: &str) -> String {
	let mut out = raw.to_owned();
	let image = rig.dir.path().join("game.iso");
	for (path, name) in [(image.as_path(), "<IMAGE>"), (rig.dir.path(), "<TMP>")] {
		for form in path_forms(path) {
			out = out.replace(&form, name);
		}
	}
	let out = out.replace(env!("CARGO_PKG_VERSION"), "<VERSION>");
	scan(
		&out,
		&[
			timestamp,
			job_id,
			build_id,
			backup_id,
			duration,
			platform,
			player_hash,
			executable,
			pid,
		],
	)
}
