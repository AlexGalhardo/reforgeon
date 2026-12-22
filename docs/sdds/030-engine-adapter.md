# SDD-030: Engine contract and the native-recomp adapter (`reforgeon-engine`)

## Summary

- Status: not the PlayStation 2 path since 2026-12-22, which is [SDD-060](060-ps2-native-engine.md). The `reforgeon-engine` crate is still in the code; whether it stays is not decided, and this text has not been checked against it.
- `reforgeon-engine` defines the `Engine` trait and one implementation, `NativeRecompEngine`, which drives the project's fork of the MIT-licensed native recompilation engine through its command-line scripts as child processes. The engine's graphical app, self-update and automatic patch lookup are never used.
- Preparing the engine means placing a pinned source snapshot and a pinned toolchain under `engine/<commit>/` with every archive checked against a pinned SHA-256. Nothing is installed system-wide; no administrator rights are needed.
- Building runs the engine's port script with the native-only option, turns its six `== [n/6]` stage lines into events, keeps the log and writes `build-manifest.json`.
- The user's disc image is never handed to the engine. The engine hard-links disc images on Windows; the chosen mitigation is a private, read-only copy owned by the project (for CHD, a decoded plain ISO) that the engine receives instead (section 6).
- Child processes run in a dedicated working directory with tree-wide cancellation. Real job objects need `unsafe`, which this crate forbids; section 8 states the safe default and a proposed isolated exception.
- Shared names (`EngineRef`, `BuildId`, error codes, events) are defined in [SDD-000](000-shared-definitions.md). Requirement areas: FR-RECOMP, FR-RUN, FR-IMPORT (private disc copy), NFR-SEC, NFR-PRIV, NFR-PERF.

## 1. Purpose and scope

### 1.1 Purpose

Isolate everything specific to one recompilation engine behind a contract owned by this project, so that the rest of the platform (core, CLI, GUI) never sees scripts, paths or output formats of an engine, and so that a second engine, including the later own Rust engine, can be added without changing callers.

### 1.2 In scope

- The `Engine` trait and its supporting types.
- `NativeRecompEngine`: prepare, verify, status, build, run.
- The pinned engine snapshot and toolchain manifest, and their verification.
- Invocation of the port script, stage and progress parsing, log capture, `build-manifest.json`.
- Cancellation, timeouts and resource limits for child processes.
- The disc-image protection rule and its implementation.
- Failure modes with stable error codes.

### 1.3 Out of scope

- Reading disc images ([SDD-010](010-disc.md)); the adapter calls it to create the private copy.
- Library, scheduling, settings, report generation ([SDD-040](040-core.md)); the adapter is job-agnostic and reports through a sink.
- Modifying or maintaining the engine fork itself (EPIC-016); this document only states what the adapter expects from the fork.
- The own Rust engine; section 13 states only how it would plug in.

## 2. Requirements covered

| Area | Obligation |
| --- | --- |
| FR-RECOMP | Build a native program from an identified disc; stage events; manifest; failure classification |
| FR-RUN | Start the built program with the disc, memory card and per-game options; report exit status |
| FR-IMPORT | Hold a private copy of the image for the engine; never alter the original |
| NFR-SEC | No system-wide installation, no elevation, verified downloads, confined child processes, scrubbed environment |
| NFR-PRIV | No telemetry, no patch lookup, no update checks; logs treated as sensitive |
| NFR-PERF | Build target of five minutes on the reference machine (the spike measured 59 to 193 seconds); adapter overhead negligible |

## 3. Facts about the engine used by this design

Read from the engine's scripts at the pinned commit, as data, without executing anything:

- The port script takes a game name and a disc source, then runs six stages and prints `== [n/6] <title>` before each: disc, executable, machine code to C++, exploring, vector unit programs, builds. With `--native-only` it skips the browser build and the Emscripten SDK.
- The game name becomes folder names under the engine root (`games/<name>`, `generated/<name>`, `build/native-<name>`) that are deleted and rebuilt; it must match letters, digits, `.`, `_`, `-` and not start with a dot. A canonical `GameId` such as `SCUS-97481` satisfies this.
- Stage 1 treats a pre-existing `games/<name>/disc.iso` as already in place and skips linking or unpacking. Otherwise, for a plain image it creates a hard link on Windows (falling back to using the original path if linking fails) and a symbolic link elsewhere; for CHD it unpacks to a new ISO; for archives and BIN/CUE it converts.
- Exploration runs the game headless for a number of frames (default 3,600) up to a number of rounds (default 8), feeding new entry points back into translation. Round results are printed as `round N: ...`.
- The setup script (also invoked by the port script when tools are missing) builds the translator tools and fetches third-party native libraries from the network; the Windows portable toolchain script downloads pinned archives, verifies SHA-256, supports a check mode, and can print download progress lines for a host.
- On success the port script prints the command line to play the game natively.
- The engine requires bash 4 or newer and Python 3; on Windows the portable toolchain supplies both (MinGit and an embeddable Python).

Anything else the adapter needs but has not been read (the fetch scripts' pins, quick-save locations, graphics-backend options) is an open question (section 17).

## 4. Public interface (planned)

```rust
// planned: reforgeon-engine public API (EngineRef, BuildId, GameId: SDD-000)

pub trait Engine: Send + Sync {
    fn reference(&self) -> EngineRef;
    fn capabilities(&self) -> EngineCapabilities;

    fn status(&self, dirs: &EngineDirs) -> Result<EngineStatus, EngineError>;
    fn prepare(&self, req: &PrepareRequest, ctx: &mut RunCtx<'_>) -> Result<PrepareOutcome, EngineError>;
    fn verify(&self, dirs: &EngineDirs, ctx: &mut RunCtx<'_>) -> Result<VerifyReport, EngineError>;
    fn build(&self, req: &BuildRequest, ctx: &mut RunCtx<'_>) -> Result<BuildOutcome, EngineError>;
    fn run(&self, req: &RunRequest, ctx: &mut RunCtx<'_>) -> Result<RunOutcome, EngineError>;
}

pub struct RunCtx<'a> {
    pub sink: &'a dyn EngineEventSink,   // events the adapter emits
    pub cancel: &'a AtomicBool,          // set by the caller to cancel
    pub offline: bool,                   // true: any network need fails with RF-NET-001
}

pub trait EngineEventSink: Send + Sync { fn emit(&self, event: EngineEvent); }

pub enum EngineEvent {
    DownloadProgress { item: String, bytes_done: u64, bytes_total: u64 },
    VerifyResult { item: String, ok: bool, expected: Option<String>, found: Option<String> },
    BuildStage { n: u8, name: StageName, status: StageStatus, duration_ms: Option<u64> },
    Progress { stage: Option<StageName>, fraction: Option<f32>, message: String },
    Log { stream: LogStream, line: String },
    RunStarted { pid: u32 },
    AudioDevice { state: AudioDeviceState },   // planned (section 10.2)
    RunExited { exit_code: Option<i32>, duration_ms: u64 },
}

pub enum AudioDeviceState { Opened, Failed }   // planned: no value for "not known"

pub struct EngineCapabilities {
    pub native_build: bool,
    pub patch_files: bool,          // user-supplied pnach files at build time
    pub reports_fallback_fraction: bool,
    pub needs_network_for_prepare: bool,
}

pub struct EngineDirs {             // all under the data directory
    pub engine_root: PathBuf,       // engine/<commit>/
    pub builds_root: PathBuf,       // builds/<GameId>/
    pub cache_root: PathBuf,        // cache/
    pub logs_root: PathBuf,         // logs/
}

pub struct BuildRequest {
    pub game_id: GameId,
    pub build_id: BuildId,
    pub disc: PrivateDisc,          // never the user's original (section 6)
    pub options: BuildOptions,      // jobs, frames, rounds, explore, patch files, widescreen
    pub limits: ProcessLimits,      // wall clock, log bytes, memory (where enforceable)
}

pub struct RunRequest {
    pub game_id: GameId,
    pub build_id: BuildId,
    pub disc: PrivateDisc,
    pub memory_card: PathBuf,       // under games/<GameId>/saves/
    pub options: RunOptions,        // backend, scale, fullscreen, widescreen, patches
    pub settings_snapshot: Option<PathBuf>, // games/<GameId>/runtime-settings.json, typed (section 10.1)
}

pub struct BuildOutcome {
    pub manifest_path: PathBuf,     // builds/<GameId>/<BuildId>/build-manifest.json
    pub warnings: Vec<EngineWarning>,
}
```

`EngineEvent` is the adapter's own event type; core maps it to the shared JSON Lines events (`build.stage`, `engine.download.progress`, `engine.verify.result`, `run.started`, `run.exited`, `job.log`, `job.progress`, and `run.audio_device`, planned) defined in SDD-000. This keeps `reforgeon-engine` free of the application's event schema.

The registry used by core to pick an engine:

```rust
// planned
pub fn engine_for(kind: &str, commit: &str) -> Result<Box<dyn Engine>, EngineError>; // RF-ENGINE-008 on unknown pair
```

## 5. On-disk layout and pins

Inside the data directory (layout owner: [SDD-040](040-core.md); names from the project brief):

```text
engine/<commit>/                       snapshot of the fork at the pinned commit
engine/<commit>/tools/portable/        pinned toolchain (Windows)
engine/<commit>/.reforge-prepared.json preparation record (below)
builds/<GameId>/<BuildId>/             one directory per build
builds/<GameId>/<BuildId>/build-manifest.json
builds/<GameId>/<BuildId>/build.log
cache/disc/<sha256-of-original>.iso    private disc copies (section 6)
```

The directory name uses the first 12 hexadecimal digits of the commit on Windows to keep path lengths short (open question O-2); the full commit is in the preparation record.

### 5.1 Pins compiled into the program

`engine-pin` (embedded TOML, parsed with `toml` and `serde`; planned):

```toml
schema_version = 1
kind = "native-recomp"
commit = "<40 hex digits>"            # the fork commit recorded in EngineRef

[snapshot]
url = "<location of the fork archive for that commit>"   # fork location not yet fixed
sha256 = "<64 hex digits>"
size_bytes = 0

[[toolchain.windows]]                  # one entry per archive the engine's portable script downloads
name = "llvm-mingw"
file = "..."
sha256 = "<64 hex digits>"
size_bytes = 0
```

`toolchain_manifest_sha256` in `EngineRef` is the SHA-256 of the canonical bytes of the `[[toolchain.*]]` tables (keys sorted, no insignificant whitespace). A change of any pinned archive changes `EngineRef` and therefore the identity of every build made with it. `engine.commit` in `config.toml` may only select a commit for which the program carries a pin; any other value is RF-ENGINE-008 (no arbitrary commits, for supply-chain reasons).

A project test compares the pinned toolchain table with the table inside the pinned snapshot's portable script (names, files, hashes, sizes) and fails on drift.

### 5.2 `.reforge-prepared.json`

```json
{
  "schema_version": 1,
  "engine_ref": { "kind": "native-recomp", "commit": "<40 hex>", "toolchain_manifest_sha256": "<64 hex>" },
  "prepared_at": "2026-11-28T12:00:00Z",
  "snapshot": { "sha256": "<archive hash>", "tree": [ { "path": "scripts/port.sh", "sha256": "<64 hex>" } ] },
  "toolchain": [ { "name": "cmake", "archive_sha256": "<64 hex>", "marker": "ok" } ],
  "tools_built": { "eerecomp": true, "vurecomp": true },
  "native_libs": { "wgpu_native": true, "sdl2": true, "dxc": "optional" }
}
```

`tree` lists the snapshot's tracked files with hashes (a few thousand entries at most; files created later by the engine under `build/`, `games/`, `generated/`, `third_party/` and `tools/` are outside it).

## 6. The user's disc image is never modified

### 6.1 Rule

The adapter never passes the user's original image path to any child process. The engine only ever receives a path inside the data directory. This is an invariant of the type system (`PrivateDisc` can only be constructed by the function in section 6.3) and a tested property of every command line the adapter builds.

### 6.2 The hazard

On Windows the engine's stage 1 hard-links the source image to `games/<name>/disc.iso`, and if linking fails it uses the source path directly; elsewhere it creates a symbolic link. A hard link or symbolic link is the same file as the original: any write through the link, by the engine, by the game, or by a script defect, would change the user's image. The stage also deletes and rebuilds folders by name, which is safe for a link name but is exactly the kind of operation the project does not want near an original.

### 6.3 Chosen mitigation: private, read-only copy

1. Compute the image's SHA-256 (already known from import) and check `cache/disc/<sha256>.iso`.
2. If absent: create it with `DiscImage::export_iso` ([SDD-010](010-disc.md)) into a temporary name in `cache/disc/`, hashing while writing; flush and synchronise; rename into place; set the read-only attribute (Windows) or mode `0444` (Unix). For an ISO source the copy is byte-identical; for a CHD source the copy is the decoded plain ISO (decision: the adapter, not the engine, decodes CHD; open question O-3 compares speeds). During the copy the original is held open read-only, with a sharing mode that denies writers where the platform allows it, and its size and modification time are compared before and after (RF-DISC-006 on change).
3. Before each build or run, check that the private copy exists with the recorded size and modification time. A full re-hash happens on `engine verify`, in `reforgeon doctor`, and after any failed build.
4. Before any removal, check that the engine root (its own name included) and every folder down to the three per-game folders is a plain folder or absent; on Windows any reparse point counts as a link. If not, stop with `RF-IO-001` and remove nothing, so a link can never send the cleanup into another folder (BUG-018). The check is repeated right before each removal, and again before the moves that follow the build (`build/native-<GameId>`, `games/<GameId>` and `generated/<GameId>`), because the script runs in between. One check covers all the moves after the build. A swap between a check and a removal or move that follows it is **not** covered and no decision accepts it (BUG-018); when a move has to copy, that time includes the copies. Then remove any existing `games/<GameId>/disc.iso` in the engine root (removing a link name never touches its target) and create a new hard link to the private copy; if the link cannot be created, copy the private copy instead. This pre-seeded file makes the engine's stage 1 take its "already in place" branch, so it never links, unpacks or converts anything and never sees the original.
5. Pass the private copy's path as the script's source argument (the script requires the argument to exist).

Effect on risk: the worst outcome of an engine defect is a damaged private copy, which is detected by the checks above and regenerated from the original. Because the private copy is read-only, a write attempt fails loudly instead of corrupting silently. The original is not touched, not linked, not renamed, not given new attributes, and not even opened by any child process.

### 6.4 Trade-offs and rejected alternatives

| Aspect | Consequence |
| --- | --- |
| Disk space | One extra copy per distinct image (CD-sized to dual-layer DVD sizes); an extra decoded ISO for CHD sources. Mitigation: entries are removed with the library entry and by a cache clean command in `doctor`; free space is checked before copying (RF-IO-0xx) |
| Time | One sequential copy per distinct image, comparable to hashing it; amortised over rebuilds because the copy is kept |
| Link inside the data directory | Hard link requires the same volume; the cache and engine directories are siblings under the data directory so this holds by default; the fallback copy covers other layouts |
| Engine behaviour change | None needed in the fork |

Alternatives considered:

- Hand the original to the engine and rely on the engine not writing: rejected, no evidence either way for the whole engine and runtime, and the hard link removes every protection.
- Make the original read-only first: rejected, it modifies the user's file metadata.
- Use a symbolic link: rejected, writes pass through, and unprivileged creation fails on Windows without developer mode.
- Rely only on a deny-write sharing mode on the original: kept as defence in depth during the copy, rejected as the primary mitigation because it does not cover non-Windows systems or links the engine creates itself.
- Copy per build into the engine folder: rejected for cost (multi-gigabyte copy per rebuild).
- A reflink or block-clone copy: not used in the first version; it needs platform calls outside safe standard-library APIs. Revisit with the ADR in section 8.

Complementary, proposed fork change (needs maintainer approval; fixes land in the fork): make stage 1 copy instead of link, or refuse to link. The adapter keeps its mitigation regardless.

## 7. Preparing the engine

### 7.1 Steps (`prepare`)

1. Lock the engine directory (an exclusive advisory lock on a lock file; the standard library's file locking). The engine crate takes this lock without waiting: when another process holds it, the call fails at once with a generic I/O error whose detail says that the engine directory is locked (read in the code, not covered by a test). The core takes its own engine lock first and polls for it until a timeout of 10 seconds, then fails with RF-LIB-006 (tested for the lock manager). No SDD-000 code is specific to a locked engine directory; whether to register one is an open question for the owner.
2. If `.reforge-prepared.json` matches the pin and `verify` passes: return `Prepared` without network access.
3. If the network is needed and `offline` is set or `network.allow_toolchain_download` is false: RF-NET-001 (exit 50). **Known gap (D-121 a, not closed here):** this check is made only where an archive has to be fetched (`obtain`). With every archive in the cache and right, `prepare` in offline mode still starts the two scripts in step 5 and 6: neither seed check reads `offline`, a script can still download after the check passed (step 6), and nothing stops a request made by a tool a script starts. D-121 says that offline preparation is refused until this work is approved, and that afterwards it is allowed only when every file is verified and no request is possible; passing the hash checks does not show the second part. The refusal belongs to the Prepare contract of the core (or to the start of `prepare_with_scripts`) and is not made by the adapter yet.
4. Snapshot: download the pinned archive to `cache/downloads/<name>.part` through a downloader (section 7.2), verify size and SHA-256, extract into `engine/<commit>.partial/`, verify each extracted file against the recorded tree on the second pass, then rename to `engine/<commit>/`. A mismatch deletes the partial download and fails with RF-ENGINE-002.
5. Toolchain (Windows): copy each of the nine verified archives into `engine/<commit>/downloads/`, the folder where both set-up scripts look for a file saved by hand. Then check, right before the script starts, that the six portable archives are there as plain files (opened without following a link; kind, size and hash read from the same handle) with the pinned size and SHA-256; a file that is missing or is not a plain file is RF-ENGINE-001, a wrong size or hash is RF-ENGINE-002, and the script is not started, because it would download that archive itself. Then run the snapshot's portable toolchain script with the target directory inside `engine/<commit>/tools/portable`, the keep-archives option, and the host-progress option whose `@app download <done> <total>` lines are turned into `engine.download.progress` events (this is a script output mode, not the engine's graphical app). A mismatch is RF-ENGINE-002. Linux and macOS: the engine expects system tools (a C++ compiler, CMake, Ninja, Python 3, bash 4 or newer, SDL2 development files, a Vulkan or Metal driver); the program does not probe or install them: the toolchain archives are pinned for Windows only, and a refusal of `prepare` on another system with RF-ENGINE-001 is planned in EPIC-024 D-10, not yet in the code.
6. Check the three setup-stage archives the same way (a missing or damaged one stops here and the script is not started), then run the setup script with `--native-only` so that the translator tools are built and the three native libraries are unpacked from the seeded archives during preparation, not during a later build. The fetch scripts of the pinned commit use the seeded copy when they can hash it, its SHA-256 is the pinned one and they can copy it, and download otherwise. The check above refuses a missing or wrong copy, but a right copy that the script cannot hash or copy (a full disk, for example) still leads to a download. In the same way `portable.ps1` downloads when the copy it made in its own folder has the wrong hash. So **both scripts stay possible network consumers after the check passed**. Neither check reads `offline` or the download permission and neither message mentions them: they say which archive is missing or wrong and which script was not started. After the scripts all nine copies are hashed again, not only measured; a mismatch fails prepare before the record is written, so the engine is not ready. What stays possible: a program that can write in the engine folder can change a copy between the check and the moment the script reads it (the handle is closed, so nothing denies writers); what the tools the scripts start (curl, tar, PowerShell, CMake, the compilers) do on the network is not examined; and a script that downloaded something would leave the copies unchanged, so the second hash check does not show it. The check has not been proven by a real run with the network blocked (open question O-4).
7. Write `.reforge-prepared.json`; release the lock.

Build does not run these scripts itself. `scripts/port.sh` runs `setup.sh` again only when a translator tool is not executable (its line 84), and `setup.sh` fetches a library only when its file is missing (lines 32, 38 and 43). The cheap status that every build starts with refuses an engine whose three library files are missing or whose seeded archives are missing or of another size, so `setup.sh` has nothing to fetch in a build that passes it, unless one of those files changes after the status was read. A build therefore hashes nothing; a copy of the right size and a wrong hash is found by `engine verify` and by the next `prepare`, which reseeds it from the cache. For the cost, the author reports that hashing synthetic files of the real sizes (359 MB in nine files) took 0.30 s with the release build on one computer (a solid-state disk, files in the system cache; the unoptimised build took 14 s, 26 MB/s), and the three setup archives (62 MB) 0.05 s. This is one measurement with warm files, not a promise, and the review did not reproduce it; a cold cache on a slow disk is bound by the disk. Steps 4 to 6 are idempotent and resumable; every step re-checks what exists. Nothing is written outside `engine/<commit>/` and `cache/downloads/`, no registry entries, no PATH changes, no elevation.

### 7.2 Downloading without new dependencies

The allow-list contains no HTTP client or archive reader. Planned approach: run the operating system's own `curl` for downloads (restricted to HTTPS, no redirects to other schemes, `--fail`, size ceiling from the pin) and `tar` for extraction (bsdtar on Windows 10 and 11 reads zip and tar archives and rejects `..` and absolute member paths by default), with all hashing and verification done in Rust. The archives are pinned by hash, so transport trust is not relied upon. If a Rust HTTP or archive crate is preferred, that is a dependency addition subject to the project's dependency review (open question O-5).

### 7.3 `status` and `verify`

`status` reads `.reforge-prepared.json` and the file system, with no hashing: `NotPrepared`, `Partial`, `Prepared`. `verify` re-hashes the snapshot tree and kept archives, re-runs the script's check mode, checks that `eerecomp` and `vurecomp` exist, and emits one `engine.verify.result` per item; any failure is RF-ENGINE-002 or RF-ENGINE-003 and the state `Drifted`. Repair is `prepare` again (it re-extracts only what failed).

## 8. Child processes: confinement, cancellation, limits

### 8.1 Process spec

All children are started through one function from a `ProcessSpec`:

| Property | Value |
| --- | --- |
| Program and arguments | Built by the adapter; never through a shell string; paths passed as separate arguments |
| Working directory | The engine root for build (script requirement), the build directory for run |
| Environment | Cleared, then a short allow-list: system root and temp variables as the OS requires, `PATH` built from the toolchain directories only, `HOME` and temp directories pointing to a per-job scratch directory under `cache/`, `PS2APP_NO_UPDATE_CHECK=1`, `PROCESSOR_ARCHITECTURE=AMD64` (a fixed text, never the host value; only on Windows x64, because the engine's build tool reads the processor from it and links the runner correctly only when it says x86_64 or AMD64; Windows on Arm gets the value the system adds), `PS2_JOBS` from `engine.jobs`, `PS2_SCALE` from `run.scale`, `PS2_GPU_BACKEND` from `run.backend` (`dx12` or `vulkan` only, set from the typed choice and never from text, and `command()` refuses any other value; `auto` sets nothing; a run only), `REFORGEON_SETTINGS_SNAPSHOT` from `RunRequest::settings_snapshot` (a run only). The user's own `PS2_*` variables and proxy variables are not forwarded |
| Standard input | Null |
| Standard output and error | Two reader threads; lines capped at 64 KiB (excess truncated with a marker); log file capped (default 64 MiB, then truncated with a marker) |
| Windows | Creation flags for no console window and a new process group |
| Unix | A new process group (the standard library's `process_group`) |

### 8.2 Cancellation and limits

The caller sets the cancellation flag. The adapter polls it every 100 ms while waiting. On cancel, timeout or exceeded log budget it terminates the whole process tree, waits up to five seconds, then reports `Cancelled` (exit 40) or the failure. Partial per-game outputs in the engine root are left for the next build to clean (builds always start by cleaning `games/<GameId>`, `generated/<GameId>` and `build/native-<GameId>`); the build directory keeps its log and a manifest with `status: "cancelled"`.

| Mechanism | `forbid(unsafe_code)` compatible | What it gives |
| --- | --- | --- |
| Windows: tree termination through the operating system's `taskkill` with tree and force options; Unix: signal the process group through the `kill` utility | Yes (safe standard library plus a system utility) | Cancellation and timeout. No resource limits. No guarantee if the host process itself dies |
| Windows job object (kill on close, active-process and memory limits) | No: it needs foreign function calls | Cancellation that survives a crashed host, memory and process-count limits |
| Unix `setrlimit`-style limits | No (via a wrapper utility only where available) | Per-process memory and CPU ceilings |

Known limits of the safe default as implemented (EPIC-004): every program is started by absolute path from fixed trusted locations (never a `PATH` search, the working directory or an extraction destination); on Unix the group is signalled only while the leader is unreaped (`SIGTERM`, a fixed two-second grace, `SIGKILL`), so every Unix cancel costs at least two seconds; descendants that outlive a leader which exited on its own are not reached on either platform (Windows `taskkill /T` cannot find them once the leader is gone, and on Unix signalling the group of a reaped leader is refused), so the adapter stops waiting on their pipes after a bounded drain and detaches. Kill-on-close would close that gap.

Decision (Proposed): ship the safe default first, plus orphan recovery: each child's process id and start time are written to `cache/locks/<JobId>.pid.json`; on start-up core scans those records, terminates survivors that still match, and marks the job interrupted ([SDD-040](040-core.md)). Propose an ADR that allows one isolated, justified `unsafe` module (a small Windows job-object wrapper with a documented safety argument) outside the `forbid` crates, so that kill-on-close and limits become real. Until that ADR is accepted, memory limits and kill-on-close are not provided and the documentation says so. This is the one place where the project brief's "job object or equivalent" and the `forbid(unsafe_code)` rule for this crate are in tension; the draft resolves it by degrading to "equivalent" and flagging the gap.

Other limits: wall-clock timeout for build (default 60 minutes, generous against the measured one to three minutes; a configuration key would have to be added through SDD-000); free-space preflight (private copy plus a build allowance to be measured, open question O-7); `PS2_JOBS` limits compiler parallelism.

## 9. Building

### 9.1 Preconditions

Engine prepared and verified (cheap check: the preparation record, tools present); private disc ready (section 6.3); lock on the engine root held (builds are serialised per engine commit because the script shares tool build directories and logs across game names); game directory lock held by core.

### 9.2 Command

Working directory: the engine root. Program: the toolchain's bash (Windows) or the system bash (Unix). Arguments:

```text
scripts/port.sh <GameId> <private-iso> --native-only [--frames N] [--rounds N] [--no-explore] [--pnach FILE]... [--pnach-section S] [--widescreen]
```

Only options the user or settings asked for are passed; defaults stay the engine's. Patch options appear only for user-supplied files placed by the patches feature (M4), passed by absolute path inside the data directory.

### 9.3 Output parsing

Both streams are read line by line.

| Line pattern | Handling |
| --- | --- |
| `== [n/6] <title>` | Close the previous stage (`finished`), open stage `n` (`started`); `n` maps to disc, executable, translate, explore, vector-units, build; unknown `n` or a title mismatch is logged as a warning, not fatal |
| `[port] testing round R of at most M` | `Progress` for stage explore with fraction `(R-1)/M` |
| `round R: <reason>, A new entry points, C new window images` | Recorded in the manifest's exploration list; fraction `R/M` |
| `[port] ps2run exited with code C` (non-zero) | Recorded as a warning (a crashing exploration run does not by itself fail the build) |
| `boots <name>` | Boot name recorded (cross-check with identification: mismatch is a warning) |
| `PCSX2 patch files for it end in _<crc>.pnach` | Executable CRC recorded for the patches feature |
| Build tool progress `[k/N] ...` (if it reaches the output) | `Progress` for stage build; whether it appears is unverified (O-8) |
| Anything else | `Log` event, written to `build.log` |

The exit status decides success: zero is success; non-zero is failure of the stage that was open (RF-ENGINE-004 with the stage name; exit 21). A script that exits zero without printing stage 6, or without producing the executable, is RF-ENGINE-005.

### 9.4 After success: artefacts and manifest

The adapter verifies the native runner executable exists, then moves the per-game output folders (`games/<GameId>` without the disc link, `generated/<GameId>`, `build/native-<GameId>`) from the engine root into `builds/<GameId>/<BuildId>/` so that the engine root stays pristine and each build is self-contained (rename on the same volume; copy and verify if a move is impossible). Whether the relocated runner and its on-demand translation cache keep working from the new location is unverified and is the first item of the implementation spike (O-1); the fallback is to run in place and record the in-place paths in the manifest.

`build-manifest.json` (never shared; excluded from diagnostic bundles with the generated code):

```json
{
  "schema_version": 1,
  "build_id": "bld-20261128T120000Z-955a1256",
  "game_id": "SCUS-97481",
  "engine_ref": { "kind": "native-recomp", "commit": "<40 hex>", "toolchain_manifest_sha256": "<64 hex>" },
  "started_at": "2026-11-28T12:00:00Z",
  "duration_ms": 193000,
  "status": "succeeded",
  "failed_stage": null,
  "error_code": null,
  "disc": { "format": "iso", "size_bytes": 4700000000, "image_sha256": "<64 hex>" },
  "options": { "native_only": true, "frames": 3600, "rounds": 8, "explore": true, "jobs": null, "patch_set_sha256": null },
  "stages": [
    { "n": 1, "name": "disc", "status": "finished", "duration_ms": 4000 },
    { "n": 2, "name": "executable", "status": "finished", "duration_ms": 1000 }
  ],
  "exploration": {
    "rounds": [ { "round": 1, "new_entry_points": 0, "new_window_images": 0, "exit_code": 0 } ],
    "halt_reason": null
  },
  "artefacts": {
    "runner": { "path": "native/ps2run", "size_bytes": 12000000, "sha256": "<64 hex>" },
    "game_dir": "game"
  },
  "runtime_fallback": { "measured": false, "fraction": null },
  "log": { "path": "build.log", "truncated": false },
  "host": { "os": "windows", "arch": "x86_64" },
  "warnings": []
}
```

Values are illustrative. Paths are relative to the build directory. `runtime_fallback.measured` stays false until the engine exposes a counter (O-9); the compatibility record then carries `fraction: null`, never a made-up number. Build identity: `BuildId` is `bld-<UTC yyyymmddThhmmssZ>-<first 8 hex of the engine commit>` as defined in SDD-000; two builds in the same second for the same game are prevented by the game lock.

### 9.5 Logs

`build.log` is the raw merged output, capped. Engine output may contain names read from the disc and host paths; logs are treated as sensitive: they stay under `builds/` and `logs/`, diagnostic bundles include only the stage summary and a redacted tail (host paths replaced by placeholders), and nothing is uploaded ([SDD-040](040-core.md)).

## 10. Running

Command (working directory: `builds/<GameId>/<BuildId>/game`):

```text
<runner> [<elf>] --disc <private-iso> --window|--fullscreen --game-dir <game dir> --memcard <memory card> [--widescreen] [--patches <file>]
```

with `PS2_SCALE` from `run.scale`. The optional `<elf>` argument is present only when the build used a patched or pre-extracted executable, taken from facts in the manifest and cross-checked in tests against the command line the script prints at the end of a build. Full screen (`run.fullscreen`) is passed as `--fullscreen` in place of `--window` (the runner treats it as a window flag as well). The runner takes the graphics back end only from the environment variable `PS2_GPU_BACKEND`, and knows `vulkan`, `dx12` and `d3d12` only; the adapter refuses any other back end (`metal`) with `RF-ENGINE-006` before anything is made or started, and passes `dx12` or `vulkan` as `PS2_GPU_BACKEND`, from the typed choice only. `auto` sets nothing, so the runner uses its own default order, and a `PS2_GPU_BACKEND` in the user's own environment never reaches it. The tests use a fake runner, so they do not show that a back end works on real hardware. The core passes both keys from the settings (flag, game, global, default; a stored `video.window_mode` decides full screen unless a flag sets it) and `reforgeon config` no longer marks them as not applied. Evidence and sources: `docs/engine/runner-options.md`.

Behaviour: emit `RunStarted` with the process id; stream output into `logs/run-<JobId>.log` (capped); wait for exit; `RunExited { exit_code, duration_ms }`. Exit zero is success; non-zero is RF-ENGINE-006 (exit 22); termination requested by the caller is cancellation (exit 40). One run per memory card at a time (the engine allows only one user of a card file); core enforces it with the per-game lock. The runner may write beside the card (backup and quarantine copies); [SDD-040](040-core.md) accounts for them.

The runner may compile newly seen code at run time with the toolchain, so the toolchain directories stay on the run `PATH`; this is the run-time path the spike did not exercise ([spike-s1.md](../research/spike-s1.md)).

### 10.1 Run output

For `run`, standard output and standard error stream to `logs/run-<JobId>.log` and carry guest and engine text, which is untrusted. The only structured lines are the in-game menu events of [EPIC-021](../plans/021-in-game-menu.md): standard output only, reserved prefix `@@reforge-overlay` at column 0 followed by one space and one JSON object, and the per-run token of the settings snapshot. They are routed before the log budget; an accepted line is written nowhere, and a rejected line is written to the log only in a redacted form (at most 256 bytes, the token and any run of 32 or more hexadecimal characters replaced by `<redacted>`, the first 20 per run). Prefixed lines never reach the `job.log` events. Prefixed lines are capped at 1,000 per second and 1 MiB per run (a line over 4,096 bytes is counted and not parsed); beyond a cap they are drained and counted, never parsed, and the run is never ended by them. Standard error is never parsed, except for the sound device lines of section 10.2 (planned). The stage parser of section 9.3 is unchanged and applies to builds only.

In every other line, on both streams, the token is replaced by `<redacted>` before the log and the `job.log` events, and so is a first part of it (8 characters or more) at the end of a line cut at the length limit. This stops an accidental echo. It cannot stop a process that splits or encodes the token on purpose: the token is valid for one run only, and the keys it can change are limited (SDD-000 section 9.1). The `paused_ms` of the run record is never more than the duration of the run.

The snapshot `games/<GameId>/runtime-settings.json` (schema 1: the game id, a 128-bit token and the effective values with their source, no path and no game content) is written by the core before each run, created exclusively with owner-only permissions where the platform supports them, and removed when the run ends. Its absolute path reaches the runner only through the environment variable `REFORGEON_SETTINGS_SNAPSHOT`, set from the typed request field; the runner ignores it unless it supports the in-game menu. The variable name is open question O-2 of EPIC-021 until the engine fork confirms it.

### 10.2 Sound device event

Planned (maintainer decision D-090), EPIC-029 `TASK-579`. The reader of the lines, `AudioWatch` in `crates/reforgeon-engine/src/audio.rs`, exists and is tested; nothing sends the event yet. The exact line forms and limits are in `docs/engine/runner-options.md`, section "Sound".

- **The variant.** `EngineEvent::AudioDevice { state: AudioDeviceState }`, with `AudioDeviceState` = `Opened` or `Failed`. `Opened` means that an error line had one of the forms that the runner prints after SDL opens a sound device; `Failed` that it had the form the runner prints when there is none. A game can print both. Neither proves that a device was opened or is missing, or means that sound plays or can be heard. The only field is `state`: no device name, driver, rate, channel count, SDL error, path or runner line. The line itself, which can hold the device name, is not hidden by this: while the log budget lasts, it goes to `logs/run-<JobId>.log` and to the `job.log` events (level `warn`, as every standard error line) like any other line, and the event adds nothing to what they show. A device name can hold the name of a person. Those lines stay sensitive and local, like the other logs (section 9.3), and the reader and the code that sends the event never copy the line into an error, a result, a report or another log. There is no value for "not known": **no event means not known**, and an engine that does not read the lines never sends it. `EngineCapabilities` gets no flag for it.
- **When.** At most once per run, by the call that reads the line that decides it, so the first decisive line of the first 256 standard error lines wins. Only standard error is read; standard output, which carries the overlay channel, never is. A line that the log budget dropped is not read, so output that fills the budget first leaves the state not known. Every error line that reaches the reader counts towards the 256, also one that is too long, and the reader keeps only the state and a counter, never a line. The event follows the `Log` event of that same line, which still carries the line as every other line does.
- **Order.** `RunStarted`, then at most one `AudioDevice`, then `RunExited` when the run sends it. The adapter guarantees it for `NativeRecompEngine`: the supervisor calls the line callback only from the loop that runs after the start callback and before `supervise` returns, and `RunExited` is sent after `supervise` returns, so a line is never read after `RunExited`; lines that were not yet taken when the loop ended (a cancellation, a descendant that holds the pipes past the two second drain) are never read. A run can also end with no `RunExited` (a failed start, or a failure to write the log); then the event, if any, is the last one of the run. A game can print a line that looks the same, so the event is a hint, not a proof. Another engine is not trusted to keep this order: the core checks it again (SDD-040).
- **Cases.** Cancelled: an event decided before the supervisor saw the cancellation stays, later lines are not read, and `RunExited` follows as before. Failed start: no process and no lines, so no event. Crash or non-zero exit: an event decided before it stays, and the outcome of the run is not changed by it. The runner prints no such line in a run without a window, so there is no event unless other text in the error stream looks the same. `Failed` never fails a run, and `RunOutcome`, exit codes and error codes are not changed.
- **Conformance.** `engine_contract_tests` (section 16) accepts a run with zero or one `AudioDevice`; with one it must be after `RunStarted` and before `RunExited`; two, or one outside that place, is a failure. The existing check that `RunStarted` comes first and `RunExited` last stays. A generic check cannot require the event, because another engine may not read the lines; the tests of `NativeRecompEngine` with the fake runner require it (below).
- **Tests of the code.** With the fake runner (`audio-lines` mode of the test support): `opened` and `failed` give one event of that state, after the `Log` event of the same line; no line, a line only on standard output, a line that is close to a decisive form but not exact, a decisive line after the first 256 standard error lines or after the log budget ended, and a line over 512 bytes give none; a game line with exactly a decisive form gives the event, which shows why it is only a hint; a second decisive line, of the same or of the other state, gives none; a run that is cancelled before the lines, a failed start and a non-zero exit keep their results and send no event that was not decided. A fake engine that sends two events, or one outside its place, is failed by the conformance check. With such an engine, the core follows the rules of SDD-040: of the events sent in the right place it passes on only the first, and it drops one sent before `RunStarted`, after the overlay output ended, after `RunExited` or in a job that is not a run. An early event does not use up the one allowed event, and a second `RunStarted` allows no new one. The same test sends the events from several threads. The event and its JSON hold only the fields of SDD-000.
- **Type for the later code.** `AudioWatch::observe` returns `Option<AudioState>` and `AudioState` has `Unknown`, so the type could give an event that says not known. The smallest change: rename the type `AudioState` to `AudioDeviceState` with only `Opened` and `Failed`, and let `observe` and `AudioWatch::state()` return `Option<AudioDeviceState>`, where `None` is not known. `AudioState` has no other user, so no second type and no conversion are needed.

## 11. What is never used

| Item | Rule |
| --- | --- |
| The engine's graphical app and its launcher scripts | Never started |
| Self-update | `PS2APP_NO_UPDATE_CHECK=1` always set; no update flow invoked |
| Automatic lookup of community patches on a third-party server (sends serial and executable CRC) | Never; only user-supplied patch files are passed, and online lookup is a separate, opt-in, per-game feature outside this crate |
| Browser (web) build, Emscripten SDK, cloning of its SDK | Never; `--native-only` always |
| System-wide dependency installers shipped in the engine (package-manager based bootstrap) | Never; no administrator rights are ever requested |
| Static file server script and any network listener | Never |
| The user's `PS2_*` environment | Not forwarded |

## 12. Failure modes and error codes

Codes are registered in SDD-000. Exit codes follow the project brief.

| Code | Situation | Exit |
| --- | --- | --- |
| RF-ENGINE-001 | Engine not prepared: no preparation record, a record that is invalid or stale, a tree that no longer matches its record, or no trusted location for a helper program | 20 |
| RF-ENGINE-002 | A downloaded archive (the snapshot or a toolchain archive) failed its SHA-256 check in `prepare`, or `verify` found a prepared file that does not match its recorded hash | 20 |
| RF-ENGINE-003 | Unpacking a toolchain archive failed | 20 |
| RF-ENGINE-004 | Build failed in stage `n` (non-zero exit of the script) | 21 |
| RF-ENGINE-005 | The script exited with zero but stage 6 or the runner executable is missing, or it printed no outputs; also a `build-manifest.json` that is missing or malformed when a build is read | 21 |
| RF-ENGINE-006 | Runner could not be started, or exited with a non-zero status | 22 |
| RF-ENGINE-007 | A child process (a build, a run or a preparation script) exceeded the wall-clock time or the output size limit and was terminated; memory and disk limits are not enforced (section 8) | 22 when a run is stopped, 21 otherwise (by the kind of the job). Today the engine starts a run with no wall-clock limit and truncates its log instead of stopping it, so a real run is not stopped at a limit; the 22 is the value the core gives if one ever is |
| RF-ENGINE-008 | Unknown engine kind, a commit with no pin, a prepared commit that differs from the requested one, or a built-in pin file that is not valid; also two commits that share the same 12-digit engine folder name | 20 |
| RF-ENGINE-009 | Private disc copy missing, changed, not read-only or outside the cache directory (a build makes a new copy first where the old one cannot be reused) | 30 |
| no code | A tool listed in the record is missing: no error is raised; `status` reports the tools as not ok and the state stays `Prepared` (tested for the file check; no tool is run) | none |
| no code | Required system tool missing (Unix) or bash/Python too old: the program does not check this; open question | none |
| no code | Engine path too long or unsuitable (Windows): the program does not check this; open question | none |
| no code | Exploration run exited abnormally: recorded as a warning in the build result; it does not fail the build | none (0) |
| no code | Cancelled: not an error and has no code (SDD-000 section 8.2, rule 4); the command ends with exit 40 | 40 |
| RF-NET-001 | Network needed but disabled (offline or setting) | 50 |
| RF-NET-002 | Download failed or incomplete | 1 |
| RF-IO-xxx | Out of disk space, permission denied in the data directory | 30 |

The `RF-ENGINE-001` to `RF-ENGINE-009` rows follow SDD-000 and the code of `reforgeon-engine`; the older numbers `RF-ENGINE-010` to `-013`, `-020`, `-021`, `-030` and `-040` of earlier drafts are not codes of the program and are not reused. A row without a code and an exit of "none" describes something the program does not report as an error. An operating system without a pinned toolchain is planned to be `RF-ENGINE-001` (EPIC-024 D-10, not yet in the code); the launcher also checks it before any request (SDD-040 `simple_support`).

Every failure event carries the code, the stage if any, and the last 20 log lines (redacted) in the human output; the full log stays in the build directory.

## 13. Adding a second engine

A second engine, for example the later own Rust engine, implements `Engine`, adds a pin file under a new `kind`, and registers in `engine_for`. The contract a second engine must satisfy: never receive the original image (the caller passes `PrivateDisc`); prepare without system-wide changes; build with stage events, a log and a manifest in the same shape; run with the same request type; honour the cancellation flag and the process-spec rules; never use the network at build or run time except where an opt-in is carried in the request. Differences are expressed in `EngineCapabilities` (for example whether it measures the run-time fallback fraction) and in engine-specific options carried in typed option structs, not in free-form maps. An in-process engine (the own-engine crates are planned and may need isolated `unsafe` under their own ADR) implements the same trait without child processes; the process-spec section then does not apply to it. A conformance test suite parameterised over `Engine` implementations is the gate for any new engine (section 16). The engine directory name is keyed on the commit; engines of different kinds must use identifiers that cannot collide (open question O-11).

## 14. Security considerations

- Supply chain: every downloaded byte is verified against a pin compiled into the program; the engine commit cannot be changed from configuration; archives are never executed or extracted before verification; extraction is confined to `engine/<commit>.partial/`.
- Confinement: no administrator rights; per-job scratch `HOME` and temp directories; scrubbed environment; no shell strings; arguments are separate; the game name passed to the script is a validated `GameId` (letters, digits, hyphen), so the script's folder deletion cannot be steered.
- Hostile native code: the exploration runs and the built game execute code translated from the disc. The safe default offers tree termination and a timeout only; stronger isolation (job-object limits, restricted tokens, Landlock, bubblewrap) is tracked in [security.md](../research/security.md) and the proposed ADR in section 8; the adapter's `ProcessSpec` is the single place to add it.
- Disc protection: section 6.
- Privacy: no telemetry, no update check, no patch lookup; logs are local and treated as sensitive; generated code and executables never leave `builds/` and are excluded from diagnostic bundles ([ADR-0001](../adrs/0001-project-license.md) covers the licence side).
- Licence boundary: the engine is a separate process and a separate licensed work (MIT); this crate links no engine code.

## 15. Performance considerations

- The build is the engine's work; the adapter adds a cached private copy (first import only), a file-tree hash at prepare time, and line parsing. The reference expectation is the five-minute build target on the reference hardware (the spike measured 59 to 193 seconds for three titles, [spike-s1.md](../research/spike-s1.md)).
- Reader threads use bounded buffers; log writing is buffered; progress events are throttled to at most ten per second per stage (terminal events are never dropped).
- `PS2_JOBS` bounds compiler parallelism; the default is the engine's own.
- Cleaning the three per-game folders at the start of each build trades a few seconds for correctness (no stale objects from a different disc revision).

## 16. Test strategy

No retail data. The adapter is tested against a fake engine.

| Fixture or double | Purpose |
| --- | --- |
| `FakeEngineRoot` | A synthetic engine directory with a tiny script or test binary that prints the six stage lines, the round lines and a play line; modes: success, fail in stage 3, hang, flood of output, output with huge lines, exit zero without artefacts, writes into its disc argument |
| Synthetic ISO | From [SDD-010](010-disc.md) test support |
| Fake download source | A local file server or file URL serving small archives, with matching and non-matching hashes |

Tests:

- Stage parser: table-driven over real-looking output, fragments split across reads, Windows line endings, unknown stage numbers.
- Command builder: every generated command line is asserted to contain no path outside the data directory and never the original image path (the disc-protection invariant), for ISO and CHD inputs.
- Disc protection end to end: run the fake engine in the mode that tries to write through `disc.iso`; assert the original's content hash, size and modification time are unchanged and the build reports RF-ENGINE-009 or a stage failure, never success with a modified original.
- Cancellation: cancel during each stage; assert the whole fake process tree is gone within the grace period on Windows and Unix CI runners; timeout and log-cap behaviour.
- Environment scrub: the fake engine dumps its environment; assert no inherited variables beyond the allow-list.
- Prepare and verify: matching and mismatching hashes; interrupted download resumed; partial directory never renamed on failure; offline refusal (exit 50 path).
- Manifest: golden file for the fake build; schema version present.
- Conformance suite: a function `engine_contract_tests<E: Engine>(factory)` runs the same scenarios against `NativeRecompEngine` (with the fake root) and, later, any other engine. For a run, it also checks the rule of section 10.2 for `AudioDevice` (planned).
- Real-engine smoke (local only, never in CI): the maintainers run prepare and a build on their own discs and record results as aggregates, as in the spike.

## 17. Open questions

| Id | Question | Why it matters |
| --- | --- | --- |
| O-1 | Does the runner and its run-time translation cache work after the build folders are relocated into `builds/<GameId>/<BuildId>/`? | Decides move versus run-in-place; first implementation spike |
| O-2 | Directory naming with a 12-digit commit prefix and the effect of path length on the engine's compiler and build tool; behaviour with spaces or non-ASCII characters in the data path | Windows path limits; the engine's own guide advises short folders |
| O-3 | CHD decode in Rust versus the engine's native unpacker: speed and memory | Decides who decodes CHD |
| O-4 | Pins and verification inside the engine's fetch scripts for the native libraries and shader compiler. The pins in the scripts equal ours and the scripts verify them (drift test); `prepare` now refuses to start a script whose seeded archive is missing or wrong. Still open: a real run with the network blocked after the downloads (not done), what the tools the scripts start do themselves, and the swap between the check and the script | Network and supply-chain surface of `prepare` |
| O-5 | Operating-system `curl` and `tar` versus an HTTP and archive crate | Dependency review; availability on all three platforms |
| O-6 | Does the runner ever open the disc for writing? (Read-only private copy makes this fail loudly.) | Validates the mitigation |
| O-7 | Disk-space allowance for a build and for the cache | Preflight check threshold |
| O-8 | Do build-tool progress lines reach the script's output? | In-stage progress for stage 6 |
| O-9 | How to measure the share of executed code that came from the run-time fallback (counter in the runner, or count of run-time artefacts) | Required field of every compatibility level record |
| O-10 | Where quick saves are written (the equivalents of `run.backend` and `run.fullscreen` are answered in section 10) | Settings and saves features |
| O-11 | Whether directory names under `engine/` should carry the engine kind | Collision-free second engine |
| O-12 | ADR for the isolated `unsafe` job-object module (Proposed, section 8) | Kill-on-close and memory limits |
