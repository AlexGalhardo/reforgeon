//! The build job: the player becomes the game's executable, next to the manifest it reads.

#![expect(clippy::expect_used, reason = "test helpers fail loudly by design")]

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use reforgeon_analysis::test_support::ElfBuilder;
use reforgeon_core::{
	BUILD_STAGES, BuildManifest, BuildOptions, Core, CoreDeps, CoreError, CoreOptions,
	DataDirLayout, GameId, GameRef, GameState, HasErrorCode, LockManager, LockName,
};
use reforgeon_disc::test_support::{ChdWriter, IsoBuilder};
use serde_json::Value;
use tempfile::TempDir;

#[path = "support/player.rs"]
#[allow(dead_code, reason = "shared with the other core tests")]
mod player;

#[path = "support/bounded.rs"]
mod bounded;
use bounded::WaitBounded;

const GAME: &str = "SLUS-21672";

struct Env {
	dir: TempDir,
	core: Core,
	image: PathBuf,
	id: GameId,
}

fn iso(boot: Vec<u8>) -> Vec<u8> {
	IsoBuilder::new().boot_bytes(boot).build()
}

fn good_boot() -> Vec<u8> {
	ElfBuilder::new().exec_segment(0x0010_0000, &[0; 8]).build()
}

fn env() -> Env {
	env_with("my game.iso", &iso(good_boot()), None)
}

/// An environment with `bytes` as the image `name`, wrapped in a CHD when the name says so.
fn env_with(name: &str, bytes: &[u8], lock_timeout: Option<Duration>) -> Env {
	let dir = tempfile::tempdir().expect("temp dir");
	let user = dir.path().join("user files");
	fs::create_dir_all(&user).expect("user dir");
	let image = user.join(name);
	if image.extension().is_some_and(|e| e == "chd") {
		ChdWriter::new(bytes.to_vec())
			.write_to(&image)
			.expect("chd");
	} else {
		fs::write(&image, bytes).expect("image");
	}
	let mut deps = CoreDeps::default();
	if let Some(timeout) = lock_timeout {
		deps = deps.with_lock_timeout(timeout);
	}
	let core = Core::open_with(
		CoreOptions {
			data_dir: dir.path().join("data"),
			offline: false,
		},
		deps,
	)
	.expect("open");
	core.library_add(&image)
		.expect("submit")
		.wait_bounded()
		.expect("added");
	Env {
		dir,
		core,
		image,
		id: GameId::new(GAME).expect("id"),
	}
}

fn game(env: &Env) -> GameRef {
	GameRef::Id(env.id.clone())
}

fn state(env: &Env) -> GameState {
	env.core.library().get(&env.id).expect("entry").state
}

fn build_folders(env: &Env) -> Vec<PathBuf> {
	fs::read_dir(env.core.layout().builds_dir(&env.id))
		.map_or_else(|_| Vec::new(), |d| d.flatten().map(|e| e.path()).collect())
}

/// The outcome of a build and every event of its job but the progress lines.
fn run_build(env: &Env) -> (Result<Value, CoreError>, Vec<Value>) {
	let sub = env.core.subscribe();
	let handle = env
		.core
		.build(&game(env), player::options())
		.expect("submit");
	let job = handle.id().as_str().to_owned();
	let result = handle.wait_bounded().map(|r| r.0);
	let mut events = Vec::new();
	while let Some(event) = sub.recv_timeout(Duration::from_millis(500)) {
		let json = event.to_json();
		if json["job_id"] != job.as_str() || json["event"] == "job.progress" {
			continue;
		}
		let end = matches!(json["event"].as_str(), Some("job.finished" | "job.failed"));
		events.push(json);
		if end {
			break;
		}
	}
	(result, events)
}

fn stages(events: &[Value]) -> Vec<(u64, &str, &str)> {
	events
		.iter()
		.filter(|e| e["event"] == "build.stage")
		.map(|e| {
			(
				e["stage"].as_u64().expect("n"),
				e["name"].as_str().expect("name"),
				e["status"].as_str().expect("status"),
			)
		})
		.collect()
}

#[test]
fn a_build_copies_the_player_under_the_title_and_records_it() {
	let env = env();
	let before: (Vec<u8>, SystemTime) = (
		fs::read(&env.image).expect("image"),
		fs::metadata(&env.image)
			.and_then(|m| m.modified())
			.expect("time"),
	);
	let (result, events) = run_build(&env);
	let value = result.expect("build succeeds");

	let mut want = Vec::new();
	for (n, name) in (1_u64..).zip(BUILD_STAGES) {
		want.push((n, name, "started"));
		want.push((n, name, "ok"));
	}
	assert_eq!(stages(&events), want);
	assert_eq!(events.last().expect("last")["state"], "succeeded");

	let entry = env.core.library().get(&env.id).expect("entry");
	assert_eq!(entry.state, GameState::Built);
	assert_eq!(entry.compat_level.number(), 3, "C3: a succeeded manifest");
	assert!(entry.last_error.is_none());

	let build_id = entry.latest_build_id.expect("latest build");
	assert_eq!(value["build_id"], build_id.as_str());
	let dir = env.core.layout().builds_dir(&env.id).join(&build_id);
	let manifest = BuildManifest::read(&dir.join("build-manifest.json")).expect("manifest");
	assert!(manifest.succeeded());
	assert_eq!(manifest.game_id, GAME);
	assert_eq!(manifest.fallback_kind, "interpreter");
	assert_eq!(manifest.engine.kind, "reforgeon-ps2");
	assert_eq!(manifest.stages.len(), BUILD_STAGES.len());
	assert!(build_id.ends_with(&manifest.engine.player_sha256[..8]));

	let executable = dir.join(&manifest.executable);
	assert_eq!(
		fs::read(&executable).expect("executable"),
		fs::read(player::exe()).expect("player")
	);
	let read_by_the_player: Value = serde_json::from_slice(
		&fs::read(executable.with_extension("reforgeon.json")).expect("game manifest"),
	)
	.expect("json");
	assert_eq!(
		read_by_the_player["disc_path"],
		env.image.to_str().expect("path")
	);
	assert_eq!(read_by_the_player["game_id"], GAME);

	let after = (
		fs::read(&env.image).expect("image"),
		fs::metadata(&env.image)
			.and_then(|m| m.modified())
			.expect("time"),
	);
	assert_eq!(after, before, "the user's image is only read");
}

#[test]
fn a_chd_image_is_built_too() {
	let env = env_with("my game.chd", &iso(good_boot()), None);
	run_build(&env).0.expect("built");
	assert_eq!(state(&env), GameState::Built);
}

#[test]
fn two_builds_have_their_own_folders() {
	let env = env();
	run_build(&env).0.expect("first");
	run_build(&env).0.expect("second");
	assert_eq!(build_folders(&env).len(), 2);
}

#[test]
fn a_boot_program_that_is_no_executable_fails_the_build_and_leaves_no_folder() {
	let env = env_with("my game.iso", &iso(b"not an ELF".repeat(16)), None);
	let (result, events) = run_build(&env);
	let err = result.expect_err("the build fails");
	assert_eq!(err.code(), Some("RF-ENGINE-004"));
	assert_eq!(err.exit_code(), 21);
	assert!(err.detail().is_some_and(|d| d.starts_with("stage 2:")));
	assert_eq!(stages(&events).last(), Some(&(2, "executable", "failed")));
	assert_eq!(state(&env), GameState::BuildFailed);
	assert_eq!(
		env.core
			.library()
			.get(&env.id)
			.expect("entry")
			.last_error
			.as_deref(),
		Some("RF-ENGINE-004")
	);
	assert_eq!(build_folders(&env), [] as [PathBuf; 0]);
}

#[test]
fn a_failed_rebuild_of_a_built_game_leaves_it_built() {
	let env = env();
	run_build(&env).0.expect("first build");
	let gone = env.dir.path().join("gone.iso");
	fs::rename(&env.image, &gone).expect("move the image away");
	run_build(&env).0.expect_err("the rebuild fails");
	assert_eq!(state(&env), GameState::Built);
	assert_eq!(build_folders(&env).len(), 1);
}

#[test]
fn a_missing_player_is_refused_at_submission() {
	let env = env();
	let options = BuildOptions {
		player: Some(env.dir.path().join("no-such-player")),
	};
	let err = env
		.core
		.build(&game(&env), Some(options))
		.err()
		.expect("refused");
	assert_eq!(err.code(), Some("RF-ENGINE-010"));
	assert_eq!(err.exit_code(), 20);
	assert_eq!(state(&env), GameState::Imported);
}

#[test]
fn an_unknown_game_is_refused_at_submission() {
	let env = env();
	let missing = GameRef::Id(GameId::new("SLES-50001").expect("id"));
	let err = env.core.build(&missing, player::options()).err();
	assert_eq!(err.and_then(|e| e.code()), Some("RF-LIB-001"));
}

#[test]
fn a_changed_image_is_refused_and_nothing_is_built() {
	let env = env();
	let mut bytes = fs::read(&env.image).expect("read");
	bytes.extend_from_slice(&[9; 2048]);
	fs::write(&env.image, bytes).expect("change");
	let err = run_build(&env).0.expect_err("refused");
	assert_eq!(err.code(), Some("RF-LIB-007"));
	assert_eq!(state(&env), GameState::Imported);
	assert_eq!(build_folders(&env), [] as [PathBuf; 0]);
}

#[test]
fn an_entry_without_a_recorded_image_is_refused_with_the_add_again_code() {
	let env = env();
	let data = env.core.layout().root().to_path_buf();
	let index = env.core.layout().library_path();
	let Env {
		dir: _dir, core, ..
	} = env;
	drop(core);
	fs::write(index, b"garbage").expect("corrupt index");
	let _ = fs::remove_file(data.join("library.json.bak"));
	let core = Core::open(CoreOptions {
		data_dir: data,
		offline: false,
	})
	.expect("reopen rebuilds the index without paths");
	let id = GameId::new(GAME).expect("id");
	let err = core
		.build(&GameRef::Id(id), player::options())
		.expect("submit")
		.wait_bounded()
		.expect_err("refused");
	assert_eq!(err.code(), Some("RF-LIB-008"));
	assert_eq!(err.exit_code(), 10);
}

#[test]
fn a_build_waits_for_the_game_lock_of_another_process_and_gives_up() {
	let env = env_with(
		"my game.iso",
		&iso(good_boot()),
		Some(Duration::from_millis(200)),
	);
	let layout = DataDirLayout::new(env.core.data_dir());
	let id = env.id.clone();
	// Another thread holds the lock, as another process would; the lock order check is per
	// thread.
	let (ready_tx, ready_rx) = std::sync::mpsc::channel();
	let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
	let holder = std::thread::spawn(move || {
		let guard = LockManager::new(&layout)
			.acquire(&LockName::Game(id))
			.expect("take the game lock");
		ready_tx.send(()).expect("ready");
		let _ = release_rx.recv_timeout(Duration::from_secs(60));
		drop(guard);
	});
	ready_rx
		.recv_timeout(Duration::from_secs(60))
		.expect("lock taken");
	let err = env
		.core
		.build(&game(&env), player::options())
		.err()
		.expect("lock not acquired in time");
	assert_eq!(err.code(), Some("RF-LIB-006"));
	assert_eq!(
		state(&env),
		GameState::Imported,
		"a refusal is not a failed build"
	);
	release_tx.send(()).expect("release");
	holder.join().expect("holder thread");
	run_build(&env).0.expect("builds once the lock is free");
}
