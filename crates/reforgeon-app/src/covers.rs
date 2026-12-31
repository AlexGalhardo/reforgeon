//! Per-game cover art management: user custom cover upload (PNG/JPEG/WebP) and automatic
//! `PlayStation` 2 standard box-art lookup by serial (`SLUS-20624`, `SCUS-97399`, etc.) into
//! `<data_dir>/covers/`.
//!
//! No third-party game art is ever bundled in the repository; covers live exclusively in the
//! user's local data directory (either uploaded from disk or fetched on demand when online).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};

/// Public community `PlayStation` 2 serial cover database (standard PCSX2 / OPL 2D box art).
pub const PS2_COVER_BASE_URL: &str =
	"https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers/default";

/// Maximum allowed cover image file size (16 MiB).
pub const MAX_COVER_BYTES: u64 = 16 * 1024 * 1024;

/// Maximum downloaded remote cover size (8 MiB).
const MAX_REMOTE_COVER_BYTES: u64 = 8 * 1024 * 1024;

/// Returns `<data_dir>/covers`.
#[must_use]
pub fn covers_dir(data_dir: &Path) -> PathBuf {
	data_dir.join("covers")
}

/// Validates that `game_id` is a safe console serial (`[A-Za-z0-9_-]{4,24}`) with no path
/// separators or traversal characters.
#[must_use]
pub fn is_valid_game_id(game_id: &str) -> bool {
	let len = game_id.len();
	(4..=24).contains(&len)
		&& game_id
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Normalizes a PS2 game serial (`SLUS-20624`) for file names and cover URLs.
#[must_use]
pub fn normalize_game_id(game_id: &str) -> Option<String> {
	let trimmed = game_id.trim().to_ascii_uppercase();
	is_valid_game_id(&trimmed).then_some(trimmed)
}

/// Builds the standard remote cover URL for a verified PS2 serial.
#[must_use]
pub fn cover_url_for_game_id(game_id: &str) -> Option<String> {
	let id = normalize_game_id(game_id)?;
	Some(format!("{PS2_COVER_BASE_URL}/{id}.jpg"))
}

/// Detects PNG, JPEG, or WebP from actual file magic bytes.
#[must_use]
pub fn detect_image_format(bytes: &[u8]) -> Option<(ImageFormat, &'static str)> {
	if bytes.len() >= 8 && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
		return Some((ImageFormat::Png, "png"));
	}
	if bytes.len() >= 3 && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
		return Some((ImageFormat::Jpeg, "jpg"));
	}
	if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
		return Some((ImageFormat::Webp, "webp"));
	}
	None
}

/// Loads a validated cover image from disk into a GPUI [`Image`].
#[must_use]
pub fn load_gpui_image(path: &Path) -> Option<Arc<Image>> {
	let meta = fs::metadata(path).ok()?;
	if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_COVER_BYTES {
		return None;
	}
	let bytes = fs::read(path).ok()?;
	let (fmt, _) = detect_image_format(&bytes)?;
	Some(Arc::new(Image::from_bytes(fmt, bytes)))
}

/// Resolves the best available local cover for a game: explicit custom cover first, then
/// `<data_dir>/covers/<GAME_ID>-custom.*`, then the cached default `<data_dir>/covers/<GAME_ID>.*`.
#[must_use]
pub fn resolve_cover_path(
	data_dir: &Path,
	game_id: &str,
	custom_cover: Option<&Path>,
) -> Option<PathBuf> {
	if let Some(custom) = custom_cover
		&& custom.is_file()
	{
		return Some(custom.to_path_buf());
	}
	let id = normalize_game_id(game_id)?;
	let dir = covers_dir(data_dir);
	for stem in [format!("{id}-custom"), id] {
		for ext in ["png", "jpg", "jpeg", "webp"] {
			let candidate = dir.join(format!("{stem}.{ext}"));
			if candidate.is_file() {
				return Some(candidate);
			}
		}
	}
	None
}

/// Copies and validates a user-uploaded cover image (PNG, JPEG, or WebP) into
/// `<data_dir>/covers/<GAME_ID>-custom.<ext>`.
///
/// # Errors
/// Returns a user-facing error message if the file cannot be read, exceeds 16 MiB, or is not a
/// valid PNG/JPEG/WebP image.
pub fn import_user_cover(data_dir: &Path, game_id: &str, source: &Path) -> Result<PathBuf, String> {
	let id = normalize_game_id(game_id).ok_or_else(|| "Invalid game serial".to_owned())?;
	let meta = fs::metadata(source)
		.map_err(|e| format!("Could not read cover {}: {e}", source.display()))?;
	if !meta.is_file() {
		return Err("Selected cover path is not a file.".to_owned());
	}
	if meta.len() == 0 || meta.len() > MAX_COVER_BYTES {
		return Err("Cover image must be non-empty and under 16 MB.".to_owned());
	}
	let bytes = fs::read(source).map_err(|e| format!("Failed reading cover file: {e}"))?;
	let (_, ext) = detect_image_format(&bytes).ok_or_else(|| {
		"Unsupported image format. Please choose a PNG, JPG, or WebP image.".to_owned()
	})?;

	let dir = covers_dir(data_dir);
	fs::create_dir_all(&dir)
		.map_err(|e| format!("Could not create covers directory {}: {e}", dir.display()))?;

	for old_ext in ["png", "jpg", "jpeg", "webp"] {
		let old = dir.join(format!("{id}-custom.{old_ext}"));
		if old.is_file() {
			let _ = fs::remove_file(old);
		}
	}

	let dest = dir.join(format!("{id}-custom.{ext}"));
	fs::write(&dest, bytes)
		.map_err(|e| format!("Could not save cover to {}: {e}", dest.display()))?;
	Ok(dest)
}

/// Downloads a remote URL directly to `dest` without spawning a visible console window on Windows.
fn download_cover_file(url: &str, dest: &Path) -> Result<(), String> {
	let program = if cfg!(windows) { "powershell" } else { "curl" };
	let mut cmd = Command::new(program);
	if cfg!(windows) {
		let dest_str = dest.to_string_lossy().replace('\'', "''");
		let script = format!(
			"$ProgressPreference='SilentlyContinue'; \
			 Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{dest_str}' -TimeoutSec 10"
		);
		cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
	} else {
		cmd.args([
			"-fsSL",
			"--max-time",
			"10",
			"-o",
			&dest.to_string_lossy(),
			url,
		]);
	}
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		cmd.creation_flags(CREATE_NO_WINDOW);
	}
	let out = cmd
		.output()
		.map_err(|e| format!("cover download process failed: {e}"))?;
	if !out.status.success() {
		return Err("cover not found online".to_owned());
	}
	Ok(())
}

/// Fetches the standard PS2 box art cover for `game_id` into `<data_dir>/covers/<GAME_ID>.jpg`
/// when not already cached locally.
///
/// # Errors
/// Returns a concise message when the serial is invalid, the network is unreachable, or the
/// downloaded payload is not a valid image.
pub fn ensure_default_cover_blocking(data_dir: &Path, game_id: &str) -> Result<PathBuf, String> {
	let id = normalize_game_id(game_id).ok_or_else(|| "invalid game serial".to_owned())?;
	let dir = covers_dir(data_dir);
	for ext in ["jpg", "png", "webp"] {
		let existing = dir.join(format!("{id}.{ext}"));
		if existing.is_file() {
			return Ok(existing);
		}
	}
	fs::create_dir_all(&dir).map_err(|e| format!("could not create covers folder: {e}"))?;
	let url = cover_url_for_game_id(&id).ok_or_else(|| "invalid game serial".to_owned())?;
	let tmp = dir.join(format!("{id}.tmp"));
	if let Err(err) = download_cover_file(&url, &tmp) {
		let _ = fs::remove_file(&tmp);
		return Err(err);
	}
	let Ok(meta) = fs::metadata(&tmp) else {
		let _ = fs::remove_file(&tmp);
		return Err("downloaded cover missing".to_owned());
	};
	if meta.len() == 0 || meta.len() > MAX_REMOTE_COVER_BYTES {
		let _ = fs::remove_file(&tmp);
		return Err("downloaded cover exceeds size limits".to_owned());
	}
	let Ok(bytes) = fs::read(&tmp) else {
		let _ = fs::remove_file(&tmp);
		return Err("could not read downloaded cover".to_owned());
	};
	let Some((_, ext)) = detect_image_format(&bytes) else {
		let _ = fs::remove_file(&tmp);
		return Err("downloaded payload is not a valid image".to_owned());
	};
	let final_path = dir.join(format!("{id}.{ext}"));
	if let Err(err) = fs::rename(&tmp, &final_path) {
		let _ = fs::remove_file(&tmp);
		return Err(format!("could not store cover: {err}"));
	}
	Ok(final_path)
}

/// Spawns a non-blocking background fetch for a game's standard PS2 cover when online.
pub fn spawn_cover_fetch(data_dir: PathBuf, game_id: String) {
	if normalize_game_id(&game_id).is_none() {
		return;
	}
	std::thread::spawn(move || {
		let _ = ensure_default_cover_blocking(&data_dir, &game_id);
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn game_id_validation_blocks_path_traversal() {
		assert_eq!(
			cover_url_for_game_id("slus-20624").as_deref(),
			Some(
				"https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers/default/SLUS-20624.jpg"
			)
		);
		assert!(cover_url_for_game_id("../etc/passwd").is_none());
		assert!(cover_url_for_game_id("SLUS/20624").is_none());
		assert!(cover_url_for_game_id("").is_none());
	}

	#[test]
	fn detect_image_format_recognizes_png_jpeg_webp_and_rejects_text() {
		let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00];
		assert_eq!(detect_image_format(&png), Some((ImageFormat::Png, "png")));
		let jpg = [0xFF, 0xD8, 0xFF, 0xE0];
		assert_eq!(detect_image_format(&jpg), Some((ImageFormat::Jpeg, "jpg")));
		let webp = *b"RIFF\x00\x00\x00\x00WEBP";
		assert_eq!(
			detect_image_format(&webp),
			Some((ImageFormat::Webp, "webp"))
		);
		assert_eq!(detect_image_format(b"<html>404</html>"), None);
	}

	#[test]
	fn import_user_cover_validates_and_takes_precedence_over_default() {
		let root =
			std::env::temp_dir().join(format!("reforgeon_covers_test_{}", std::process::id()));
		let _ = fs::remove_dir_all(&root);
		assert!(fs::create_dir_all(covers_dir(&root)).is_ok());

		// Write a default JPEG cover first.
		let default_cover = covers_dir(&root).join("SLUS-20624.jpg");
		assert!(fs::write(&default_cover, [0xFF, 0xD8, 0xFF, 0xE0]).is_ok());
		assert_eq!(
			resolve_cover_path(&root, "SLUS-20624", None),
			Some(default_cover)
		);

		// Reject non-image file.
		let bad = root.join("bad.png");
		assert!(fs::write(&bad, b"not an image").is_ok());
		assert!(import_user_cover(&root, "SLUS-20624", &bad).is_err());

		// Import valid PNG custom cover and verify precedence.
		let good = root.join("custom.png");
		assert!(fs::write(&good, [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]).is_ok());
		let imported = import_user_cover(&root, "SLUS-20624", &good);
		assert!(imported.is_ok());
		if let Ok(path) = imported {
			assert!(path.ends_with("SLUS-20624-custom.png"));
			assert_eq!(
				resolve_cover_path(&root, "SLUS-20624", Some(&path)),
				Some(path.clone())
			);
			assert_eq!(resolve_cover_path(&root, "SLUS-20624", None), Some(path));
		}

		let _ = fs::remove_dir_all(&root);
	}
}
