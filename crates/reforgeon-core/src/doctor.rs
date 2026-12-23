//! `doctor`: read-only checks of a data directory and an optional diagnostic bundle.
//!
//! The bundle is a directory `diagnostics/<UTC>/` with one file, `summary.json`, built
//! from an allow-list: check results, versions, platform, a few non-path settings, and the
//! game ids with their state. It never holds an image path, a host path, a log, a save or a
//! build.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::atomic::{STALE_TEMP_AGE, scan_stale_temps, write_atomic};
use crate::core::{Core, probe_writable};
use crate::error::{CoreError, ErrorCode, HasErrorCode};
use crate::ids::JobId;
use crate::layout::create_private_dir;
use crate::records::{LibraryEntry, RECORD_SCHEMA_VERSION};
use crate::scheduler::log_is_unfinished;
use crate::schema::read_version;
use crate::time::utc_now;

/// Settings whose values go into a bundle. Paths and anything else are left out.
const BUNDLE_SETTINGS: &[&str] = &[
	"network.allow_patch_lookup",
	"run.backend",
	"run.scale",
	"run.fullscreen",
	"ui.language",
	"ui.theme",
];

/// Most problems listed in one message.
const MAX_LISTED: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
	Ok,
	Warn,
	Fail,
}

impl CheckStatus {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Ok => "ok",
			Self::Warn => "warn",
			Self::Fail => "fail",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorCheck {
	pub id: String,
	pub status: CheckStatus,
	pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
	pub checks: Vec<DoctorCheck>,
	pub failures: u32,
	pub warnings: u32,
	/// Absolute path of the bundle directory, when one was written.
	pub bundle_path: Option<String>,
}

type Entries = Result<Vec<LibraryEntry>, CoreError>;

fn check(id: &str, status: CheckStatus, message: Option<String>) -> DoctorCheck {
	DoctorCheck {
		id: id.to_owned(),
		status,
		message,
	}
}

fn from_problems(id: &str, fail: bool, problems: &[String]) -> DoctorCheck {
	if problems.is_empty() {
		return check(id, CheckStatus::Ok, None);
	}
	let mut text = problems
		.iter()
		.take(MAX_LISTED)
		.cloned()
		.collect::<Vec<_>>()
		.join("; ");
	if problems.len() > MAX_LISTED {
		let _ = write!(text, "; and {} more", problems.len() - MAX_LISTED);
	}
	let status = if fail {
		CheckStatus::Fail
	} else {
		CheckStatus::Warn
	};
	check(id, status, Some(text))
}

/// Folder names under `games/` that parse as a game id and hold an `identity.json`.
fn game_folders_with_identity(core: &Core) -> Vec<String> {
	let Ok(dirs) = fs::read_dir(core.layout().games_dir()) else {
		return Vec::new();
	};
	let mut ids: Vec<String> = dirs
		.flatten()
		.filter(|d| d.file_type().is_ok_and(|t| t.is_dir()))
		.filter_map(|d| d.file_name().to_str().map(str::to_owned))
		.filter(|name| {
			name.parse::<crate::GameId>()
				.is_ok_and(|id| core.layout().identity_path(&id).exists())
		})
		.collect();
	ids.sort();
	ids
}

fn version_problem(path: &Path, shown: &str, current: u32) -> Option<String> {
	match read_version(path) {
		Ok(v) if v > current => Some(format!(
			"{shown} has schema_version {v}, newer than the supported {current}"
		)),
		Ok(_) => None,
		Err(e) if e.code() == Some(ErrorCode::LIB_STORED_FILE.as_str()) => {
			let mut bak = path.as_os_str().to_owned();
			bak.push(".bak");
			let alt = if Path::new(&bak).exists() {
				"; a .bak copy exists"
			} else {
				""
			};
			Some(format!("{shown} is corrupt{alt}"))
		}
		Err(e) => Some(format!(
			"{shown} cannot be read: {}",
			e.code().unwrap_or("error")
		)),
	}
}

fn check_schema_versions(core: &Core, folders: &[String]) -> DoctorCheck {
	let mut problems = Vec::new();
	let library = core.layout().library_path();
	if library.exists() {
		problems.extend(version_problem(
			&library,
			"library.json",
			RECORD_SCHEMA_VERSION,
		));
	}
	for name in folders {
		if let Ok(id) = name.parse::<crate::GameId>() {
			problems.extend(version_problem(
				&core.layout().identity_path(&id),
				&format!("games/{name}/identity.json"),
				RECORD_SCHEMA_VERSION,
			));
			let analysis = core.layout().analysis_path(&id);
			if analysis.exists() {
				problems.extend(version_problem(
					&analysis,
					&format!("games/{name}/analysis.json"),
					RECORD_SCHEMA_VERSION,
				));
			}
		}
	}
	from_problems("schema-versions", true, &problems)
}

fn check_index(entries: &Entries, folders: &[String]) -> DoctorCheck {
	let Ok(entries) = entries else {
		return check(
			"index-consistent",
			CheckStatus::Warn,
			Some("not checked: the library index cannot be read".to_owned()),
		);
	};
	let indexed: BTreeSet<&str> = entries.iter().map(|e| e.game_id.as_str()).collect();
	let on_disk: BTreeSet<&str> = folders.iter().map(String::as_str).collect();
	let dangling: Vec<String> = indexed
		.difference(&on_disk)
		.map(|id| format!("{id} is in the index but has no identity file"))
		.collect();
	if !dangling.is_empty() {
		return from_problems("index-consistent", true, &dangling);
	}
	let unindexed: Vec<String> = on_disk
		.difference(&indexed)
		.map(|id| format!("{id} has an identity file but is not in the index"))
		.collect();
	from_problems("index-consistent", false, &unindexed)
}

fn check_images(entries: &Entries) -> DoctorCheck {
	let Ok(entries) = entries else {
		return check("images-present", CheckStatus::Ok, None);
	};
	let missing: Vec<String> = entries
		.iter()
		.filter(|e| e.image_path.is_empty() || !Path::new(&e.image_path).exists())
		.map(|e| format!("image of {} is missing or unknown", e.game_id))
		.collect();
	from_problems("images-present", false, &missing)
}

/// The code and the fixed meaning of an error, never its message or detail: those can carry
/// key names, parser text or paths the user supplied.
fn static_text(e: &CoreError) -> String {
	let Some(code) = e.code() else {
		return "check failed".to_owned();
	};
	match crate::table::lookup(code) {
		Some(info) => format!("{code}: {}", info.meaning),
		None => code.to_owned(),
	}
}

fn check_stale_files(core: &Core) -> (DoctorCheck, DoctorCheck) {
	let temps = match scan_stale_temps(core.layout().root(), STALE_TEMP_AGE) {
		Ok(found) if found.is_empty() => check("stale-temp-files", CheckStatus::Ok, None),
		Ok(found) => check(
			"stale-temp-files",
			CheckStatus::Warn,
			Some(format!("{} stale temporary file(s)", found.len())),
		),
		Err(e) => check("stale-temp-files", CheckStatus::Fail, Some(static_text(&e))),
	};
	let mut stale_markers = 0usize;
	if let Ok(dir) = fs::read_dir(core.layout().locks_dir()) {
		for entry in dir.flatten() {
			let name = entry.file_name().to_string_lossy().into_owned();
			let stale = name
				.strip_suffix(".cancel")
				.and_then(|stem| JobId::parse(stem).ok())
				.is_some_and(|id| !log_is_unfinished(core.layout(), &id));
			if stale {
				stale_markers += 1;
			}
		}
	}
	let locks = if stale_markers == 0 {
		check("stale-locks", CheckStatus::Ok, None)
	} else {
		check(
			"stale-locks",
			CheckStatus::Warn,
			Some(format!("{stale_markers} cancel marker(s) of finished jobs")),
		)
	};
	(temps, locks)
}

/// Stable id of the check that reports a directory of the old name next to the data directory.
pub const LEGACY_DIR_CHECK: &str = "legacy-data-dir";

/// Present only when the data directory is the default `reforgeon` one and a `ps2-reforge`
/// directory exists next to it (ADR-0019 rule 2): both exist, the new one is used and the old one
/// was left untouched. The message never repeats a path.
fn check_legacy_dir(core: &Core) -> Option<DoctorCheck> {
	let old = crate::data_dir::legacy_sibling(core.layout().root())?;
	fs::symlink_metadata(old).ok()?;
	Some(check(
		LEGACY_DIR_CHECK,
		CheckStatus::Warn,
		Some(
			"a data directory of the old name still exists next to this one and was left untouched; check that nothing is missing here, then remove it by hand"
				.to_owned(),
		),
	))
}

fn check_settings(core: &Core, folders: &[String]) -> DoctorCheck {
	let mut result = core.settings().list(None).map(drop);
	for name in folders {
		if result.is_err() {
			break;
		}
		if let Ok(id) = name.parse::<crate::GameId>()
			&& core.layout().settings_path(&id).exists()
		{
			result = core.settings().list(Some(&id)).map(drop);
		}
	}
	match result {
		Ok(()) => check("settings-files", CheckStatus::Ok, None),
		Err(e) => check("settings-files", CheckStatus::Fail, Some(static_text(&e))),
	}
}

fn platform_text() -> String {
	format!(
		"os={} arch={} reforgeon={}",
		std::env::consts::OS,
		std::env::consts::ARCH,
		env!("CARGO_PKG_VERSION")
	)
}

impl Core {
	/// Runs every check; changes nothing.
	///
	/// A failing check is a result, not an error: the call itself fails only when a check
	/// cannot be carried out at all.
	///
	/// # Errors
	/// Currently none; the result is reserved for checks that cannot run.
	pub fn doctor(&self) -> Result<DoctorReport, CoreError> {
		Ok(self.run_checks().0)
	}

	/// Runs the checks and writes `diagnostics/<UTC>/summary.json`.
	///
	/// # Errors
	/// `RF-IO-*` when the bundle cannot be written.
	pub fn doctor_bundle(&self) -> Result<DoctorReport, CoreError> {
		let (mut report, entries) = self.run_checks();
		let path = self.write_bundle(&report, entries.as_ref().ok())?;
		report.bundle_path = Some(path);
		Ok(report)
	}

	fn run_checks(&self) -> (DoctorReport, Entries) {
		let folders = game_folders_with_identity(self);
		let entries = self.library().list();
		let writable = match probe_writable(self.layout().root()) {
			Ok(()) => check("data-dir-writable", CheckStatus::Ok, None),
			Err(e) => check(
				"data-dir-writable",
				CheckStatus::Fail,
				Some(static_text(&e)),
			),
		};
		let (temps, locks) = check_stale_files(self);
		let mut checks = vec![
			writable,
			check_schema_versions(self, &folders),
			check_settings(self, &folders),
			check_index(&entries, &folders),
			check_images(&entries),
			temps,
			locks,
			check("platform", CheckStatus::Ok, Some(platform_text())),
		];
		checks.extend(check_legacy_dir(self));
		let count = |s: CheckStatus| {
			u32::try_from(checks.iter().filter(|c| c.status == s).count()).unwrap_or(u32::MAX)
		};
		let report = DoctorReport {
			failures: count(CheckStatus::Fail),
			warnings: count(CheckStatus::Warn),
			checks,
			bundle_path: None,
		};
		(report, entries)
	}

	fn summary(&self, report: &DoctorReport, entries: Option<&Vec<LibraryEntry>>) -> Value {
		let settings: Vec<Value> = self
			.settings()
			.list(None)
			.unwrap_or_default()
			.into_iter()
			.filter(|r| BUNDLE_SETTINGS.contains(&r.key.as_str()))
			.map(|r| json!({ "key": r.key, "value": r.value, "source": r.source.as_str() }))
			.collect();
		let games: Vec<Value> = entries.map_or_default(|list| {
			list.iter()
				.map(|e| {
					json!({
						"game_id": e.game_id,
						"state": e.state.as_str(),
						"compat_level": e.compat_level.to_string(),
					})
				})
				.collect()
		});
		let checks: Vec<Value> = report
			.checks
			.iter()
			.map(|c| json!({ "id": c.id, "status": c.status.as_str(), "message": c.message }))
			.collect();
		json!({
			"schema_version": 1,
			"created_at": utc_now(),
			"reforge_version": env!("CARGO_PKG_VERSION"),
			"platform": { "os": std::env::consts::OS, "arch": std::env::consts::ARCH },
			"offline": self.offline,
			"counts": { "failures": report.failures, "warnings": report.warnings },
			"checks": checks,
			"settings": settings,
			"games": games,
		})
	}

	fn write_bundle(
		&self,
		report: &DoctorReport,
		entries: Option<&Vec<LibraryEntry>>,
	) -> Result<String, CoreError> {
		let parent = self.layout().diagnostics_dir();
		create_private_dir(&parent).map_err(|e| CoreError::from_io(&e, "create diagnostics"))?;
		let stamp: String = utc_now()
			.chars()
			.filter(|c| !matches!(c, '-' | ':'))
			.collect();
		let mut dir = parent.join(&stamp);
		let mut n = 1;
		loop {
			match fs::create_dir(&dir) {
				Ok(()) => break,
				Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => {
					n += 1;
					dir = parent.join(format!("{stamp}-{n}"));
				}
				Err(e) => return Err(CoreError::from_io(&e, "create bundle directory")),
			}
		}
		let text = serde_json::to_string_pretty(&self.summary(report, entries))
			.map_err(|_| CoreError::storage(ErrorCode::IO_GENERIC, "bundle cannot be encoded"))?;
		write_atomic(&dir.join("summary.json"), text.as_bytes())?;
		Ok(dir.to_string_lossy().into_owned())
	}
}
