# SDD-040: Application logic (`reforgeon-core`)

> **Note of 2026-12-22:** the external engine and `reforgeon-engine` were removed (ADR-0021, ADR-0022). What this document says about engine preparation, its lock, its jobs and the private copy of the disc image no longer applies. A build packages the prebuilt player; see [SDD-000](000-shared-definitions.md), which is up to date.


## Summary

- Status: Proposed. Nothing in this document is implemented; every interface is planned.
- `reforgeon-core` is the single application layer under both the CLI and the future GUI. It owns the library, the job scheduler, settings (global and per game), saves, patches and mods management, compatibility report generation, and the storage layout of the data directory.
- Per-game files (`identity.json`, `analysis.json`, `settings.toml`, reports) are the source of truth; `library.json` is a derived index that can be rebuilt after damage.
- Concurrency uses plain threads, channels and advisory file locks (no async runtime): one heavy job at a time, light jobs in parallel, one active run per game, and cross-process safety between a CLI and a GUI on the same data directory.
- Every file written is replaced atomically (temporary file, flush, rename), carries `schema_version`, and migrates forward through tested, reversible-by-backup steps.
- Core depends on `reforgeon-disc`, `reforgeon-analysis` and `reforgeon-engine`, and re-exports what the CLI and GUI need so that they depend on core only.
- Shared names (`GameId`, `JobId`, states, levels, events, error codes) are defined in [SDD-000](000-shared-definitions.md). Requirement areas: FR-LIB, FR-IMPORT, FR-RECOMP, FR-RUN, FR-COMPAT, FR-SET, FR-SAVE, FR-CHEAT, FR-MOD, FR-CLI, NFR-SEC, NFR-PRIV, NFR-PERF.

## 1. Purpose and scope

### 1.1 Purpose

Hold all behaviour that is not specific to a disc format, an executable format, an engine or a user interface: what is in the library, what each game's state is, which jobs run and in what order, which settings apply, where files live, and how they survive crashes. A command-line invocation and a GUI action are two callers of the same functions.

### 1.2 In scope

- Library store and game state machine (milestones M1, M2).
- Job scheduler: kinds `identify`, `analyze`, `engine-prepare`, `build`, `run`, `report`, `scan`; states; events; cancellation; recovery.
- Settings: global `config.toml`, per-game `settings.toml`, precedence with environment and command-line overrides (M2).
- Saves management for memory cards and quick saves (M3).
- Patches (cheats and patch files) and mods management: storage, validation, enablement; application is done through the engine at build or run time (M4, M5).
- Compatibility report generation, `.json` and `.md` (M1).
- Storage layout, locking, atomic writes, schema versions and migration.

### 1.3 Out of scope

- Disc parsing ([SDD-010](010-disc.md)), executable analysis ([SDD-020](020-analysis.md)), engine invocation ([SDD-030](030-engine-adapter.md)).
- User interface and command parsing ([SDD-050](050-cli.md); the GUI has its own design gate).
- Online patch lookup client and any other network service: only the hook (`PatchProvider`) and the opt-in rules are defined here.
- Per-game logic: none exists in core; per-game data is data files under the game's directory.

## 2. Requirements covered

| Area | Obligation |
| --- | --- |
| FR-LIB | Add, list, show, remove games; derive state; keep the index consistent |
| FR-IMPORT | Orchestrate identify, private copy and library admission |
| FR-RECOMP | Schedule engine preparation and builds; keep build records |
| FR-RUN | Start runs on a chosen build; one run per game |
| FR-COMPAT | Compatibility levels with evidence, engine reference and fallback fraction; reports |
| FR-SET | Global and per-game settings with validation and precedence |
| FR-SAVE | List, back up, export, import, restore memory cards and quick saves |
| FR-CHEAT | Store and enable user-supplied patch files; opt-in lookup rules |
| FR-MOD | Install, validate, enable and disable mods (data replacement, memory patches) |
| FR-CLI | Provide every operation the CLI exposes |
| NFR-SEC | Atomic writes; confinement of paths; no code execution from user files |
| NFR-PRIV | No telemetry; reports and bundles exclude game content and host paths |
| NFR-PERF | Fast listing and start-up with many games |

## 3. Design overview

```text
CLI / GUI
   |  (only dependency: reforgeon-core)
   v
Core facade ---- Library store ---- GameDir files (identity, analysis, settings, reports)
   |                |
   |                +-- Settings resolver (defaults < config.toml < settings.toml < env < flags)
   +-- Scheduler ---+-- Event bus --> subscribers (renderers, log file)
   |      |
   |      +-- workers --> reforgeon-disc / reforgeon-analysis / reforgeon-engine
   +-- Saves, Patches, Mods managers
   +-- Report generator
   +-- Storage (DataDir, atomic writer, locks, migrations)
```

Candidate dependencies (from the project allow-list; each addition subject to the project's dependency review): `serde`, `serde_json`, `toml`, `thiserror`, `ulid` (job identifiers), `sha2` (patch and mod content hashes). Timestamps use the standard library's system time with a small own UTC formatter; no date-time crate is requested.

### 3.1 Facade

```rust
// planned: reforgeon-core public API (types named in SDD-000 are not redefined here)

pub struct Core { /* data dir, config, library, scheduler, event bus */ }

impl Core {
    pub fn open(opts: CoreOptions) -> Result<Core, CoreError>;      // runs start-up recovery (section 9.5)
    pub fn data_dir(&self) -> &DataDir;
    pub fn subscribe(&self, filter: EventFilter) -> Subscription;   // std channel receiver

    // identity and library
    pub fn identify(&self, image: &Path) -> Result<IdentifyResult, CoreError>;          // inline, cancellable
    pub fn library_add(&self, path: &Path, opts: AddOptions) -> Result<Vec<GameSummary>, CoreError>;
    pub fn library_list(&self, filter: &GameFilter) -> Result<Vec<GameSummary>, CoreError>;
    pub fn library_show(&self, id: &GameId) -> Result<GameDetail, CoreError>;
    pub fn library_remove(&self, id: &GameId, scope: RemoveScope) -> Result<RemoveReport, CoreError>;

    // jobs
    pub fn submit(&self, req: JobRequest) -> Result<JobHandle, CoreError>;
    pub fn cancel(&self, job: &JobId) -> Result<(), CoreError>;
    pub fn job(&self, job: &JobId) -> Result<JobRecord, CoreError>;

    // settings
    pub fn config_get(&self, key: &str, game: Option<&GameId>) -> Result<ResolvedValue, CoreError>;
    pub fn config_set(&self, key: &str, value: &str, game: Option<&GameId>) -> Result<(), CoreError>;
    pub fn config_list(&self, game: Option<&GameId>) -> Result<Vec<ResolvedValue>, CoreError>;

    // saves, patches, mods, reports
    pub fn saves(&self) -> SavesApi<'_>;
    pub fn patches(&self) -> PatchesApi<'_>;
    pub fn mods(&self) -> ModsApi<'_>;
    pub fn report(&self, id: &GameId, opts: ReportOptions) -> Result<ReportPaths, CoreError>;

    // simple build flow (EPIC-025)
    pub fn simple_support(&self) -> Support;                                            // no I/O; Windows x86-64 only today
    pub fn simple_plan(&self, image: &Path) -> Result<SimplePlan, CoreError>;           // no network, no job
    pub fn simple_check_output(&self, parent: &Path, image_bytes: u64) -> Result<OutputCheck, CoreError>;
    pub fn simple_build(&self, req: SimpleRequest) -> Result<JobHandle, CoreError>;     // job `simple-build`

    pub fn doctor(&self, opts: DoctorOptions) -> Result<DoctorReport, CoreError>;
}

pub enum JobRequest {
    Identify { image: PathBuf },
    Analyze { game: GameId },
    EnginePrepare,
    Build { game: GameId, opts: BuildOptions },
    Run { game: GameId, build: Option<BuildId> },
    Report { game: GameId, opts: ReportOptions },
    SimpleBuild { request: SimpleRequest },
}
```

`Core` re-exports the types the front ends use (`GameId`, `BuildId`, `EngineRef`, event and error types) so that the CLI and GUI do not depend on the lower crates.

### 3.2 Types and result of the simple flow

```text
Support { Available, UnavailableOnThisSystem }
OutputCheck { folder, free_bytes (optional), needed_bytes, synced_online }
DownloadConsent { NotGiven, Given }   Given allows one run to download; it never overrides offline mode
SimpleRequest { image, output_parent, download }
DownloadItem { name, file, host, size_bytes, cached }
DownloadBlock { OfflineFlag, Configuration }
EngineNeed { Ready, Download { items, remaining_bytes, installed_estimate_bytes }, NotConfigured, UnsupportedSystem }
SimplePlan { engine, blocked (optional), space }
SpaceReport { needed_bytes, free_bytes (optional), drive, estimate_is_partial }

`simple-result` (job result, schema_version 1): game_id, build_id, output_dir (absolute path; redacted in reports),
folder_name, bytes, files, elapsed_ms, start_file, synced_online, leftover (name or null), warnings (fixed sentences),
phases (list of { phase, status, duration_ms }).
```

Behaviour, in one list: `simple_plan` and `simple_support` never open a connection; `simple_build` without `DownloadConsent::Given` on an unprepared engine fails with `RF-NET-004` before any request; offline mode fails with `RF-NET-001` whatever the consent; the phases are `prepare`, `read`, `check`, `build`, `save`; an existing `RF-LIB-002` (already added) continues; nothing in the chosen folder is replaced or deleted and the only deletion is the job's own staging folder (EPIC-025 section 6.3).

## 4. Storage layout and atomic writes

### 4.1 Layout

Data directory resolution: `--data-dir`, then `REFORGEON_DATA_DIR`, then the platform default (`%LOCALAPPDATA%\reforgeon`, `$XDG_DATA_HOME/reforgeon`, `~/Library/Application Support/reforgeon`). Both programs choose the directory through `reforgeon_core::data_dir::resolve`. An explicit `--data-dir` or `REFORGEON_DATA_DIR` is used as given and never migrated. For the default location only, when `reforgeon` does not exist and the old `ps2-reforge` does, the old directory is renamed (never copied, never deleted; a link or reparse point is refused; if the rename fails the old directory keeps being used and the reason is reported; if both exist the new one wins and `doctor` reports the old one). Stored absolute paths that point into the old directory (`image_path` of `library.json`, `paths.library_dirs` of `config.toml`) are rewritten with the atomic writer; a marker file inside the directory lets the next start finish an interrupted migration. Programs that start together take turns through the lock file `.reforgeon-migration.lock` next to both directories, removed when the migration is done; a program that keeps the old directory holds it shared until it exits, so the directory is not renamed under it. A job lock held inside the old directory (also by an older version) stops the migration until the next start. An older version that is open but idle holds no lock and cannot be detected, so it must be closed first. The toolchain that the engine's own scripts installed holds absolute paths of the old location, which the migration cannot rewrite, so after the migration every engine counts as not prepared. Before the rename, the marker gets a list: the name of each directory directly under `engine/` that has a preparation record, and the SHA-256 of that record. A marker left by an earlier attempt is replaced, and the list does not change after the rename. If `engine/`, an engine directory or a record is a link, a reparse point or unreadable, nothing is renamed, the old directory keeps being used and the reason is reported. After the rename, in the same locked step and after the stored paths, the record of each listed engine is set aside: it is renamed with the suffix `.before-migration`, never deleted, and replaces an earlier file of that name. This happens only while the content of the record is the listed one. A new record holds the second of its preparation, so an engine that the user prepares again is never reset, also when the marker stays for another reason; file times and sizes are never used. A link found after the rename is not followed. If a record cannot be changed, or a job holds a lock in the data directory, the marker stays, the next start tries again, and the notice says so. If the list cannot be used, nothing is reset, and the marker stays while any engine has a record; after preparing the engine again, the marker file can be deleted by hand. While the marker is there and a listed engine was reset and not prepared again, the notice of every start, also of the start that finishes the migration, says to prepare the engine again before the next build and that games built before may have to be built again; it repeats no path. Build and run refuse an engine without its record. `engine prepare` replaces such an engine directory, in its final location, from the verified archives of `cache/downloads` (offline when they are all there). This removes the runners built in place in it and what a run wrote beside them (recorded vector programs, drawing pipelines, live-compiled libraries, discovered entries and overlays); building or playing makes them again. Memory cards, their backups, save states, reports, logs and key settings are in `games/<GameId>/saves/`, outside it. When the migration is undone by hand, the engine stays not prepared: prepare it again with the old version. Residual: a link planted, or a record replaced, between the check and the rename of a record is not detected. Layout from the project brief, with the sub-structure core adds inside the free-form folders:

```text
config.toml
library.json
games/<GameId>/identity.json
games/<GameId>/analysis.json
games/<GameId>/settings.toml
games/<GameId>/saves/
games/<GameId>/patches/
games/<GameId>/mods/<mod-id>/mod.toml
games/<GameId>/reports/report-<UTC>.json, .md, runs.jsonl
engine/<commit>/
builds/<GameId>/<BuildId>/
cache/disc/ cache/downloads/ cache/locks/ cache/scratch/<JobId>/
logs/reforgeon-<date>.log, logs/<JobId>.jsonl, logs/run-<JobId>.log
diagnostics/
```

Rules: a `GameId` is validated against `^[A-Z]{4}-[0-9]{5}$` before it is ever used as a directory name; no user-provided string is joined to a path without confinement checks (section 12). On Unix the data directory is created with mode `0700`; on Windows the default location is already user-private.

### 4.2 Atomic write protocol

Every file core writes (JSON or TOML) uses one function:

1. Serialise to memory; validate by parsing it back.
2. Create `<dir>/.<name>.tmp-<pid>-<n>` (process id and a per-process counter, as implemented) with exclusive creation; write; flush; `sync_all`.
3. Keep the previous generation: replace `<name>.bak` with the current file (hard link or copy), skipped for logs.
4. Rename the temporary file over the target (replace semantics; the standard library's rename replaces existing files on both Windows and Unix).
5. On Unix, open the directory and `sync_all` it. On Windows directory flushing is not available through safe APIs; the residual window is documented.

A reader sees either the old or the new file, never a partial one. Start-up recovery deletes temporary files older than one minute whose owner lock is not held.

A reader of a stored JSON file (`read_regular_capped`) takes no lock. It looks at the path (a link, a reparse point or a file that is not regular is refused), opens it, and checks that the handle is the file it looked at (device and inode on Unix). A rename between the two looks is a normal replacement, not corruption: the reader looks again from the start, at most four times and without waiting, and reads the file of the try that agreed. A file that changed on every try is reported as `RF-IO-001` ("stored file changed while it was read"), never as `RF-LIB-003`. A failure to look at a file that is not "not found" is an error, never an absent file: no reader starts from an empty default and writes it back because of it. A broken link is there, not absent. Only a file shown to be corrupt is repaired: the recovery of `library.json` applies the same rules again once it holds the library lock, and changes nothing when the index, its backup or an identity file cannot be read, or when the index is newer. Its replacement is complete before the old file is moved aside, and the old file goes back when the write fails. Save backups are not deleted for the retention limit while that limit cannot be read.

### 4.3 Schema versions and migration

Every JSON and TOML file has an integer `schema_version` at top level.

- Reader policy: version equal to current: read; lower: migrate in memory through a chain of pure functions `vN -> vN+1`, and when the file is next written, first copy the old file to `<name>.v<N>.bak`; higher: refuse to modify and report RF-CFG or RF-LIB (code by file type) saying the data was written by a newer version, leaving it untouched (read-only access to what is understood may still be allowed).
- Unknown fields are preserved on rewrite within the same version (serde flattened map), so older and newer builds can share a directory across a minor change.
- Migrations are tested with frozen fixture files per historical version (section 14).
- Comments in `config.toml` are not preserved by a rewrite (the allow-listed TOML crate parses to a table); a user-facing note in the file header says so. Whether to add a format-preserving editor is an open question (O-5).

## 5. Library store

### 5.1 Records

`games/<GameId>/identity.json` (from [SDD-010](010-disc.md)) is authoritative for identity. `library.json` is an index for fast listing:

```json
{
  "schema_version": 1,
  "games": [
    {
      "game_id": "SCUS-97481",
      "title": "SCUS-97481",
      "image": { "path": "D:\\games\\gow2.iso", "format": "iso", "size_bytes": 4700000000,
                 "modified": "2026-10-01T09:00:00Z", "sha256": "<64 hex digits>" },
      "added_at": "2026-11-28T12:00:00Z",
      "stored_state": "imported",
      "compat": { "level": "C3", "mode": "measured", "engine_ref": { "kind": "native-recomp", "commit": "<40 hex>", "toolchain_manifest_sha256": "<64 hex>" },
                  "fallback_fraction": null, "recorded_at": "2026-11-28T12:05:00Z" },
      "last_build": "bld-20261128T120000Z-955a1256",
      "latest_report": "report-20261128T121000Z"
    }
  ]
}
```

Values are illustrative. The image path is the user's location of the image; it is never used for writing. Rebuilding the index scans `games/*/identity.json` and per-game records; image paths that cannot be recovered are marked missing and the user is asked to re-add the image.

### 5.2 Admission

`library_add(path)`: for a file, run identify (without the hash cache if the file changed), compute the hash, check duplicates, write `identity.json`, update the index, create the game directory with its sub-folders. For a directory: scan it (non-recursive by default; a recursive option bounded by depth 4 and 10,000 files) for files whose content sniffs as ISO or CHD (extension is only a prefilter) and add each. Configured `paths.library_dirs` are scanned by the GUI and by an explicit scan call, never silently by the CLI.

Duplicates: same hash and same `GameId`: update the stored path (relocation). Same `GameId`, different hash: refused with RF-LIB-003 (a different dump of the same serial) unless the existing entry is removed first. Same hash, different `GameId` cannot happen (identity is derived from content).

The hash is cached by (path, size, modification time); an unchanged triple skips re-hashing. A mismatch on a later use (build, copy) triggers re-hashing and RF-LIB-007 if the content no longer matches the recorded hash. As implemented (EPIC-007): the private copy is verified against the recorded hash from the bytes actually exported (an ISO through the hash taken while writing the copy, a CHD through a private temporary copy that is hashed and then exported), so a file swapped with the same size and time is refused.

### 5.3 Removal

`library_remove(id, scope)` never deletes the user's image. Scopes:

| Scope | Removes |
| --- | --- |
| `Entry` (default) | Library entry, `analysis.json`, builds, the private disc copy if no other entry uses it, reports older than the latest |
| `Everything` | The above plus saves, patches, mods, settings and reports; requires explicit confirmation (a flag in the CLI; a dialog in the GUI) |

Removal refuses while a job or run for the game is active (RF-LIB-004).

### 5.4 Game state machine

Persisted state (`stored_state`) is one of `imported`, `analysis-pending`, `build-failed`, `built`, `playable`, `experimental`, `unsupported`. Transient states (`analyzing`, `building`, `running`) and `update-available` are computed, so a crash can never leave a game stuck in them.

```rust
// planned: pure function, table-tested
pub fn derive_state(stored: StoredState, active: &[ActiveJob], engine: &EngineStatus,
                    last_build: Option<&BuildSummary>) -> GameState;
```

| From | Event | To |
| --- | --- | --- |
| (none) | admission | `imported` |
| `imported` | analysis requested | `analysis-pending` (while queued), `analyzing` (derived while running) |
| any with build | build job queued or running | `building` (derived) |
| any | build succeeded | `built` |
| any | build failed | `build-failed` |
| `built` | level C4 or higher attested or measured with the current engine | `playable` or `experimental` (see below) |
| any | marked by the maintainers' data or the user as not working | `unsupported` |
| any with build | run job running | `running` (derived) |
| `built`, `playable`, `experimental` | engine reference of the build differs from the prepared engine | `update-available` (derived, informational) |

`playable` means level C6 or higher recorded; `experimental` means C4 or C5 recorded; both with the engine reference of the record. These are labels over evidence, not promises. A build made with one engine reference never counts as evidence for another.

### 5.5 Compatibility levels and evidence

Levels C0 to C9 are as defined in SDD-000. Evidence rules:

| Level | Source | Mode |
| --- | --- | --- |
| C1 | `identity.json` valid | measured |
| C2 | `analysis.json` with `evidence.satisfied` true | measured |
| C3 | A build manifest with `status: succeeded` for the engine reference | measured |
| C4 to C9 | Human observation, or a later automated harness (EPIC-014) | attested (this draft) |

Each level record carries `mode` (`measured` or `attested`), the engine reference, `fallback_fraction` (a number or `null` when not measured; a fallback to an emulator never counts as success) and a timestamp. Attestation is recorded through the report command with an explicit level and a free-text note; the generated report states "attested by the user, not measured". Whether and how to automate C4 (first non-black frame) is an open question (O-3).

## 6. Job scheduler

### 6.1 Model

A job is a unit of work with a `JobId`, a kind, optional `GameId`, and a state in `queued`, `running`, `succeeded`, `failed`, `cancelled`. The scheduler owns a bounded set of worker threads and a first-in-first-out queue per class.

| Class | Kinds | Concurrency |
| --- | --- | --- |
| Heavy | `engine-prepare`, `build`, `simple-build` | One at a time across the whole data directory (CPU, disk, and the engine root are exclusive) |
| Light | `identify`, `analyze`, `report`, `scan` | Up to two at a time; never for the same game as a heavy job on that game. A `scan` holds one Light slot for its whole length (EPIC-009 D-13) |
| Interactive | `run` | One per game; may overlap with other games' jobs; starting a run does not wait for heavy jobs of other games |

Within a game, `build` and `run` exclude each other in this draft (open question O-2).

### 6.2 Lifecycle and events

`submit` validates the request (game exists, preconditions), allocates `job-<ULID>`, appends to the queue and returns a handle. Workers emit `job.started`, then `job.progress` and `job.log`, then exactly one of `job.finished` or `job.failed`. Stage and engine events from [SDD-030](030-engine-adapter.md) are mapped to `build.stage`, `engine.download.progress`, `engine.verify.result`, `run.started`, `run.exited`. Event payload definitions are in SDD-000.

The sound device event is planned (maintainer decision D-090). The core maps `EngineEvent::AudioDevice` to `run.audio_device` with the `build_id` of the run, as it does for `run.started`. SDD-000 promises the order and at most one event, and no engine is trusted to keep either, so the core enforces both:

- Only a `run` job accepts the event. It accepts it from the first `RunStarted` until the first of these: it passed one on, the overlay output ended (`overlay_finished`), or `RunExited` arrived. Any other event is dropped without an error, also in a build or prepare job, which has no `build_id` for it. An early event does not use up the one allowed event. A second `RunStarted` does not allow another one.
- `EngineEventSink::emit` takes `&self` and can be called from several threads. One lock therefore covers both the state change and the sending of `run.started`, `run.audio_device`, `run.overlay_dropped` and `run.exited`. A flag that is only atomic is not enough, because another thread could send an event between the check and the send.
- A dropped event is not logged: a bad engine could send any number of them.

Nothing is stored: the run result (`build_id`, `exit_code`, `duration_ms`), `runs.jsonl` and the game state are unchanged, and the event is kept only in the job's `logs/<JobId>.jsonl` with every other event. A failed device does not fail the run and moves no state. No event means that the state is not known. A new stored or public result field for it (for example `audio` in the run result) is not added; it would be a change to the run result and needs its own decision.

`engine_verify` emits one `engine.verify.result` per item and then fails with `RF-ENGINE-002` when any item does not match, so the job ends in `job.failed`; a successful verification returns `{"ok": true, "mismatches": []}`.

Delivery: an event bus fans events out to subscribers over standard channels. Progress events are coalesced per job (at most ten per second) and may be dropped for slow subscribers; lifecycle events are never dropped (the bus blocks the producer for a bounded time, then records the subscriber as lagging). Every job also writes its events to `logs/<JobId>.jsonl`.

### 6.3 Cancellation

`cancel(job)`: a queued job moves to `cancelled` immediately; a running job has its cancellation flag set; workers pass the flag to the lower crates (hash loop, sweep, engine child supervision) and finish with `cancelled` (exit code 40 in the CLI). Cross-process cancellation (for example a GUI cancelling a CLI-started job) uses a marker file `cache/locks/<JobId>.cancel` polled by the job's watcher. Cancelling a run terminates the game process; the game's own memory-card writes are atomic on the engine side, quick saves in progress are not.

### 6.4 Failure and retry

A failed job records `error_code`, the failing stage, and the log paths; nothing retries automatically. A failed build leaves the game in `build-failed` with its build directory and manifest for inspection; the next build starts clean.

## 7. Settings

### 7.1 Keys

From the project brief; types and validation are core's:

| Key | Scope | Type and validation |
| --- | --- | --- |
| `paths.library_dirs` | global | Array of absolute directory paths; non-existent entries are kept and flagged |
| `engine.kind` | global | `native-recomp` (the only value in this plan) |
| `engine.commit` | global | A commit for which the program carries a pin |
| `engine.jobs` | global, per game | Integer from 1 to 256, or absent for the engine's default |
| `network.allow_toolchain_download` | global | Boolean, default true until an offline installer exists |
| `network.allow_patch_lookup` | global, per game | Boolean, default false |
| `run.backend` | global, per game | `dx12`, `vulkan`, `metal`, `auto` |
| `run.scale` | global, per game | Integer 1 to 8 (SDD-000 section 9.1; 8 is a core limit, not an engine promise) |
| `run.fullscreen` | global, per game | Boolean |
| `ui.language` | global | Language tag |
| `ui.theme` | global | `system`, `light`, `dark` |

Online patch lookup requires both the global key and the per-game key to be true; either false disables it. It sends the game serial and executable CRC to a third-party server, which is why it is off by default.

Whether some keys have an effect depends on the engine (for example the keys of the in-game menu that no runner reads yet); `config list` marks such keys as not yet applied rather than hiding them.

### 7.2 Resolution and files

Precedence, lowest to highest: built-in default, `config.toml`, per-game `settings.toml`, environment (`REFORGEON_OFFLINE` forces `--offline` semantics; `REFORGEON_DATA_DIR`, `REFORGEON_LOG` are not settings), command-line flags. `config get` and `config list` report the winning source (`default`, `global`, `game`, `env`, `flag`).

`config.toml` and `settings.toml` are not versioned and reject unknown keys with `RF-CFG-001`, on `set` and on load (SDD-000 section 10 wins over the earlier draft, which versioned them and preserved unknown keys on load; forward compatibility of these files is open question D-033 of the workers session). `config set` parses the value according to the key's type, validates, and writes atomically under the settings lock. Offline mode (`--offline` or `REFORGEON_OFFLINE`) overrides every network permission to false for the process.

## 8. Saves, patches and mods

### 8.1 Saves (M3)

Directory `games/<GameId>/saves/` holds the memory-card file the engine uses and the engine's side files (it writes backup copies and quarantines damaged cards next to the card file; core knows these name patterns and lists them as `card`, `card-backup`, `card-damaged`). Quick-save location is unconfirmed ([SDD-030](030-engine-adapter.md) O-10); until it is, core manages only the card and any file the engine places in `saves/`.

Operations (all refuse while a run for the game is active):

| Operation | Behaviour |
| --- | --- |
| list | Name, kind, size, modification time; no content parsing |
| backup | Copy to `saves/backups/<UTC>/` with a small manifest (names, sizes, hashes) |
| export | Copy a file out to a user-chosen location, never overwriting without confirmation |
| import | Copy a file in after validating size and extension; the previous card is backed up first |
| restore | From a backup directory, same pre-backup rule |
| delete | Only with explicit confirmation; offers a backup first |

Validation: a card file's size shall match one of the sizes of the card formats the engine accepts (confirmed against the engine before implementation); core does not interpret card contents. Saves are user data: never uploaded, never in diagnostic bundles or reports.

### 8.2 Patches (M4)

`games/<GameId>/patches/` holds user-supplied patch files (the engine's patch format is the community text format; file names conventionally end with the executable CRC). Core: validates (text only, size cap 1 MiB, line cap, no NUL), stores by copy, records name, size and SHA-256, and keeps an ordered enabled list in `settings.toml` with optional section names. A patch is never fetched without the opt-in rules in section 7.1. The `PatchProvider` trait (planned; implementation later, needs a network client and a dependency review) returns candidate files for a serial and CRC; the user must approve each file before it is stored.

Patches change translation, so enabling or disabling one marks the current build stale: `build-manifest.json` records the `patch_set_sha256`; a differing enabled set shows a "rebuild needed" flag and the next build receives the files through the adapter. The executable CRC is learned from the engine's first build output ([SDD-030](030-engine-adapter.md), section 9.3); before then patches are stored but not matched.

### 8.3 Mods (M5)

Mods in this plan are data only: replacement of data files and memory patches. A mod is a directory `games/<GameId>/mods/<mod-id>/` with `mod.toml` (`schema_version`, `id`, `name`, `version`, `kind` in `data-replace` and `memory-patch`, `files`, `credits`, `licence` text field) and the files it names. Core installs by copying from a user-selected folder.

Validation: ids match `^[a-z0-9][a-z0-9._-]{0,63}$`; every file path in `files` is relative, normalised, free of `..`, drive letters, reserved device names, alternate data streams and case-folding collisions; symbolic links and special files are rejected; per-file and total size caps; the manifest is the only thing interpreted. Nothing in a mod is ever executed by core. Function hooks are later work and would need the isolation design in [security.md](../research/security.md), section 3. How the engine consumes data replacements and memory patches is to be assessed against the engine's capabilities (open question O-6).

## 9. Concurrency, locks and crash safety

### 9.1 Threads and shared state

Plain `std::thread` workers; no async runtime. In-process state sits behind `Mutex` or `RwLock` with these rules: no lock is held across file or network I/O except the short file-lock critical sections below; no lock is held while calling into the engine; events are sent after state changes, not inside lock scopes.

### 9.2 File locks (cross-process)

Advisory exclusive locks (the standard library's file locking) on files in `cache/locks/`:

| Lock | Guards |
| --- | --- |
| `library.lock` | Read-modify-write of `library.json` (short) |
| `engine.lock` | Engine prepare and build (long; held by the heavy job) |
| `game-<GameId>.lock` | Build, analyze, run, remove, saves operations for one game |
| `settings.lock` | Read-modify-write of `config.toml` and `settings.toml` |

Lock order: `settings` or `library` before `game` before `engine`; never the reverse. A process that cannot take a lock within its timeout fails with a clear code (RF-LIB-006) instead of waiting forever. Readers do not lock; they rely on atomic replacement.

A `simple-build` job takes the engine lock alone for its `prepare` phase, the library lock briefly for `read`, and from `check` on the game lock, with the engine lock under it for `build`, so the order above holds; it holds no lock between phases that it does not hold in the existing jobs.

### 9.2.1 The private disc copy

The private disc copy `cache/disc/<image hash>.iso` may be in use by a game started from an exported folder. A build or run shall not remove or rewrite an existing copy whose hash is right, and no cache cleanup, uninstall helper or diagnostic tool shall delete a file of `cache/disc` without the user's explicit request naming it.

### 9.3 Interrupted work

Each running job writes `cache/locks/<JobId>.pid.json` (process id, start time, kind, game) and, for child processes, the child's id and start time. Locks are released by the operating system when a process dies, so stale locks cannot wedge the store.

### 9.4 Corruption handling

On a failed parse or failed validation of `library.json`: try `library.json.bak`; if that also fails, move the bad file aside as `library.json.corrupt-<UTC>` and rebuild from per-game files (section 5.1). Per-game files that fail to parse are reported by `doctor` with their `.bak` alternative; core never deletes user data to repair state.

### 9.5 Start-up recovery

`Core::open` first creates the fixed directories and returns their errors unchanged (a link in place of one is `RF-IO-004`), except that a permission failure under an existing root is the unwritable data directory `RF-IO-006`, like a root that cannot be created or written (all exit 30), then probes that the directory is writable. `Core::open_for_doctor`, used only by `doctor`, returns a diagnostic core that writes nothing when only the write probe (or the creation of a missing fixed directory for lack of permission) fails, so `doctor` can report on a read-only directory (BUG-010). `Core::open` then runs: delete stale temporary files; read pid files and terminate surviving children that still match their recorded start time; mark jobs whose owner is gone as `failed` with `RF-LIB-006` and the detail "interrupted" (SDD-000 wins, see section 11); verify schema versions and report anything newer; reconcile the index with the game directories. Recovery is idempotent and logged.

## 10. Report generation

`report(id, opts)` writes `games/<GameId>/reports/report-<UTC>.json` and `.md` (the JSON last, so a present JSON implies a complete pair; both written atomically).

Contents of the JSON:

```json
{
  "schema_version": 1,
  "game_id": "SCUS-97481",
  "generated_at": "2026-11-28T12:10:00Z",
  "reforge_version": "0.1.0",
  "identity": { "region": "ntsc-u", "disc_version": "1.00", "media": "dvd", "image_format": "iso" },
  "levels": [
    { "level": "C1", "mode": "measured", "engine_ref": null, "fallback_fraction": null, "recorded_at": "..." },
    { "level": "C3", "mode": "measured", "engine_ref": { "kind": "native-recomp", "commit": "<40 hex>", "toolchain_manifest_sha256": "<64 hex>" },
      "fallback_fraction": null, "recorded_at": "..." }
  ],
  "current_level": "C3",
  "analysis": { "executable_words": 950272, "syscall_stubs": 120, "iop_modules": 7, "vu_candidates": 3 },
  "build": { "build_id": "bld-20261128T120000Z-955a1256", "duration_ms": 193000, "stages_ok": 6,
             "exploration_rounds": 1, "new_entry_points": 0 },
  "runs": [ { "build_id": "bld-20261128T120000Z-955a1256", "duration_ms": 600000, "exit_code": 0, "scale": 1 } ],
  "notes": [ { "level": "C4", "text": "attested by the user, not measured" } ],
  "host": { "os": "windows", "arch": "x86_64" },
  "warnings": []
}
```

Values are illustrative. Rules: the report includes serial, region, disc version, levels with their engine references and fallback fractions, aggregate counts from analysis and build, and run summaries from `runs.jsonl`. It excludes host paths, user names, the image hash (included only with an explicit option), module names and hashes, log excerpts, generated file names, and anything derived from game content beyond counts. The `.md` file is a deterministic rendering of the JSON by a fixed template (no template engine), with the required statement that a fallback to an emulator is not a successful static recompilation and that unmeasured values are shown as "not measured".

`runs.jsonl` is appended by the run job (one JSON object per line: build id, start, duration, exit code, scale, backend) with the atomic-append rule: write a whole line with a single write call under the game lock, and tolerate a truncated last line on read.

## 11. Error handling

Codes are registered in SDD-000 section 8.1, which wins over the meanings below where they differ (EPIC-007 decision D-1 gives the mapping the implementation follows; for example a hash mismatch is `RF-LIB-007`, and "interrupted" and "same serial, different image" are `RF-LIB-006` with a detail). Core passes lower-layer codes through unchanged (`CoreError::Lower`).

| Code | Meaning | CLI exit |
| --- | --- | --- |
| RF-LIB-001 | Game not found in the library | 1 |
| RF-LIB-008 | The library entry has no recorded image (for example after an index rebuild); add the image again | 10 |
| RF-LIB-003 | Same serial already present with a different image | 1 |
| RF-LIB-004 | Operation refused: a job or run is active for the game | 1 |
| RF-LIB-005 | Hash mismatch on re-verification | 10 |
| RF-LIB-006 | Lock not acquired in time | 1 |
| RF-LIB-007 | Job interrupted (recovered at start-up) | 1 |
| RF-LIB-008 | Precondition not met (no build to run, engine not prepared maps to RF-ENGINE-001 instead) | 1 |
| RF-LIB-010 | Patch or mod rejected by validation | 1 |
| RF-LIB-011 | Save operation refused or failed validation | 1 |
| RF-CFG-001 | Unknown key | 2 |
| RF-CFG-002 | Invalid value for key | 2 |
| RF-CFG-003 | File written by a newer version; not modified | 1 |
| RF-CFG-004 | File corrupt and no usable backup | 1 |
| RF-IO-001 | Write failed (permissions, disk full, path problems) | 30 |

The registry in SDD-000 section 8.1 wins. For the simple build flow: `RF-OUT-001` to `RF-OUT-003` (exit 30) report the output step; `RF-NET-004` (exit 50) reports a download that was not agreed; `RF-IO-002` and `RF-IO-003` are reused for a folder that cannot be written and a full drive.

The brief's exit-code table has no entries for RF-LIB or RF-CFG; this draft maps as shown (open question O-7).

## 12. Security considerations

- All user-controlled names (mod ids and file paths, patch names, save names, game ids) pass confinement checks before touching the file system; the data directory is the only write root; the user's images are only read; symbolic links inside game directories are never followed for writes or deletes.
- Deleting (`library_remove`) uses explicit lists of known paths under the game's directories, never a recursive delete of a computed path outside `games/<GameId>/`, `builds/<GameId>/`, `cache/`.
- Settings that enable network features default to off or are guarded by two switches; offline mode wins over everything.
- No user file is interpreted as code. Mods and patches are data validated by size and shape.
- Reports and diagnostic bundles are built from an allow-list of fields; generated code, executables, saves, images and logs with host paths are excluded by construction (no "include directory" feature). Bundles are directories of JSON and redacted text; the archive format is an open question (O-8).
- Recovery never trusts pid files blindly: a process is terminated only if its recorded start time matches.
- Licence: core links no third-party copyleft code; the project, launcher included, is `AGPL-3.0-or-later` ([ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md)).

## 13. Performance considerations

- Listing reads only `library.json` (about a few hundred bytes per game; a library of a thousand games is well under a megabyte); per-game files are read on demand. Targets, to be measured: list under 50 ms for 1,000 entries, start-up recovery under 200 ms without orphans.
- The hash cache avoids re-reading multi-gigabyte images on every start.
- Heavy-job exclusivity avoids disk and CPU contention; light jobs overlap with them.
- Atomic writes cost an extra flush; they are limited to small files. Logs and `runs.jsonl` use append.
- Event coalescing keeps GUI and terminal rendering cheap during long stages.

## 14. Test strategy

All data is synthetic; temporary data directories per test; the engine is replaced by the fake engine of [SDD-030](030-engine-adapter.md), images by builders from [SDD-010](010-disc.md) and ELFs from [SDD-020](020-analysis.md).

| Area | Tests |
| --- | --- |
| Atomic writer | Fault injection at each step (before temp creation, after write, before rename, after rename, before directory flush); assert old or new content only, never a partial file; leftover cleanup |
| Migrations | Frozen fixture file per historical schema version; migrate to current; round trip; unknown fields preserved; newer version refused untouched |
| Index recovery | Corrupt `library.json`, corrupt `.bak`, both; rebuild equals expected; user files untouched |
| State machine | Table-driven `derive_state` over all rows including engine drift; no stuck transient states after simulated crash |
| Scheduler | Heavy exclusivity, light concurrency, per-game exclusion, queue order, cancellation of queued and running jobs, event ordering (`job.started` first, exactly one terminal event), bounded channel behaviour with a slow subscriber |
| Locks | Two processes (test helper binary) contending for each lock; killed holder; ordering violation detected in debug builds |
| Settings | Precedence matrix (default, global, game, env, flag) for every key; both-switch rule for patch lookup; offline override; invalid values; unknown key on set versus on load |
| Library | Admission, duplicates, relocation, removal scopes, refusal while active, missing image handling, hash cache invalidation |
| Saves, patches, mods | Path traversal and reserved-name corpus for mods; size and shape limits; backup and restore round trips; refusal during a run |
| Reports | Golden JSON and Markdown for a synthetic game at C1, C2, C3 and attested C4; privacy test (no host path, no hash, no module names, no log text anywhere in the output); "not measured" rendering |
| Crash recovery | Start a fake build, kill the host process, reopen: job marked interrupted, child terminated, locks free |
| Platform | The suite runs on Windows and Linux runners; macOS is added when a macOS runner proves it (no platform is claimed supported before a real test) |

## 15. Open questions

| Id | Question | Why it matters |
| --- | --- | --- |
| O-1 | Where do quick saves land, and how are `.backups` and `damaged` card files named exactly | Saves feature (M3) |
| O-2 | May a run of an older build proceed while a newer build of the same game is being built? | Concurrency policy and disk usage |
| O-3 | Automating C4 (first non-black frame) from frame captures judged by statistics, as in the spike | Level evidence without manual attestation; EPIC-014 |
| O-4 | Where does the user choose the C4 to C9 attestation in the CLI (`report` flags proposed in SDD-050) | Registered in SDD-000 |
| O-5 | Format-preserving TOML editing (new dependency) versus rewriting without comments | User experience of `config.toml`; dependency review |
| O-6 | How the engine consumes data replacement and memory patches for mods (the engine has texture dump and override features not assessed here) | M5 scope |
| O-7 | Exit codes for RF-LIB, RF-CFG and RF-ELF failures | CLI contract |
| O-8 | Diagnostic bundle archive format (directory only until an archive tool or crate is approved) | `doctor` output |
| O-9 | Retention policy for old builds (each build holds generated code and an executable of considerable size) | Disk usage; proposal: keep the latest successful and the latest failed build, prune others on request |
| O-10 | Configuration key for the build timeout and other engine limits (not in the brief) | Needs SDD-000 registration |
