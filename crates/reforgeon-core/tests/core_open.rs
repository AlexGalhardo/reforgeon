//! `Core::open` and `doctor` on temporary data directories with synthetic records.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use proptest::prelude::*;
use reforgeon_core::{
	BootExecutable, CheckStatus, Core, CoreDeps, CoreOptions, DataDirLayout, DoctorReport, Extra,
	GameId, HasErrorCode, IdentityRecord, ImageInfo, LockManager, LockName, RecoveryOutcome,
	SettingsStore,
};

#[path = "support/links.rs"]
#[allow(dead_code, reason = "shared with the other link tests")]
mod links;

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const GAME: &str = "SLUS-21672";

fn options(dir: &Path) -> CoreOptions {
	CoreOptions {
		data_dir: dir.to_path_buf(),
		offline: false,
	}
}

fn identity() -> IdentityRecord {
	IdentityRecord {
		schema_version: 1,
		game_id: GAME.to_owned(),
		region: "NTSC-U".to_owned(),
		disc_version: None,
		media: "dvd".to_owned(),
		boot_executable: BootExecutable {
			name: "SLUS_216.72".to_owned(),
			size_bytes: 1024,
		},
		video_mode: None,
		image: ImageInfo {
			format: "iso".to_owned(),
			size_bytes: 4096,
			sha256: SHA.to_owned(),
		},
		identified_at: "2026-11-28T12:00:00Z".to_owned(),
		tool_version: "0.1.0".to_owned(),
		serial_raw: None,
		volume_id: None,
		extra: Extra::new(),
	}
}

fn check<'a>(report: &'a DoctorReport, id: &str) -> &'a reforgeon_core::DoctorCheck {
	report
		.checks
		.iter()
		.find(|c| c.id == id)
		.expect("check present")
}

fn game_id() -> GameId {
	GameId::new(GAME).expect("valid id")
}

#[test]
fn open_on_an_empty_directory_creates_the_layout() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let root = tmp.path().join("fresh").join("data");
	let core = Core::open(options(&root)).expect("open");
	assert_eq!(core.data_dir(), root);
	for sub in ["games", "logs", "diagnostics", "cache/locks"] {
		assert!(root.join(sub).is_dir(), "{sub}");
	}
	assert!(!root.join(".reforgeon-write-probe").exists());
	let report = core.open_report();
	assert_eq!(report.stale_temps_removed, 0);
	assert_eq!(report.index, RecoveryOutcome::NotNeeded);
	assert!(report.index_error.is_none());
	assert_eq!(core.library().list().expect("list").len(), 0);
	let doctor = core.doctor().expect("doctor");
	assert_eq!(doctor.failures, 0);
	assert_eq!(doctor.warnings, 0);
}

#[test]
fn open_on_a_path_that_is_a_file_is_rf_io_006() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let file = tmp.path().join("not-a-directory");
	fs::write(&file, b"x").expect("write");
	let err = Core::open(options(&file)).err().expect("must fail");
	assert_eq!(err.code(), Some("RF-IO-006"));
	assert_eq!(err.exit_code(), 30);
}

#[cfg(unix)]
#[test]
fn open_on_a_read_only_directory_is_rf_io_006() {
	use std::os::unix::fs::PermissionsExt;

	let tmp = tempfile::tempdir().expect("tempdir");
	let root = tmp.path().join("ro");
	fs::create_dir(&root).expect("mkdir");
	fs::set_permissions(&root, fs::Permissions::from_mode(0o500)).expect("chmod");
	let writable_anyway = File::create(root.join("probe")).is_ok();
	let result = Core::open(options(&root));
	fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).expect("restore");
	if writable_anyway {
		return; // running as a user that ignores permissions
	}
	assert_eq!(result.err().expect("must fail").code(), Some("RF-IO-006"));
}

#[test]
fn open_removes_stale_temporary_files_and_keeps_fresh_ones() {
	let tmp = tempfile::tempdir().expect("tempdir");
	Core::open(options(tmp.path())).expect("first open");
	let old = tmp.path().join("games").join(".library.json.tmp-1-1");
	let fresh = tmp.path().join("games").join(".library.json.tmp-1-2");
	for path in [&old, &fresh] {
		fs::write(path, b"partial").expect("write");
	}
	let hour_ago = SystemTime::now() - Duration::from_secs(3600);
	File::options()
		.write(true)
		.open(&old)
		.expect("open")
		.set_modified(hour_ago)
		.expect("set mtime");
	let core = Core::open(options(tmp.path())).expect("second open");
	assert_eq!(core.open_report().stale_temps_removed, 1);
	assert!(!old.exists());
	assert!(fresh.exists());
}

#[test]
fn open_repairs_a_corrupt_index() {
	let tmp = tempfile::tempdir().expect("tempdir");
	{
		let core = Core::open(options(tmp.path())).expect("open");
		core.library()
			.add(&identity(), "/images/a.iso")
			.expect("add");
	}
	fs::write(tmp.path().join("library.json"), b"{ not json").expect("corrupt");
	let core = Core::open(options(tmp.path())).expect("reopen");
	assert!(matches!(
		core.open_report().index,
		RecoveryOutcome::Rebuilt { entries: 1, .. } | RecoveryOutcome::RestoredFromBackup
	));
	assert_eq!(core.library().list().expect("list").len(), 1);
}

#[test]
fn open_with_waits_for_the_library_lock_only_as_long_as_the_configured_timeout() {
	let tmp = tempfile::tempdir().expect("tempdir");
	drop(Core::open(options(tmp.path())).expect("first open"));
	fs::write(tmp.path().join("library.json"), b"{ not json").expect("corrupt");
	// The lock guard is not `Send` and a second acquisition on one thread is an order
	// violation, so another thread holds it for the whole call.
	let (locked_tx, locked_rx) = std::sync::mpsc::channel();
	let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
	let layout = DataDirLayout::new(tmp.path());
	let holder = std::thread::spawn(move || {
		let _held = LockManager::new(&layout)
			.acquire(&LockName::Library)
			.expect("hold the library lock");
		locked_tx.send(()).expect("signal");
		let _ = release_rx.recv();
	});
	locked_rx.recv().expect("lock held");

	let started = Instant::now();
	let result = Core::open_with(
		options(tmp.path()),
		CoreDeps::default().with_lock_timeout(Duration::from_millis(200)),
	);
	let waited = started.elapsed();
	assert!(
		result.is_err(),
		"the index cannot be repaired while the lock is held"
	);
	assert!(
		waited < Duration::from_secs(5),
		"open_with waited {waited:?} instead of about the configured 200 ms"
	);
	release_tx.send(()).expect("release");
	holder.join().expect("holder thread");
}

#[test]
fn a_newer_index_does_not_stop_open_and_doctor_reports_it() {
	let tmp = tempfile::tempdir().expect("tempdir");
	Core::open(options(tmp.path())).expect("first open");
	let index = tmp.path().join("library.json");
	let newer = br#"{"schema_version":99,"updated_at":"x","games":[]}"#;
	fs::write(&index, newer).expect("plant");

	let core = Core::open(options(tmp.path())).expect("open still succeeds");
	let err = core.open_report().index_error.as_ref().expect("recorded");
	assert_eq!(err.code(), Some("RF-LIB-003"));
	assert_eq!(fs::read(&index).expect("read"), newer, "file untouched");
	assert_eq!(
		core.library().list().expect_err("refused").code(),
		Some("RF-LIB-003")
	);

	let report = core.doctor().expect("doctor does not fail");
	let versions = check(&report, "schema-versions");
	assert_eq!(versions.status, CheckStatus::Fail);
	assert!(
		versions
			.message
			.as_deref()
			.is_some_and(|m| m.contains("library.json"))
	);
	assert!(report.failures >= 1);
}

#[test]
fn doctor_reports_a_planted_newer_identity_as_a_failure() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let image = tmp.path().join("disc.iso");
	fs::write(&image, b"synthetic").expect("image");
	core.library()
		.add(&identity(), &image.to_string_lossy())
		.expect("add");
	assert_eq!(core.doctor().expect("doctor").failures, 0);

	let path = core.layout().identity_path(&game_id());
	let text = fs::read_to_string(&path).expect("read");
	fs::write(
		&path,
		text.replacen("\"schema_version\": 1", "\"schema_version\": 99", 1),
	)
	.expect("plant");
	let report = core.doctor().expect("doctor");
	let versions = check(&report, "schema-versions");
	assert_eq!(versions.status, CheckStatus::Fail);
	assert!(
		versions
			.message
			.as_deref()
			.is_some_and(|m| m.contains("games/SLUS-21672/identity.json") && m.contains("99")),
		"{versions:?}"
	);
	assert_eq!(report.failures, 1);
}

#[test]
fn doctor_reports_a_corrupt_per_game_settings_file() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let image = tmp.path().join("disc.iso");
	fs::write(&image, b"synthetic").expect("image");
	core.library()
		.add(&identity(), &image.to_string_lossy())
		.expect("add");
	assert_eq!(core.doctor().expect("doctor").failures, 0);

	fs::write(
		core.layout().settings_path(&game_id()),
		"this is = = not toml",
	)
	.expect("plant");
	let report = core.doctor().expect("doctor");
	assert_eq!(check(&report, "settings-files").status, CheckStatus::Fail);
	assert_eq!(report.failures, 1);
}

#[test]
fn doctor_reports_a_newer_analysis_file() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let image = tmp.path().join("disc.iso");
	fs::write(&image, b"synthetic").expect("image");
	core.library()
		.add(&identity(), &image.to_string_lossy())
		.expect("add");
	let path = core.layout().analysis_path(&game_id());
	fs::write(&path, br#"{"schema_version":7}"#).expect("plant");
	let report = core.doctor().expect("doctor");
	let versions = check(&report, "schema-versions");
	assert_eq!(versions.status, CheckStatus::Fail);
	assert!(
		versions
			.message
			.as_deref()
			.is_some_and(|m| m.contains("games/SLUS-21672/analysis.json") && m.contains('7')),
		"{versions:?}"
	);
}

/// A directory where the write probe goes makes the data directory unwritable for
/// `Core::open` on every platform, without changing permissions.
fn block_writes(root: &Path) {
	fs::create_dir_all(root).expect("root");
	Core::open(options(root)).expect("first open creates the layout");
	fs::create_dir(root.join(".reforgeon-write-probe")).expect("block");
}

#[test]
fn doctor_runs_on_a_data_directory_that_cannot_be_written() {
	let tmp = tempfile::tempdir().expect("tempdir");
	block_writes(tmp.path());
	assert_eq!(
		Core::open(options(tmp.path()))
			.err()
			.expect("open fails")
			.code(),
		Some("RF-IO-006"),
		"other commands still need a writable directory"
	);

	let core = Core::open_for_doctor(options(tmp.path())).expect("diagnostic open");
	let report = core.doctor().expect("doctor");
	assert_eq!(
		check(&report, "data-dir-writable").status,
		CheckStatus::Fail
	);
	assert!(report.failures >= 1);
}

/// Every file below `root` as (relative path, kind, size, mtime).
fn tree_snapshot(root: &Path) -> Vec<(String, bool, u64, Option<SystemTime>)> {
	fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, bool, u64, Option<SystemTime>)>) {
		for entry in fs::read_dir(dir).expect("read_dir").flatten() {
			let meta = fs::symlink_metadata(entry.path()).expect("meta");
			let rel = entry
				.path()
				.strip_prefix(root)
				.expect("inside")
				.to_string_lossy()
				.into_owned();
			out.push((rel, meta.is_dir(), meta.len(), meta.modified().ok()));
			if meta.is_dir() {
				walk(&entry.path(), root, out);
			}
		}
	}
	let mut out = Vec::new();
	walk(root, root, &mut out);
	out.sort_by(|a, b| a.0.cmp(&b.0));
	out
}

#[test]
fn the_diagnostic_core_changes_nothing_in_the_blocked_directory() {
	let tmp = tempfile::tempdir().expect("tempdir");
	block_writes(tmp.path());
	let game = tmp.path().join("games").join(GAME);
	fs::create_dir_all(&game).expect("game dir");
	fs::write(
		game.join("settings.toml"),
		"[network]
allow_toolchain_download = false
",
	)
	.expect("settings");
	fs::write(tmp.path().join("library.json"), b"{\"schema_version\":0}").expect("old index");
	fs::write(tmp.path().join(".tmp-stale-file.tmp"), b"x").expect("temp");

	let before = tree_snapshot(tmp.path());
	let core = Core::open_for_doctor(options(tmp.path())).expect("diagnostic open");
	let report = core.doctor().expect("doctor");
	assert_eq!(
		check(&report, "data-dir-writable").status,
		CheckStatus::Fail
	);
	let _ = core.library().list();
	let _ = core.settings().list(Some(&game_id()));
	assert_eq!(tree_snapshot(tmp.path()), before);
}

#[test]
fn open_for_doctor_fails_when_a_fixed_directory_is_a_file() {
	let tmp = tempfile::tempdir().expect("tempdir");
	fs::write(tmp.path().join("games"), b"x").expect("file named games");
	let err = Core::open_for_doctor(options(tmp.path()))
		.err()
		.expect("must fail");
	assert!(err.code().is_some());
	assert_ne!(err.code(), Some("RF-IO-006"), "not the unwritable fallback");
	assert!(Core::open(options(tmp.path())).is_err());
}

#[cfg(any(unix, windows))]
#[test]
fn open_for_doctor_refuses_a_link_in_place_of_a_fixed_directory() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let outside = tmp.path().join("outside");
	fs::create_dir(&outside).expect("outside");
	let root = tmp.path().join("data");
	fs::create_dir(&root).expect("root");
	let made = links::try_dir_link(&outside, &root.join("games"));
	if !links::link_made_or_skip(made) {
		return;
	}
	let err = Core::open_for_doctor(options(&root)).err().expect("fails");
	assert_eq!(err.code(), Some("RF-IO-004"));
	assert_eq!(
		Core::open(options(&root)).err().and_then(|e| e.code()),
		Some("RF-IO-004")
	);
	assert_eq!(fs::read_dir(&outside).expect("outside").count(), 0);
}

#[test]
fn doctor_reports_on_a_half_created_directory_that_cannot_be_written() {
	let tmp = tempfile::tempdir().expect("tempdir");
	// Only some fixed directories exist; the probe name is taken by a directory.
	fs::create_dir(tmp.path().join("games")).expect("games");
	fs::create_dir(tmp.path().join(".reforgeon-write-probe")).expect("block");
	let core = Core::open_for_doctor(options(tmp.path())).expect("diagnostic open");
	let report = core.doctor().expect("doctor");
	assert_eq!(
		check(&report, "data-dir-writable").status,
		CheckStatus::Fail
	);
}

#[cfg(unix)]
#[test]
fn doctor_reports_on_a_read_only_directory_with_missing_fixed_directories() {
	use std::os::unix::fs::PermissionsExt;

	let tmp = tempfile::tempdir().expect("tempdir");
	let root = tmp.path().join("ro");
	fs::create_dir(&root).expect("mkdir");
	fs::set_permissions(&root, fs::Permissions::from_mode(0o500)).expect("chmod");
	let writable_anyway = File::create(root.join("probe")).is_ok();
	let opened = Core::open_for_doctor(options(&root));
	let report = opened.as_ref().ok().map(Core::doctor);
	let after = fs::read_dir(&root).expect("dir").count();
	fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).expect("restore");
	if writable_anyway {
		return; // running as a user that ignores permissions
	}
	let report = report.expect("diagnostic open").expect("doctor");
	assert_eq!(
		check(&report, "data-dir-writable").status,
		CheckStatus::Fail
	);
	assert_eq!(after, 0, "nothing created");
}

#[test]
fn open_for_doctor_still_refuses_a_path_that_is_not_a_directory() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let file = tmp.path().join("not-a-directory");
	fs::write(&file, b"x").expect("write");
	let err = Core::open_for_doctor(options(&file)).err().expect("fails");
	assert_eq!(err.code(), Some("RF-IO-006"));
}

#[test]
fn open_for_doctor_on_a_writable_directory_behaves_like_open() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open_for_doctor(options(tmp.path())).expect("open");
	assert_eq!(core.doctor().expect("doctor").failures, 0);
}

#[test]
fn doctor_reports_a_missing_image_as_a_warning() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let image = tmp.path().join("gone.iso");
	core.library()
		.add(&identity(), &image.to_string_lossy())
		.expect("add");
	let report = core.doctor().expect("doctor");
	assert_eq!(check(&report, "images-present").status, CheckStatus::Warn);
	assert_eq!(report.failures, 0);
	assert_eq!(report.warnings, 1);

	fs::write(&image, b"synthetic").expect("image");
	let report = core.doctor().expect("doctor");
	assert_eq!(check(&report, "images-present").status, CheckStatus::Ok);
}

#[test]
fn doctor_reports_index_drift_stale_files_and_stale_markers() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let image = tmp.path().join("disc.iso");
	fs::write(&image, b"synthetic").expect("image");
	core.library()
		.add(&identity(), &image.to_string_lossy())
		.expect("add");

	// An index entry whose identity file vanished is a failure.
	fs::remove_file(core.layout().identity_path(&game_id())).expect("remove");
	let report = core.doctor().expect("doctor");
	assert_eq!(check(&report, "index-consistent").status, CheckStatus::Fail);

	// A stale temporary file and a marker of a finished job are warnings.
	let stale = tmp.path().join("games").join(".x.json.tmp-9-9");
	fs::write(&stale, b"partial").expect("write");
	File::options()
		.write(true)
		.open(&stale)
		.expect("open")
		.set_modified(SystemTime::now() - Duration::from_secs(3600))
		.expect("mtime");
	let job = reforgeon_core::JobId::new();
	fs::write(
		core.layout()
			.locks_dir()
			.join(format!("{}.cancel", job.as_str())),
		b"",
	)
	.expect("marker");
	let report = core.doctor().expect("doctor");
	assert_eq!(check(&report, "stale-temp-files").status, CheckStatus::Warn);
	assert_eq!(check(&report, "stale-locks").status, CheckStatus::Warn);
	assert_eq!(check(&report, "platform").status, CheckStatus::Ok);
}

#[test]
fn the_bundle_holds_no_image_path_and_no_host_path() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(options(tmp.path())).expect("open");
	let image = tmp.path().join("secret-image-name.iso");
	core.library()
		.add(&identity(), &image.to_string_lossy())
		.expect("add");
	let library_dir = tmp.path().join("my-private-library");
	core.settings()
		.set("paths.library_dirs", &library_dir.to_string_lossy(), None)
		.expect("set");

	let report = core.doctor_bundle().expect("bundle");
	let bundle = report.bundle_path.expect("bundle path");
	let bundle = Path::new(&bundle);
	assert!(bundle.starts_with(tmp.path().join("diagnostics")));
	let names: Vec<_> = fs::read_dir(bundle)
		.expect("read dir")
		.flatten()
		.map(|e| e.file_name().to_string_lossy().into_owned())
		.collect();
	assert_eq!(names, ["summary.json"]);

	let text = fs::read_to_string(bundle.join("summary.json")).expect("summary");
	let parsed: serde_json::Value = serde_json::from_str(&text).expect("json");
	assert_eq!(parsed["schema_version"], 1);
	assert_eq!(parsed["games"][0]["game_id"], GAME);
	let root = tmp.path().to_string_lossy().into_owned();
	let escaped = root.replace('\\', "\\\\");
	for needle in [
		root.as_str(),
		escaped.as_str(),
		"secret-image-name",
		"my-private-library",
		".iso",
		"\\\\",
		SHA,
	] {
		assert!(!text.contains(needle), "bundle leaks {needle:?}");
	}
	assert!(text.contains("\"run.scale\""));
	assert!(!text.contains("paths.library_dirs"));

	// A second bundle in the same second does not overwrite the first.
	let second = core.doctor_bundle().expect("second bundle");
	assert_ne!(second.bundle_path.as_deref(), bundle.to_str());
}

#[test]
fn offline_option_forces_network_settings_off() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let core = Core::open(CoreOptions {
		data_dir: tmp.path().to_path_buf(),
		offline: true,
	})
	.expect("open");
	let r = core
		.settings()
		.get("network.allow_patch_lookup", None)
		.expect("get");
	assert_eq!(r.value, serde_json::json!(false));
	assert_eq!(r.source.as_str(), "flag");
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(64))]

	#[test]
	fn arbitrary_keys_and_values_never_panic_the_settings_parser(
		key in ".{0,40}",
		value in ".{0,80}",
		known in prop::sample::select(vec![
			"paths.library_dirs",
			"network.allow_patch_lookup",
			"run.backend", "run.scale", "run.fullscreen", "ui.language", "ui.theme",
		]),
	) {
		let tmp = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(tmp.path());
		layout.ensure_dirs().expect("layout");
		let store = SettingsStore::with_env(&layout, false, None).expect("store");
		for k in [key.as_str(), known] {
			if let Err(e) = store.set(k, &value, None) {
				prop_assert!(matches!(e.code(), Some("RF-CFG-001" | "RF-CFG-002")), "{e}");
			}
			let _ = store.get(k, None);
		}
		// Whatever was stored, the file reads back.
		prop_assert!(store.list(None).is_ok());
	}

	#[test]
	fn arbitrary_file_contents_never_panic_the_settings_reader(
		bytes in prop::collection::vec(any::<u8>(), 0..200),
		text in ".{0,120}",
	) {
		let tmp = tempfile::tempdir().expect("tempdir");
		let layout = DataDirLayout::new(tmp.path());
		layout.ensure_dirs().expect("layout");
		let store = SettingsStore::with_env(&layout, false, None).expect("store");
		for content in [bytes, text.into_bytes()] {
			fs::write(layout.config_path(), content).expect("write");
			if let Err(e) = store.list(None) {
				prop_assert!(
					matches!(e.code(), Some("RF-CFG-001" | "RF-CFG-002" | "RF-CFG-003")),
					"{e}"
				);
			}
		}
	}
}

#[test]
fn doctor_messages_carry_no_user_supplied_text() {
	let bs = char::from(92u8);
	let win = format!("C:{bs}Users{bs}someone{bs}secret");
	let secrets = [
		win.as_str(),
		"/home/someone/secret",
		"someone",
		"zzz-malformed-text",
	];
	let nl = char::from(10u8);
	let configs = [
		format!("'{win}' = 1{nl}"),
		format!("'/home/someone/secret' = 2{nl}"),
		format!("[run]{nl}scale = \"zzz-malformed-text\"{nl}"),
		format!("[run]{nl}zzz-malformed-text = 1{nl}[/home/someone/secret]{nl}"),
		format!("[run{nl}scale = 'someone{nl}"),
	];
	for config in configs {
		let tmp = tempfile::tempdir().expect("tempdir");
		let core = Core::open(options(tmp.path())).expect("open");
		fs::write(core.layout().config_path(), &config).expect("config");

		let report = core.doctor_bundle().expect("bundle");
		let settings = check(&report, "settings-files");
		assert_eq!(settings.status, CheckStatus::Fail, "config: {config:?}");
		let message = settings.message.clone().expect("message");
		assert!(message.starts_with("RF-"), "message: {message}");
		assert!(!message.contains('('), "detail leaked: {message}");

		let mut texts: Vec<String> = report
			.checks
			.iter()
			.filter_map(|c| c.message.clone())
			.collect();
		let bundle = report.bundle_path.expect("bundle path");
		for entry in fs::read_dir(&bundle).expect("bundle dir").flatten() {
			texts.push(fs::read_to_string(entry.path()).expect("file"));
		}
		for text in texts {
			for secret in secrets {
				assert!(!text.contains(secret), "{secret:?} leaked in {text:?}");
			}
		}
	}
}

#[test]
fn programs_that_open_the_same_directory_together_all_succeed() {
	const STARTS: usize = 8;
	let dir = tempfile::tempdir().expect("temporary directory");
	for round in 0..25 {
		let barrier = std::sync::Barrier::new(STARTS);
		std::thread::scope(|scope| {
			for _ in 0..STARTS {
				scope.spawn(|| {
					barrier.wait();
					let opened = Core::open(options(dir.path()));
					assert!(opened.is_ok(), "round {round}: {:?}", opened.err());
				});
			}
		});
	}
	assert!(!dir.path().join(".reforgeon-write-probe").exists());
}

#[test]
fn doctor_reports_a_leftover_old_data_directory_only_when_it_exists() {
	let parent = tempfile::tempdir().expect("temporary parent");
	let current = parent.path().join("reforgeon");
	let core = Core::open(options(&current)).expect("open");
	let has = |report: &DoctorReport| report.checks.iter().any(|c| c.id == "legacy-data-dir");
	assert!(!has(&core.doctor().expect("doctor")), "no old directory");

	fs::create_dir(parent.path().join("ps2-reforge")).expect("old directory");
	let report = core.doctor().expect("doctor");
	let found = check(&report, "legacy-data-dir");
	assert_eq!(found.status, CheckStatus::Warn);
	let message = found.message.as_deref().expect("a message");
	assert!(
		!message.contains(&*parent.path().to_string_lossy()),
		"{message}"
	);
	assert_eq!(report.warnings, 1);
	assert!(parent.path().join("ps2-reforge").is_dir(), "left untouched");

	// A directory with another name has no old sibling to report, even if one exists.
	let other = parent.path().join("elsewhere");
	let core = Core::open(options(&other)).expect("open");
	assert!(!has(&core.doctor().expect("doctor")));
}
