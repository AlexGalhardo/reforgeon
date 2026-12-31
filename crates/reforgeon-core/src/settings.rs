//! Settings: the key registry of SDD-000 section 9.1, validation, the resolver and the
//! `config.toml` / `settings.toml` files.
//!
//! Precedence, lowest to highest: built-in default, `config.toml`, per-game `settings.toml`,
//! environment, command-line flag. The environment only matters through `REFORGEON_OFFLINE`,
//! which, like `--offline`, forces every `network.*` key to false and wins over everything.
//! `network.allow_patch_lookup` also has the both-switch rule: a game uses the lookup only
//! when the global and the per-game values are both true.
//!
//! The files are not versioned (D-6). An unknown key is `RF-CFG-001` on load as well as on
//! set; a bad value is `RF-CFG-002`; a file that is not TOML is `RF-CFG-003`. A retired key
//! ([`RETIRED_KEYS`]) in a file is ignored on load and dropped by the next change to that file.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reforgeon_disc::GameId;
use serde_json::{Value, json};

use crate::atomic::write_atomic;
use crate::error::{CoreError, ErrorCode, HasErrorCode};
use crate::layout::DataDirLayout;
use crate::locks::{LockManager, LockName};
use crate::schema::presence;

/// Largest settings file read; a bigger one is not a settings file.
pub(crate) const MAX_FILE_BYTES: u64 = 1024 * 1024;
const RUN_SCALE_MAX: i64 = 8;
const PATCH_LOOKUP: &str = "network.allow_patch_lookup";
const WINDOW_MODE: &str = "video.window_mode";
/// Keys of the external engine, which files written by earlier versions may still hold.
const RETIRED_KEYS: &[&str] = &[
	"engine.kind",
	"engine.commit",
	"engine.jobs",
	"network.allow_toolchain_download",
];

/// Where a resolved value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
	Default,
	Global,
	Game,
	Env,
	Flag,
}

impl Source {
	#[must_use]
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Default => "default",
			Self::Global => "global",
			Self::Game => "game",
			Self::Env => "env",
			Self::Flag => "flag",
		}
	}
}

/// The winning value of a key.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedValue {
	pub key: String,
	pub value: Value,
	pub source: Source,
	/// The player has no option for this key yet.
	pub not_applied: bool,
}

/// The operating system, for the `run.backend` check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
	Windows,
	Linux,
	MacOs,
	Other,
}

impl Platform {
	#[must_use]
	pub fn current() -> Self {
		if cfg!(target_os = "windows") {
			Self::Windows
		} else if cfg!(target_os = "linux") {
			Self::Linux
		} else if cfg!(target_os = "macos") {
			Self::MacOs
		} else {
			Self::Other
		}
	}

	fn supports_backend(self, backend: &str) -> bool {
		match backend {
			"auto" => true,
			"dx12" => self == Self::Windows,
			"vulkan" => matches!(self, Self::Windows | Self::Linux),
			"metal" => self == Self::MacOs,
			_ => false,
		}
	}
}

#[derive(Clone, Copy)]
enum Kind {
	PathList,
	/// `""` or one absolute path that passes the path screening for a folder to create.
	Path,
	Language,
	Int {
		min: i64,
		max: i64,
	},
	/// `0` or `min` to `max`; the registry reports `min` and `max` only.
	IntOrZero {
		min: i64,
		max: i64,
	},
	Bool,
	Choice(&'static [&'static str]),
	/// `""` or up to three [`CHORD_BUTTONS`] joined by `+`.
	Chord,
	/// `WxH` inside the window size limits.
	Resolution,
	/// A device name: at most [`DEVICE_NAME_MAX`] characters, no control characters.
	DeviceName,
}

/// Gamepad button names a chord may use (`overlay.gamepad_chord`).
const CHORD_BUTTONS: &[&str] = &[
	"select", "start", "l1", "l2", "l3", "r1", "r2", "r3", "cross", "circle", "square", "triangle",
	"up", "down", "left", "right",
];
const OVERLAY_HOTKEYS: &[&str] = &[
	"F1",
	"F2",
	"F3",
	"F4",
	"F5",
	"F6",
	"F7",
	"F8",
	"F9",
	"F10",
	"F11",
	"F12",
	"Tab",
	"Backquote",
];
const RESOLUTION_WIDTH: (i64, i64) = (640, 7680);
const RESOLUTION_HEIGHT: (i64, i64) = (480, 4320);
const DEVICE_NAME_MAX: usize = 128;
/// Most characters of a stored path (`paths.output_dir`).
const PATH_VALUE_MAX: usize = 1024;
const CHORD_MAX_BUTTONS: usize = 3;

#[derive(Clone, Copy)]
enum Default {
	EmptyList,
	Text(&'static str),
	Int(i64),
	Bool(bool),
}

pub(crate) struct KeyDef {
	name: &'static str,
	kind: Kind,
	default: Default,
	per_game: bool,
	not_applied: bool,
}

/// A key of the in-game menu. The player reads none of them, so each is marked not applied
/// until the runtime half of EPIC-021 exists.
const fn key(name: &'static str, kind: Kind, default: Default, per_game: bool) -> KeyDef {
	KeyDef {
		name,
		kind,
		default,
		per_game,
		not_applied: true,
	}
}

const KEYS: &[KeyDef] = &[
	KeyDef {
		name: "paths.library_dirs",
		kind: Kind::PathList,
		default: Default::EmptyList,
		per_game: false,
		not_applied: false,
	},
	KeyDef {
		name: "paths.output_dir",
		kind: Kind::Path,
		default: Default::Text(""),
		per_game: false,
		not_applied: false,
	},
	KeyDef {
		name: PATCH_LOOKUP,
		kind: Kind::Bool,
		default: Default::Bool(false),
		per_game: true,
		not_applied: false,
	},
	KeyDef {
		name: "run.backend",
		kind: Kind::Choice(&["dx12", "vulkan", "metal", "auto"]),
		default: Default::Text("auto"),
		per_game: true,
		not_applied: true,
	},
	KeyDef {
		name: "run.scale",
		kind: Kind::Int {
			min: 1,
			max: RUN_SCALE_MAX,
		},
		default: Default::Int(1),
		per_game: true,
		not_applied: false,
	},
	KeyDef {
		name: "run.fullscreen",
		kind: Kind::Bool,
		default: Default::Bool(false),
		per_game: true,
		not_applied: false,
	},
	KeyDef {
		name: "ui.language",
		kind: Kind::Language,
		default: Default::Text("en"),
		per_game: false,
		not_applied: false,
	},
	KeyDef {
		name: "ui.theme",
		kind: Kind::Choice(&["system", "light", "dark", "high-contrast"]),
		default: Default::Text("system"),
		per_game: false,
		not_applied: false,
	},
	KeyDef {
		name: "saves.backup_retention",
		kind: Kind::Int { min: 1, max: 100 },
		default: Default::Int(5),
		per_game: true,
		not_applied: false,
	},
	KeyDef {
		name: "saves.auto_backup",
		kind: Kind::Bool,
		default: Default::Bool(true),
		per_game: true,
		not_applied: false,
	},
	// In-game menu (EPIC-021, SDD-000 section 9.1).
	key("overlay.enabled", Kind::Bool, Default::Bool(true), true),
	key(
		"overlay.hotkey",
		Kind::Choice(OVERLAY_HOTKEYS),
		Default::Text("F1"),
		false,
	),
	key(
		"overlay.gamepad_chord",
		Kind::Chord,
		Default::Text("select+start"),
		false,
	),
	key(
		"overlay.pause_on_open",
		Kind::Bool,
		Default::Bool(true),
		true,
	),
	key(
		"overlay.hud",
		Kind::Choice(&["off", "fps", "compact", "full"]),
		Default::Text("off"),
		true,
	),
	key(
		"overlay.hud_position",
		Kind::Choice(&["top-left", "top-right", "bottom-left", "bottom-right"]),
		Default::Text("top-left"),
		false,
	),
	key(
		"overlay.scale",
		Kind::Int { min: 50, max: 300 },
		Default::Int(100),
		false,
	),
	key(
		"overlay.opacity",
		Kind::Int { min: 30, max: 100 },
		Default::Int(80),
		false,
	),
	key(
		"overlay.reduced_motion",
		Kind::Bool,
		Default::Bool(false),
		false,
	),
	key(
		"overlay.high_contrast",
		Kind::Bool,
		Default::Bool(false),
		false,
	),
	key(
		"video.window_mode",
		Kind::Choice(&["windowed", "borderless", "fullscreen"]),
		Default::Text("windowed"),
		true,
	),
	key(
		"video.resolution",
		Kind::Resolution,
		Default::Text("1280x720"),
		true,
	),
	key(
		"video.aspect",
		Kind::Choice(&["auto", "4:3", "16:9", "stretch"]),
		Default::Text("auto"),
		true,
	),
	key("video.vsync", Kind::Bool, Default::Bool(true), true),
	key(
		"video.fps_limit",
		Kind::IntOrZero { min: 20, max: 360 },
		Default::Int(0),
		true,
	),
	key(
		"video.frame_pacing",
		Kind::Choice(&["auto", "late", "early"]),
		Default::Text("auto"),
		true,
	),
	key(
		"video.fps_floor",
		Kind::IntOrZero { min: 15, max: 120 },
		Default::Int(0),
		true,
	),
	key(
		"video.dynamic_resolution",
		Kind::Bool,
		Default::Bool(false),
		true,
	),
	key(
		"video.min_scale",
		Kind::Int { min: 50, max: 100 },
		Default::Int(50),
		true,
	),
	key(
		"video.upscale",
		Kind::Choice(&["none", "bilinear", "fsr1"]),
		Default::Text("none"),
		true,
	),
	key(
		"video.sharpness",
		Kind::Int { min: 0, max: 100 },
		Default::Int(50),
		true,
	),
	key(
		"video.texture_filter",
		Kind::Choice(&["native", "bilinear"]),
		Default::Text("native"),
		true,
	),
	// Numbers as text on purpose: the value is a label, and a number is refused as a type error.
	key(
		"video.anisotropy",
		Kind::Choice(&["1", "2", "4", "8", "16"]),
		Default::Text("1"),
		true,
	),
	key(
		"video.msaa",
		Kind::Choice(&["off", "2", "4", "8"]),
		Default::Text("off"),
		true,
	),
	key("video.fxaa", Kind::Bool, Default::Bool(false), true),
	key(
		"audio.volume",
		Kind::Int { min: 0, max: 100 },
		Default::Int(100),
		true,
	),
	key(
		"audio.mute_when_unfocused",
		Kind::Bool,
		Default::Bool(true),
		false,
	),
	key(
		"audio.latency_ms",
		Kind::Int { min: 0, max: 500 },
		Default::Int(0),
		true,
	),
	key(
		"audio.output_device",
		Kind::DeviceName,
		Default::Text(""),
		false,
	),
];

/// What a caller needs to know about one settings key (SDD-000 section 9.1).
#[derive(Debug, Clone, PartialEq)]
pub struct KeyInfo {
	pub name: &'static str,
	/// `bool`, `int`, `choice`, `text`, `language`, `path` or `path-list`.
	pub value_type: &'static str,
	/// Lowest value; for a key that also accepts `0` (`video.fps_limit`) the lowest non-zero one.
	pub minimum: Option<i64>,
	pub maximum: Option<i64>,
	pub choices: &'static [&'static str],
	pub default: Value,
	pub per_game: bool,
	/// False while the player has no option for the key (`not_applied`).
	pub applied: bool,
}

/// Every key, in the order of `config list`.
#[must_use]
pub fn registry() -> Vec<KeyInfo> {
	KEYS.iter().map(KeyDef::info).collect()
}

pub(crate) fn find(key: &str) -> Result<&'static KeyDef, CoreError> {
	KEYS.iter().find(|d| d.name == key).ok_or_else(|| {
		CoreError::config(ErrorCode::CFG_UNKNOWN_KEY, "unknown configuration key")
			.with_detail(format!("key {key}"))
	})
}

impl KeyDef {
	fn info(&self) -> KeyInfo {
		let (value_type, minimum, maximum, choices): (_, _, _, &'static [&'static str]) =
			match self.kind {
				Kind::PathList => ("path-list", None, None, &[]),
				Kind::Path => ("path", None, None, &[]),
				Kind::Chord | Kind::Resolution | Kind::DeviceName => ("text", None, None, &[]),
				Kind::Language => ("language", None, None, &[]),
				Kind::Int { min, max } | Kind::IntOrZero { min, max } => {
					("int", Some(min), Some(max), &[])
				}
				Kind::Bool => ("bool", None, None, &[]),
				Kind::Choice(options) => ("choice", None, None, options),
			};
		KeyInfo {
			name: self.name,
			value_type,
			minimum,
			maximum,
			choices,
			default: self.default_value(),
			per_game: self.per_game,
			applied: !self.not_applied,
		}
	}

	pub(crate) fn default_value(&self) -> Value {
		match self.default {
			Default::EmptyList => json!([]),
			Default::Text(t) => json!(t),
			Default::Int(i) => json!(i),
			Default::Bool(b) => json!(b),
		}
	}

	fn is_network(&self) -> bool {
		self.name.starts_with("network.")
	}

	fn invalid(&self, why: &str) -> CoreError {
		CoreError::config(
			ErrorCode::CFG_INVALID_VALUE,
			"invalid value for a configuration key",
		)
		.with_detail(format!("{}: {why}", self.name))
	}

	/// Checks `value` against the key's type and range and returns its normal form.
	fn validate(&self, value: &Value, platform: Option<Platform>) -> Result<Value, CoreError> {
		match self.kind {
			Kind::Bool => value
				.as_bool()
				.map(Value::Bool)
				.ok_or_else(|| self.invalid("expected true or false")),
			Kind::Int { min, max } => {
				let n = value
					.as_i64()
					.ok_or_else(|| self.invalid("expected an integer"))?;
				if (min..=max).contains(&n) {
					Ok(json!(n))
				} else {
					Err(self.invalid(&format!("expected {min} to {max}")))
				}
			}
			Kind::Choice(options) => {
				let s = value
					.as_str()
					.filter(|s| options.contains(s))
					.ok_or_else(|| {
						self.invalid(&format!("expected one of {}", options.join(", ")))
					})?;
				if let Some(p) = platform
					&& self.name == "run.backend"
					&& !p.supports_backend(s)
				{
					return Err(self.invalid("backend not available on this platform"));
				}
				Ok(json!(s))
			}
			Kind::Language => match value.as_str() {
				Some(s) if is_language_tag(s) => Ok(json!(s)),
				_ => Err(self.invalid("expected a BCP 47 language tag")),
			},
			Kind::IntOrZero { min, max } => {
				let n = value
					.as_i64()
					.ok_or_else(|| self.invalid("expected an integer"))?;
				if n == 0 || (min..=max).contains(&n) {
					Ok(json!(n))
				} else {
					Err(self.invalid(&format!("expected 0 or {min} to {max}")))
				}
			}
			Kind::Resolution => value
				.as_str()
				.and_then(parse_resolution)
				.map(|(w, h)| json!(format!("{w}x{h}")))
				.ok_or_else(|| self.invalid("expected WxH from 640x480 to 7680x4320")),
			Kind::DeviceName => match value.as_str() {
				Some(s)
					if s.chars().count() <= DEVICE_NAME_MAX && !s.chars().any(char::is_control) =>
				{
					Ok(json!(s))
				}
				_ => Err(self.invalid("expected up to 128 characters without control characters")),
			},
			Kind::Chord => match value.as_str() {
				Some(s) if is_chord(s) => Ok(json!(s)),
				_ => Err(self.invalid("expected up to three gamepad buttons joined by +")),
			},
			Kind::Path => match value.as_str() {
				Some("") => Ok(json!("")),
				Some(s)
					if s.chars().count() <= PATH_VALUE_MAX && !s.chars().any(char::is_control) =>
				{
					if !Path::new(s).is_absolute() {
						return Err(self.invalid("expected an absolute path"));
					}
					crate::user_path::screen_folder(Path::new(s)).map_err(|()| {
						self.invalid("expected a path to a folder on a local drive")
					})?;
					Ok(json!(s))
				}
				_ => Err(self.invalid("expected an absolute path without control characters")),
			},
			Kind::PathList => {
				let items = value
					.as_array()
					.ok_or_else(|| self.invalid("expected a list of paths"))?;
				for item in items {
					match item.as_str() {
						Some(p) if Path::new(p).is_absolute() => {}
						_ => return Err(self.invalid("every entry must be an absolute path")),
					}
				}
				Ok(value.clone())
			}
		}
	}

	/// Parses text typed by a user (`config set`) into a value of the key's type.
	fn parse_text(&self, raw: &str) -> Result<Value, CoreError> {
		match self.kind {
			Kind::Bool => match raw {
				"true" => Ok(json!(true)),
				"false" => Ok(json!(false)),
				_ => Err(self.invalid("expected true or false")),
			},
			Kind::Int { .. } | Kind::IntOrZero { .. } => raw
				.trim()
				.parse::<i64>()
				.map(|n| json!(n))
				.map_err(|_| self.invalid("expected an integer")),
			Kind::PathList => {
				if raw.trim_start().starts_with('[') {
					serde_json::from_str(raw).map_err(|_| self.invalid("expected a JSON list"))
				} else {
					Ok(json!([raw]))
				}
			}
			_ => Ok(json!(raw)),
		}
	}
}

fn is_chord(s: &str) -> bool {
	if s.is_empty() {
		return true;
	}
	let parts: Vec<&str> = s.split('+').collect();
	parts.len() <= CHORD_MAX_BUTTONS
		&& parts.iter().all(|p| CHORD_BUTTONS.contains(p))
		&& parts
			.iter()
			.enumerate()
			.all(|(i, p)| !parts[..i].contains(p))
}

/// The rules that tie two keys together (EPIC-021 D-8), checked when a value is set.
/// `effective` gives the value another key would have once the change is stored.
fn cross_check(
	name: &str,
	value: &Value,
	effective: &dyn Fn(&str) -> Value,
) -> Result<(), &'static str> {
	const FLOOR_ABOVE_LIMIT: &str = "video.fps_floor must not exceed a non-zero video.fps_limit";
	let number = |key: &str| effective(key).as_i64().unwrap_or(0);
	match name {
		"video.fps_floor" => {
			let floor = value.as_i64().unwrap_or(0);
			let limit = number("video.fps_limit");
			if floor > 0 && limit > 0 && floor > limit {
				return Err(FLOOR_ABOVE_LIMIT);
			}
			if floor == 0 && effective("video.dynamic_resolution") == json!(true) {
				return Err("video.dynamic_resolution needs a non-zero video.fps_floor");
			}
		}
		"video.fps_limit" => {
			let limit = value.as_i64().unwrap_or(0);
			let floor = number("video.fps_floor");
			if limit > 0 && floor > limit {
				return Err(FLOOR_ABOVE_LIMIT);
			}
		}
		"video.dynamic_resolution" if *value == json!(true) && number("video.fps_floor") == 0 => {
			return Err("video.dynamic_resolution needs a non-zero video.fps_floor");
		}
		_ => {}
	}
	Ok(())
}

/// `WxH` in plain decimal digits, inside the window size limits.
fn parse_resolution(s: &str) -> Option<(i64, i64)> {
	let (w, h) = s.split_once('x')?;
	let plain = |t: &str| (1..=5).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
	if !plain(w) || !plain(h) || w.starts_with('0') || h.starts_with('0') {
		return None;
	}
	let (w, h): (i64, i64) = (w.parse().ok()?, h.parse().ok()?);
	let fits = |n: i64, (lo, hi): (i64, i64)| (lo..=hi).contains(&n);
	(fits(w, RESOLUTION_WIDTH) && fits(h, RESOLUTION_HEIGHT)).then_some((w, h))
}

/// `language[-subtag]...`: a 2 to 3 letter primary subtag, then 1 to 8 alphanumeric ones.
fn is_language_tag(s: &str) -> bool {
	if s.len() > 35 {
		return false;
	}
	let mut parts = s.split('-');
	let primary_ok = parts
		.next()
		.is_some_and(|p| (2..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphabetic()));
	primary_ok
		&& parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

type Values = BTreeMap<String, Value>;

fn toml_to_json(value: &toml::Value) -> Option<Value> {
	match value {
		toml::Value::String(s) => Some(json!(s)),
		toml::Value::Integer(i) => Some(json!(i)),
		toml::Value::Boolean(b) => Some(json!(b)),
		toml::Value::Array(items) => items
			.iter()
			.map(toml_to_json)
			.collect::<Option<Vec<_>>>()
			.map(Value::Array),
		toml::Value::Float(_) | toml::Value::Datetime(_) | toml::Value::Table(_) => None,
	}
}

fn json_to_toml(value: &Value) -> Option<toml::Value> {
	match value {
		Value::String(s) => Some(toml::Value::String(s.clone())),
		Value::Number(n) => n.as_i64().map(toml::Value::Integer),
		Value::Bool(b) => Some(toml::Value::Boolean(*b)),
		Value::Array(items) => items
			.iter()
			.map(json_to_toml)
			.collect::<Option<Vec<_>>>()
			.map(toml::Value::Array),
		Value::Null | Value::Object(_) => None,
	}
}

fn parse_error(message: &str) -> CoreError {
	CoreError::config(ErrorCode::CFG_PARSE, "settings file cannot be parsed").with_detail(message)
}

fn flatten(
	table: &toml::Table,
	prefix: &str,
	for_game: bool,
	out: &mut Values,
) -> Result<(), CoreError> {
	for (name, value) in table {
		let key = if prefix.is_empty() {
			name.clone()
		} else {
			format!("{prefix}.{name}")
		};
		if let toml::Value::Table(inner) = value {
			flatten(inner, &key, for_game, out)?;
			continue;
		}
		if RETIRED_KEYS.contains(&key.as_str()) {
			continue;
		}
		let def = find(&key)?;
		if for_game && !def.per_game {
			return Err(CoreError::config(
				ErrorCode::CFG_UNKNOWN_KEY,
				"key is not valid in a per-game file",
			)
			.with_detail(format!("key {key}")));
		}
		let json = toml_to_json(value).ok_or_else(|| def.invalid("unsupported value type"))?;
		let valid = def.validate(&json, None);
		// SDD-000: a remembered folder that does not pass the screening any more is dropped. The
		// user did not type it, so it must not make the other settings unreadable.
		if matches!(def.kind, Kind::Path) && json.is_string() && valid.is_err() {
			continue;
		}
		out.insert(key, valid?);
	}
	Ok(())
}

/// Reads one settings file. A file that cannot be parsed is `RF-CFG-003` whose detail names
/// the file by `label` (relative to the data directory) and says when a parsable `.bak`
/// exists; there is no fallback to it.
fn read_values(path: &Path, for_game: bool, label: &str) -> Result<Values, CoreError> {
	let err = match read_raw(path, for_game) {
		Err(e) if e.code() == Some(ErrorCode::CFG_PARSE.as_str()) => e,
		other => return other,
	};
	let mut detail = format!("{label}: {}", err.detail().unwrap_or("cannot be parsed"));
	let backup = path.with_extension("toml.bak");
	if backup.is_file() && read_raw(&backup, for_game).is_ok() {
		detail.push_str("; a backup ");
		detail.push_str(label);
		detail.push_str(".bak exists and can be read, but it is not used");
	}
	Err(parse_error(&detail))
}

fn read_raw(path: &Path, for_game: bool) -> Result<Values, CoreError> {
	// The path itself: a link whose target is not there now is not a missing file, and a change
	// to "empty" settings would replace it (BUG-016).
	if !presence(fs::symlink_metadata(path).map(|_| ()))? {
		return Ok(Values::new());
	}
	let meta = fs::metadata(path).map_err(|e| CoreError::from_io(&e, "read settings file"))?;
	if meta.len() > MAX_FILE_BYTES {
		return Err(parse_error("file is too large"));
	}
	let text = match fs::read_to_string(path) {
		Ok(t) => t,
		Err(e) if e.kind() == ErrorKind::InvalidData => {
			return Err(parse_error("file is not UTF-8 text"));
		}
		Err(e) => return Err(CoreError::from_io(&e, "read settings file")),
	};
	let table: toml::Table = text
		.parse()
		.map_err(|e: toml::de::Error| parse_error(e.message()))?;
	let mut out = Values::new();
	flatten(&table, "", for_game, &mut out)?;
	Ok(out)
}

fn render(values: &Values) -> Result<String, CoreError> {
	let mut root = toml::Table::new();
	for (key, value) in values {
		let toml_value = json_to_toml(value).ok_or_else(|| {
			CoreError::config(ErrorCode::CFG_INVALID_VALUE, "value cannot be stored")
		})?;
		let mut parts: Vec<&str> = key.split('.').collect();
		let Some(leaf) = parts.pop() else { continue };
		let mut table = &mut root;
		for part in parts {
			let entry = table
				.entry(part.to_owned())
				.or_insert_with(|| toml::Value::Table(toml::Table::new()));
			let toml::Value::Table(next) = entry else {
				return Err(
					CoreError::config(ErrorCode::CFG_PARSE, "key clash").with_detail(key.clone())
				);
			};
			table = next;
		}
		table.insert(leaf.to_owned(), toml_value);
	}
	toml::to_string(&root)
		.map_err(|_| CoreError::config(ErrorCode::CFG_INVALID_VALUE, "settings cannot be written"))
}

/// Reads and writes settings and resolves them.
#[derive(Debug, Clone)]
pub struct SettingsStore {
	layout: DataDirLayout,
	locks: LockManager,
	platform: Platform,
	/// What forces offline mode, if anything.
	offline: Option<Source>,
	flags: Values,
}

impl SettingsStore {
	/// A store that reads `REFORGEON_OFFLINE` from the process environment.
	///
	/// # Errors
	/// `RF-CFG-002` when `REFORGEON_OFFLINE` has a value other than `1`, `true`, `0`, `false`
	/// (an empty value counts as unset).
	pub fn new(layout: &DataDirLayout, offline_flag: bool) -> Result<Self, CoreError> {
		let env = crate::env_fallback::lookup_process("REFORGEON_OFFLINE").map(|found| found.value);
		Self::with_env(layout, offline_flag, env.as_deref())
	}

	/// Like [`SettingsStore::new`] with the value of `REFORGEON_OFFLINE` given by the caller.
	///
	/// # Errors
	/// `RF-CFG-002` when `env_offline` is not `1`, `true`, `0` or `false`.
	pub fn with_env(
		layout: &DataDirLayout,
		offline_flag: bool,
		env_offline: Option<&str>,
	) -> Result<Self, CoreError> {
		let from_env = match env_offline {
			None | Some("" | "0" | "false") => false,
			Some("1" | "true") => true,
			Some(_) => {
				return Err(CoreError::config(
					ErrorCode::CFG_INVALID_VALUE,
					"invalid value for REFORGEON_OFFLINE",
				)
				.with_detail("expected 1, true, 0 or false"));
			}
		};
		let offline = if offline_flag {
			Some(Source::Flag)
		} else if from_env {
			Some(Source::Env)
		} else {
			None
		};
		Ok(Self {
			layout: layout.clone(),
			locks: LockManager::new(layout),
			platform: Platform::current(),
			offline,
			flags: Values::new(),
		})
	}

	#[must_use]
	pub fn with_platform(mut self, platform: Platform) -> Self {
		self.platform = platform;
		self
	}

	#[must_use]
	pub fn with_lock_timeout(mut self, timeout: Duration) -> Self {
		self.locks = self.locks.with_timeout(timeout);
		self
	}

	/// Adds a command-line override for this process: source `flag`, never written to disk.
	///
	/// # Errors
	/// `RF-CFG-001` for an unknown key, `RF-CFG-002` for a bad value.
	pub fn with_flag(mut self, key: &str, raw: &str) -> Result<Self, CoreError> {
		let def = find(key)?;
		let value = def.validate(&def.parse_text(raw)?, Some(self.platform))?;
		self.flags.insert(key.to_owned(), value);
		Ok(self)
	}

	/// True when `--offline` or `REFORGEON_OFFLINE` forces network keys off.
	#[must_use]
	pub fn is_offline(&self) -> bool {
		self.offline.is_some()
	}

	fn game_values(&self, game: Option<&GameId>) -> Result<Option<Values>, CoreError> {
		game.map(|g| {
			self.require_game(g)?;
			self.read_file(Some(g))
		})
		.transpose()
	}

	/// The values stored in `config.toml`, or in the game's `settings.toml`.
	fn read_file(&self, game: Option<&GameId>) -> Result<Values, CoreError> {
		match game {
			Some(g) => read_values(
				&self.layout.settings_path(g),
				true,
				&format!("games/{g}/settings.toml"),
			),
			None => read_values(&self.layout.config_path(), false, "config.toml"),
		}
	}

	fn require_game(&self, game: &GameId) -> Result<(), CoreError> {
		if self.layout.game_dir(game).is_dir() {
			Ok(())
		} else {
			Err(CoreError::library(
				ErrorCode::LIB_NOT_FOUND,
				"game not found",
			))
		}
	}

	fn resolve(&self, def: &KeyDef, global: &Values, per_game: Option<&Values>) -> ResolvedValue {
		let (mut value, mut source) = if let Some(v) = self.flags.get(def.name) {
			(v.clone(), Source::Flag)
		} else if let Some(v) = global.get(def.name) {
			(v.clone(), Source::Global)
		} else {
			(def.default_value(), Source::Default)
		};
		if def.per_game
			&& let Some(v) = per_game.and_then(|m| m.get(def.name))
		{
			if def.name == PATCH_LOOKUP {
				// Both switches: a false above stays false; a true is narrowed by the game.
				if value == json!(true) {
					value = v.clone();
					source = Source::Game;
				}
			} else if source != Source::Flag {
				value = v.clone();
				source = Source::Game;
			}
		}
		if def.is_network()
			&& let Some(forced) = self.offline
		{
			value = json!(false);
			source = forced;
		}
		ResolvedValue {
			key: def.name.to_owned(),
			value,
			source,
			not_applied: def.not_applied,
		}
	}

	/// Like [`SettingsStore::resolve`], except that a stored `video.window_mode` decides
	/// `run.fullscreen` and shows its own source (D-10): `fullscreen` is true, the other two
	/// modes false. A command-line flag on `run.fullscreen` still wins.
	fn resolve_with_window_mode(
		&self,
		def: &KeyDef,
		global: &Values,
		per_game: Option<&Values>,
	) -> ResolvedValue {
		let mut resolved = self.resolve(def, global, per_game);
		if def.name == "run.fullscreen"
			&& resolved.source != Source::Flag
			&& let Some(mode_def) = KEYS.iter().find(|d| d.name == WINDOW_MODE)
		{
			let mode = self.resolve(mode_def, global, per_game);
			if mode.source != Source::Default {
				resolved.value = json!(mode.value == json!("fullscreen"));
				resolved.source = mode.source;
			}
		}
		resolved
	}

	/// The winning value of `key`; with `game`, per-game values take part.
	///
	/// # Errors
	/// `RF-CFG-001` for an unknown key; `RF-LIB-001` when `game` is not in the library;
	/// `RF-CFG-003` or `RF-CFG-002` when a file is bad.
	pub fn get(&self, key: &str, game: Option<&GameId>) -> Result<ResolvedValue, CoreError> {
		let def = find(key)?;
		let global = self.read_file(None)?;
		let per_game = self.game_values(game)?;
		Ok(self.resolve_with_window_mode(def, &global, per_game.as_ref()))
	}

	/// Every key in registry order.
	///
	/// # Errors
	/// `RF-LIB-001` when `game` is not in the library; `RF-CFG-003` or `RF-CFG-001`/`-002`
	/// when a file is bad.
	pub fn list(&self, game: Option<&GameId>) -> Result<Vec<ResolvedValue>, CoreError> {
		let global = self.read_file(None)?;
		let per_game = self.game_values(game)?;
		Ok(KEYS
			.iter()
			.map(|def| self.resolve_with_window_mode(def, &global, per_game.as_ref()))
			.collect())
	}

	/// Parses `raw` as the type of `key`, validates it and writes it to `config.toml`, or to
	/// the game's `settings.toml` when `game` is given, atomically under the settings lock.
	///
	/// A list of paths is a JSON list (`["C:\\a","C:\\b"]`) or a single path.
	///
	/// # Errors
	/// `RF-CFG-001` unknown key, `RF-CFG-002` bad value, `RF-CFG-004` for a global-only key
	/// with `game`, `RF-LIB-001` when the game has no directory, `RF-LIB-006` when the lock
	/// times out, `RF-IO-005` when the write fails.
	pub fn set(
		&self,
		key: &str,
		raw: &str,
		game: Option<&GameId>,
	) -> Result<ResolvedValue, CoreError> {
		let def = find(key)?;
		let value = def.validate(&def.parse_text(raw)?, Some(self.platform))?;
		self.store(def, value, game)
	}

	/// Removes the stored value of `key` from `config.toml`, or from the game's
	/// `settings.toml` when `game` is given, atomically under the settings lock, and returns
	/// the value that applies afterwards. Nothing stored is not an error and writes nothing.
	///
	/// # Errors
	/// `RF-CFG-001` unknown key, `RF-CFG-004` for a global-only key with `game`, `RF-LIB-001`
	/// when the game has no directory, `RF-CFG-003` when the file is bad, `RF-LIB-006` when
	/// the lock times out, `RF-IO-005` when the write fails.
	pub fn unset(&self, key: &str, game: Option<&GameId>) -> Result<ResolvedValue, CoreError> {
		let def = find(key)?;
		let path = self.target_path(def, game)?;
		{
			let _guard = self.locks.acquire(&LockName::Settings)?;
			let mut values = self.read_file(game)?;
			if values.remove(def.name).is_some() {
				write_atomic(&path, render(&values)?.as_bytes())?;
			}
		}
		self.get(def.name, game)
	}

	fn target_path(&self, def: &KeyDef, game: Option<&GameId>) -> Result<PathBuf, CoreError> {
		match game {
			Some(g) => {
				if !def.per_game {
					return Err(CoreError::config(
						ErrorCode::CFG_USAGE,
						"this key has no per-game value",
					)
					.with_detail(format!("key {}", def.name)));
				}
				self.require_game(g)?;
				Ok(self.layout.settings_path(g))
			}
			None => Ok(self.layout.config_path()),
		}
	}

	fn store(
		&self,
		def: &KeyDef,
		value: Value,
		game: Option<&GameId>,
	) -> Result<ResolvedValue, CoreError> {
		// Refuses a global-only key with a game before anything is read.
		let path = self.target_path(def, game)?;
		{
			let _guard = self.locks.acquire(&LockName::Settings)?;
			let mut values = self.read_file(game)?;
			let global = if game.is_some() {
				self.read_file(None)?
			} else {
				Values::new()
			};
			let effective = |key: &str| {
				values
					.get(key)
					.or_else(|| global.get(key))
					.cloned()
					.or_else(|| find(key).ok().map(KeyDef::default_value))
					.unwrap_or(Value::Null)
			};
			cross_check(def.name, &value, &effective).map_err(|why| def.invalid(why))?;
			values.insert(def.name.to_owned(), value);
			write_atomic(&path, render(&values)?.as_bytes())?;
		}
		self.get(def.name, game)
	}
}

#[cfg(test)]
mod registry {
	use serde_json::json;

	use super::*;

	fn info(key: &str) -> KeyInfo {
		registry()
			.into_iter()
			.find(|k| k.name == key)
			.expect("key in the registry")
	}

	#[test]
	fn has_every_key_in_list_order() {
		let names: Vec<&str> = registry().iter().map(|k| k.name).collect();
		assert_eq!(
			names,
			[
				"paths.library_dirs",
				"paths.output_dir",
				"network.allow_patch_lookup",
				"run.backend",
				"run.scale",
				"run.fullscreen",
				"ui.language",
				"ui.theme",
				"saves.backup_retention",
				"saves.auto_backup",
				"overlay.enabled",
				"overlay.hotkey",
				"overlay.gamepad_chord",
				"overlay.pause_on_open",
				"overlay.hud",
				"overlay.hud_position",
				"overlay.scale",
				"overlay.opacity",
				"overlay.reduced_motion",
				"overlay.high_contrast",
				"video.window_mode",
				"video.resolution",
				"video.aspect",
				"video.vsync",
				"video.fps_limit",
				"video.frame_pacing",
				"video.fps_floor",
				"video.dynamic_resolution",
				"video.min_scale",
				"video.upscale",
				"video.sharpness",
				"video.texture_filter",
				"video.anisotropy",
				"video.msaa",
				"video.fxaa",
				"audio.volume",
				"audio.mute_when_unfocused",
				"audio.latency_ms",
				"audio.output_device",
			]
		);
		let dir = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(dir.path());
		layout.ensure_dirs().expect("layout");
		let listed: Vec<String> = SettingsStore::with_env(&layout, false, None)
			.expect("store")
			.list(None)
			.expect("list")
			.into_iter()
			.map(|r| r.key)
			.collect();
		assert_eq!(listed, names);
	}

	#[test]
	fn types_ranges_and_choices() {
		let scale = info("run.scale");
		assert_eq!((scale.minimum, scale.maximum), (Some(1), Some(8)));
		let backend = info("run.backend");
		assert_eq!(backend.value_type, "choice");
		assert_eq!(backend.choices, ["dx12", "vulkan", "metal", "auto"]);
		assert_eq!((backend.minimum, backend.maximum), (None, None));
		assert_eq!(info("paths.library_dirs").value_type, "path-list");
		assert_eq!(info("ui.language").value_type, "language");
		assert_eq!(info("run.fullscreen").value_type, "bool");
		assert_eq!(info("run.scale").choices, [] as [&str; 0]);
	}

	#[test]
	fn numbers_for_the_text_choices_are_a_type_error() {
		for (key, n) in [("video.msaa", 4), ("video.anisotropy", 16)] {
			let def = find(key).expect("key");
			assert!(
				def.validate(&json!(n), None).is_err(),
				"{key} accepted a number"
			);
			assert!(def.validate(&json!(n.to_string()), None).is_ok());
		}
	}

	#[test]
	fn defaults_and_scope() {
		assert_eq!(info("paths.library_dirs").default, json!([]));
		assert_eq!(info("ui.language").default, json!("en"));
		let patch = info("network.allow_patch_lookup");
		assert_eq!(patch.default, json!(false));
		assert!(patch.per_game);
		assert!(info("run.scale").per_game);
		assert!(!info("ui.theme").per_game);
	}
}

#[cfg(test)]
mod theme {
	use super::*;
	use crate::HasErrorCode;

	fn rig() -> (tempfile::TempDir, DataDirLayout) {
		let dir = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(dir.path());
		layout.ensure_dirs().expect("layout");
		(dir, layout)
	}

	#[test]
	fn four_values_are_accepted_and_stored() {
		let (_dir, layout) = rig();
		let s = SettingsStore::with_env(&layout, false, None).expect("store");
		for theme in ["system", "light", "dark", "high-contrast"] {
			let r = s.set("ui.theme", theme, None).expect(theme);
			assert_eq!(r.value, json!(theme));
			assert_eq!(s.get("ui.theme", None).expect("get").value, json!(theme));
		}
	}

	#[test]
	fn other_values_are_cfg_002_and_leave_the_file_alone() {
		let (_dir, layout) = rig();
		let s = SettingsStore::with_env(&layout, false, None).expect("store");
		s.set("ui.theme", "dark", None).expect("set");
		let before = fs::read(layout.config_path()).expect("file");
		for bad in ["sepia", "High-Contrast", "high_contrast", ""] {
			let err = s.set("ui.theme", bad, None).expect_err(bad);
			assert_eq!(err.code(), Some("RF-CFG-002"), "{bad}");
		}
		assert_eq!(fs::read(layout.config_path()).expect("file"), before);
	}

	#[test]
	fn the_registry_lists_the_four_choices() {
		let theme = registry()
			.into_iter()
			.find(|k| k.name == "ui.theme")
			.expect("key");
		assert_eq!(theme.choices, ["system", "light", "dark", "high-contrast"]);
	}
}

#[cfg(test)]
mod tests {
	use std::sync::mpsc::channel;
	use std::thread;

	use super::*;
	use crate::HasErrorCode;

	struct Rig {
		_dir: tempfile::TempDir,
		layout: DataDirLayout,
	}

	fn rig() -> Rig {
		let dir = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(dir.path());
		layout.ensure_dirs().expect("layout");
		Rig { _dir: dir, layout }
	}

	fn game() -> GameId {
		GameId::new("SLUS-21672").expect("valid id")
	}

	fn with_game(rig: &Rig) -> GameId {
		let g = game();
		fs::create_dir_all(rig.layout.game_dir(&g)).expect("game dir");
		g
	}

	fn store(rig: &Rig) -> SettingsStore {
		SettingsStore::with_env(&rig.layout, false, None)
			.expect("store")
			.with_platform(Platform::Linux)
	}

	fn abs(name: &str) -> String {
		let root = if cfg!(windows) { "C:\\" } else { "/" };
		format!("{root}{name}")
	}

	fn code(err: &CoreError) -> Option<&'static str> {
		err.code()
	}

	/// For each key: two distinct valid texts and the matching values.
	fn samples() -> Vec<(&'static str, String, String, Value, Value)> {
		let (a, b) = (abs("games-a"), abs("games-b"));
		vec![
			(
				"paths.library_dirs",
				a.clone(),
				b.clone(),
				json!([a]),
				json!([b]),
			),
			(
				"run.backend",
				"vulkan".into(),
				"auto".into(),
				json!("vulkan"),
				json!("auto"),
			),
			("run.scale", "2".into(), "3".into(), json!(2), json!(3)),
			(
				"saves.backup_retention",
				"7".into(),
				"9".into(),
				json!(7),
				json!(9),
			),
			(
				"saves.auto_backup",
				"false".into(),
				"true".into(),
				json!(false),
				json!(true),
			),
			(
				"run.fullscreen",
				"true".into(),
				"false".into(),
				json!(true),
				json!(false),
			),
			(
				"ui.language",
				"pt-BR".into(),
				"de".into(),
				json!("pt-BR"),
				json!("de"),
			),
			(
				"ui.theme",
				"dark".into(),
				"light".into(),
				json!("dark"),
				json!("light"),
			),
		]
	}

	#[test]
	fn defaults_follow_the_registry() {
		let rig = rig();
		let all = store(&rig).list(None).expect("list");
		assert_eq!(all.len(), 39);
		assert!(all.iter().all(|r| r.source == Source::Default));
		let by_key = |k: &str| all.iter().find(|r| r.key == k).expect("key").value.clone();
		assert_eq!(by_key("paths.library_dirs"), json!([]));
		assert_eq!(by_key(PATCH_LOOKUP), json!(false));
		assert_eq!(by_key("run.backend"), json!("auto"));
		assert_eq!(by_key("run.scale"), json!(1));
		assert_eq!(by_key("run.fullscreen"), json!(false));
		assert_eq!(by_key("ui.language"), json!("en"));
		assert_eq!(by_key("ui.theme"), json!("system"));
		assert_eq!(by_key("saves.backup_retention"), json!(5));
		assert_eq!(by_key("saves.auto_backup"), json!(true));
	}

	#[test]
	fn saves_keys_resolve_per_game_over_global_and_refuse_bad_values() {
		let rig = rig();
		let g = with_game(&rig);
		let s = store(&rig);
		let got = |s: &SettingsStore, key: &str| s.get(key, Some(&g)).expect("get");
		assert_eq!(got(&s, "saves.backup_retention").source, Source::Default);
		s.set("saves.backup_retention", "7", None).expect("global");
		assert_eq!(got(&s, "saves.backup_retention").value, json!(7));
		s.set("saves.backup_retention", "3", Some(&g))
			.expect("game");
		let eff = got(&s, "saves.backup_retention");
		assert_eq!(eff.value, json!(3));
		assert_ne!(eff.source, Source::Default);
		s.set("saves.auto_backup", "false", Some(&g)).expect("game");
		assert_eq!(got(&s, "saves.auto_backup").value, json!(false));
		for (key, bad) in [
			("saves.backup_retention", "0"),
			("saves.backup_retention", "101"),
			("saves.backup_retention", "yes"),
			("saves.auto_backup", "maybe"),
		] {
			let err = s.set(key, bad, None).expect_err(bad);
			assert_eq!(code(&err), Some("RF-CFG-002"), "{key}={bad}");
		}
		let err = s.set("saves.nope", "1", None).expect_err("unknown");
		assert_eq!(code(&err), Some("RF-CFG-001"));
		assert!(
			store(&rig)
				.list(None)
				.expect("list")
				.iter()
				.all(|r| !r.not_applied || !r.key.starts_with("saves."))
		);
	}

	#[test]
	fn precedence_matrix_for_every_key() {
		let rig = rig();
		let g = with_game(&rig);
		for (key, text_a, text_b, val_a, val_b) in samples() {
			let def = find(key).expect("key");
			let plain = store(&rig);
			assert_eq!(
				plain.get(key, Some(&g)).expect("get").source,
				Source::Default
			);

			let set = plain.set(key, &text_a, None).expect("set global");
			assert_eq!((set.source, &set.value), (Source::Global, &val_a), "{key}");
			assert_eq!(
				plain.get(key, Some(&g)).expect("get").source,
				Source::Global
			);

			if def.per_game {
				let set = plain.set(key, &text_b, Some(&g)).expect("set game");
				assert_eq!((set.source, &set.value), (Source::Game, &val_b), "{key}");
				// Without a game the global value still shows.
				assert_eq!(plain.get(key, None).expect("get").value, val_a);
			} else {
				let err = plain.set(key, &text_b, Some(&g)).expect_err("global only");
				assert_eq!(code(&err), Some("RF-CFG-004"), "{key}");
			}

			let flagged = store(&rig).with_flag(key, &text_b).expect("flag");
			let got = flagged.get(key, Some(&g)).expect("get");
			assert_eq!((got.source, &got.value), (Source::Flag, &val_b), "{key}");
		}
	}

	#[test]
	fn both_switches_are_needed_for_patch_lookup() {
		let rig = rig();
		let g = with_game(&rig);
		let s = store(&rig);
		let eff = |s: &SettingsStore| s.get(PATCH_LOOKUP, Some(&g)).expect("get");

		// Global on, game unset: on.
		s.set(PATCH_LOOKUP, "true", None).expect("global");
		assert_eq!(eff(&s).value, json!(true));
		// Game off wins.
		s.set(PATCH_LOOKUP, "false", Some(&g)).expect("game off");
		let r = eff(&s);
		assert_eq!((r.value, r.source), (json!(false), Source::Game));
		// Game on, global on: on.
		s.set(PATCH_LOOKUP, "true", Some(&g)).expect("game on");
		assert_eq!(eff(&s).value, json!(true));
		// Global off, game on: off.
		s.set(PATCH_LOOKUP, "false", None).expect("global off");
		let r = eff(&s);
		assert_eq!((r.value, r.source), (json!(false), Source::Global));
		// A flag that turns the global on still meets the game switch.
		let flagged = store(&rig).with_flag(PATCH_LOOKUP, "true").expect("flag");
		assert_eq!(
			flagged.get(PATCH_LOOKUP, Some(&g)).expect("get").value,
			json!(true)
		);
		s.set(PATCH_LOOKUP, "false", Some(&g)).expect("game off");
		assert_eq!(
			flagged.get(PATCH_LOOKUP, Some(&g)).expect("get").value,
			json!(false)
		);
	}

	#[test]
	fn a_flag_on_full_screen_beats_a_stored_window_mode() {
		let rig = rig();
		let s = store(&rig);
		s.set("video.window_mode", "fullscreen", None)
			.expect("mode");
		let mode = s.get("run.fullscreen", None).expect("get");
		assert_eq!((mode.value, mode.source), (json!(true), Source::Global));
		let flagged = store(&rig)
			.with_flag("run.fullscreen", "false")
			.expect("flag");
		let r = flagged.get("run.fullscreen", None).expect("get");
		assert_eq!((r.value, r.source), (json!(false), Source::Flag));
	}

	#[test]
	fn offline_forces_network_keys_false() {
		let rig = rig();
		let g = with_game(&rig);
		let plain = store(&rig);
		plain.set(PATCH_LOOKUP, "true", None).expect("set");
		plain.set(PATCH_LOOKUP, "true", Some(&g)).expect("set");

		for (flag, env, expected) in [
			(false, Some("1"), Source::Env),
			(false, Some("true"), Source::Env),
			(true, None, Source::Flag),
			(true, Some("1"), Source::Flag),
		] {
			let s = SettingsStore::with_env(&rig.layout, flag, env).expect("store");
			assert!(s.is_offline());
			let r = s.get(PATCH_LOOKUP, Some(&g)).expect("get");
			assert_eq!((r.value, r.source), (json!(false), expected));
			// Other keys are not touched.
			assert_eq!(
				s.get("ui.theme", None).expect("get").source,
				Source::Default
			);
		}
		for env in [None, Some(""), Some("0"), Some("false")] {
			let s = SettingsStore::with_env(&rig.layout, false, env).expect("store");
			assert!(!s.is_offline());
			assert_eq!(s.get(PATCH_LOOKUP, None).expect("get").value, json!(true));
		}
		let err = SettingsStore::with_env(&rig.layout, false, Some("maybe")).expect_err("bad env");
		assert_eq!(code(&err), Some("RF-CFG-002"));
	}

	#[test]
	fn unknown_keys_are_rejected_everywhere() {
		let rig = rig();
		let s = store(&rig);
		for result in [
			s.get("ui.colour", None).map(drop),
			s.set("ui.colour", "x", None).map(drop),
			s.with_flag("nope", "1").map(drop),
		] {
			assert_eq!(code(&result.expect_err("unknown")), Some("RF-CFG-001"));
		}
		fs::write(rig.layout.config_path(), "[ui]\ncolour = \"x\"\n").expect("write");
		let err = store(&rig)
			.get("ui.theme", None)
			.expect_err("unknown on load");
		assert_eq!(code(&err), Some("RF-CFG-001"));
		assert_eq!(err.exit_code(), 2);
	}

	#[test]
	fn invalid_values_are_rejected() {
		let rig = rig();
		let s = store(&rig);
		let cases = [
			("run.scale", "0"),
			("run.scale", "9"),
			("run.fullscreen", "yes"),
			("run.backend", "opengl"),
			("ui.theme", "blue"),
			("ui.language", "not a tag"),
			("ui.language", "e"),
			("paths.library_dirs", "relative/dir"),
			("paths.library_dirs", "[1, 2]"),
			("paths.library_dirs", "[unclosed"),
		];
		for (key, raw) in cases {
			let err = s.set(key, raw, None).expect_err(raw);
			assert_eq!(code(&err), Some("RF-CFG-002"), "{key} = {raw}");
		}
		assert!(!rig.layout.config_path().exists(), "nothing was written");
		// Boundaries are accepted.
		for (key, raw) in [("run.scale", "1"), ("run.scale", "8")] {
			s.set(key, raw, None).expect(raw);
		}
	}

	#[test]
	fn run_backend_is_checked_against_the_platform() {
		let rig = rig();
		for (platform, ok, bad) in [
			(Platform::Windows, "dx12", "metal"),
			(Platform::Linux, "vulkan", "dx12"),
			(Platform::MacOs, "metal", "vulkan"),
		] {
			let s = store(&rig).with_platform(platform);
			s.set("run.backend", ok, None).expect(ok);
			let err = s.set("run.backend", bad, None).expect_err(bad);
			assert_eq!(code(&err), Some("RF-CFG-002"));
			s.set("run.backend", "auto", None).expect("auto");
		}
		// A file written on another platform still loads.
		fs::write(rig.layout.config_path(), "[run]\nbackend = \"metal\"\n").expect("write");
		let s = store(&rig);
		assert_eq!(
			s.get("run.backend", None).expect("get").value,
			json!("metal")
		);
	}

	#[test]
	fn unparsable_files_are_cfg_003() {
		let rig = rig();
		for bytes in [&b"this is = = not toml"[..], &[0xff, 0xfe, 0x00][..]] {
			fs::write(rig.layout.config_path(), bytes).expect("write");
			let err = store(&rig).get("ui.theme", None).expect_err("bad file");
			assert_eq!(code(&err), Some("RF-CFG-003"));
		}
		let big = vec![b'#'; usize::try_from(MAX_FILE_BYTES).expect("fits") + 1];
		fs::write(rig.layout.config_path(), big).expect("write");
		assert_eq!(
			code(&store(&rig).get("ui.theme", None).expect_err("big")),
			Some("RF-CFG-003")
		);
	}

	#[test]
	fn wrongly_typed_file_values_are_cfg_002() {
		let rig = rig();
		fs::write(rig.layout.config_path(), "[run]\nscale = \"four\"\n").expect("write");
		let err = store(&rig).get("run.scale", None).expect_err("type");
		assert_eq!(code(&err), Some("RF-CFG-002"));
		fs::write(rig.layout.config_path(), "[run]\nscale = 1.5\n").expect("write");
		assert_eq!(
			code(&store(&rig).get("run.scale", None).expect_err("float")),
			Some("RF-CFG-002")
		);
	}

	#[test]
	fn set_round_trips_through_toml_and_keeps_other_keys() {
		let rig = rig();
		let s = store(&rig);
		s.set("ui.theme", "dark", None).expect("set");
		s.set("run.scale", "3", None).expect("set");
		s.set(
			"paths.library_dirs",
			&format!("[{:?}, {:?}]", abs("a"), abs("b")),
			None,
		)
		.expect("set list");
		let text = fs::read_to_string(rig.layout.config_path()).expect("file");
		assert!(
			text.contains("[ui]") && text.contains("theme = \"dark\""),
			"{text}"
		);
		assert!(!text.contains("schema_version"));
		let fresh = store(&rig);
		assert_eq!(
			fresh.get("ui.theme", None).expect("get").value,
			json!("dark")
		);
		assert_eq!(fresh.get("run.scale", None).expect("get").value, json!(3));
		assert_eq!(
			fresh.get("paths.library_dirs", None).expect("get").value,
			json!([abs("a"), abs("b")])
		);
		assert!(rig.layout.config_path().with_extension("toml.bak").exists());
	}

	#[test]
	fn per_game_files_are_separate_and_need_the_game() {
		let rig = rig();
		let s = store(&rig);
		let err = s
			.set("run.scale", "2", Some(&game()))
			.expect_err("no game dir");
		assert_eq!(code(&err), Some("RF-LIB-001"));
		let g = with_game(&rig);
		s.set("run.scale", "2", Some(&g)).expect("set");
		assert!(rig.layout.settings_path(&g).exists());
		assert!(!rig.layout.config_path().exists());
		// A global-only key in a per-game file is refused on load.
		fs::write(rig.layout.settings_path(&g), "[ui]\ntheme = \"dark\"\n").expect("write");
		assert_eq!(
			code(&s.get("run.scale", Some(&g)).expect_err("bad game file")),
			Some("RF-CFG-001")
		);
	}

	#[test]
	fn retired_engine_keys_are_ignored_on_load_and_dropped_by_the_next_change() {
		let rig = rig();
		let g = with_game(&rig);
		let old = "[engine]\nkind = \"native-recomp\"\ncommit = \"x\"\njobs = \"four\"\n\
		           [network]\nallow_toolchain_download = false\n[ui]\ntheme = \"dark\"\n";
		fs::write(rig.layout.config_path(), old).expect("write");
		fs::write(rig.layout.settings_path(&g), "[engine]\njobs = 2\n").expect("write");
		let s = store(&rig);
		assert_eq!(s.get("ui.theme", None).expect("get").value, json!("dark"));
		assert!(s.list(Some(&g)).is_ok());
		for key in RETIRED_KEYS {
			let err = s.get(key, None).expect_err(key);
			assert_eq!(code(&err), Some("RF-CFG-001"));
		}
		s.set("ui.theme", "light", None).expect("set");
		let text = fs::read_to_string(rig.layout.config_path()).expect("file");
		assert!(
			!text.contains("engine") && !text.contains("toolchain"),
			"{text}"
		);
	}

	#[test]
	fn not_applied_marks_the_menu_keys_and_the_backend() {
		let rig = rig();
		let marked: Vec<String> = store(&rig)
			.list(None)
			.expect("list")
			.into_iter()
			.filter(|r| r.not_applied)
			.map(|r| r.key)
			.collect();
		assert_eq!(marked.len(), 30);
		assert!(marked.iter().all(|k| {
			["overlay.", "video.", "audio."]
				.iter()
				.any(|area| k.starts_with(area))
				|| k == "run.backend"
		}));
	}

	#[test]
	fn set_waits_on_the_settings_lock() {
		let rig = rig();
		let locks = LockManager::new(&rig.layout);
		let (held_tx, held_rx) = channel::<()>();
		let (done_tx, done_rx) = channel::<()>();
		let holder = thread::spawn(move || {
			let _guard = locks.acquire(&LockName::Settings).expect("lock");
			held_tx.send(()).expect("held");
			done_rx.recv_timeout(Duration::from_secs(10)).expect("done");
		});
		held_rx.recv_timeout(Duration::from_secs(10)).expect("held");
		let s = store(&rig).with_lock_timeout(Duration::from_millis(60));
		let err = s.set("ui.theme", "dark", None).expect_err("locked");
		assert_eq!(code(&err), Some("RF-LIB-006"));
		assert!(!rig.layout.config_path().exists());
		done_tx.send(()).expect("release");
		holder.join().expect("holder");
		s.set("ui.theme", "dark", None).expect("set after release");
	}

	/// A link to a place that is not there now (a drive that is not mounted) is not a missing
	/// file: the next change would replace the link with a file that holds only that change.
	#[test]
	fn a_broken_link_in_place_of_the_settings_is_an_error_and_stays() {
		let r = rig();
		let s = store(&r);
		let target = r.layout.root().join("elsewhere");
		fs::create_dir(&target).expect("target");
		let made = crate::test_links::try_dir_link(&target, &r.layout.config_path());
		if !crate::test_links::link_made_or_skip(made) {
			return;
		}
		fs::remove_dir(&target).expect("break the link");
		let read = s.get("ui.theme", None);
		let written = s.set("ui.theme", "dark", None);
		let meta = fs::symlink_metadata(r.layout.config_path()).expect("still there");
		assert!(crate::scan::is_link(&meta), "the link was replaced");
		assert_eq!(read.expect_err("read").code(), Some("RF-IO-001"));
		assert_eq!(written.expect_err("write").code(), Some("RF-IO-001"));
	}
}
