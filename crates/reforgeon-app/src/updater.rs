//! Hourly GitHub Releases auto-update checker (`https://github.com/AlexGalhardo/reforgeon`).
//!
//! Polls the GitHub Releases `latest` endpoint once at startup and every 1 hour (`3600 s`) while
//! the launcher is running (skipped completely in `--offline` mode or when disabled in Settings).
//! Never runs an unverified installer automatically: it surfaces a prominent Update button with
//! the direct Windows Inno Setup `.exe` download URL (or release page fallback).

use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

/// Automatic update polling interval: every 1 hour.
pub const AUTO_UPDATE_INTERVAL: Duration = Duration::from_secs(3600);

/// GitHub Releases API endpoint for the latest open-source REFORGEON release.
pub const GITHUB_LATEST_API_URL: &str =
	"https://api.github.com/repos/AlexGalhardo/reforgeon/releases/latest";

/// Fallback web page when no specific Windows installer asset is listed.
pub const GITHUB_RELEASES_URL: &str = "https://github.com/AlexGalhardo/reforgeon/releases/latest";

/// Available newer release discovered on GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
	pub version: String,
	pub tag: String,
	pub download_url: String,
	pub release_url: String,
}

/// Live state of the launcher auto-updater displayed in the Topbar and Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
	Disabled,
	Offline,
	Checking,
	UpToDate {
		checked_at_unix: u64,
	},
	UpdateAvailable {
		info: UpdateInfo,
		checked_at_unix: u64,
	},
	Error {
		message: String,
		checked_at_unix: u64,
	},
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
	tag_name: String,
	html_url: String,
	#[serde(default)]
	assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
	name: String,
	browser_download_url: String,
}

/// Parses a `vX.Y.Z` or `X.Y.Z` version string into `(major, minor, patch)`.
#[must_use]
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
	let trimmed = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
	let core = trimmed.split(['-', '+']).next()?;
	let mut parts = core.split('.');
	let major = parts.next()?.parse::<u64>().ok()?;
	let minor = parts.next()?.parse::<u64>().ok()?;
	let patch = parts.next()?.parse::<u64>().ok()?;
	if parts.next().is_some() {
		return None;
	}
	Some((major, minor, patch))
}

/// Returns `true` when `candidate_tag` is strictly newer than `current_version`.
#[must_use]
pub fn is_newer_version(current_version: &str, candidate_tag: &str) -> bool {
	match (parse_semver(current_version), parse_semver(candidate_tag)) {
		(Some(cur), Some(cand)) => cand > cur,
		_ => false,
	}
}

/// Parses a GitHub `/releases/latest` JSON payload into an [`UpdateInfo`] if it is newer than
/// `current_version`.
///
/// # Errors
/// Returns a concise error description when the JSON is malformed or missing `tag_name`.
pub fn parse_latest_release(
	json_body: &str,
	current_version: &str,
) -> Result<Option<UpdateInfo>, String> {
	let rel: GitHubRelease =
		serde_json::from_str(json_body).map_err(|e| format!("invalid release JSON: {e}"))?;
	if !is_newer_version(current_version, &rel.tag_name) {
		return Ok(None);
	}
	let version = rel
		.tag_name
		.trim()
		.strip_prefix('v')
		.unwrap_or(rel.tag_name.trim())
		.to_owned();
	let installer_url = rel
		.assets
		.iter()
		.find(|a| {
			a.name.ends_with("-windows-x64-setup.exe")
				&& a.browser_download_url
					.starts_with("https://github.com/AlexGalhardo/reforgeon/")
		})
		.map(|a| a.browser_download_url.clone());
	let release_url = if rel
		.html_url
		.starts_with("https://github.com/AlexGalhardo/reforgeon/")
	{
		rel.html_url
	} else {
		GITHUB_RELEASES_URL.to_owned()
	};
	let download_url = installer_url.unwrap_or_else(|| release_url.clone());
	Ok(Some(UpdateInfo {
		version,
		tag: rel.tag_name,
		download_url,
		release_url,
	}))
}

/// Fetches the latest GitHub release JSON without opening a console window on Windows.
fn fetch_latest_release_json(current_version: &str) -> Result<String, String> {
	let user_agent = format!("REFORGEON/{current_version}");
	let program = if cfg!(windows) { "powershell" } else { "curl" };
	let mut cmd = Command::new(program);
	if cfg!(windows) {
		let script = format!(
			"$ProgressPreference='SilentlyContinue'; \
			 $headers = @{{ 'User-Agent' = '{user_agent}'; 'Accept' = 'application/vnd.github+json' }}; \
			 (Invoke-WebRequest -UseBasicParsing -Uri '{GITHUB_LATEST_API_URL}' -Headers $headers -TimeoutSec 10).Content"
		);
		cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
	} else {
		cmd.args([
			"-fsSL",
			"--max-time",
			"10",
			"-H",
			&format!("User-Agent: {user_agent}"),
			"-H",
			"Accept: application/vnd.github+json",
			GITHUB_LATEST_API_URL,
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
		.map_err(|e| format!("update check failed to run: {e}"))?;
	if !out.status.success() {
		return Err("Could not reach GitHub Releases (offline or rate-limited)".to_owned());
	}
	String::from_utf8(out.stdout).map_err(|e| format!("non-UTF-8 release response: {e}"))
}

/// Performs one synchronous check against GitHub Releases and updates `slot`.
pub fn check_now_blocking(slot: &Arc<Mutex<UpdateStatus>>, current_version: &str) {
	if let Ok(mut g) = slot.lock() {
		*g = UpdateStatus::Checking;
	}
	let now = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map_or(0, |d| d.as_secs());
	let next = match fetch_latest_release_json(current_version)
		.and_then(|body| parse_latest_release(&body, current_version))
	{
		Ok(Some(info)) => UpdateStatus::UpdateAvailable {
			info,
			checked_at_unix: now,
		},
		Ok(None) => UpdateStatus::UpToDate {
			checked_at_unix: now,
		},
		Err(message) => UpdateStatus::Error {
			message,
			checked_at_unix: now,
		},
	};
	if let Ok(mut g) = slot.lock() {
		*g = next;
	}
}

/// Spawns a one-shot background update check.
pub fn spawn_update_check(slot: Arc<Mutex<UpdateStatus>>, current_version: &'static str) {
	std::thread::spawn(move || {
		check_now_blocking(&slot, current_version);
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn semver_comparison_handles_v_prefix_and_equal_versions() {
		assert!(is_newer_version("0.8.0", "v0.8.1"));
		assert!(is_newer_version("0.8.0", "v0.9.0"));
		assert!(is_newer_version("0.8.0", "1.0.0"));
		assert!(!is_newer_version("0.8.0", "v0.8.0"));
		assert!(!is_newer_version("0.8.0", "v0.7.0"));
		assert!(!is_newer_version("0.8.0", "not-a-version"));
	}

	#[test]
	fn parse_latest_prefers_windows_inno_setup_asset() {
		let json = r#"{
			"tag_name": "v0.9.0",
			"html_url": "https://github.com/AlexGalhardo/reforgeon/releases/tag/v0.9.0",
			"assets": [
				{
					"name": "reforgeon-0.9.0-windows-x64-portable.zip",
					"browser_download_url": "https://github.com/AlexGalhardo/reforgeon/releases/download/v0.9.0/reforgeon-0.9.0-windows-x64-portable.zip"
				},
				{
					"name": "reforgeon-0.9.0-windows-x64-setup.exe",
					"browser_download_url": "https://github.com/AlexGalhardo/reforgeon/releases/download/v0.9.0/reforgeon-0.9.0-windows-x64-setup.exe"
				}
			]
		}"#;
		let info = parse_latest_release(json, "0.8.0").ok().flatten();
		assert!(info.is_some());
		if let Some(u) = info {
			assert_eq!(u.version, "0.9.0");
			assert!(
				u.download_url
					.ends_with("reforgeon-0.9.0-windows-x64-setup.exe")
			);
		}
	}

	#[test]
	fn parse_latest_returns_none_when_up_to_date() {
		let json = r#"{
			"tag_name": "v0.8.0",
			"html_url": "https://github.com/AlexGalhardo/reforgeon/releases/tag/v0.8.0",
			"assets": []
		}"#;
		assert_eq!(parse_latest_release(json, "0.8.0"), Ok(None));
	}

	#[test]
	fn parse_latest_rejects_untrusted_asset_host() {
		let json = r#"{
			"tag_name": "v0.9.1",
			"html_url": "https://evil.example/fake",
			"assets": [
				{
					"name": "reforgeon-0.9.1-windows-x64-setup.exe",
					"browser_download_url": "https://evil.example/malware-windows-x64-setup.exe"
				}
			]
		}"#;
		let info = parse_latest_release(json, "0.8.0").ok().flatten();
		assert!(info.is_some());
		if let Some(u) = info {
			assert_eq!(u.download_url, GITHUB_RELEASES_URL);
			assert_eq!(u.release_url, GITHUB_RELEASES_URL);
		}
	}
}
