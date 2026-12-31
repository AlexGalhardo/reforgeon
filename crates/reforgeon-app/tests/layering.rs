//! Layering and safety structure of the GPUI Kit application crate.

#![allow(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn metadata() -> Value {
	let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
	let out = Command::new(cargo)
		.args(["metadata", "--format-version", "1", "--no-deps"])
		.current_dir(root())
		.output()
		.expect("cargo metadata starts");
	assert!(
		out.status.success(),
		"cargo metadata failed: {}",
		String::from_utf8_lossy(&out.stderr)
	);
	serde_json::from_slice(&out.stdout).expect("metadata is JSON")
}

fn members(meta: &Value) -> Vec<&Value> {
	let ids: Vec<&str> = meta["workspace_members"]
		.as_array()
		.expect("members")
		.iter()
		.filter_map(Value::as_str)
		.collect();
	meta["packages"]
		.as_array()
		.expect("packages")
		.iter()
		.filter(|p| ids.contains(&p["id"].as_str().unwrap_or_default()))
		.collect()
}

fn deps_of(package: &Value) -> Vec<(String, Option<String>)> {
	package["dependencies"]
		.as_array()
		.expect("deps")
		.iter()
		.map(|d| {
			(
				d["name"].as_str().unwrap_or_default().to_owned(),
				d["kind"].as_str().map(str::to_owned),
			)
		})
		.collect()
}

#[test]
fn only_the_two_window_programs_depend_on_gpui_and_nothing_on_the_app() {
	let meta = metadata();
	for package in members(&meta) {
		let name = package["name"].as_str().unwrap_or_default();
		if name == "reforgeon-app" {
			continue;
		}
		// The game window is the other leaf program: it draws, and no crate builds on it.
		for (dep, _) in deps_of(package) {
			assert!(
				dep != "reforgeon-app"
					&& dep != "reforgeon-player"
					&& (name == "reforgeon-player" || !dep.starts_with("gpui")),
				"{name} depends on {dep}"
			);
		}
	}
}

#[test]
fn the_app_depends_on_the_core_only_among_workspace_crates() {
	let meta = metadata();
	let all = members(&meta);
	let names: Vec<&str> = all.iter().filter_map(|p| p["name"].as_str()).collect();
	let app = all
		.iter()
		.find(|p| p["name"] == "reforgeon-app")
		.expect("app is a member");
	for (dep, kind) in deps_of(app) {
		if !names.contains(&dep.as_str()) {
			continue;
		}
		match kind.as_deref() {
			Some("dev") => assert!(
				dep == "reforgeon-disc" || dep == "reforgeon-analysis",
				"unexpected dev-dependency {dep}"
			),
			_ => assert_eq!(dep, "reforgeon-core", "unexpected dependency {dep}"),
		}
	}
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
	for entry in fs::read_dir(dir).expect("dir") {
		let path = entry.expect("entry").path();
		if path.is_dir() {
			rust_files(&path, out);
		} else if path.extension().is_some_and(|e| e == "rs") {
			out.push(path);
		}
	}
}

#[test]
fn project_code_has_no_unsafe() {
	let base = Path::new(env!("CARGO_MANIFEST_DIR"));
	let mut files = Vec::new();
	rust_files(&base.join("src"), &mut files);
	for file in files {
		let text = fs::read_to_string(&file).expect("source");
		for (n, line) in text.lines().enumerate() {
			let code = line.split("//").next().unwrap_or_default();
			assert!(
				!code.contains("unsafe") && !code.contains("allow(unsafe_code"),
				"{}:{} uses unsafe",
				file.display(),
				n + 1
			);
		}
	}
}
