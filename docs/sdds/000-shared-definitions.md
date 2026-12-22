# SDD-000: Shared definitions

## Summary

- This document is the single source of truth for names, identifiers, states, commands, events, error codes, configuration keys, environment variables, file formats, versioning rules and public crate interfaces of REFORGEON.
- Every other document (PRDs, ADRs, SDDs, plans, tests) shall use these definitions and shall not invent a local alternative. A document that needs a new name adds it here first.
- "Shall" marks a requirement; interface sketches are pseudocode, not code. Much of it was written before any code and has not been rechecked against it. The engine definitions describe the external-engine contract; the PlayStation 2 runtime is now [SDD-060](060-ps2-native-engine.md), and the launcher is GPUI Kit.
- REFORGEON is the official name, chosen by the maintainer on 2026-11-28; the project was called PS2-REFORGE before. The technical identifiers defined here (crate, binary, data-folder, file and environment names) use `reforgeon` since EPIC-028 (ADR-0019). Trademark and legal review of the name are open.
- Decisions taken by the maintainers (see the ADRs) are binding; items marked "Proposed" still need maintainer approval.
- Research behind the decisions is in [`../research/`](../research/index.md); the licence decision is in [`../adrs/0001-project-license.md`](../adrs/0001-project-license.md).

## 1. Scope and conventions

### 1.1 Document status

| Item | Value |
| --- | --- |
| Status | Planned (specification before implementation) |
| Applies to | All crates, the CLI, the GUI, the engine contract, stored files, documentation |
| Change rule | A change to a name, code, schema or state here is a change to a contract and needs a CHANGELOG entry and, for schemas, a `schema_version` decision (section 10) |

### 1.2 Naming conventions

| Thing | Convention | Example |
| --- | --- | --- |
| Crate | `reforgeon-<role>`, kebab-case | `reforgeon-disc` |
| Rust items | Standard Rust style (`snake_case`, `CamelCase`) | `DiscImage`, `identify` |
| Binaries | `reforgeon` (CLI), `reforgeon-app` (GUI) | |
| CLI commands and flags | kebab-case, lowercase | `--data-dir` |
| JSON object keys | `snake_case` | `schema_version` |
| Event names | lowercase, dot separated, `<area>.<verb>` | `build.stage` |
| Configuration keys | lowercase, dot separated, `snake_case` segments | `network.allow_toolchain_download` |
| Environment variables | `REFORGEON_` prefix, upper case | `REFORGEON_DATA_DIR` |
| Error codes | `RF-<AREA>-NNN`, three digits, never reused | `RF-DISC-001` |
| Enumerated string values | lowercase kebab-case, except serials, regions and compatibility levels | `analysis-pending`, `NTSC-U`, `C4` |
| Timestamps | RFC 3339, UTC, `Z` suffix | `2026-11-28T14:03:07Z` |
| Hashes | SHA-256, 64 lowercase hexadecimal characters | |
| Sizes and durations | Integers in bytes and milliseconds; field names end in `_bytes`, `_ms` | `duration_ms` |
| Paths inside JSON files | Relative to the data directory when they point inside it, with `/` as separator; absolute only for user-owned inputs (`image_path`) | `builds/SCUS-97481/bld-.../manifest` |

### 1.3 Requirement language

"Shall" is a requirement on the implementation. "Planned" describes intended design. "Proposed" is a decision awaiting maintainer approval. Nothing in this document is implemented, and no platform is claimed to be supported.

## 2. Entities and identifiers

### 2.1 Entity table

| Entity | Identifier | Format and rules |
| --- | --- | --- |
| Game | `GameId` | Disc serial in canonical form `AAAA-NNNNN` (four upper-case letters, hyphen, five digits), for example `SLUS-21672`. Derived from the disc content (`SYSTEM.CNF` `BOOT2` entry), never from the file name. Regular expression `^[A-Z]{4}-[0-9]{5}$`. A disc whose serial does not match is rejected with `RF-DISC-006` |
| Disc version | `disc_version` | String from the `VER` entry of `SYSTEM.CNF` (for example `1.00`), or `null` when absent. Kept separately from `GameId`; two revisions of one serial share a `GameId` and are told apart by `disc_version` and image hash |
| Disc image | SHA-256 of the image file | Streaming hash over the file as stored. Format `iso` or `chd`. For CHD the hash is of the `.chd` file, not of the decompressed data |
| Engine | `EngineRef` | `{ kind, commit, toolchain_manifest_sha256 }`. `kind` is `native-recomp` for the first engine. `commit` is the full 40-character commit of the project's fork. `toolchain_manifest_sha256` is the SHA-256 of the toolchain manifest that lists every pinned archive and its hash |
| Build | `BuildId` | `bld-<yyyymmddThhmmssZ>-<8 hex>`; the timestamp is UTC at build start, the hex is the first 8 characters of the engine commit. Example `bld-20261128T140307Z-a1b2c3d4`. One directory per build under `builds/<GameId>/` |
| Backup | `BackupId` | `YYYYMMDDTHHMMSSZ`, the UTC creation time, with an optional suffix `-N` (`N` from 2 to 999) when the same second was taken; ordered by time and then by `N` as a number. Names the directory `games/<GameId>/saves/backups/<BackupId>/` |
| Job | `JobId` | `job-<ULID>` (26-character Crockford base32, time-sortable). Kinds: `identify`, `analyze`, `engine-prepare`, `build`, `run`, `report`, `scan` |
| Requirement | `FR-<AREA>-NNN`, `NFR-<AREA>-NNN` | Areas: VISION, LIB, IMPORT, RECOMP, RUN, COMPAT, SET, SAVE, INPUT, MOD, CHEAT, PLUGIN, GH, CLI, MCP, DIST, UPD, A11Y, PERF, SEC, PRIV, COMM. Numbers are never reused |
| Architecture decision record | `ADR-NNNN` | Four digits, file `docs/adrs/NNNN-<slug>.md` |
| Software design document | `SDD-NNN` | Three digits, file `docs/sdds/NNN-<slug>.md`. This document is `SDD-000` |
| Epic, task, bug | `EPIC-NNN`, `TASK-NNN`, `BUG-NNN` | Three digits, never reused |
| Compatibility level | `C0` to `C9` | Section 5 |
| Error code | `RF-<AREA>-NNN` | Section 8 |

### 2.2 Serial and region rules

The boot entry of `SYSTEM.CNF` has the form `cdrom0:\SLUS_216.72;1`. The canonical `GameId` is obtained by taking the file name, replacing `_` with `-`, and removing the dot: `SLUS_216.72` becomes `SLUS-21672`. The parser shall tolerate the `cdrom0:` prefix, a leading backslash or slash, the `;1` version suffix, and upper or lower case.

Region is derived from the serial prefix; the table is data inside `reforgeon-disc` and can be extended without changing the schema.

| Prefix | `region` value |
| --- | --- |
| `SLUS`, `SCUS` | `NTSC-U` |
| `SLES`, `SCES` | `PAL` |
| `SLPM`, `SLPS`, `SCPS`, `SCAJ` | `NTSC-J` |
| `SLKA`, `SCKA` | `NTSC-K` |
| any other | `unknown` |

### 2.3 Engine reference

Every compatibility record and every build manifest carries the full `EngineRef`. Two results obtained with different `EngineRef` values are never merged. The configured pin lives in `engine.commit` (section 9); the pinned value shipped with a release is part of that release.

## 3. Game states and job states

### 3.1 Game states

The GUI and the CLI shall use exactly these names. One exception, approved on 2026-11-28: the launcher's library tiles, rows and game page header may show the plain words of `docs/design/launcher-reforgeon.md` section 7.9, with the canonical name in Details and in the accessible description. The state of a game is stored in `library.json` and recomputed from the files on disk when the library is opened.

| State | Meaning |
| --- | --- |
| `imported` | The game is in the library, identified (level C1). The disc image is readable. This is also the state after a successful analysis (level C2): the evidence is in `analysis.json` |
| `analysis-pending` | An `analyze` job is queued and has not started |
| `analyzing` | An `analyze` job is running |
| `building` | A `build` job is running |
| `build-failed` | The last build failed; the error code is recorded |
| `built` | At least one build succeeded (level C3) and no compatibility report has classified the game yet |
| `playable` | The latest report has level C6 or above for the current build |
| `experimental` | The latest report has level C4 or C5 for the current build, or C6 or above with a recorded major defect |
| `unsupported` | The latest report records that the game cannot be built or run on the current engine, or the build failed after a retry and the user or a maintainer classified it so |
| `running` | A `run` job is running. Transient: when it ends the game returns to the state it had before |
| `update-available` | A build exists, but the configured engine pin differs from the engine of that build. Overlay on `built`, `playable`, `experimental` or `unsupported`; the underlying state is kept in `base_state` |

### 3.2 Game state transitions

Any transition not listed is invalid and shall be rejected with `RF-LIB-006`.

| From | Event | To |
| --- | --- | --- |
| (none) | `library add` succeeds (identify job succeeded) | `imported` |
| `imported` | An `analyze` job is queued | `analysis-pending` |
| `analysis-pending` | The job starts | `analyzing` |
| `analysis-pending` | The job is cancelled | `imported` |
| `analyzing` | The job succeeds | `imported` (with `analysis.json` written) |
| `analyzing` | The job fails or is cancelled | `imported` (error kept in `last_error`) |
| `imported`, `build-failed`, `built`, `playable`, `experimental`, `unsupported`, `update-available` | A `build` job starts | `building` |
| `building` | The job succeeds | `built` |
| `building` | The job fails or is cancelled | `build-failed` if no earlier successful build exists, otherwise the previous state |
| `built` | A `report` job writes a report with level C6 or above | `playable` |
| `built` | A `report` job writes a report with level C4 or C5 | `experimental` |
| `built`, `experimental` | A `report` job records that the game cannot work on this engine | `unsupported` |
| `playable` | A new report drops below C6 | `experimental` |
| `built`, `playable`, `experimental` | A `run` job starts | `running` |
| `running` | The job ends (any exit status) | The state before `running` (a following `report` may change it) |
| `built`, `playable`, `experimental`, `unsupported` | The configured engine pin differs from the engine of the latest build | `update-available` (overlay) |
| `update-available` | A build job starts | `building` |
| any | `library remove` succeeds | (none) |

Rules:

1. A `build` is allowed from `imported` without a prior analysis; analysis is evidence for C2, not a build prerequisite.
2. `run` requires a successful build; otherwise the command fails with exit code 22 and `RF-LIB-004`.
3. At most one job per game is in `running` at a time (build, run, analyze or report). Identify jobs for different images may run in parallel.
4. The `unsupported` and `experimental` classifications are always the result of a `report`, never inferred from a failed build alone, except `build-failed` after a retry.

### 3.3 Job states

| State | Meaning | Terminal |
| --- | --- | --- |
| `queued` | Accepted, waiting for a worker or for the per-game lock | no |
| `running` | A worker is executing it | no |
| `succeeded` | Finished with exit status 0 | yes |
| `failed` | Finished with an error; an error code is recorded | yes |
| `cancelled` | Stopped at the user's request (CLI interrupt, GUI cancel) | yes |

| From | To | Trigger |
| --- | --- | --- |
| (none) | `queued` | Job created |
| `queued` | `running` | Worker picks the job |
| `queued` | `cancelled` | Cancel before start |
| `running` | `succeeded` | Work finished without error |
| `running` | `failed` | Error; `job.failed` emitted |
| `running` | `cancelled` | Cancellation requested and the child process tree is terminated |

A terminal job is never reopened; a retry creates a new `JobId`. In the CLI, each command is one job; the job is created, run and finished inside the process.

## 4. Job kinds

| Kind | Produced by | Writes | Events |
| --- | --- | --- | --- |
| `identify` | `identify`, `library add` | `games/<GameId>/identity.json` (only when adding) | `job.*` |
| `analyze` | `analyze` | `analysis.json` | `job.*` |
| `engine-prepare` | `engine prepare` | `engine/<commit>/` | `job.*`, `engine.download.progress`, `engine.verify.result` |
| `build` | `build` | `builds/<GameId>/<BuildId>/` including `build-manifest.json` | `job.*`, `build.stage` |
| `run` | `run` | Saves and logs | `job.*`, `run.started`, `run.exited`, `run.audio_device` (planned) |
| `report` | `report` | `reports/<BuildId>.json` and `.md` | `job.*` |
| `scan` | `library scan` | `games/<GameId>/identity.json` and the library index for each image added | `job.*`, `job.progress` |
| `simple-build` | `make`, the launcher's Build button | `games/<GameId>/identity.json` and `analysis.json`, `builds/<GameId>/<BuildId>/`, `engine/<12 digits>/` on first use, and one new folder in the folder the user chose | `job.*`, `simple.phase`, `engine.download.progress`, `engine.verify.result`, `build.stage` |

## 5. Compatibility levels

Every level record carries the `EngineRef`, the `BuildId` and the fraction of executed code that came from a run-time fallback (`fallback_fraction`, a number from 0 to 1, or `null` when not measured). A fallback to an emulator is not a successful static recompilation: a level reached only through an emulator fallback shall be recorded with `fallback_kind: "emulator"` and shall not be reported as C3 or above for recompilation purposes.

| Level | Name | Required evidence | Evidence source |
| --- | --- | --- | --- |
| C0 | Not tested | None. Default for any game without a record | |
| C1 | Disc identified | `identity.json` with a valid serial, region, boot executable name and image hash | `identify` |
| C2 | Executable analysed | `analysis.json` for the same image hash: ELF headers parsed, segments and sections listed, instruction-class statistics, IOP module list | `analyze` |
| C3 | Recompilation completed | A `build-manifest.json` with `outcome: "succeeded"`, all six stages `ok`, an executable present, `fallback_kind` not `emulator` | `build` |
| C4 | Boots | A run of the built game that reaches the first non-black frame without an abort. Evidence: frame statistics (not images) and the exit status | `run`, `report` |
| C5 | Menus work | A recorded run in which menu navigation by input produces changing frames and no abort. A person confirms, or a scripted input sequence with frame-statistic checks | `run`, `report` |
| C6 | Gameplay started | A person or a scripted run confirms interactive gameplay (player control in a level or scene) | `report` |
| C7 | Gameplay stable | Thirty minutes of gameplay without a crash, with frame time recorded (mean, 95th and 99th percentile) | `report` |
| C8 | Campaign completed | The main storyline played to the end on a build with the same engine reference, with notes of problems | `report` |
| C9 | Full compatibility | Per-game documented criteria met (the criteria live in the game's compatibility page) | `report` |

Rules:

- A level is claimed only with its evidence attached; "likely" or "not confirmed" results are recorded as the highest confirmed level plus a note.
- Levels are cumulative per `EngineRef`: C6 implies the evidence for C1 to C5 exists for that engine reference.
- Evidence is metadata only: counts, statistics, exit codes, durations and short strings. Images, audio, disassembly and game content are never part of a record.
- Status mapping used by `report` for game states: C0 to C3 map to `built` or earlier; C4 and C5 to `experimental`; C6 and above to `playable` (section 3.2).

## 6. Command-line interface

Binary: `reforgeon`. Planned.

### 6.1 Global flags

| Flag | Meaning |
| --- | --- |
| `--json` | Machine-readable output. Results are one JSON document on stdout; events are JSON Lines on stdout (section 7). Logs stay on stderr |
| `--data-dir <path>` | Data directory (section 11). Overrides `REFORGEON_DATA_DIR` and the default |
| `--offline` | Forbid all network access. Overrides `REFORGEON_OFFLINE` and configuration. A command that needs the network fails with exit code 50 and `RF-NET-001` |
| `--verbose` | More diagnostic output on stderr |
| `--quiet` | Only errors on stderr; no progress rendering. Does not suppress `--json` output |
| `--version`, `--help` | Standard; `--version` prints the application version and, with `--json`, the schema versions it reads and writes |

The desktop application `reforgeon-app` (EPIC-008) takes no subcommand and accepts only three options: `--data-dir <path>` and `--offline`, with the same meaning and precedence as above, and `--reduced-motion`, which turns off non-essential animation (also set by `REFORGEON_REDUCED_MOTION`, section 9.2). `--version` on its own prints `reforgeon-app <version>` and exits with code 0 without opening the data directory or a window. Any other argument is a usage error.

`--verbose` and `--quiet` together are a usage error (`RF-CFG-004`, exit code 2). Without `--json`, output is for humans and is not a stable contract; with `--json` the shapes in this document are stable within a `schema_version`.

### 6.2 Commands

| Command | Purpose | Job kind | Result in `--json` mode |
| --- | --- | --- | --- |
| `reforgeon identify <image>` | Read the disc; print serial, region, version, boot executable and image hash. Writes nothing | `identify` | The `identity` object (section 11.3) |
| `reforgeon analyze <image\|GameId>` | Produce `analysis.json` (level C2 evidence). For a path, the game shall already be in the library or the command fails with `RF-LIB-001`; analysis never adds a game implicitly | `analyze` | The `analysis` object |
| `reforgeon library add <image>` | Identify and add a game; copy nothing, store the image path | `identify` | The library entry |
| `reforgeon library list` | List games with state and compatibility level | none | Array of entries |
| `reforgeon library show <GameId>` | Show one entry with the latest build and report | none | Entry plus summaries |
| `reforgeon library remove <GameId> [--everything]` | Remove the game from the library. Never touches the disc image. Asks for confirmation unless `--json` or `--quiet` is given together with an explicit `--yes`. Saves are kept; with `--everything` it also deletes the game's saves, patches, mods, settings and reports (needs `--yes`) | none | `{ "removed": "<GameId>", "everything": <bool> }` |
| `reforgeon library scan` | Scan the directories listed in `paths.library_dirs` (not recursive) and add the disc images found; never writes into those directories | `scan` | `{ added: [{ game_id, file }], skipped: [{ file, reason, code }], missing_directories: [string], link_directories: [string], truncated: boolean, counts: { directories, examined, added, skipped, not_examined } }` |
| `reforgeon engine status` | Show the pinned engine, whether it is present, and toolchain state | none | `{ engine_ref, prepared, toolchain_ok }` |
| `reforgeon engine prepare` | Download and verify the pinned snapshot and toolchain, unpack inside `engine/<commit>/` | `engine-prepare` | `{ engine_ref, prepared }` |
| `reforgeon engine verify` | Re-verify every file hash of the prepared engine and toolchain | `engine-prepare` | `{ engine_ref, ok, mismatches }` |
| `reforgeon build <GameId>` | Recompile through the engine; emits stage events | `build` | The build manifest |
| `reforgeon make <image> --out <folder> [--allow-download]` | Prepare the build tools if needed (only with `--allow-download`), import, identify, analyse and build the game, then save a game folder inside `<folder>`. The disc image is only read; nothing in `<folder>` is replaced or deleted. Fails on a system that cannot build games before doing anything | `simple-build` | The `simple-result` object (SDD-040 section 3.2) |
| `reforgeon run <GameId> [--build <BuildId>]` | Start the built game; the latest successful build when `--build` is absent | `run` | `{ build_id, exit_status }` |
| `reforgeon report <GameId>` | Write the compatibility report (`.json` and `.md`) from the recorded evidence | `report` | The `compat-report` object |
| `reforgeon config get <key>` | Print one setting | none | `{ key, value, source, not_applied }` |
| `reforgeon config set <key> <value>` | Validate and store a setting; per-game with `--game <GameId>` | none | `{ key, value, source, not_applied }` |
| `reforgeon config unset <key>` | Remove a stored value so the key resolves from the next lower level; per-game with `--game <GameId>`, otherwise from `config.toml`. Succeeds when nothing was stored | none | `{ key, value, source, not_applied }` (the value that applies after the reset) |
| `reforgeon config list` | Print all settings with defaults and sources | none | Array of `{ key, value, source, not_applied }` |
| `reforgeon doctor` | Diagnose the environment and write a local diagnostic bundle under `diagnostics/` | none | `{ checks, bundle_path }` |
| `reforgeon patch list <GameId>` | List the game's patches with status and the unregistered files in its patch directory | none | `{ game_id, patches, unregistered, ignored, patch_set_sha256 }` |
| `reforgeon patch show <GameId> <name>` | Show one patch | none | The patch object |
| `reforgeon patch add <GameId> <file> [--description <text>] [--author <text>]` | Validate a user-supplied file and store a copy, disabled | none | The patch object |
| `reforgeon patch enable <GameId> <name>` | Enable a patch for the game | none | The patch object |
| `reforgeon patch disable <GameId> <name>` | Disable a patch for the game | none | The patch object |
| `reforgeon patch remove <GameId> <name> --yes` | Delete a stored patch and its record | none | `{ game_id, removed }` |
| `reforgeon patch export <GameId> <name> <destination>` | Copy the stored patch to a new file; never overwrites | none | `{ game_id, name, bytes }` |
| `reforgeon patch lookup <GameId> --yes` | Ask the configured patch provider for candidates; needs the global opt-in, the explicit per-game opt-in and a network | none | `{ game_id, stored, rejected }` |
| `reforgeon saves list <GameId>` | List the card, other save files and backups with size and modification time | none | `{ game_id, quick_saves, entries, skipped, truncated }` |
| `reforgeon saves backup <GameId>` | Back up every save file now | none | `{ backup_id, reason, created_at, files, pruned }` |
| `reforgeon saves export <GameId> <name> <destination> [--overwrite]` | Copy one save file out to a path the user chose | none | `{ name, destination, size, sha256 }` |
| `reforgeon saves import <GameId> <source>` | Replace the card with a file the user chose, after backing up the current files | none | `{ name, size, sha256, previous_backup, pruned }` |
| `reforgeon saves restore <GameId> <BackupId> --yes` | Restore a backup over the current files, after backing up the current files; files not in the backup are kept | none | `{ backup_id, restored, kept, previous_backup, pruned }` |
| `reforgeon saves delete <GameId> <name> --yes` | Delete one save file (backed up first) or one backup (`backups/<BackupId>`) | none | `{ deleted, backup }` |

Additional flags are limited to those in the table (`--build`, `--game`, `--yes`, `--description`, `--author`, `--overwrite`, `--everything`, `--out`, `--allow-download`). `--overwrite` is valid only for `saves export` and `--everything` only for `library remove`; `--out` and `--allow-download` are valid only for `make`, and `--allow-download` never overrides `--offline` or `REFORGEON_OFFLINE`; `--yes` also confirms `saves restore` ("confirm the restore; the current files are backed up first") and `saves delete` ("confirm deleting the save file or backup; a save file is backed up first"). The `--yes` help text is per command: for `patch remove` "confirm deleting the stored patch"; for `patch lookup` "confirm sending the game serial and executable CRC to the provider named in the disclosure". A new command or flag is added to this table before it is implemented.

### 6.3 Exit codes

| Code | Meaning | Typical error codes |
| --- | --- | --- |
| 0 | Success | |
| 1 | Unspecified failure | `RF-LIB-*` not listed below, `RF-PATCH-*`, `RF-SAVE-*` |
| 2 | Usage error (bad flag, missing argument, invalid configuration value) | `RF-CFG-001`, `RF-CFG-002`, `RF-CFG-004` |
| 10 | Invalid or unreadable image (also a malformed boot executable) | `RF-DISC-001`, `RF-DISC-004`, `RF-DISC-005`, `RF-DISC-007`, `RF-ELF-*`, `RF-LIB-008` |
| 11 | Unsupported image format | `RF-DISC-002` |
| 12 | Not a PS2 disc | `RF-DISC-003`, `RF-DISC-006` |
| 20 | Engine not prepared | `RF-ENGINE-001`, `RF-ENGINE-008` |
| 21 | Engine build failed | `RF-ENGINE-004`, `RF-ENGINE-005`, `RF-ENGINE-007` (during build or engine preparation) |
| 22 | Engine run failed (also: run requested without a successful build) | `RF-ENGINE-006`, `RF-ENGINE-007` (during run), `RF-LIB-004` |
| 30 | I/O error | `RF-IO-*`, `RF-OUT-*`, `RF-ENGINE-009` |
| 40 | Cancelled | none |
| 50 | Network needed but disabled, or a download that was not agreed | `RF-NET-001`, `RF-NET-004` |

When several errors apply, the first one that stopped the job decides the exit code. Exit codes never change meaning within a major version.

## 7. Events

Events are emitted as JSON Lines (one JSON object per line) on stdout when `--json` is set, and are the same objects the GUI receives from `reforgeon-core`. Planned.

### 7.1 Envelope

Every event has these fields.

| Field | Type | Meaning |
| --- | --- | --- |
| `event` | string | Event name from the table in 7.2 |
| `schema_version` | integer | Event schema version; 1 initially |
| `ts` | string | RFC 3339 UTC timestamp with millisecond precision |
| `job_id` | string or null | `JobId`; null only for events outside a job |
| `game_id` | string or null | `GameId` when the job concerns one game |

### 7.2 Event definitions

| Event | Additional fields | Meaning |
| --- | --- | --- |
| `job.started` | `kind` (job kind), `args` (object, sanitised, no secrets) | A job moved to `running` |
| `job.progress` | `percent` (number 0-100 or null when unknown), `message` (short string), `current` (integer or null), `total` (integer or null) | Generic progress |
| `job.log` | `level` (`error`, `warn`, `info`, `debug`), `message` (string), `source` (`reforgeon`, `engine`; the value `reforgeon` is kept for the core's own lines so that the event contract does not change, ADR-0019 rule 1) | A log line. Engine output is forwarded with `source: "engine"` |
| `job.finished` | `state` (`succeeded` or `cancelled`), `duration_ms`, `result` (object or null; the same object printed as the command result) | Terminal event for a job that did not fail |
| `job.failed` | `code` (`RF-<AREA>-NNN`), `message` (string), `exit_code` (integer), `duration_ms`, `detail` (object or null; no game content) | Terminal event for a failed job |
| `engine.download.progress` | `artifact` (name of the pinned archive), `bytes_done`, `bytes_total` (integer or null), `index`, `count` | One archive of the toolchain or snapshot is downloading |
| `engine.verify.result` | `artifact`, `ok` (boolean), `expected_sha256`, `actual_sha256`, `index`, `count` | One archive or file was verified |
| `build.stage` | `stage` (integer 1 to 6), `name`, `status` (`started`, `ok`, `failed`), `duration_ms` (integer or null until `ok` or `failed`), `engine_line` (the raw `== [n/6]` line, short string) | Stage of the engine build |
| `simple.phase` | `phase` (`prepare`, `read`, `check`, `build`, `save`), `index` (integer 1 to 5), `of` (integer, 5), `status` (`started`, `ok`, `failed`, `skipped`), `duration_ms` (integer or null until `ok` or `failed`) | A phase of a `simple-build` job. A phase that is not needed (`prepare` on a prepared engine) is `skipped` |
| `run.started` | `build_id`, `pid` (integer), `command_id` (opaque string identifying the launch configuration, not the command line) | The game process started |
| `run.exited` | `build_id`, `exit_status` (integer or null if killed), `signal` (string or null), `duration_ms` | The game process ended |
| `run.audio_device` | `build_id`, `state` (`opened` or `failed`) | Planned (maintainer decision D-090). At most once per run, when one of the first lines of the run's error stream decided it: `opened` says that a line looked like the runner's line for an opened sound device, `failed` that a line looked like its line for no sound device. **A game can print the same lines**, so the event is only a hint. It does not prove that a device was opened or is missing, and never says that sound works or can be heard. No event means that the state is not known; there is no value for that. It carries no device name, driver, rate, SDL error, path or runner line (SDD-030 section 10.2). The line itself, which can hold the device name, still reaches the log file and the `job.log` events at level `warn` while the log budget lasts, and the event adds nothing to what they show |
| `run.overlay_dropped` | `build_id`, `dropped` (integer), `reasons` (object: reason name to count) | Once, at the end of a run in which in-game menu events or lines were dropped (wrong token, bad value, rate or size cap, a lock timeout). Never one event per dropped line |
| `config.changed` | `keys` (array of setting keys) | Settings were stored for the game on behalf of the in-game menu; an open settings screen can refresh. Emitted after each flush that stored something |

Build stages: 1 `disc`, 2 `executable`, 3 `translate`, 4 `explore`, 5 `vector-units`, 6 `build`. Exactly one `job.finished` or `job.failed` event ends every job; for `run`, `run.exited` precedes it, and `run.overlay_dropped`, when there is one, comes just before `run.exited`. `run.audio_device` (planned), when there is one, comes after `run.started` and, when `run.exited` is sent, before it, so before `run.overlay_dropped` too; a run without it has not decided the state. The core enforces this order and the limit of one for every engine, and only a `run` job can have the event (SDD-040). A run that fails to start, or is cancelled before a line decides the state, has none.

The event `run.audio_device` does not change `schema_version`. No rule of this document raises the schema version of the events for a new event name: section 7.1 says that the version is 1 initially, and the rules below say that a consumer tolerates unknown events and fields. The rule for stored files (section 10.2 rule 1: raise the version only for a change that an older reader could misinterpret; an optional field does not) is applied here by analogy, and `run.overlay_dropped` and `config.changed` were added to schema 1 the same way. An older reader that does not know the name ignores the event, and then sees the same as a run with no event: the state is not known. The value of `state` is closed: a third value, or a field that changes the meaning of the two, is a change that raises the version.

Rules:

- `--json` output never mixes human text with events on stdout.
- Events are delivered in order; a consumer shall tolerate unknown fields and unknown events.
- Messages never contain disc contents, game assets or the user's absolute paths other than the `image_path` the user typed.

## 8. Error codes

Format `RF-<AREA>-NNN`. Areas: `DISC`, `ELF`, `ENGINE`, `LIB`, `SAVE`, `CFG`, `IO`, `NET`, `PATCH`, `OUT`. Codes are stable strings; the message text may change, the code and its meaning never. A retired code is never reused.

### 8.1 Initial registry

| Code | Meaning | Exit |
| --- | --- | --- |
| `RF-DISC-001` | Image cannot be opened or read | 10 |
| `RF-DISC-002` | Image format not supported (neither ISO nor CHD, or an unsupported CHD codec) | 11 |
| `RF-DISC-003` | Image has no ISO 9660 volume or no `SYSTEM.CNF`: not a PS2 disc | 12 |
| `RF-DISC-004` | ISO 9660 structure malformed (bad descriptor, extent out of range, directory loop) | 10 |
| `RF-DISC-005` | CHD decoding failed (corrupt hunk, parent file missing, checksum mismatch) | 10 |
| `RF-DISC-006` | `SYSTEM.CNF` found but the boot entry does not yield a valid serial | 12 |
| `RF-DISC-007` | Image exceeds the configured size or hunk limits (resource-exhaustion guard) | 10 |
| `RF-DISC-008` | Image hash could not be computed (read error during streaming) | 10 |
| `RF-ELF-001` | Boot executable is not a valid ELF | 10 |
| `RF-ELF-002` | ELF class, endianness or machine is not MIPS R5900 little-endian | 10 |
| `RF-ELF-003` | ELF header or program header table is truncated | 10 |
| `RF-ELF-004` | A segment or section lies outside the file or overlaps illegally | 10 |
| `RF-ELF-005` | IOP module list could not be read (module directory missing or malformed) | 10 |
| `RF-ENGINE-001` | Engine is not prepared (snapshot or toolchain missing) | 20 |
| `RF-ENGINE-002` | A downloaded archive failed its SHA-256 check | 20 |
| `RF-ENGINE-003` | Unpacking a toolchain archive failed | 20 |
| `RF-ENGINE-004` | The engine build exited with an error | 21 |
| `RF-ENGINE-005` | Engine build output could not be parsed (unknown stage line or missing stage) | 21 |
| `RF-ENGINE-006` | The built game exited abnormally or could not be started | 22 |
| `RF-ENGINE-007` | A child process exceeded a time, memory or disk limit and was terminated | 21 or 22 |
| `RF-ENGINE-008` | The pinned engine commit is missing from the snapshot or does not match `engine.commit` | 20 |
| `RF-ENGINE-009` | The disc image could not be staged safely for the engine (copy failed; a hard link to the original is never allowed) | 30 |
| `RF-LIB-001` | Game not found in the library | 1 |
| `RF-LIB-002` | Game already in the library (same `GameId` and image hash) | 1 |
| `RF-LIB-003` | A stored file has a `schema_version` newer than this application supports, or is corrupt | 1 |
| `RF-LIB-004` | Build not found, or no successful build to run | 22 |
| `RF-LIB-005` | Job not found | 1 |
| `RF-LIB-006` | Invalid state transition or a conflicting job already runs for the game | 1 |
| `RF-LIB-007` | Image hash differs from the one recorded for the game (image changed on disk) | 1 |
| `RF-LIB-008` | The library entry has no recorded image (for example after an index rebuild); add the image again | 10 |
| `RF-SAVE-001` | Save file or backup not found (no card to back up, unknown name, unknown backup identifier) | 1 |
| `RF-SAVE-002` | Export destination exists and overwriting was not confirmed | 1 |
| `RF-SAVE-003` | A backup does not match its manifest (a listed file is missing, or its size or SHA-256 differs) | 1 |
| `RF-CFG-001` | Unknown configuration key | 2 |
| `RF-CFG-002` | Invalid value for a configuration key | 2 |
| `RF-CFG-003` | `config.toml` or `settings.toml` cannot be parsed | 1 |
| `RF-CFG-004` | Invalid command-line usage (conflicting or missing flags or arguments) | 2 |
| `RF-IO-001` | Generic I/O error | 30 |
| `RF-IO-002` | Permission denied | 30 |
| `RF-IO-003` | No space left on device | 30 |
| `RF-IO-004` | A path escapes the data directory (path traversal or symlink out of the tree) | 30 |
| `RF-IO-005` | Atomic write of a data file failed | 30 |
| `RF-IO-006` | Data directory missing and cannot be created, or not writable | 30 |
| `RF-IO-007` | A save or memory-card file failed validation (not a regular file, a link or special file, over the size cap, empty on import, or a size the card policy does not accept) | 30 |
| `RF-OUT-001` | The output folder was refused or the output name could not be placed. The detail is one of a fixed list: missing, not a folder, not local, link, unsupported character, name taken, drive cannot hold the files | 30 |
| `RF-OUT-002` | The output path would be too long (more than 240 characters on Windows) | 30 |
| `RF-OUT-003` | The build output cannot be saved safely (a link, device or other entry in it, a missing listed file, a size or count over the cap, or a file that changed while it was copied) | 30 |
| `RF-NET-001` | The operation needs the network but it is disabled (`--offline`, `REFORGEON_OFFLINE` or configuration) | 50 |
| `RF-NET-002` | Network request failed (DNS, connection, timeout, HTTP error) | 1 |
| `RF-NET-003` | Server certificate or TLS validation failed | 1 |
| `RF-NET-004` | A download is needed and was not agreed (`reforgeon make` without `--allow-download`, or a job started without the user's consent); offline mode is `RF-NET-001` | 50 |
| `RF-PATCH-001` | A patch file was rejected by validation (size, line count, line length, encoding, control character, empty file); the detail names the file and the first offending line | 1 |
| `RF-PATCH-002` | Patch not found in the game's patch store | 1 |
| `RF-PATCH-003` | A patch with that name already exists in the index or as a file in the patch directory (registered or not), or its name collides with either when case is ignored, or a per-game limit is reached | 1 |
| `RF-PATCH-004` | No patch provider is available in this build | 1 |
| `RF-PATCH-005` | The export destination already exists or cannot be created without overwriting | 1 |
| `RF-PATCH-006` | The patch cannot be enabled because it is incompatible with the game, changed on disk, or missing | 1 |

### 8.2 Rules

1. Every `RF-` code that can reach a user shall be documented in `docs/` once the troubleshooting guide exists; until then this registry is the reference.
2. A new code takes the next free number in its area. A new area needs an entry here and in the brief's area list.
3. The `detail` field of `job.failed` may carry structured data, but never game content.
4. Cancellation is not an error and has no code; it is `job.finished` with state `cancelled` and exit code 40.

### 8.3 Warning codes

Warnings never fail an operation and have no exit code; they are carried in the stored record that produced them (for example the `warnings` block of `analysis.json`). Registered by the orchestrator when EPIC-003 was integrated (roadmap blocker B-8).

| Code | Meaning |
| --- | --- |
| `RF-ELF-W01` | Entry point outside every executable segment, or not 4-byte aligned |
| `RF-ELF-W02` | A loadable segment lies outside the 32 MiB main memory window (raw virtual address) |
| `RF-ELF-W03` | Extended section count not followed |
| `RF-ELF-W04` | An IOP module is truncated, malformed or skipped (a skipped module names the limit hit) |
| `RF-ELF-W05` | Data appears mixed into executable segments |
| `RF-ELF-W06` | The boot program's ELF type is not executable (`ET_EXEC`) |

## 9. Configuration

File `config.toml` in the data directory (global) and `games/<GameId>/settings.toml` (per game). Unknown keys are rejected with `RF-CFG-001`. Precedence, highest first: command-line flag, environment variable, per-game setting, global setting, built-in default.

### 9.1 Keys

| Key | Type | Default | Scope | Meaning |
| --- | --- | --- | --- | --- |
| `paths.library_dirs` | array of strings | `[]` | global | Directories scanned for disc images when the user asks for a scan. Read-only use; the project never writes there |
| `paths.output_dir` | string (absolute path) | `""` | global | The folder last used to save a game folder. Written only after a successful save; offered again when it still passes the path screening, otherwise dropped. Hidden from the settings screen; a path, redacted in reports and diagnostics |
| `engine.kind` | string | `"native-recomp"` | global | Engine used for new builds. Only `native-recomp` exists at first |
| `engine.commit` | string (40 hex) | `"955a125621343c5dfbb08d3e9724fea4d6bfb299"` | global | Engine commit to prepare and use. The default is the commit pinned by the release, and a test keeps it equal to the last `native-recomp` pin. Changing it makes games `update-available` |
| `engine.jobs` | integer, 0 to 256 | `0` | global | Parallel jobs given to the engine build. `0` means automatic (number of cores). A larger value is `RF-CFG-002` |
| `network.allow_toolchain_download` | boolean | `true` | global | Allow `engine prepare` to download the pinned toolchain. Default true until an offline installer exists |
| `network.allow_patch_lookup` | boolean | `false` | global and per game | Allow an online patch lookup, which sends the game serial and executable CRC to a third-party server. Off by default; an opt-in is also required per game |
| `run.backend` | enum `dx12`, `vulkan`, `metal`, `auto` | `"auto"` | global and per game | Graphics backend for the built game. `auto` selects by platform. A value not available on the platform is an error (`RF-CFG-002`). The runner reads the environment variable `PS2_GPU_BACKEND` and knows `dx12` and `vulkan` only: the engine passes those two from this key, sets nothing for `auto`, and refuses `metal` with `RF-ENGINE-006` before the runner process starts (SDD-030 section 10). On macOS the settings accept `metal`, so there the run job does start, and it can back up the memory card and prepare the private disc copy before the engine refuses (exit code 22). On Windows and Linux `metal` is refused with `RF-CFG-002` before a job exists |
| `run.scale` | integer, 1 to 8 | `1` | global and per game | Internal resolution multiplier; `1` is native resolution. A larger value is `RF-CFG-002`; 8 is a core limit, not an engine promise |
| `run.fullscreen` | boolean | `false` | global and per game | Start the game full screen. The engine passes it as `--fullscreen` in place of `--window` (SDD-030 section 10) |
| `ui.language` | string (BCP 47 tag) | `"en"` | global | Interface language |
| `ui.theme` | enum `system`, `light`, `dark`, `high-contrast` | `"system"` | global | Interface theme |
| `saves.backup_retention` | integer, 1 to 100 | `5` | global and per game | Number of save backups kept per game; older ones are deleted after a new backup. When this setting cannot be read, no backup is deleted for the limit |
| `saves.auto_backup` | boolean | `true` | global and per game | Back up the card before the first launch after the build changes |
| `overlay.enabled` | boolean | `true` | global and per game | The in-game menu can be opened |
| `overlay.hotkey` | enum `F1`, `F2`, `F3`, `F4`, `F5`, `F6`, `F7`, `F8`, `F9`, `F10`, `F11`, `F12`, `Tab`, `Backquote` | `"F1"` | global | Extra keyboard key that opens and closes the in-game menu; F1 itself stays reserved so that the menu can always be opened |
| `overlay.gamepad_chord` | string | `"select+start"` | global | Gamepad chord that opens the menu: up to three buttons (`select`, `start`, `l1`, `l2`, `l3`, `r1`, `r2`, `r3`, `cross`, `circle`, `square`, `triangle`, `up`, `down`, `left`, `right`) joined by `+`, without repeats; the first is held, then the last is pressed. Empty disables it |
| `overlay.pause_on_open` | boolean | `true` | global and per game | Pause the guest while the menu is open (when the runtime can) |
| `overlay.hud` | enum `off`, `fps`, `compact`, `full` | `"off"` | global and per game | Always-on performance readout |
| `overlay.hud_position` | enum `top-left`, `top-right`, `bottom-left`, `bottom-right` | `"top-left"` | global | Readout corner |
| `overlay.scale` | integer, 50 to 300 | `100` | global | Menu and readout size, percent |
| `overlay.opacity` | integer, 30 to 100 | `80` | global | Panel opacity, percent |
| `overlay.reduced_motion` | boolean | `false` | global | No animated transitions or smoothing in the graph |
| `overlay.high_contrast` | boolean | `false` | global | Opaque panel, strong borders and focus ring |
| `video.window_mode` | enum `windowed`, `borderless`, `fullscreen` | `"windowed"` | global and per game | Window mode. When set, it wins over `run.fullscreen`, and `config list` shows `run.fullscreen` with the source of `video.window_mode`. The runner has two modes only: `fullscreen` starts the game full screen, and `windowed` and `borderless` both start it in a window (`config list` marks this key `not applied` because the in-game menu does not read it; its effect on `run.fullscreen` is the only one today) |
| `video.resolution` | string | `"1280x720"` | global and per game | Window size in windowed mode, `WxH` in plain decimal digits, 640x480 to 7680x4320 |
| `video.aspect` | enum `auto`, `4:3`, `16:9`, `stretch` | `"auto"` | global and per game | Output aspect handling; widescreen works only for titles that support it |
| `video.vsync` | boolean | `true` | global and per game | Vertical sync |
| `video.fps_limit` | integer, 0 or 20 to 360 | `0` | global and per game | Presentation cap. `0` matches the title rate; below the title rate it is not applied by the runtime; applied only when the runtime confirms the capability |
| `video.frame_pacing` | enum `auto`, `late`, `early` | `"auto"` | global and per game | When the limiter waits relative to presenting |
| `video.fps_floor` | integer, 0 or 15 to 120 | `0` | global and per game | Target for dynamic resolution; `0` is off. A non-zero value above a non-zero `video.fps_limit` is `RF-CFG-002` |
| `video.dynamic_resolution` | boolean | `false` | global and per game | Allow the runtime to lower its internal scale to hold `video.fps_floor`; needs a non-zero `video.fps_floor`. The scale the runtime picks is never stored |
| `video.min_scale` | integer, 50 to 100 | `50` | global and per game | Lowest internal scale dynamic resolution may use, percent of the launch scale |
| `video.upscale` | enum `none`, `bilinear`, `fsr1` | `"none"` | global and per game | Final-image upscale pass |
| `video.sharpness` | integer, 0 to 100 | `50` | global and per game | Sharpening amount of the upscale pass |
| `video.texture_filter` | enum `native`, `bilinear` | `"native"` | global and per game | Texture filtering override |
| `video.anisotropy` | enum `1`, `2`, `4`, `8`, `16` | `"1"` | global and per game | Anisotropic filtering, written as text; a number is `RF-CFG-002`. Applied only when the runtime reports support |
| `video.msaa` | enum `off`, `2`, `4`, `8` | `"off"` | global and per game | Multisample anti-aliasing, written as text; a number is `RF-CFG-002`. Applied only when the runtime reports support; a change needs a restart |
| `video.fxaa` | boolean | `false` | global and per game | Post-process anti-aliasing. Applied only when the runtime reports support |
| `audio.volume` | integer, 0 to 100 | `100` | global and per game | Master volume |
| `audio.mute_when_unfocused` | boolean | `true` | global | Silence the game when its window loses focus |
| `audio.latency_ms` | integer, 0 to 500 | `0` | global and per game | Output latency offset; `0` is the runtime default. Applied only when the runtime exposes it |
| `audio.output_device` | string | `""` | global | Device name, at most 128 characters without control characters; empty is the system default. Applied only when the runtime exposes it |

The `overlay.*`, `video.*` and `audio.*` keys belong to the in-game menu of [EPIC-021](../plans/021-in-game-menu.md), whose runtime half does not exist yet. No engine reads them: they can be stored, `config list` marks them `not applied`, and no menu opens in a game. The descriptions above say what they will do. The game process can change only those of them that have a per-game value, plus `run.backend`, `run.scale` and `run.fullscreen`, and only for its own game. Every other key is refused, including the per-game `network.allow_patch_lookup` (a consent) and `saves.*` (they protect user data). Values sent together are checked together: one that breaks a cross-key rule is tried again after the others.

`reforgeon config unset` removes a stored value; the `scan` of `paths.library_dirs` runs only on an explicit `reforgeon library scan` or from the GUI, never as a side effect of another command.

Planned extensions (not keys yet): audio, input mapping, mods, cheats. Each is added here with type, default and meaning before it is implemented.

### 9.2 Environment variables

| Variable | Type | Meaning | Equivalent |
| --- | --- | --- | --- |
| `REFORGEON_DATA_DIR` | path | Data directory | `--data-dir` |
| `REFORGEON_OFFLINE` | `1`, `true`, `0`, `false` | Forbid network access | `--offline` |
| `REFORGEON_REDUCED_MOTION` | any value; empty or `0` means off | Reduced motion in `reforgeon-app` | `--reduced-motion` (`reforgeon-app` only) |
| `REFORGEON_LOG` | filter string (`error`, `warn`, `info`, `debug`, `trace`, or per-target directives) | Log verbosity and targets on stderr and in `logs/` | `--verbose` raises it to `debug` |

The engine adapter sets, for child processes only, `PS2APP_NO_UPDATE_CHECK=1`. That variable belongs to the engine, is not a project setting, and is never read from the user's environment.

The old names `REFORGEON_DATA_DIR`, `REFORGEON_OFFLINE`, `REFORGEON_REDUCED_MOTION` and `REFORGEON_LOG` are still read when the new name is unset, with a warning, and are removed in the second minor version after EPIC-028 (ADR-0019).

Offline rule: `--offline` or `REFORGEON_OFFLINE` wins over `network.allow_toolchain_download`. With offline set and no engine prepared, `engine prepare` fails with exit code 50.

## 10. Versioning

### 10.1 Application

- SemVer `MAJOR.MINOR.PATCH` for the application and for all workspace crates (one workspace version; crates are not released independently at first).
- Git tags `vX.Y.Z`, annotated. Pre-1.0 releases may change commands, flags and schemas in a MINOR version, always with a CHANGELOG entry.
- From 1.0: removing or changing the meaning of a command, flag, exit code, event, error code or JSON field is a MAJOR change; adding any of them is MINOR; fixes are PATCH.
- Commit messages follow Conventional Commits; the changelog follows Keep a Changelog.

### 10.2 Stored file schemas

| File | Current `schema_version` |
| --- | --- |
| `library.json` | 1 |
| `identity.json` | 1 |
| `analysis.json` | 1 |
| `build-manifest.json` | 1 |
| `compat-report.json` | 1 |
| `patches/index.json` | 1 |
| `backup-manifest.json` | 1 |
| `reforgeon-export.json` (in an exported game folder, not in the data directory) | 1 |
| Event envelope | 1 |
| `config.toml` / `settings.toml` | not versioned; unknown keys rejected, new keys have defaults |

Rules:

1. `schema_version` is an integer, starting at 1, incremented on any change that an older reader could misinterpret (removed or renamed field, changed type or meaning). Adding an optional field does not change it.
2. A reader accepts its own version and older ones it knows how to migrate, and rejects a newer version with `RF-LIB-003` without modifying the file.
3. Migrations are one-way and run on first open; before migrating, the previous file is kept as `<name>.bak.v<N>`.
4. Writers always write the newest version. Files are written atomically: write to a temporary file in the same directory, flush, then rename.
5. The engine contract (section 13.3) has its own version, `engine_contract_version`, an integer starting at 1; the engine pin and the contract version are recorded in each `build-manifest.json`.

## 11. Data directory and file formats

### 11.1 Location

Default: `%LOCALAPPDATA%\reforgeon` (Windows), `$XDG_DATA_HOME/reforgeon` or `~/.local/share/reforgeon` (Linux), `~/Library/Application Support/reforgeon` (macOS). Overridden by `--data-dir` or `REFORGEON_DATA_DIR`. The directory is created with user-only permissions where the platform supports them. Nothing is written outside it, except by the user's explicit request (for example exporting a report).

On first start, when the directory `reforgeon` does not exist and the old directory of the same parent (the name from before the rename, in SDD-040 section 4.1) does, the old one is renamed (never copied or deleted). The preparation record of every engine under `engine/` is then set aside, so that each engine counts as not prepared and the user prepares it again (SDD-040 section 4.1). If an engine cannot be checked for this, or the rename fails, the old directory keeps being used and the reason is reported; if both exist, `reforgeon` is used and `doctor` reports the old one. An explicit `--data-dir` or `REFORGEON_DATA_DIR` never triggers a migration.

### 11.2 Layout

```text
config.toml
library.json                      library index (schema_version)
games/<GameId>/identity.json      what `identify` found
games/<GameId>/analysis.json      what `analyze` found (metadata only)
games/<GameId>/settings.toml      per-game settings
games/<GameId>/saves/             memory cards and quick saves
games/<GameId>/saves/backups/<BackupId>/  copied save files and backup-manifest.json
games/<GameId>/patches/           user-supplied patch files
games/<GameId>/patches/index.json patch records of the game (schema_version)
games/<GameId>/mods/              user-supplied mods
games/<GameId>/reports/           compatibility reports
engine/<commit>/                  engine source snapshot and its pinned toolchain
builds/<GameId>/<BuildId>/        generated code, executable, build-manifest.json (never shared)
cache/  logs/  diagnostics/
```

Rules:

- Generated code and executables are translations of the game's own code. They stay under `builds/`, are never uploaded and are excluded from diagnostic bundles.
- `reports/` holds one pair `<BuildId>.json` and `<BuildId>.md` per report; the files contain metadata only and are safe to share.
- Within a build directory, the engine works in `work/` (staged disc copy, intermediate files, engine log). `build-manifest.json` sits at the top of the directory.
- The disc image is never copied into `games/`; `library.json` stores its path. For a build, the adapter stages a private copy (or a reflink) inside `work/`, never a hard link.
- `diagnostics/` bundles contain: application and schema versions, platform, `config.toml` with paths redacted, the last log files, `identity.json` and `analysis.json` of selected games, build manifests without logs of game output. They contain no images, no executables, no generated code.
- Every path taken from user input, from a disc or from a mod is resolved and checked to stay inside its allowed root (`RF-IO-004`).

### 11.3 `identity.json`

Written by `library add`; also the object printed by `identify --json`.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `game_id` | string | Canonical serial, `GameId` |
| `region` | string | `NTSC-U`, `PAL`, `NTSC-J`, `NTSC-K` or `unknown` |
| `disc_version` | string or null | `VER` from `SYSTEM.CNF`, kept only as printable ASCII without spaces of at most 16 characters, otherwise null |
| `media` | string | `cd` or `dvd` (from the volume size) |
| `boot_executable` | object | `{ name: string, size_bytes: integer }`; `name` is the file name from the boot entry, for example the serial-shaped name |
| `video_mode` | string or null | `VMODE` from `SYSTEM.CNF`, `NTSC` or `PAL` in upper case, otherwise null |
| `image` | object | `{ format: "iso" or "chd", size_bytes: integer, sha256: string }` |
| `identified_at` | string | RFC 3339 UTC |
| `tool_version` | string | Application version that wrote the file |

### 11.4 `analysis.json`

Metadata only. Written by `analyze`; also the object printed by `analyze --json`.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `game_id` | string | `GameId` |
| `image_sha256` | string | Hash of the image analysed; the file is stale if it differs from `identity.json` |
| `analyzed_at` | string | RFC 3339 UTC |
| `tool_version` | string | Application version |
| `elf` | object | `{ machine: string, endianness: "little", entry_point: integer, program_headers: [ { kind: string, vaddr: integer, file_size: integer, mem_size: integer, flags: string } ], sections: [ { name: string, vaddr: integer, size_bytes: integer, kind: string } ] }` |
| `instruction_stats` | object | `{ words_swept: integer, by_class: { class name: integer }, unknown_share: number, jump_link_words: integer, distinct_call_targets: integer, return_jumps: integer, other_register_jumps: integer, register_link_jumps: integer, syscall_words: integer }`, as in SDD-020 section 5.6 (plan 003, D-5); counts only. The report field `total_words` is read from `words_swept` |
| `iop_modules` | array | `[ { name: string, size_bytes: integer, source: "disc" or "builtin" } ]`; module names only |
| `warnings` | array of strings | Non-fatal findings, short strings |

### 11.5 `build-manifest.json`

Written by `build`, at the top of the build directory; also the object printed by `build --json`.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `build_id` | string | `BuildId` |
| `game_id` | string | `GameId` |
| `image_sha256` | string | Hash of the disc image used |
| `engine` | object | `EngineRef`: `{ kind, commit, toolchain_manifest_sha256 }` |
| `engine_contract_version` | integer | Version of the adapter contract used |
| `host` | object | `{ os: string, arch: string }` |
| `options` | object | `{ native_only: boolean, jobs: integer }` |
| `started_at`, `finished_at` | string | RFC 3339 UTC |
| `duration_ms` | integer | Total wall time |
| `stages` | array | Six objects `{ stage: 1..6, name: string, status: "ok" or "failed" or "skipped", duration_ms: integer }` |
| `exploration` | object | `{ rounds: integer, new_entry_points: integer }` |
| `vu_programs_translated` | integer | Vector-unit programs translated |
| `fallback_kind` | string | `none`, `runtime-translation` or `emulator`; the last means the result is not a static recompilation |
| `outcome` | string | `succeeded` or `failed` |
| `error_code` | string or null | `RF-` code when failed |
| `artifacts` | object | `{ executable: string (relative path), executable_size_bytes: integer }`; null fields when failed |
| `log` | string | Relative path of the collected engine log |

### 11.6 `compat-report.json`

One file per report, `games/<GameId>/reports/<BuildId>.json`; the `.md` file is generated from it.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `game_id` | string | `GameId` |
| `generated_at` | string | RFC 3339 UTC |
| `tool_version` | string | Application version |
| `disc` | object | `{ region: string, disc_version: string or null, media: string }` (no image hash, to keep reports shareable) |
| `build_id` | string | The build the report covers |
| `engine` | object | `EngineRef` |
| `level` | string | Highest confirmed level, `C0` to `C9` |
| `levels` | array | One record per level reached: `{ level: string, confirmed_at: string, method: "automated" or "manual", evidence: object, notes: string or null }`; `evidence` holds only metadata such as frame counts, statistics, exit status, durations |
| `fallback_fraction` | number or null | Fraction (0 to 1) of executed code that came from a run-time fallback; null when not measured |
| `fallback_kind` | string | As in the build manifest |
| `environment` | object | `{ os: string, arch: string, gpu_class: string, backend: string }` |
| `frame_time` | object or null | `{ mean_ms: number, p95_ms: number, p99_ms: number, samples: integer }`; required from C7 |
| `known_issues` | array | `[ { id: string, summary: string, subsystem: string, severity: string } ]` |
| `next_steps` | array of strings | Short suggestions |
| `first_failing` | object or null | `{ level: "C1".."C9", reason: string }`, the first level whose evidence is missing or rejected; optional, added by EPIC-006 for `FR-COMPAT-004` |

### 11.7 `library.json`

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `updated_at` | string | RFC 3339 UTC |
| `games` | array | Entries below, sorted by `game_id` |

Entry fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `game_id` | string | `GameId` |
| `title` | string or null | User-editable display name; no title database ships with the project |
| `image_path` | string | Absolute path of the disc image, as the user gave it |
| `image_sha256` | string | Hash recorded at import |
| `image_format` | string | `iso` or `chd` |
| `added_at` | string | RFC 3339 UTC |
| `state` | string | Game state (section 3.1) |
| `base_state` | string or null | Underlying state when `state` is `update-available` or `running` |
| `last_error` | string or null | Last `RF-` code, if any |
| `latest_build_id` | string or null | Latest successful `BuildId` |
| `compat_level` | string | Highest confirmed level, `C0` to `C9` |
| `last_played_at` | string or null | RFC 3339 UTC |

### 11.8 `patches/index.json`

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `updated_at` | string | RFC 3339 UTC |
| `patches` | array | Ordered records (insertion order; this is the apply order) |
| `patches[].name` | string | Canonical file name (stored form: `^[A-Za-z0-9][A-Za-z0-9._-]{0,89}\.pnach$`, 96 bytes at most, no `..`, no device name); the same function validates names on add, on lookup storage and on index load |
| `patches[].sha256` | string | Lowercase hex SHA-256 of the stored bytes |
| `patches[].size_bytes` | integer | Size of the stored file |
| `patches[].description` | string | 0 to 200 characters of plain text, no control, line break or bidirectional character |
| `patches[].author` | string | 0 to 100 characters of plain text under the same rule |
| `patches[].origin` | string | `user`, or `lookup:<provider-id>` with `<provider-id>` matching `^[a-z0-9][a-z0-9-]{0,31}$` |
| `patches[].enabled` | boolean | Default false |
| `patches[].added_at` | string | RFC 3339 UTC |
| `patches[].game_id` | string | `GameId` the patch was added for |
| `patches[].disc_version` | string or null | `disc_version` of the game's `identity.json` at add time |
| `patches[].declared_crc` | string or null | Eight hexadecimal digits taken from a `_<crc>` suffix of the file name, informational only |

### 11.9 `backup-manifest.json`

Written last into `games/<GameId>/saves/backups/<BackupId>/`; a backup directory without a valid manifest is incomplete. It holds no path and no content.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | 1 |
| `backup_id` | string | The `BackupId`, equal to the directory name |
| `created_at` | string | RFC 3339 UTC |
| `reason` | string | `manual`, `pre-import`, `pre-restore`, `pre-delete` or `pre-run` |
| `game_id` | string | The `GameId` |
| `build_id` | string or null | The `BuildId` for reason `pre-run`, otherwise `null` |
| `files` | array | `{ name, size, sha256 }` per file: a plain file name, its size in bytes and its lower-case hexadecimal SHA-256; at most 64 files of 64 MiB, 256 MiB in total |

### 11.10 Exported game folder and `reforgeon-export.json`

A successful `simple-build` creates one folder inside the folder the user chose, named by the game serial (`SLUS-00000`, then `SLUS-00000 (2)` and so on; an existing name is never reused). It is created as `reforgeon-part-<JobId>` and renamed when complete. It is outside the data directory and is the user's own; the program never modifies or deletes it after the job ends.

```text
<SERIAL>/
  Start <SERIAL>.cmd      Windows start file (absent when the data directory name is not safe to write into it)
  native/                 the runner and the files named by the exact list of EPIC-025 section 6.3
  game/                   the per-game folder of the build (the runner writes into it)
  saves/                  memory card of this folder only (card.ps2); empty when made
  README.txt              plain-words description and limits
  reforgeon-export.json   the record below
```

`reforgeon-export.json`: `schema_version` (1), `game_id`, `build_id`, `engine` (`kind`, `commit`, `toolchain_manifest_sha256`), `disc_sha256` (the image hash that names the private disc copy), `created_at` (UTC, RFC 3339), `bytes`, `files`, `start_file` (boolean), `needs_reforgeon_data_dir` (always true). No host path and no game content. The folder works only on the computer that made it and only while the data directory and its private disc copy exist. It is made from the user's disc and is for the user's own use; the project never distributes it. The full path of the chosen folder must not contain a semicolon (`;`): the Windows loader cannot start the runner from such a path, so the export refuses it with `RF-OUT-001`.

## 12. Process and trust rules referenced by the contracts

- The user's disc image is opened read-only and never modified, renamed or moved.
- Child processes run in a dedicated working directory under the data directory, under a job object (Windows) or process group (Linux, macOS) so that cancellation terminates the whole tree, with limits on run time, memory and disk.
- The adapter never uses the engine's graphical application or its self-update, and drives the command-line scripts only.
- No telemetry. Diagnostics are local bundles without game content.

## 13. Public interfaces between crates

All signatures below are planned pseudocode, not code. They fix names and responsibilities; exact types may be refined in the owning SDD without changing the names. Layering: `reforgeon-app` and `reforgeon-cli` depend only on `reforgeon-core`; `reforgeon-core` depends on `reforgeon-disc`, `reforgeon-analysis` and `reforgeon-engine`; nothing depends upward. All crates forbid `unsafe` at foundation. Public functions return a typed error that carries an `ErrorCode` (13.6).

### 13.1 `reforgeon-disc` (planned)

```rust
// pseudocode, planned
pub enum ImageFormat { Iso, Chd }
pub enum Region { NtscU, Pal, NtscJ, NtscK, Unknown }
pub enum Media { Cd, Dvd }

pub struct GameId(String);              // validated AAAA-NNNNN
impl GameId { pub fn parse(s: &str) -> Result<GameId, DiscError>; }

pub struct DiscImage { /* opaque, read-only */ }
impl DiscImage {
    pub fn open(path: &Path, limits: &ReadLimits) -> Result<DiscImage, DiscError>;
    pub fn format(&self) -> ImageFormat;
    pub fn read_file(&self, path_in_volume: &str) -> Result<Vec<u8>, DiscError>; // bounded by limits
    pub fn sha256(&self, progress: &mut dyn FnMut(u64, u64)) -> Result<Sha256Hex, DiscError>;
}

pub struct Identity {
    pub game_id: GameId, pub region: Region, pub disc_version: Option<String>,
    pub media: Media, pub boot_executable: BootExecutable,
    pub video_mode: Option<String>, pub image: ImageInfo,
}
pub fn identify(image: &DiscImage, progress: &mut dyn FnMut(u64, u64)) -> Result<Identity, DiscError>;
pub fn parse_system_cnf(bytes: &[u8]) -> Result<SystemCnf, DiscError>;
pub fn canonical_serial(boot_entry: &str) -> Result<GameId, DiscError>;
```

### 13.2 `reforgeon-analysis` (planned)

```rust
// pseudocode, planned
pub struct Analysis {
    pub elf: ElfSummary, pub instruction_stats: InstructionStats,
    pub iop_modules: Vec<IopModule>, pub warnings: Vec<String>,
}
pub fn analyze_boot_executable(
    elf_bytes: &[u8],
    iop_module_names: &dyn IopModuleSource, // supplied by reforgeon-disc through the core
    limits: &AnalysisLimits,
) -> Result<Analysis, ElfError>;
```

The crate reads bytes and returns counts and names. It never returns instruction text or code bytes.

### 13.3 `reforgeon-engine` (planned)

```rust
// pseudocode, planned
pub struct EngineRef { pub kind: EngineKind, pub commit: String, pub toolchain_manifest_sha256: Sha256Hex }
pub enum EngineKind { NativeRecomp }

pub trait Engine {
    fn engine_ref(&self) -> &EngineRef;
    fn contract_version(&self) -> u32;
    fn status(&self, data: &DataDirLayout) -> Result<EngineStatus, EngineError>;
    fn prepare(&self, req: PrepareRequest, sink: &mut dyn EventSink, cancel: &CancelToken) -> Result<EngineStatus, EngineError>;
    fn verify(&self, sink: &mut dyn EventSink, cancel: &CancelToken) -> Result<VerifyReport, EngineError>;
    fn build(&self, req: BuildRequest, sink: &mut dyn EventSink, cancel: &CancelToken) -> Result<BuildOutcome, EngineError>;
    fn run(&self, req: RunRequest, sink: &mut dyn EventSink, cancel: &CancelToken) -> Result<RunOutcome, EngineError>;
}

pub struct BuildRequest { pub game_id: GameId, pub image_path: PathBuf, pub build_dir: PathBuf, pub jobs: u32, pub native_only: bool }
pub struct RunRequest   { pub build_dir: PathBuf, pub image_path: PathBuf, pub memory_card_path: PathBuf, pub options: RunOptions }
pub struct RunOptions   { pub backend: Backend, pub scale: u32, pub fullscreen: bool }

pub struct NativeRecompEngine { /* the first adapter */ }
```

Contract (`engine_contract_version = 1`):

- `prepare` places the pinned snapshot, downloads the pinned toolchain archives, verifies every SHA-256, unpacks inside `engine/<commit>/`. Nothing system-wide, no administrator rights. Emits `engine.download.progress` and `engine.verify.result`.
- `build` runs the engine's port script with the native-only option inside `build_dir/work/`, parses `== [n/6]` stage lines into `build.stage` events, collects the log, and returns data for `build-manifest.json`.
- `run` starts the built executable with the disc path, memory-card path and options, and reports the exit status.
- `EventSink` receives the event structs of section 7; `CancelToken` is checked by the adapter, which terminates the child process tree on cancellation.
- A different engine (including a future own Rust engine) implements the same trait and the same contract version, or a documented newer one.

### 13.4 `reforgeon-core` (planned)

```rust
// pseudocode, planned
pub struct Core { /* owns DataDirLayout, Library, JobRunner, Settings, Engine */ }
impl Core {
    pub fn open(opts: CoreOptions) -> Result<Core, CoreError>;       // data dir, offline flag
    pub fn identify(&self, image: &Path) -> Result<JobHandle<Identity>, CoreError>;
    pub fn library(&self) -> &LibraryStore;                          // add, list, show, remove
    pub fn analyze(&self, target: GameRef) -> Result<JobHandle<Analysis>, CoreError>;
    pub fn engine(&self) -> &EngineService;                          // status, prepare, verify
    pub fn build(&self, id: &GameId) -> Result<JobHandle<BuildManifest>, CoreError>;
    pub fn run(&self, id: &GameId, build: Option<BuildId>) -> Result<JobHandle<RunResult>, CoreError>;
    pub fn report(&self, id: &GameId) -> Result<JobHandle<CompatReport>, CoreError>;
    pub fn settings(&self) -> &SettingsStore;                        // get, set, list (global and per game)
    pub fn doctor(&self) -> Result<DoctorReport, CoreError>;
    pub fn subscribe(&self) -> EventStream;                          // all events of section 7
}
pub struct JobHandle<T> { pub fn id(&self) -> &JobId; pub fn cancel(&self); pub fn wait(self) -> Result<T, CoreError>; }
pub enum GameRef { Id(GameId), Path(PathBuf) }
pub struct LibraryEntry { /* fields of section 11.7 */ }
```

`Core::saves() -> SavesApi` lists, backs up, exports, imports, restores and deletes the save files and backups of a game (`list`, `backup`, `export`, `import`, `restore`, `delete`, `check_card`).

`reforgeon-core` owns the state machines (sections 3.2 and 3.3), the storage layout and the atomic writes, the per-game job lock and the compatibility level logic. Saves, patch, mod and cheat management are added here by later epics and are not part of the foundation interface. The CLI and the GUI call only these functions; neither contains business logic.

### 13.5 `reforgeon-cli` and `reforgeon-app` (planned)

- `reforgeon-cli` (binary `reforgeon`): parses arguments (section 6), calls `Core`, renders human output or JSON, maps `ErrorCode` to exit code (section 6.3). It exposes no public library API.
- `reforgeon-app` (binary `reforgeon-app`): GPUI Kit GUI over `Core`; created only after the GUI design gate. It uses `Core::subscribe` for live state and issues the same operations as the CLI.

### 13.6 Error type shared by all crates

```rust
// pseudocode, planned
pub struct ErrorCode(&'static str);          // "RF-DISC-001"
pub trait HasErrorCode { fn code(&self) -> ErrorCode; fn exit_code(&self) -> i32; }
```

Each crate defines its own error enum (`DiscError`, `ElfError`, `EngineError`, `CoreError`) implementing `HasErrorCode`. The mapping from code to exit code is the table in section 8.1; it lives in one place, `reforgeon-core`.

### 13.7 Planned, not created

| Crate | Role | Note |
| --- | --- | --- |
| `reforgeon-oracle` | PCSX2 PINE client and savestate reader for differential tests | Oracle runs as a separate process |
| `reforgeon-mcp` | MCP server, a thin wrapper over the same `Core` API | After the CLI |
| `reforgeon-ir`, `reforgeon-translate`, `reforgeon-runtime` | Own Rust engine | Behind the gate described in [`../architecture/overview.md`](../architecture/overview.md); may need isolated, justified `unsafe`, policy in an ADR |

## 14. Planned documents that depend on this one

PRDs under `docs/prds/`, the design documents `docs/sdds/010` to `050`, the compatibility pages under `docs/compatibility/`, the strategy under `docs/testing/`, and the ADRs 0002 to 0009 in `docs/adrs/` shall use the identifiers, states, codes and names defined here.
