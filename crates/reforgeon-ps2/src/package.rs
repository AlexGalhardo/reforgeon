//! Turns a disc into a ready game without compiling anything: the prebuilt player is copied
//! under the game's name, next to a manifest that tells it which disc to run.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use reforgeon_disc::{DiscImage, DiscLimits};
use serde::{Deserialize, Serialize};

use crate::elf::ElfImage;
use crate::r5900::{Instr, decode};
use crate::recompiler::{NativeRecompReport, RecompError, RecompStageEvent};

const MANIFEST_SUFFIX: &str = "reforgeon.json";
const MANIFEST_VERSION: u32 = 1;
/// The file holds a title, a serial and one path, and any program may have written it.
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

/// What the player reads at start, stored as `<executable stem>.reforgeon.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameManifest {
	pub schema_version: u32,
	pub title: String,
	pub game_id: String,
	pub disc_path: PathBuf,
}

impl GameManifest {
	#[must_use]
	pub fn path_for(executable: &Path) -> PathBuf {
		executable.with_extension(MANIFEST_SUFFIX)
	}

	/// The manifest next to `executable`, or `None` when it is absent, larger than 256 KiB,
	/// malformed or of another schema version.
	#[must_use]
	pub fn load(executable: &Path) -> Option<Self> {
		let file = fs::File::open(Self::path_for(executable)).ok()?;
		let mut text = String::new();
		let read = file
			.take(MAX_MANIFEST_BYTES + 1)
			.read_to_string(&mut text)
			.ok()?;
		if read as u64 > MAX_MANIFEST_BYTES {
			return None;
		}
		serde_json::from_str(&text)
			.ok()
			.filter(|manifest: &Self| manifest.schema_version == MANIFEST_VERSION)
	}
}

#[derive(Debug, Clone)]
pub struct PackageConfig {
	pub iso_path: PathBuf,
	pub output_dir: PathBuf,
	pub game_title: String,
	/// The `reforgeon-player` executable shipped with the launcher.
	pub player_exe: PathBuf,
}

/// Executable stem for a title: letters and digits of any script, spaces, dashes and underscores
/// only. A title without any of them gives the serial, so that two games never share a file.
fn file_stem_for(title: &str, serial: &str) -> String {
	let cleaned: String = title
		.chars()
		.map(|c| {
			if c.is_alphanumeric() || c == '-' || c == '_' {
				c
			} else {
				' '
			}
		})
		.collect();
	let stem = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
	if stem.is_empty() {
		return serial.to_owned();
	}
	// Windows also reserves `COM` and `LPT` with a superscript digit, which counts as one here.
	let reserved = ["CON", "PRN", "AUX", "NUL"]
		.iter()
		.any(|name| stem.eq_ignore_ascii_case(name))
		|| (stem.chars().count() == 4
			&& (stem.to_ascii_uppercase().starts_with("COM")
				|| stem.to_ascii_uppercase().starts_with("LPT")));
	if reserved {
		format!("Game {stem}")
	} else {
		stem
	}
}

/// Writes `<title>.exe` and its manifest into the output folder, after checking that the disc
/// boots far enough to have a readable program.
///
/// # Errors
/// Returns [`RecompError`] when the disc or its boot executable cannot be read, the player is
/// missing, or the output folder cannot be written.
pub fn package_game<F>(
	cfg: &PackageConfig,
	mut on_stage: F,
) -> Result<NativeRecompReport, RecompError>
where
	F: FnMut(RecompStageEvent),
{
	let mut stage = |stage_index: usize, message: String| {
		on_stage(RecompStageEvent {
			stage_index,
			message,
		});
	};
	let io = |context: &'static str| move |source| RecompError::Io { context, source };

	stage(0, format!("[1/6] Opening disc {}", cfg.iso_path.display()));
	let disc = DiscImage::open(&cfg.iso_path, &DiscLimits::default())
		.map_err(|e| RecompError::Disc(e.to_string()))?;
	let identity = disc
		.identify()
		.map_err(|e| RecompError::Disc(format!("identify: {e}")))?;
	let boot_file = identity.boot_executable.name.clone();
	let game_id = identity.game_id.as_str().to_owned();

	stage(1, format!("[2/6] Reading boot program {boot_file}"));
	let elf_bytes = disc
		.read_file(&boot_file, 64 * 1024 * 1024)
		.map_err(|e| RecompError::Disc(format!("extracting {boot_file}: {e}")))?;
	let elf = ElfImage::parse(&elf_bytes)?;

	let (mut total_instructions, mut decoded_instructions) = (0usize, 0usize);
	for (_pc, word) in elf.executable_words() {
		total_instructions += 1;
		if !matches!(decode(word), Instr::Unknown { .. }) {
			decoded_instructions += 1;
		}
	}
	stage(
		2,
		format!("[3/6] Checked {decoded_instructions}/{total_instructions} instructions"),
	);

	if !cfg.player_exe.is_file() {
		return Err(RecompError::Io {
			context: "finding reforgeon-player next to the launcher",
			source: std::io::Error::from(std::io::ErrorKind::NotFound),
		});
	}
	fs::create_dir_all(&cfg.output_dir).map_err(io("creating the output folder"))?;
	let stem = file_stem_for(&cfg.game_title, &game_id);
	let executable = cfg
		.output_dir
		.join(format!("{stem}.{}", std::env::consts::EXE_EXTENSION))
		.with_extension(std::env::consts::EXE_EXTENSION);

	stage(3, format!("[4/6] Writing {}", executable.display()));
	fs::copy(&cfg.player_exe, &executable).map_err(io("copying the player"))?;

	stage(4, "[5/6] Writing the game manifest".to_owned());
	let manifest = GameManifest {
		schema_version: MANIFEST_VERSION,
		title: cfg.game_title.clone(),
		game_id: game_id.clone(),
		// The game is started from another folder than the build.
		disc_path: std::path::absolute(&cfg.iso_path).map_err(io("resolving the disc path"))?,
	};
	let text = serde_json::to_string_pretty(&manifest)
		.map_err(|e| RecompError::Disc(format!("manifest: {e}")))?;
	fs::write(GameManifest::path_for(&executable), text).map_err(io("writing the manifest"))?;

	let report = NativeRecompReport {
		game_id,
		boot_file,
		entry_point: elf.entry,
		total_instructions,
		decoded_instructions,
		discovered_functions: 0,
		emitted_rust_units: 0,
		generated_project_dir: cfg.output_dir.clone(),
		executable_path: Some(executable),
	};
	if let Ok(json) = serde_json::to_string_pretty(&report) {
		let _ = fs::write(cfg.output_dir.join("reforgeon-native-build.json"), json);
	}
	stage(5, "[6/6] Game ready".to_owned());
	Ok(report)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_title_becomes_a_safe_file_stem() {
		for (title, stem) in [
			("God of War II: (USA)", "God of War II USA"),
			("..\\..\\evil", "evil"),
			("a\u{202E}b\0c", "a b c"),
			("NUL", "Game NUL"),
			("com\u{00B9}", "Game com\u{00B9}"),
			("***", "SLUS-21672"),
		] {
			assert_eq!(file_stem_for(title, "SLUS-21672"), stem);
		}
	}

	#[test]
	fn the_manifest_sits_next_to_the_executable() {
		let executable = Path::new("out").join("Some Game.exe");
		assert_eq!(
			GameManifest::path_for(&executable),
			Path::new("out").join("Some Game.reforgeon.json")
		);
	}
}
