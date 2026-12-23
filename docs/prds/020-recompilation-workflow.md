# PRD 020: Recompilation workflow

> **Note of 2026-12-22:** the requirements about preparing and driving an external engine are withdrawn with it (ADR-0021). A build packages the prebuilt player, with no download and no compiler (ADR-0022). The requirements below have not been rewritten yet.


## Summary

- Covers identify, analyse, engine preparation, build, progress, cancellation and failure handling.
- Analysis is metadata only and runs without the engine and without network access.
- The engine is driven through its command-line scripts only, with its update check off; it never receives a path through which the user's image could be changed.
- Spike S1 measured 59 to 193 seconds from disc to executable on a reference machine; the budget is 5 minutes (`NFR-PERF-001`).
- This PRD holds 17 requirements (`FR-RECOMP-001` to `017`).

## Workflow

| Step | Job kind | Needs engine | Needs network | Output |
| --- | --- | --- | --- | --- |
| Identify | `identify` | No | No | `identity.json` (level C1) |
| Analyse | `analyze` | No | No | `analysis.json` (level C2) |
| Prepare engine | `engine-prepare` | Downloads it | First use only | `engine/<commit>/` |
| Build | `build` | Yes | No | `builds/<GameId>/<BuildId>/` (level C3) |

## Engine contract

The first engine is the project's fork of an MIT-licensed C++ recompiler, pinned to a commit (ADR-0003). The adapter sets `PS2APP_NO_UPDATE_CHECK=1`, drives the command-line scripts with the native-only option, parses the `== [n/6]` stage lines into `build.stage` events, and runs child processes in a dedicated working directory with a job object or equivalent (ADR-0002). Toolchain archives are pinned by SHA-256 (ADR-0005).

## Out of scope

- Reading, showing or sending game code, disassembly or generated code to any tool or service.
- An own recompilation engine (gated, Phase 4).

## Requirements

Each requirement is one testable statement. Milestones M1 to M5 and phases are defined in PRD 000; priorities are must, should or could. Epic identifiers are provisional and are fixed in the roadmap stage. Traceability to decisions, design documents and verification is in `traceability.md`.

| ID | Requirement | Milestone | Priority | Epics | Acceptance criterion |
| --- | --- | --- | --- | --- | --- |
| `FR-RECOMP-001` | The platform shall produce `analysis.json` for a disc through `reforgeon analyze`, containing boot-executable metadata (ELF headers, sections, segments, instruction-class statistics and IOP module list), and shall record level C2 from it. | M1 | must | EPIC-003, EPIC-005 | `reforgeon analyze <image>` on a fixture writes `analysis.json` that validates against its schema and sets the game's level to C2 in the next report. |
| `FR-RECOMP-002` | The platform shall run `identify` and `analyze` without the engine and without network access. | M1 | must | EPIC-002, EPIC-003 | On a data directory with no `engine/` folder and with `--offline`, both commands succeed on a fixture. |
| `FR-RECOMP-003` | The platform shall prepare the pinned engine by placing the engine snapshot, downloading each pinned toolchain archive, verifying its SHA-256 and unpacking inside `engine/<commit>/`, without administrator rights and without system-wide installation. | M1 | must | EPIC-004 | Run as a standard user, `reforgeon engine prepare` ends with exit code 0, `reforgeon engine verify` ends with exit code 0, and no file or environment change exists outside the data directory. |
| `FR-RECOMP-004` | The platform shall stop on any SHA-256 mismatch during preparation, delete the unverified file and report the case with an `RF-ENGINE-NNN` code. | M1 | must | EPIC-004 | Serving a deliberately altered archive from a local test server makes `engine prepare` fail, leaves no unverified file in `engine/`, and returns the engine-not-prepared exit code 20 on the next `build`. |
| `FR-RECOMP-005` | The platform shall drive the engine only through its command-line scripts with the native-only option and `PS2APP_NO_UPDATE_CHECK=1`, and shall never start the engine's graphical application or its self-update. | M1 | must | EPIC-004 | A test with a stand-in engine script records the command line and environment of each invocation and shows the native-only option, the variable, and no call to a graphical application. |
| `FR-RECOMP-006` | The platform shall translate the engine's six build stages (disc, executable, translate, explore, vector-units, build) into `build.stage` events, in order, with start and end times. | M1 | must | EPIC-004, EPIC-005 | With the stand-in engine, `reforgeon build --json` emits six `build.stage` events numbered 1 to 6, and a `job.finished` event. |
| `FR-RECOMP-007` | The platform shall write a `BuildId` directory per build containing the generated output and a `build-manifest.json` with the engine reference, image hash, stage durations, exit status and log location. | M1 | must | EPIC-004, EPIC-007 | After a build, `builds/<GameId>/<BuildId>/build-manifest.json` validates against its schema and the directory name matches the `BuildId` format. |
| `FR-RECOMP-008` | The platform shall never overwrite an existing build: a rebuild shall create a new `BuildId`, and generated code shall stay under `builds/`. | M1 | must | EPIC-004, EPIC-007 | Two builds of one fixture produce two directories with different `BuildId` values and unchanged content in the first. |
| `FR-RECOMP-009` | The platform shall show the build's current stage, elapsed time and the tail of the engine log in the CLI and the GUI while the build runs. | M1 | must | EPIC-005, EPIC-008 | In the CLI, `job.progress` and `job.log` events appear during a build; in the GUI, a test finds the stage name, elapsed time and log lines on the progress screen. |
| `FR-RECOMP-010` | The platform shall let the user cancel a queued or running job so that, when the cancel command returns, no engine descendant process remains and the job is in state `cancelled`. | M1 | must | EPIC-004, EPIC-007, EPIC-005 | Cancelling a build of the stand-in engine with child processes ends with exit code 40, job state `cancelled`, and an empty list of processes started from the working directory. |
| `FR-RECOMP-011` | The platform shall, when a build fails, set the game state `build-failed`, keep the log, name the failing stage and return exit code 21, and shall leave earlier successful builds usable. | M1 | must | EPIC-004, EPIC-007 | A stand-in engine that fails at stage 4 yields the state `build-failed`, exit code 21, an `RF-ENGINE-NNN` code naming stage 4, and an earlier fixture build still runs. |
| `FR-RECOMP-012` | The platform shall give the engine a disc path whose modification cannot reach the user's original image, because the engine hard-links disc images on Windows. | M1 | must | EPIC-004 | After a build with a stand-in that writes to its input path, the original image hash is unchanged and its hard-link count is 1. |
| `FR-RECOMP-013` | The platform shall run engine child processes in a dedicated working directory under the data directory, within a job object or the equivalent of the platform, with the parallelism taken from `engine.jobs`. | M1 | must | EPIC-004 | The stand-in engine records its working directory and parallelism argument; the directory is under the data directory and the argument equals the configured `engine.jobs`. |
| `FR-RECOMP-014` | The platform shall check the free disk space before preparation and before a build and shall refuse to start with an `RF-IO-NNN` code and exit code 30 when the space is insufficient. | M1 | should | EPIC-004, EPIC-005 | With a test hook that reports 1 MiB of free space, `engine prepare` and `build` return exit code 30 and start no child process. |
| `FR-RECOMP-015` | The platform shall return exit code 50 and start no download when a step needs the network and `--offline`, `REFORGEON_OFFLINE` or `network.allow_toolchain_download=false` forbids it. | M1 | must | EPIC-004, EPIC-005 | On an empty data directory with `--offline`, `reforgeon engine prepare` returns exit code 50 and no network connection is attempted. |
| `FR-RECOMP-016` | The platform shall persist every job with its `JobId`, kind and state, shall run one build at a time by default, and shall mark a job found `running` after an unclean exit as `failed`. | M2 | should | EPIC-007 | A test kills the core during a stand-in build; on the next start the job is `failed`, no engine process remains, and a new build can be queued. |
| `FR-RECOMP-017` | The platform shall refuse to prepare an engine commit that has no pinned toolchain manifest hash. | M1 | should | EPIC-004, EPIC-016 | Setting `engine.commit` to a commit absent from the pinned list makes `engine prepare` fail with an `RF-ENGINE-NNN` code before any download. |

## Open points

- Run-time compilation of code first seen at run time was not exercised in spike S1; its pauses and cache are unmeasured (see `FR-RUN-009`).
- Whether the engine snapshot is bundled with the application or fetched at preparation time is not fixed by the decisions; `FR-RECOMP-003` allows both.

## References

References: `docs/research/index.md`, `docs/research/spike-s1.md`, `docs/adrs/0001-project-license.md`; shared names are defined in `docs/sdds/000-shared-definitions.md`.
