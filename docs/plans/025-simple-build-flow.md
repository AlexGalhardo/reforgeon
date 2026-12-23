# EPIC-025: Simple build flow in the launcher

**Note of 2026-12-22:** this plan was written for the earlier launcher toolkit. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). Toolkit names, APIs and files below are historical; do not dispatch the app tasks as written.

## Summary

- Detailed plan, written on 2026-11-28 after a source survey of `release/v0.6.0`, the branches of EPIC-021, EPIC-013 and EPIC-024 as they were then (unmerged), the pinned toolkit sources, the engine fork at `reforgeon/base` and the crates of the three approved dependencies. Reviewed and finalised on 2026-11-28 by `specialist-runtime`. Nothing in this file is implemented.
- Note of 2026-11-28, after the survey: `release/v0.6.0` now holds the launcher half of EPIC-021 (the menu does not open in games and its 29 settings are not applied yet), the app part of EPIC-013 (a fake pad only, no real controller support) and delivery 1 of EPIC-024. The findings below keep the state seen at survey time. The remaining prerequisites still apply: the runtime half of EPIC-021 for any step that needs the menu in games, and real controller support for the pad path of the app tasks. The core tasks of EPIC-023 are no longer a prerequisite: EPIC-023 comes after M-A (roadmap section 6.4).
- Goal: the whole launcher flow is three actions. The user chooses a disc image (click, or drop it on the window), chooses the folder where the result is saved, and clicks Build. Everything else (build tools, import, identification, analysis, the build, the copy to the chosen folder) happens by itself, with plain progress and plain error messages that say what to do next. No engine, toolchain, job-count or compatibility-level choice appears anywhere in this flow.
- What a build gives today is a **folder**, not a single file, and it does not run on its own: the runner needs the private disc copy, a game folder, a memory card path and the toolchain's runtime DLL and compiler (section 6.1, with file and line evidence). By maintainer decision D-1 this epic saves a **game folder** (the runner, its DLLs, the game folder, its own saves folder and a small start file). The folder works **only on this computer, only while REFORGEON's data folder is still here**, and every text says so. A one-file pack that embeds the disc is a separate, later epic (`EPIC-027`, section 6.12) that may ship only if it proves itself; it never blocks this epic.
- Nobody has run a build outside the data directory. That is the first thing this epic proves: `TASK-470` is a local smoke check with a synthetic ELF that needs no code from this epic and runs before any of it. If it fails the epic stops and the maintainer decides (section 6.1.2).
- The global settings screen is reduced to what the maintainer asked for: the theme and the planned automatic-update toggle (`network.auto_update`, EPIC-023 D-2). Every other key keeps its place in the registry, the configuration file and `reforgeon config`, and gets an automatic value or a stated reason (section 6.8). The F1 in-game menu (EPIC-021) is unchanged and is where the in-game keys are edited.
- The first run is automatic but never silent: one dialog says what will be downloaded (10 archives, 360,947,417 bytes on Windows, checked against the built-in pin), from where, and how much disk space follows. The click on "Download and build" in that dialog is the single consent and applies to this run only (D-6). A cancelled preparation keeps the verified archives, so the next try resumes at file granularity (section 6.6).
- `engine.commit` has no default today, so a fresh install cannot build. Setting it to the built-in pin, with a test that keeps the two equal, is an explicit prerequisite task (`TASK-471`).
- Work order follows the crate owners: `TASK-470` starts now (no crate); core and CLI tasks (`TASK-471` to `TASK-479`) start now: the launcher half of EPIC-021 is integrated, and EPIC-023 comes after M-A (roadmap section 6.4); app tasks (`TASK-480` to `TASK-488`) wait for EPIC-013 and the core tasks; `TASK-489` is a manual session on the maintainer's machine. Everything uses synthetic images, fake backends and fake pads.
- Three dependencies are approved by the maintainer (D-3, D-4, D-5) and were checked on 2026-11-28 against crates.io and the official repositories (section 6.5): `rfd` `=0.18.0`, `fs4` `=1.1.0` and an unstable windowing feature of the already pinned UI toolkit. Each has a fallback that works without it, by keyboard. The checks found no blocker, and two corrections to the first draft: the toolkit feature changes one line of `Cargo.lock` (not nothing), and `rfd` on Linux needs a backend feature chosen at build time.
- EPIC-025 works with today's engine adapter and does not depend on EPIC-026, whose Delivery 2 may later replace the adapter underneath it. Everything sits behind one new core API (`Core::simple_support`, `Core::simple_plan`, `Core::simple_build`), so the engine can change underneath it.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-025` |
| Name | Simple build flow in the launcher |
| Phase | 2 Universal Launcher MVP |
| Milestone | M1b follow-up (the GUI import and build flow made non-technical); planning label only |
| Priority | P1 |
| Size | L (core and CLI part M, app part M to L) |
| Owner role | `TASK-470`: runtime (a senior with the prepared engine, no crate files); `TASK-471` to `TASK-479`: Senior, Rust systems (`senior-a`); `TASK-480` to `TASK-488`: Senior, launcher UI and input (`senior-d`); `TASK-489`: the maintainer |
| Status | `TODO` (`TASK-470` and the core part startable now; EPIC-023 comes after M-A; app part waits for EPIC-013 integrated and the core part) |
| Depends on | `EPIC-004`, `EPIC-005`, `EPIC-007`, `EPIC-008` delivery 1, `EPIC-009`, `EPIC-010`, `EPIC-016` (all integrated); `EPIC-021` (its launcher half is integrated); `EPIC-023` no longer blocks this epic: it comes after M-A and is rebased onto it (`settings.rs`, `error.rs` and the SDD-000 registry are shared); `EPIC-013` (app files must be free); linked, not blocking: `EPIC-018` (strings), `EPIC-022` (landing page captures), `EPIC-024` (platform refusal, section 12), `EPIC-026` (native engine, independent) |
| Crates touched | `crates/reforgeon-core/` and `crates/reforgeon-cli/` (one agent, `TASK-471` to `TASK-479`), then `crates/reforgeon-app/` (another agent, `TASK-480` to `TASK-488`); never two agents in one crate at the same time, section 19. The root `Cargo.toml` is never edited; `crates/reforgeon-core/Cargo.toml` and `crates/reforgeon-app/Cargo.toml` gain the three approved entries |
| Branch | `epic/025-simple-build-flow` from the active release branch |
| Target release | `v0.7.0` (planning label) |
| Wave | After EPIC-021 and EPIC-013 |
| Task identifier block | `TASK-470` to `TASK-489` (all twenty used) |

## 2. Objective

After this epic a person who knows nothing about recompilation can open the launcher, drop a PlayStation 2 disc image on it (or click to choose one), choose a folder, click Build, and end with a game folder in the chosen place. The same operation exists as one command (`reforgeon make`), so it is testable without a window. Every state of the flow (empty, dragging over, invalid file, unsupported disc, disc already imported, checking, download needed, preparing, building, saving, cancelled, failed, low disk space, finished) has a plain English text, a keyboard path, a screen reader name and a test. The launcher never writes into the chosen folder except by creating one new folder there with a staged copy, never replaces or deletes a user file, and never modifies the disc image. The result says only what is known: the build finished, where the folder is and how big it is; whether the game starts or plays is not claimed, and the limits of the folder (this computer only, only while REFORGEON's data is here, for the user's own use) are stated wherever the folder is offered.

## 3. Value

It closes the part of `FR-VISION-009` that needs a clean-profile walk-through without a terminal, completes the file selection and drag-and-drop part of `FR-IMPORT-001`, delivers the consent dialog of `FR-DIST-002` and the free-space check of `FR-RECOMP-014`, and makes the landing page able to show the real flow. It also gives the maintainer one command that runs the whole path, which shortens manual testing on the six owned games.

## 4. Requirements covered

### 4.1 Closed or partly closed by this epic

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-IMPORT-001` (GUI part) | File choice by click (built-in browser, native dialog after D-3), drop from the operating system after D-4, typed path always; one file at a time | ADR-0009 | SDD-040, SDD-050 |
| `FR-DIST-002` | The consent dialog lists archives, origins and sizes before any connection; no byte is requested before the click (`TASK-476`, `TASK-483`) | ADR-0005 | SDD-030 |
| `FR-RECOMP-014` | Free space checked before preparation, before the build and before the copy; refusal with `RF-IO-003`, exit code 30 (`TASK-473`, `TASK-477`) | ADR-0005 | SDD-030 |
| `FR-VISION-009` (partly) | A tester goes from a disc image to a game folder with three actions; the clean-profile walk-through itself is `TASK-489` | none | none |
| `NFR-PRIV-001` | No network use except the one consented download and the update toggle of EPIC-023; the flow adds no telemetry | ADR-0004 | SDD-030 |
| `NFR-A11Y-001` to `NFR-A11Y-004` (flow part) | Keyboard, pad, screen reader names, both themes and high contrast (`TASK-488`) | none | none |

### 4.2 Proposed new requirements (for `docs/prds/`, added by the orchestrator)

| Proposed id | Text |
| --- | --- |
| `FR-FLOW-001` | The launcher shall offer a build flow of three user actions: choose a disc image, choose an output folder, click Build; preparation, import, identification, analysis, build and copy shall run without further input except one download consent. |
| `FR-FLOW-002` | The flow shall show no engine, toolchain, job-count, compatibility-level or settings choice, and every error shall be shown as a plain sentence that says what to do next, with the code and log behind a Details control. |
| `FR-FLOW-003` | The output step shall create one new folder inside the chosen folder through a staged copy and an atomic rename, shall never overwrite, replace or delete an existing file or folder, and shall leave nothing behind after a failure or a cancellation. |
| `FR-FLOW-004` | The result shall state only what is known (the build finished, where it is, its size) and shall not state that a game is playable. |
| `FR-FLOW-005` | The same flow shall be available from the command line as `reforgeon make` with the same checks, the same consent rule and the same exit codes. |

### 4.3 Left to other epics or blocked

| Requirement or item | Owner or reason |
| --- | --- |
| A single self-contained file (the engine fork's one-file pack) | Follow-up epic `EPIC-027` (planning label, section 6.12), decided by the maintainer in D-1: tested first, shipped only if it works, never blocks this epic. It needs adapter work and embeds the user's disc |
| Linux, macOS and Windows on ARM builds | The pin holds toolchain archives for Windows x86-64 only (`crates/reforgeon-engine/src/builtin_pin.toml`, tables `pins.toolchain.windows`); the launcher says so before a disc is chosen (section 12) |
| Controller mapping screens | `EPIC-013` |
| In-game settings | `EPIC-021` (F1 menu) |
| Localisation of the new strings | `EPIC-018`; every string is written with `@tr` so the catalogue can pick it up |
| Game detail, saves, patches, mods, reports screens | Unchanged; reachable from the Library |

## 5. Scope and out of scope

### 5.1 In scope

- The proof that a build runs outside the data directory, before any code (`TASK-470`).
- The built-in `engine.commit` default and its drift test (`TASK-471`).
- The output folder rules, the remembered folder, free-space checks, the staged copy, the start file and the export record (`TASK-472` to `TASK-475`).
- The platform and download plan (`TASK-476`), the pipeline job (`TASK-477`), the command (`TASK-478`), end-to-end tests with a fake engine and the protection of the private disc copy (`TASK-479`).
- The app seam, the flow model, the plain text catalogue, the Home screen and its states, the consent dialog, progress, cancel and resume, the finished and failed states, the built-in file browser (`TASK-480` to `TASK-485`).
- The reduced settings screen (`TASK-486`).
- The native file dialog and the file drop from the operating system, both approved (`TASK-487`).
- Whole-flow input, screen reader and theme tests with synthetic captures for the landing page (`TASK-488`) and the manual session (`TASK-489`).

### 5.2 Out of scope

- Any change to `crates/reforgeon-engine/`, `crates/reforgeon-disc/`, `crates/reforgeon-analysis/` and to the engine fork (read-only; the flow uses the existing adapter, so EPIC-026 can replace it). Anything `TASK-470` finds that needs a change there is a stop condition (section 17).
- A single-file executable (`EPIC-027`), an installer for game folders, shortcuts on the desktop.
- Sharing of game folders: they are made from the user's disc and are for the user only (`.agents/rules/licensing.md`).
- Batch building of several discs at once (one disc per run).
- New compatibility claims: no level is shown in this flow.
- Removing keys from the registry: keys stay (CLI, tests, EPIC-021), only the screen changes.

### 5.3 File scope

- `TASK-470`: `docs/engine/export-smoke.md` only (new). No crate, no fork file.
- Core and CLI tasks (`TASK-471` to `TASK-479`), now (the launcher half of EPIC-021 is integrated, and EPIC-023 comes after M-A): `crates/reforgeon-core/src/settings.rs` (the `engine.commit` default, one new key, one new value kind), `src/error.rs` (the new codes and their exit codes), `src/output/` (new: `mod.rs`, `target.rs`, `space.rs`, `select.rs`, `copy.rs`, `start.rs`, `record.rs`), `src/simple/` (new: `mod.rs`, `support.rs`, `plan.rs`, `run.rs`), `src/events.rs` and `src/state.rs` (one event, one job kind), `src/identify.rs`, `src/analyze.rs`, `src/build.rs`, `src/engine_service.rs`, `src/scheduler.rs` (class mapping only) (extract the job bodies and add read-only accessors, no behaviour change), `src/lib.rs` (declare and re-export only), `crates/reforgeon-core/Cargo.toml` (`fs4`, one test helper binary), `crates/reforgeon-core/tests/engine_default.rs`, `output_*.rs`, `simple_*.rs`, `tests/support/`; `crates/reforgeon-cli/src/` (`args.rs`, `commands.rs`, `backend.rs`, `core_backend.rs`, `exit.rs`, `handlers/make.rs` new, `handlers/mod.rs`, `render/`), `crates/reforgeon-cli/tests/wired_make*.rs`, goldens.
- App tasks (`TASK-480` to `TASK-488`), after EPIC-013 is integrated: `crates/reforgeon-app/src/` (`backend.rs`, `bridge.rs`, `controller.rs`, `router.rs`, `flow.rs` new, `opener.rs` new, `browser.rs` new, `picker.rs` new, `drop.rs` new, `view/plain.rs` new, `view/settings.rs`), `crates/reforgeon-app/ui/` (the Home, browser, Settings and dialog screens, the plain text catalogue, the shared types and the window), `crates/reforgeon-app/Cargo.toml` (`rfd`, the toolkit feature), `crates/reforgeon-app/tests/`, `crates/reforgeon-app/examples/shots.rs`.
- Shared files: the root `Cargo.toml` is never edited. `Cargo.lock` changes only through `cargo` in `TASK-473` (`fs4`), `TASK-487` (`rfd` and the toolkit feature) and the hand-off lists the exact packages (section 6.5). The orchestrator edits, in the commit that approves each dependency or before the task that needs it: `.agents/rules/dependencies.md` (rows of section 6.5.4), `THIRD_PARTY_NOTICES.md` (rows of section 6.5.4; `tools/release/check_notices.py` must pass), `docs/sdds/000` to `050` (the text of `025-sdd-edits.md`), `docs/prds/` (section 4.2). `deny.toml` needs no edit (section 6.5.3).
- Everything else is read-only for this epic. A change outside the file scope is a stop condition.

## 6. Design

### 6.1 What a build produces and needs today

All evidence is from `release/v0.6.0` and from the engine fork at the pinned base (read only, nothing checked out or run). "Not verified" means the code suggests it but nobody has run it.

| Question | Answer | Evidence |
| --- | --- | --- |
| Where does a build go? | `<data dir>/builds/<GameId>/<BuildId>/`. The default data dir is `%LOCALAPPDATA%\reforgeon` (ADR-0011 Q-8) | `crates/reforgeon-core/src/layout.rs:116` (`builds_dir`); `crates/reforgeon-core/src/build.rs:536` (`create_private_dir(&self.dirs.builds_root)`) |
| What is in it? | `native/` (the **whole** CMake build folder `build/native-<game>` of the engine, moved), `game/` (the per-game folder), `generated/` (translated code), `build.log`, `build-manifest.json`. If the move fails, outputs stay in the engine root and the manifest records `in_place` | `crates/reforgeon-engine/src/manifest.rs:126-170` (`finalize_outputs`, `relocate_dir`); `scripts/port.sh:220` of the fork configures `-B "$native"` |
| What does the runner receive when started? | `--disc <private image> --window --game-dir <build>/game --memcard <card>` and the working directory `<build>/game`; the toolchain directories are on `PATH` | `crates/reforgeon-engine/src/launcher.rs:274-300` (`run_spec`), `launcher.rs:145-149` (`RunLayout::in_build_dir`) |
| Which disc does it read? | The **private, sealed copy** `<data dir>/cache/disc/<sha256>.iso`, never the user's file | `crates/reforgeon-core/src/build.rs:140-215` (`private_disc`); `launcher.rs:284` |
| Where is the memory card? | `<data dir>/games/<GameId>/saves/<card file>` | `crates/reforgeon-core/src/run.rs:178-187` |
| Does it start by double click? | **No.** Without arguments the runner prints its usage and exits, unless it carries an appended one-file bundle | fork `host/main.cpp:729-731` (`use_self_bundle`, `return usage()`) and `host/main.cpp:875-876` |
| Which files must sit beside the runner? | `SDL2.dll` (copied beside it by the build) and, when present, `dxcompiler.dll` and `dxil.dll`. The graphics library `wgpu-native` is linked statically. The C++ library and the compiler runtime are linked statically (`-static-libgcc -static-libstdc++`), but `PS2_WIN_STATIC` is off in a normal build, so the thread library (`libwinpthread-1.dll`, pulled in by `pthread`) was expected to be found through the `PATH`. `TASK-470` corrected this for the runner executable: its import table lists no `libwinpthread-1.dll`, and it started with the toolchain absent from `PATH`. Libraries compiled at run time were not examined | fork `CMakeLists.txt:19-26`, `CMakeLists.txt:254` and `698-711` |
| Does it need a compiler at run time? | Yes, for code it meets and the build did not translate (background translation). It looks for a compiler through `PS2_VU_CXX`, then `<exe dir>/compiler/...`, then **the absolute compiler path baked in at build time** (`PS2_LIVE_DEFAULT_CXX` = `CMAKE_CXX_COMPILER`, which is inside the data directory), then `CXX`, then the `PATH`. So a copied runner finds the compiler only while that engine folder exists | fork `runtime/src/live_build.cpp:324-350` (`find_compiler`), `CMakeLists.txt:132`; SDD-030 section 10 |
| What does the runner write while it runs? | Compiled libraries into `<game dir>/vu1-live` and `<game dir>/ee-live`, logs (a `ps2run_*.log` file in a folder, else the system temp folder) and a `keys.ini` file for key bindings (its folder was not verified; `TASK-470` records it). The game folder must therefore be writable | fork `host/main.cpp:916-975`, `host/main.cpp:165-185`, `host/keymap.cpp:105`; `docs/plans/021-in-game-menu.md` D-24 |
| What does the launcher's own run set that a start file would not? | A cleared environment with `PATH` made only of the seven toolchain folders plus `System32`, `HOME` and temp folders under `cache/`, `PS2_SCALE`; and, from EPIC-021, a per-run settings snapshot that is deleted when the run ends. A start file starts with the user's own environment and no snapshot, so the in-game menu runs with the runtime's own defaults and nothing the launcher stores (scale, key bindings, video settings) applies | SDD-030 section 8.1 and 10; `docs/plans/021-in-game-menu.md` D-3, D-24 |
| Does the whole thing run from a folder outside the data dir? | **Run once, synthetic only (`TASK-470`, `docs/engine/export-smoke.md`).** Before that check this was not verified: the relocation into `builds/` was exercised by the synthetic smoke build (120 frames, `docs/engine/pin-record.md` section 6), which built and ran the runner in a scratch folder with the toolchain on `PATH`, from an ELF argument and not from `--disc`. A copy to an arbitrary folder, started by a start file, with `--disc` and `--memcard`, had never been run. `TASK-470` ran it with a synthetic ELF and image: it starts and stops by itself, except that a `;` in the full path stops the runner from starting (section 6.1.2). Real games and run-time compilation stay with `TASK-489` | `docs/engine/pin-record.md:167-173`; `docs/engine/smoke-without-disc.md` |
| Does a build keep anything that came from the disc? | The sealed disc copy stays in `cache/disc` (never copied). The runner contains the code translated from the game's own program, and `game/` may hold extracted files (SDD-030 section 10 mentions a "pre-extracted executable"). Not verified for the folder `game/`: `TASK-470` lists the file names, types and sizes of a synthetic build, and `TASK-489` records for real games only whether `game/` holds anything besides generated tables and caches (yes or no) | `crates/reforgeon-core/src/build.rs:138-215`; SDD-030 section 10 |
| Is there a single-file option? | The fork has one: a fully static runner (`PS2_WIN_STATIC`, `scripts/pack_runner.sh`) with a `PS2PACK1` bundle appended (assets, virtual disc spans, live libraries). The adapter never calls it, and `pack_runner.sh` expects `generated/<name>` in the engine root, where the adapter no longer leaves it | fork `CMakeLists.txt:19-26`, `scripts/pack_runner.sh:1-7`, `runtime/include/ps2/disc_bundle.hpp:1-90`; `manifest.rs:162-170` |
| How big is the preparation? | 10 archives, 360,947,417 bytes (Windows); 379 s for the first `engine prepare`; engine folder about 1.75 GB plus a download cache of about 0.4 GB | `crates/reforgeon-engine/src/builtin_pin.toml` (sum of `size_bytes`); `docs/engine/pin-record.md:156-167` |
| Is there a free-space check? | **No.** Only the reaction to a full disk exists (`StorageFull` to `RF-IO-003`). `FR-RECOMP-014` is open | `crates/reforgeon-core/src/error.rs:137` (`from_io`); no `available_space` anywhere in `crates/` (searched) |
| Does `engine.commit` have a default? | No. It is `Default::Null`, although SDD-000 section 9.1 already says the default is "the commit pinned by the release"; `Core::engine` fails with `RF-ENGINE-008` while it is unset, so a fresh install must run `reforgeon config set engine.commit <40 digits>` once (recorded in `docs/engine/pin-record.md` section 6). `TASK-471` makes the code match the SDD | `crates/reforgeon-core/src/settings.rs:143-150`; `crates/reforgeon-core/src/engine_service.rs:24-38`; SDD-000 section 9.1 |
| Which codes can the build steps raise today? | The engine crate raises `RF-ENGINE-001` to `-009`, `RF-NET-001`, `RF-NET-002` and `RF-IO-001` or `-003`; SDD-030 section 12 additionally documents `RF-ENGINE-010` to `-013`, `-020`, `-021`, `-030` and `-040` for the script and run steps. `RF-ENGINE-010` therefore means "build failed in stage n" and cannot be reused | `crates/reforgeon-engine/src/error.rs:62-76`; SDD-030 section 12 |

**Conclusion.** A build is a set of folders in the data directory that the launcher starts with the right arguments. Taking the runner out of that setting does not give a working program: it needs the sealed disc copy (which stays in `cache/disc`), a game folder, a card path and, for code the build did not translate, the toolchain's compiler. The smallest honest output is **a game folder plus a start file** that supplies those arguments on the same computer (section 6.2), and it is only an output once `TASK-470` has shown that it runs. A single self-contained file is possible only through the fork's pack, which is not wired and would embed the user's disc; that is `EPIC-027` (section 6.12), not this epic.

#### 6.1.1 Proven, and not proven

| Statement | Status | Proved or settled by |
| --- | --- | --- |
| The runner takes `--disc`, `--window`, `--game-dir`, `--memcard` and works in `game/` | Proven by reading the adapter and the fork; run only inside the data directory | `launcher.rs:274-301`, `host/main.cpp` |
| The sealed copy is named by the image hash and is not removed by `library remove` (it only deletes folders of the game), by `reforgeon-core`'s other operations or by anything in `cache/` today. **But** `private_disc` reuses an existing copy only for an ISO image; for a CHD image it writes a new temporary copy and then removes the old file and renames the new one in, on every build and every launcher run (`build.rs:158-215`). On Windows that removal fails while a saved folder's game has the file open, and for a moment the file does not exist | Proven by reading `build.rs`, `library.rs`; the CHD behaviour is a finding of this review | `TASK-479` (a test, and a change that keeps an existing copy whose hash is right) |
| The runner starts from a copy outside the data directory | Proven for a synthetic ELF and image, with the change of section 6.1.2; unproven for real games | `TASK-470`, `TASK-489` |
| The runner starts with only the toolchain's `llvm-mingw/bin` first on `PATH` (thread library) | Not needed: the runner started with the toolchain absent from `PATH` and does not import the thread library (libraries compiled at run time not examined) | `TASK-470` |
| `--game-dir` and `--memcard` accept paths relative to the working directory, and a folder name with a space, `&`, `(` or a non-ASCII letter | Proven for the names listed in `docs/engine/export-smoke.md`, except `;` (refused, section 6.3) | `TASK-470` (the start file is written by hand from the template of section 6.2) |
| `--disc` accepts a synthetic ISO that holds the synthetic ELF | Proven (43,008-byte synthetic image); no real disc tried | `TASK-470` tries it; if the runner needs real disc content the check records "not tested with `--disc`" and `TASK-489` covers it with real games |
| Compiling unseen code at run time works from the copy | Unproven; a synthetic ELF never meets unseen code | `TASK-489` (real games) records whether the folder starts and whether the first minutes run; it does not claim more |
| No file of the copied `native/` or `game/` is a copy of the disc | Unproven for real games | `TASK-470` lists a synthetic build; `TASK-489` records yes or no |
| The start file behaves the same under a user's own environment variables | Unproven; the variables the runner reads are recorded | `TASK-470` records the `PS2_*` and `CXX` variables the runner reads and the start file does not clear them (documented limit) |

#### 6.1.2 If `TASK-470` fails

**Result: outcome 2** (`docs/engine/export-smoke.md`, synthetic ELF and synthetic image only). The copied runner starts outside the data directory with the planned files. The one change is that the full path of the exported folder must not contain a semicolon (`;`), because the Windows loader then fails to start the runner. Sections 6.2 and 6.3 and the `TASK-472` row carry the change. The check also corrects one statement: the runner executable of this build does not import `libwinpthread-1.dll`. The folder name `a;b,c=d` of the `TASK-470` row did not start and the others did. The change is a limit on where the export may write, not on the files copied or the start file, which is why outcome 2 below also covers it.

`TASK-470` ends in one of three recorded outcomes, and the epic follows exactly one:

1. **Runs as designed.** The start file template of section 6.2 is frozen. `TASK-472` onwards start.
2. **Runs after a stated change in the files copied, in the start file or in the folders the export may write to** (for example one more DLL, a different `PATH`, absolute instead of relative arguments, a refused character in the path). The change is written into section 6.2 and section 6.3 by the orchestrator, the plan is re-reviewed for that change only, and `TASK-472` onwards start. A change in the engine, the fork or the pin is not allowed here: it is a stop condition.
3. **Does not run outside the data directory in any variant that stays inside this epic's file scope.** Nothing of `TASK-471` to `TASK-489` that depends on the folder (`TASK-474`, `TASK-475`, the output wording of `TASK-483`, `TASK-484`) starts. The orchestrator brings the result to the maintainer with two options: (a) a smaller output, a start file only, that runs the build **in place** inside the data directory (the folder would then also stop working when a build is deleted from the launcher), or (b) a fork change under `EPIC-016`/`EPIC-026` first. Decision D-15. The rest of the epic (consent, platform notice, `engine.commit`, Home, browser, settings, dialogs) does not depend on the output and may continue only if the maintainer says so.

### 6.2 The output: a game folder

The chosen folder receives one new folder named after the game's serial (for example `SLUS-00000`, with a space and `(2)`, then `(3)`, appended when the name is taken). The title is not used in the name: the library often has none, and a serial is always plain ASCII (`GameId` is validated), so the name is safe on every file system.

```text
<chosen folder>/<SERIAL>/
  Start <SERIAL>.cmd        Windows start file (section 6.2.1); only on Windows in this epic
  native/                   the runner and the files it needs beside it (exact list, section 6.3)
  game/                     the per-game folder of the build (the runner writes into it)
  saves/                    memory card of this folder only (D-2); empty when made
  README.txt                what this folder is, what it needs and its limits, plain words
  reforgeon-export.json       schema_version, game id, build id, engine reference, disc hash, sizes, no host paths
```

What the folder is, in one sentence (the same words appear in the README and on the finished screen): a game folder made from your own disc that starts only on this computer and only while REFORGEON and its data are still installed here. It holds no copy of the disc image and no compiler; it refers to the private disc copy and to the toolchain's compiler folder inside REFORGEON's data folder. The limits, all stated to the user:

- It does not work on another computer, and it stops working if the data folder of REFORGEON is deleted or its disc copy is removed. Building the same disc image again in REFORGEON brings it back, because the disc copy is named by the image hash (section 6.3, "The sealed disc copy").
- Settings and controls chosen in REFORGEON (picture size, the F1 menu choices, key bindings) are not used by it, because the settings snapshot of EPIC-021 exists only during a run started by the launcher.
- Its saves are separate from the saves REFORGEON keeps for the same game (D-2). The card file has the same name and format (`card.ps2`), so the Saves screen can import it.
- It is for the user's own use: it contains a program converted from the user's disc. It is never shared by this project, and the README and the finished screen ask the user not to share it.

#### 6.2.1 The start file

A start file is a generated, ASCII-only Windows batch file with CRLF line endings. Every line is a constant of the generator except three values the generator checks first: the 64-hex disc hash, the 12-hex engine folder and the data folder prefix. **No text from the user, the disc or the library is ever written into it**: not the chosen folder (it finds itself through `%~dp0`), not the title, not the image name or path. The file name uses the serial, which is validated (`GameId`: four capital letters, a hyphen, five digits). The data folder prefix is `%LOCALAPPDATA%\reforgeon` when the data directory is the default one, and the absolute path only when it holds nothing but ASCII letters, digits, space and `._-()\:` and does not end in a space or dot; otherwise the folder is made **without** a start file and the README and the finished screen say so (nothing is escaped, ever).

```bat
@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "DATA=%LOCALAPPDATA%\reforgeon"
set "DISC=%DATA%\cache\disc\<64 hex>.iso"
set "TOOLS=%DATA%\engine\<12 hex>\tools\portable\llvm-mingw\bin"
if not exist "%DISC%" goto nodata
if not exist "%TOOLS%\clang++.exe" goto nodata
if not exist "%~dp0native\ps2run.exe" goto nofiles
pushd "%~dp0game" || goto nofiles
set "PATH=%TOOLS%;%PATH%"
echo The game is running. This window closes when you close the game.
start "" /wait "..\native\ps2run.exe" --disc "%DISC%" --window --game-dir "." --memcard "..\saves\card.ps2"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" goto failed
exit /b 0
:nodata
echo The data of REFORGEON for this game was not found.
echo This folder only works on the computer where it was made, while REFORGEON and its data are still installed.
echo Open REFORGEON and build the game again to make a new folder.
pause
exit /b 1
:nofiles
echo Some files of this folder are missing. Build the game again in REFORGEON to make a new folder.
pause
exit /b 1
:failed
echo The game stopped with an error, code %RC%.
echo Open REFORGEON and build the game again, or look at the details of the game there.
pause
exit /b %RC%
```

Rules of the generator, each a test (`TASK-475`):

- The argument list is **derived from the adapter's own run specification** (`Launcher::run_spec` with the layout of the saved folder), not typed twice: a test builds the specification for a fake build and the start file's arguments, replaces the three path prefixes, and requires equality. If the adapter later adds an argument (SDD-030 section 10 names `--widescreen`, `--patches` and an `<elf>` argument), the test fails until the generator follows.
- The 12-hex engine folder is taken from `DataDirLayout::engine_dir` for the engine commit recorded in the build manifest, never recomputed; the disc hash is the one `PrivateDisc` reports after it was re-verified.
- The executable is named by an explicit relative path (`..\native\ps2run.exe`), never searched through `PATH` or the current folder. The working directory is `game\`, as in the launcher (`RunLayout::in_build_dir`). No argument comes from outside the file (`%*` is never used).
- Only `PATH` is changed, and only by putting the toolchain's compiler folder first (the runner may compile at run time; `TASK-470` showed that this build starts without that folder on `PATH`, and the line stays for the run-time compiler). The user's own `PS2_*` and `CXX` variables are not cleared; `TASK-470` lists which ones the runner reads and the README says they apply.
- The file never asks for administrator rights, never calls `runas`, and does nothing that needs them. A folder in a place the user cannot write to is refused at export time (section 6.3), because the runner writes into `game\`.
- A missing data folder, a missing disc copy or a missing compiler gives a plain message and a pause (labels `nodata`, `nofiles`, `failed`); no message holds a path.
- The start file never has to handle a path with `;`, because the export refuses that path (section 6.3). The user can still move or rename the folder later. With a `;` in its path the runner then fails to start, the start file shows its generic `failed` message with a code (the loader error appears as -1073741515 in `cmd.exe`), and the README says to keep `;` out of the path. A check inside the start file was not adopted: it would be a template line that `TASK-470` did not run.
- A folder name with spaces, `&`, `(`, `)`, `^`, `%`, `!`, `,`, `=`, `'`, `+`, `[`, `]`, `{`, `}`, `@`, `~` or a non-ASCII letter must start the (stub) runner with the exact expected arguments and working directory. The helper imports no DLL from its own folder, so this test proves the quoting of `cmd.exe` and not the Windows loader: `TASK-470` tried the real runner only with spaces, `&`, `(`, `)`, `^`, `%`, `!`, `,`, `=` and two non-ASCII letters, and `TASK-489` (items 7 and 13) covers the rest. The test (`start_exec`, Windows only) runs the real `cmd.exe`, taken from the system directory the way the existing `test_links::system_cmd_exe` does, on the real file with a helper program in place of the runner that writes its arguments, working directory and `PATH` to a file; the characters that Windows forbids in a name (`"`, `|`, `<`, `>`, `*`, `?`, `:`) cannot occur. A second case sets `LOCALAPPDATA` to an empty folder and expects the `nodata` message and exit code 1.

Residual, stated: a `PATH` that already contains a double quote can break the `set` line (the user's own environment); `cmd.exe` shows a console window while the game runs; an antivirus program may ask about a batch file.

#### 6.2.2 Why a batch file, and not a shortcut or a launcher command

| Option | Safety and fit | Decision |
| --- | --- | --- |
| Batch file (`.cmd`) | Plain text the user can read; no binary; nothing user-controlled is written into it (above); refers to its own folder with `%~dp0`; tested through the real `cmd.exe`. Costs: a console window, and security software may warn | **Chosen** |
| Shortcut (`.lnk`) | A binary format; the safe-Rust way to write it is a hand-made file of the documented format; stores absolute paths and a working directory, so moving the folder on the same computer breaks it; cannot show a plain message when the data is gone | Rejected |
| A call back into the launcher (for example `reforgeon-app --start <folder>`) | Needs the launcher's own path, which moves with updates and portable copies; would run a program whose location is stored in a user-writable file | Rejected for this epic; possible later (`EPIC-027` or an installer epic) |
| PowerShell script | Blocked by the default execution policy; starts a larger program with its own quoting rules | Rejected |
| A generated executable | Needs a compiler or a prebuilt stub with a new release artefact | Rejected |

#### 6.2.3 Why a separate card (D-2)

The core serialises runs per game and backs up the card before a launch (`crates/reforgeon-core/src/run.rs`, EPIC-010). A start file cannot take that lock. Giving the folder its own `saves/` keeps it from touching the launcher's card, so EPIC-010's backups, the Saves screen and `reforgeon saves ...` never see or change it, and a second build of the same game (`SERIAL (2)`) starts with an empty card, not a copy of the first folder's saves. The first folder's saves stay in the first folder. The README says both.

#### 6.2.4 Generated text

The README, the export record and the start file are generated text, tested by golden files; none holds a host path other than the data folder prefix described above. Draft of the README (the golden text is written in `TASK-475`; every sentence is kept):

```text
REFORGEON game folder for SERIAL

This folder was made by REFORGEON from a disc image you own.
It is for your own use only. Please do not copy it, share it or upload it:
it contains a program converted from your game.

To start the game, open "Start SERIAL.cmd".

What to know:
- It works only on this computer, and only while REFORGEON and its data are still installed here.
- The disc image is not in this folder. REFORGEON keeps a private copy. If that copy or the data of REFORGEON is deleted, this folder stops working. Building the same disc again in REFORGEON makes it work again.
- Settings and controls you chose in REFORGEON are not used here.
- Saves made here are kept in the "saves" folder of this folder. They are separate from the saves REFORGEON keeps. The Saves screen of REFORGEON can import the file "saves\card.ps2".
- If you move or rename this folder, keep any semicolon (;) out of the new path, or the game will not start.
- Whether the game starts and plays correctly has not been checked.
```

When the folder is made without a start file (a custom data folder with unsupported characters), the README replaces the second paragraph with: "No start file was made because the data folder of REFORGEON has a name this version cannot use safely. Start the game from REFORGEON."

### 6.3 Output rules (the safe copy)

The private build directory stays the source of truth and is never changed. The export reads it and writes only inside the chosen folder.

| Concern | Rule | Test (task) |
| --- | --- | --- |
| Screening | The final path (chosen folder plus the new name) goes through `reforgeon_core::screen_user_path(..., PathUse::Create)` (`crates/reforgeon-core/src/user_path.rs:135`). On Windows that refuses UNC, verbatim non-disk and device forms, NT namespace forms, wildcards, alternate data streams, device names and (for verbatim) trailing dots or spaces. A path that arrives by drop, by the native dialog, by the built-in browser or typed is screened the same way (`Read` for the disc, `Create` for the folder). The launcher never builds a path to the chosen folder any other way | `TASK-472` |
| Characters the Windows loader cannot take | A `;` anywhere in the resolved path of the chosen folder, or in the new folder's name, makes the runner fail to start (`TASK-470`: loader error, exit code 3221225781). The resolved path is checked for `;` after `canonicalize` and before anything is created, and is refused with `RF-OUT-001` (reason "unsupported character"). The rule belongs to the Windows runner, which every export of this epic carries; it tests the path text, so it runs on any host, and it must be keyed to the target if a non-Windows export is ever added. No other character was found to break the loader; the ones `TASK-470` did not try are listed in `docs/engine/export-smoke.md` section 6 | `TASK-472` |
| The chosen folder | Must exist and be a directory. Whether it can be written is found by the staging `create_dir` (`TASK-474`, below). It is resolved once with `canonicalize` and the resolved form is used from then on; if the resolved form no longer passes the screening it is refused. On Windows a mapped network drive and a junction or link that points to a share resolve to a UNC form and are refused as "not local"; this is expected from `canonicalize` but was **not tested on a real mapped drive** (`TASK-489`, item 7). The new folders are never links | `TASK-472` |
| Same-user race | Between the check and the write the user (or a program running as the user) could replace the chosen folder with a link. This crosses no privilege boundary, the staging folder is created by `create_dir` on the resolved path and the result is checked again before the rename (`symlink_metadata` of the staging folder and its parent), and the residual is documented, not eliminated: `std` offers no handle-based directory API without `unsafe` | `TASK-474` |
| Name | `<SERIAL>`, then `<SERIAL> (2)` and so on up to 99. A name that exists, whatever it is (file, folder, link), is skipped, never reused; names are compared without case. The final step is `rename` of the staging folder to the chosen name. On Windows a `rename` of a folder onto an existing file, folder or link fails, so a name created in between makes it fail and the job tries the next number once, then fails with `RF-OUT-001` (reason "name taken"). On other systems `rename` can replace an **empty** folder created in that instant; the window is microseconds, the folder would be empty and made by the same user, and builds are Windows-only today (section 12) | `TASK-472`, `TASK-474` |
| Staging | The copy goes to `<chosen folder>/reforgeon-part-<job id>/` created with `create_dir` (it fails if present), and the first file written there is a marker (`.reforgeon-part`) naming the job. The final step is one `rename` inside the same folder, so it is on the same volume and atomic as the file system allows. A rename that fails with a sharing violation or access denied (a virus scanner or a sync client holds a file open) is retried up to 5 times, 400 ms apart, then fails with `RF-IO-002` and the staging folder is removed. Nothing is written elsewhere in the chosen folder | `TASK-474` |
| What is copied | Only regular files and folders, chosen from the build by an **exact list**: from `native/` the runner (`ps2run.exe`, the name `runner_relative_path()` gives), `SDL2.dll`, `dxcompiler.dll` and `dxil.dll` when present, and any other file `TASK-470` shows the runner needs; all of `game/`; nothing from `generated/`, the CMake tree, test programs or the logs. The list is one constant; `TASK-470` is its evidence. A link, junction, device or any other entry in the source fails the export with `RF-OUT-003` (the build output comes from a process, so a planted link must never be followed). A listed file that is missing, other than the two optional DXC files, fails the export; it never falls back to copying a folder wholesale | `TASK-470`, `TASK-474` |
| Size limits | The number of files, the depth and the total bytes are counted before the first write; above generous caps (`TASK-474` sets them from the sizes recorded by `TASK-470`, ten times the largest: 8 files, 22,274,872 bytes the largest, 47,197,462 bytes in all, depth 4; `saves/` is never counted; `TASK-489` item 3 checks them against real games) the export fails with `RF-OUT-003` instead of filling a disk | `TASK-474` |
| Existing files | No existing file or folder in the chosen folder is opened for writing, renamed, replaced or removed. The only thing removed is the staging folder the same job created | `TASK-474`, `TASK-479` |
| Cancellation | The cancel flag is checked every 64 KiB (the same chunk as `crate::atomic::copy`). On cancel or error the staging folder is removed, and only after `symlink_metadata` shows a plain folder, the marker file with this job's id is present and its name is `reforgeon-part-<this job id>`; the result then says "nothing was added" | `TASK-474` |
| Partial copies after a crash | A crash or a power loss leaves `reforgeon-part-<id>`. A later export never deletes it: it reports it by name (marker present) in the result, and the text tells the user it is safe to delete. A folder that matches the name but has no marker is not reported as ours | `TASK-474` |
| Cleanup that fails | If the staging folder cannot be removed (a file lock), the job result carries its name; the plain text tells the user it is safe to delete | `TASK-474` |
| Low disk space | Before the first write the needed bytes (sum of the listed sizes, plus 1/32 margin) are compared with the available space of the chosen folder's volume (`fs4::available_space`, quota-aware on Windows). A shortfall refuses the export before anything is created, with `RF-IO-003`. A full disk during the copy maps to the same code and the staging folder is removed | `TASK-473`, `TASK-474` |
| A drive that cannot hold a large file | A copy that fails with "file too large" (a FAT32 drive; `ErrorKind::FileTooLarge`) fails with `RF-OUT-001` (reason "drive cannot hold the files") and the staging folder is removed | `TASK-474` |
| Long paths | Before the copy the longest relative path of the selection is added to the final folder path; above 240 characters on Windows the export is refused with `RF-OUT-002` (the runner and the start file are not tested with longer paths; the launcher does not use `\\?\` forms, which the screening refuses). Non-ASCII chosen folders work: paths are `OsString` end to end and no error text repeats a path | `TASK-472`, `TASK-474` |
| Folders the user cannot write to | The staging `create_dir` is the probe; `PermissionDenied` becomes `RF-IO-002`. No probe file is written. A writable folder such as `C:\Program Files` that the user can write to as an administrator is not special-cased | `TASK-474` |
| Synced and removable folders | A chosen folder under a OneDrive folder (the `OneDrive`, `OneDriveConsumer` or `OneDriveCommercial` environment variable is a prefix of the resolved path) gets one notice at the folder step: "This folder is synced online. The saved game would be uploaded to your OneDrive." It is a notice, never a refusal. A removable drive gets the "do not remove the drive" note during the save phase only | `TASK-472`, `TASK-483` |
| The sealed disc copy | The start file depends on `cache/disc/<image hash>.iso`. The export checks that it exists and hashes right before writing the start file (`PrivateDisc::adopt` and `verify_hash`; if not, the flow ends with `RF-ENGINE-009`, the code the engine crate raises for a missing, changed or misplaced private copy). No operation of this epic deletes or replaces it. `private_disc` keeps an existing copy whose hash is right for a CHD image too (today it replaces it each time, `build.rs:158-215`), so a launcher build never removes a file a saved folder's game has open; a test removes nothing in `library remove`, `library remove --everything`, a second build and a re-add of the same image. Any future cache cleanup must skip files of `cache/disc` (SDD-040 text in `025-sdd-edits.md`) | `TASK-479` |
| The disc image | Opened for reading only, by the existing code. A test hashes the original before and after every outcome | `TASK-479` |
| Remembering | After a **successful** export the chosen folder is stored in the hidden key `paths.output_dir` (global, type `path`, default empty). A failed or cancelled attempt stores nothing. On the next start it is offered again if it still passes the screening, otherwise it is silently dropped. The report and diagnostic redaction treats the value as a host path | `TASK-470` |

Copy source and target are both local files; the copy streams in 64 KiB chunks, so memory does not grow with file size. The existing staged-copy helper `crate::atomic::copy` is tied to the save-file cap and `RF-SAVE-*` codes, so `TASK-474` writes a tree copy of its own on the same `CopyOps` fault-injection pattern rather than reusing it.

Hostile folder matrix. The tests of `TASK-472` and `TASK-479` cover at least these cases, each with its expected result, so a reviewer can check the list against the test names:

| Case | Expected |
| --- | --- |
| `\\server\share\x`, `\\?\UNC\server\share\x` | `RF-OUT-001` (not local), nothing created |
| `\\?\C:\x`, `\\.\C:\x`, `\??\C:\x` | `RF-OUT-001` (not local or bad form), nothing created |
| `C:\x\NUL`, `C:\x\COM1`, `C:\x\aux` | `RF-OUT-001`, nothing created |
| `C:\x:stream`, `C:\x\a*b`, `C:\x\a?b` | `RF-OUT-001`, nothing created |
| `C:\a;b`, `C:\a;b\x`, `C:\x\a;b`, and a folder without `;` that is a link to one of them | `RF-OUT-001` (unsupported character), nothing created. The check runs on the resolved path of the chosen folder before anything is written, on any host (the runner it protects is the Windows one). The output name cannot add a `;`, because it is a serial and a number |
| A folder that does not exist; a file used as folder | `RF-OUT-001` (missing; not a folder), nothing created |
| A junction or symbolic link to a folder inside the same drive | Resolved once; the copy goes to the target; the new folder is a plain folder |
| A junction or link that points to a network share | `RF-OUT-001` (not local), nothing created |
| A folder that is read-only or denies creation | `RF-IO-002`, nothing created |
| Final name taken as a file, a folder, a link, or in another case (`slus-00000`) | The next free number; the existing entry is unchanged |
| A name created between the check and the rename | The next number once; a second collision gives `RF-OUT-001`; nothing replaced |
| A source `native/` or `game/` with a link, a junction, a device or a file larger than the cap | `RF-OUT-003`, nothing written |
| A listed file missing in the source | `RF-OUT-003`, nothing written |
| Total path longer than 240 characters | `RF-OUT-002`, nothing written |
| Cancel before the first write, at each 64 KiB boundary, and between the last write and the rename | Parent tree equal to the starting tree (compared by a test helper that walks the tree itself, not by the code under test) |
| `PermissionDenied`, `StorageFull`, `FileTooLarge` injected at each write; a removal of the staging folder that fails; a rename that fails twice then works; a rename that always fails | The mapped code; no staging folder left except the failing-removal case, where the result names it |
| A source file that grows or shrinks while it is copied | `RF-OUT-003`; staging folder removed |
| A leftover `reforgeon-part-<old id>` with and without the marker | Reported when marked, ignored when not; never deleted |
| A chosen folder under `OneDrive` (environment variable set in the test) | Export works; the sync notice is returned |

Independent oracle rule: every "tree equal" check uses a helper in `tests/support/` that lists names, kinds, sizes and SHA-256 of every file by its own walk; no check calls the copy code to decide what was copied.

### 6.4 The core API and the pipeline

One new module `reforgeon_core::simple`, exposed through `Core`. The app and the CLI both call it, so the engine behind it can change.

| Call | Kind | Purpose |
| --- | --- | --- |
| `Core::simple_check_output(parent: &Path, image_bytes: u64) -> Result<OutputCheck, CoreError>` | synchronous, no job | Screens and resolves the folder, checks that it is a directory (it does not check that it can be written: the staging `create_dir` of `TASK-474` is the probe, section 6.3), reports free space against the estimate (section 6.6). Runs on every folder choice |
| `Core::simple_support() -> Support` | synchronous, no I/O | Says whether this system can build games at all (Windows on x86-64), before any disc is chosen. The app calls it when Home opens and shows the notice of section 6.7 at the top; the drop zone and "Choose a disc" stay visible but disabled with that reason |
| `Core::simple_plan(image: &Path) -> Result<SimplePlan, CoreError>` | synchronous, no network | States what Build will do: engine ready or not, the download plan with sizes and origins, whether downloads are blocked (and by what), the space estimate |
| `Core::simple_build(req: SimpleRequest) -> Result<JobHandle, CoreError>` | job `simple-build` (heavy class) | Runs the phases below in one job; result is `simple-result` JSON |

Phases of the job, in order, each emitting `EventBody::SimplePhase { phase, index, of, status, duration_ms }` (`status`: `started`, `ok`, `failed`, `skipped`) plus the existing progress events:

1. `prepare`: only when the engine is not prepared. Refused with `RF-NET-004` when the request does not carry `DownloadConsent::Given`; refused with `RF-NET-001` when `--offline` or `REFORGEON_OFFLINE` is in force, **whatever the consent**; when only the setting `network.allow_toolchain_download` is false, `DownloadConsent::Given` allows this one run to download and leaves the setting unchanged (D-6). The block reason is therefore read in two parts (`DownloadBlock::OfflineFlag`, `DownloadBlock::Configuration`), which needs a read accessor in the settings service. Calls the existing prepare body.
2. `read`: identify and admit the image (`library_add` body). `RF-LIB-002` (same image, same place) is **not** an error here: the job continues with the existing entry. `RF-LIB-006` with the detail `same serial, different image` stops with its code; the same code without that detail means a lock timeout and is shown as such. The sealed disc copy is made by the build step as today.
3. `check`: the existing analysis body. A failure stops the flow before the long build; it is shown as "unsupported" (section 6.7).
4. `build`: the existing build body, unchanged, with default options (`engine.jobs` honoured). Cancel and failure keep the library state rules of `BuildJob::run`.
5. `save`: the export of section 6.3, then the update of `paths.output_dir`.

Locks follow SDD-040 section 9.2 (library before game before engine, never the reverse). `prepare` takes only the engine lock and releases it when the phase ends; `read` takes the library lock briefly; from `check` on the job holds the game lock, and `build` takes the engine lock under it, as the existing build body does; `save` holds the game lock only. No lock is held across the consent dialog (the job does not exist until the click). A job of another game can run in between the phases, and a `build`, `analyze` or `run` of the same game is refused with `RF-LIB-006` while this job runs. The existing job bodies are turned into `pub(crate)` functions that take a `JobCtx` (a mechanical extraction in `TASK-477`); the public jobs `identify`, `analyze`, `engine_prepare` and `build` keep their signatures and behaviour, and a test per body proves it.

The progress mapping is stable: `prepare` is the download and unpack counts (`EngineDownloadProgress` carries bytes), `read` is the hashing bytes, `build` is the six engine stages (`BuildStage`), `save` is bytes copied. No phase invents a percentage it cannot measure; an unmeasured phase reports `None` and the UI shows a moving bar only when reduced motion is off.

`reforgeon make <IMAGE> --out <FOLDER> [--allow-download] [--json]` calls `simple_support` and `simple_plan`, prints the plan, refuses with exit code 50 and `RF-NET-004` when a download is needed and `--allow-download` is absent, and otherwise runs the job with the usual event stream. `--allow-download` is the command-line form of the click; like the click it never overrides `--offline` or `REFORGEON_OFFLINE` (exit 50, `RF-NET-001`). It is the CLI face of the same flow (`FR-FLOW-005`).

### 6.5 Choosing files

The findings on the file dialogs and file drop of the launcher toolkit of that time were removed on 2026-12-22 ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). What the plan concluded from them: that toolkit had no native file or folder dialog, and receiving files dropped from the operating system needed an unstable windowing feature of the toolkit.

Decision for the plan. The click path must not depend on anything unproven, so there are three layers, each usable alone:

1. **Typed or pasted path** (exists today, `import_check`): always available, works with keyboard and screen reader.
2. **Built-in browser** (`TASK-485`): a list of folders and files read with `std::fs`, no dependency, keyboard and pad navigable, shows only folders and `.iso`/`.chd` files (or only folders for the output step), never follows links. It is what "click to choose" opens whenever the native dialog is unavailable or fails.
3. **Native dialog and OS drop** (`TASK-487`), thin adapters behind the app seam. Both are approved (D-3, D-4); each returns `None` or no event instead of failing, so layers 1 and 2 always remain.

Opening the result folder needs no crate: `Backend::open_folder` starts `explorer.exe`, `xdg-open` or `open` with the absolute path as one argument and no shell, only for a folder the job reported as its own output (`TASK-480`).

#### 6.5.1 Dependency review (D-3, D-4, D-5), 2026-11-28

Checked against the crates.io API, the crate archives from `static.crates.io` (read, never built), the official repositories and the RustSec advisory repository. Nothing was installed and no lock file was written. The maintainer approved the three entries; the checks below found no blocker.

| Item | `rfd` | `fs4` | Toolkit windowing feature |
| --- | --- | --- | --- |
| Version | 0.18.0 (latest stable on crates.io, published 2026-11-07; tag `0.18.0` in `PolyMeilex/rfd`) | 1.1.0 (latest stable, published 2026-04-28; tag `1.1.0` in `al8n/fs4`) | none new: the toolkit pin stays |
| Licence | MIT (`LICENSE`, Copyright 2022 Bartłomiej Maryńczak) | `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`) | GPL-3.0-only like the rest of the toolkit (ADR-0001) |
| Minimum Rust | 1.92 | 1.75 | already built with the workspace's pinned 1.100.1 |
| Where | `reforgeon-app` only | `reforgeon-core` only | `reforgeon-app` only |
| Transitive crates new to `Cargo.lock` (resolved by hand from the crates.io metadata and the `Cargo.lock` of `release/v0.6.0`; **the real diff is known only after `cargo` runs in the task**) | `rfd`, `pollster` 1.0.3 (`MIT OR Apache-2.0`, Linux portal), `objc2-uniform-type-identifiers` 0.3.2 (`Zlib OR Apache-2.0 OR MIT`, macOS; the lock holds only 0.2.2). Already in the lock and reused: `windows-sys` 0.61.2, `raw-window-handle` 0.6.2, `log`, `libc`, `percent-encoding`, `objc2` 0.6.5, `objc2-app-kit` 0.3.2, `objc2-foundation` 0.3.2, `objc2-core-foundation`, `block2` 0.6.2, `dispatch2`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `js-sys`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys` | `fs4` only. Reused: `rustix` 1.1.6 (feature `fs`) and `windows-sys` 0.61.2 (features `Win32_Foundation`, `Win32_Storage_FileSystem`, `Win32_System_IO`) | none; the toolkit's entry gains one dependency line |
| Stop rule for the task | A package other than the three listed, or a second version of a crate already present, is a stop condition | A package other than `fs4` is a stop condition | A new package is a stop condition |
| `unsafe` | Yes, inside the crate (COM calls on Windows, a runtime-loaded `libdbus` on Linux, Objective-C on macOS): about 280 mentions in `src/`. The workspace's `unsafe_code` rules cover our own code only (ADR-0006 rule 2) | Yes, 15 mentions: Win32 calls for the volume path and free space, and file locks | Inside winit, already present |
| `build.rs` and system libraries | `build.rs` only links the AppKit framework on macOS and, on Linux, requires **exactly one** backend feature (`gtk3`, `gtk4` or `xdg-portal`) or the build panics. Default features are `xdg-portal` and `wayland`: no GTK; the portal speaks D-Bus through `libdbus-1` loaded at run time (`dlopen`), so nothing extra is needed to build and the library is needed to run. Windows needs nothing | none | none |
| Advisories | None in the RustSec advisory repository for `rfd`, `pollster`, `objc2-uniform-type-identifiers` and `fs4` (looked up by crate name on 2026-11-28) | none | none new |
| Effect on `deny.toml` | None: MIT, `MIT OR Apache-2.0` and `Zlib OR Apache-2.0 OR MIT` are all satisfiable with the allowed list (`MIT`, `Apache-2.0`, `Zlib`); no new exception or advisory ignore | None | None |
| Effect on `THIRD_PARTY_NOTICES.md` | Four rows (below) | | |

Checks that remain for the task that adds each item: read the crate source again at the pinned version, run `cargo deny check` and `python -I tools/release/check_notices.py`, and attach `git diff Cargo.lock` to the hand-off.

#### 6.5.2 How each is used

- **`rfd` 0.18.0**, in `crates/reforgeon-app/src/picker.rs` only, through the **asynchronous** `rfd::AsyncFileDialog`. On Windows that opens the dialog on its own thread (`rfd/src/backend/win_cid/file_dialog.rs:23`), so no async runtime is needed and the window thread never enters COM in a mode that could clash with winit's `OleInitialize`; the future is driven on the UI event loop. The dialog has no parent window (the toolkit feature that gives the window handle is not approved), so it is not modal: while a picker is open the Home screen disables Build and both choose buttons and shows "Choose in the window that opened." Filters: `iso`, `chd` for the disc; none for the folder (`pick_folder`). The returned path is only a suggestion: it goes through the same screening and the same checks as a typed path. A cancelled dialog and a dialog that fails to open both return `None` and the built-in browser is offered. `Cargo.toml` entry: `rfd = { version = "=0.18.0" }` with default features, because a Linux build with `default-features = false` panics in `build.rs` and contributors do build the workspace on Linux; Windows ignores those features. On Linux the default backend is the XDG desktop portal over D-Bus (not GTK). Answer to Q-5.
- **`fs4` 1.1.0**, in `crates/reforgeon-core/src/output/space.rs` only. The function is `fs4::available_space(path) -> std::io::Result<u64>` (crate root, `src/lib.rs:212`), the bytes available to the calling user. On Windows it calls `GetVolumePathNameW` for the volume that holds the path, then `GetDiskFreeSpaceExW` and returns the caller-scoped figure, so a per-user quota is honoured; on Unix it calls `statvfs`. The core passes it the **resolved** chosen folder, so a link in the original text cannot point it at another volume. A failure returns `None` (unknown) and the flow continues with the full-disk reaction. Answer to Q-4. `Cargo.toml` entry: `fs4 = { version = "=1.1.0", default-features = false, features = ["sync"] }` (the default feature set is `sync` alone).
- **Toolkit windowing feature**, in `crates/reforgeon-app/src/drop.rs` only. A pure function turns a window event into a flow event (hover with a name, hover cancelled, dropped path); one file at a time; a second file in the same gesture gives the "first file was used" text.

#### 6.5.3 Edits to `deny.toml`

None. A `cargo deny check` run is part of `TASK-473` and `TASK-487`, and a finding there is a stop condition.

#### 6.5.4 Edits to `.agents/rules/dependencies.md` and `THIRD_PARTY_NOTICES.md` (orchestrator)

Add to the table "Approved for one crate only" of `.agents/rules/dependencies.md`:

| Crate | Pin | Allowed in | Use |
| --- | --- | --- | --- |
| `rfd` | `=0.18.0` | `reforgeon-app` | Native file and folder dialogs of the simple build flow (EPIC-025, D-3); MIT; `unsafe` only inside the crate; Windows first, Linux after a review of its backend |
| `fs4` | `=1.1.0` | `reforgeon-core` | Free disk space of a volume (`available_space`) for `FR-RECOMP-014` (EPIC-025, D-5); `MIT OR Apache-2.0`; `default-features = false, features = ["sync"]` |

and a sentence under that table: "The unstable windowing feature of the toolkit is allowed in `reforgeon-app` only, for dropped files (EPIC-025, D-4); `tests/layering.rs` allows that one name and no other `unstable-*` feature."

Add to the table of `THIRD_PARTY_NOTICES.md` four rows (the licence cell is the expression `cargo metadata` reports; `tools/release/check_notices.py` must pass): `rfd` 0.18.0 `MIT`; `fs4` 1.1.0 `MIT OR Apache-2.0`; `pollster` 1.0.3 `MIT OR Apache-2.0`; `objc2-uniform-type-identifiers` 0.3.2 `Zlib OR Apache-2.0 OR MIT`. The rows are added in the commit that adds the dependency; versions are re-read from `Cargo.lock` then.

### 6.6 First run: consent, download, cancel, resume

The first Build click on a computer without a prepared engine goes through this, in order:

1. `simple_plan` reads the engine state (`engine_status`, cheap) and the pin. If the engine is prepared, no dialog appears and the job starts.
2. Otherwise the app opens the **consent dialog** (section 6.7). It lists what is missing from the pin and the local cache: each archive with name, size and host (`github.com`, `www.python.org`, `frippery.org` for the current pin; GitHub files are served from GitHub's own download servers, which the text says), the total still to download, and the disk space that follows. With a clean cache the total is 10 archives and 360,947,417 bytes (the sum of `size_bytes` in `builtin_pin.toml`, a test computes it from the pin and compares it with what the dialog model shows). Nothing has been requested from the network at this point; `simple_plan` and the dialog make no connection.
3. The click on **"Download and build"** is the only consent. It calls `simple_build` with `DownloadConsent::Given`. There is no earlier or implicit consent: opening the launcher, choosing a file, choosing a folder and clicking Build all stay offline. The consent is for this run only; nothing is stored.
4. Offline rules are unchanged and win: `--offline` or `REFORGEON_OFFLINE` makes the dialog a notice with no download button ("started in offline mode"). When the setting `network.allow_toolchain_download` is false (D-6, refined by this review) the dialog says so, and the primary button reads "Download this time and build": the click allows this one run to download and does **not** change the setting, because the setting is not shown anywhere in the launcher any more and a hidden permanent change could not be undone there. In both cases the core refuses with `RF-NET-001` (offline) or `RF-NET-004` (no consent) if the app is bypassed.
5. **Cancel** is available in the dialog ("Not now") and during preparation ("Stop"). It sets the job's cancel flag, which the transfer and unpack already observe.
6. **Resume.** Each verified archive stays in `cache/downloads` and is reused (`prepare_engine.rs:155-175`); an archive in progress is deleted and restarts (`prepare_engine.rs:185-190`, no byte-range resume). So after a stop, the next plan shows only the archives still missing, with the smaller remaining size, and the text says "files already downloaded are kept". Resume is at file granularity, not byte granularity, and the plan text never claims more. The unpack and set-up steps restart from the verified archives: a stop during them leaves an engine folder without its record, which the next preparation replaces (`prepare_engine.rs:143-150`), so the six minutes of set-up are repeated even though nothing is downloaded again. The text promises only that downloaded files are kept. A cached archive that no longer matches its size or hash is deleted and fetched again.

Space before preparation and build (estimate, labelled as such in the UI):

| Part | Source |
| --- | --- |
| Download cache and engine folder, first run only | measured on 2026-11-28: about 0.4 GB and about 1.75 GB (`docs/engine/pin-record.md:167`) |
| Sealed disc copy | the image's logical size (ISO), or the decoded size plus a temporary copy of the CHD file (`build.rs:140-215`) |
| Build output | not measured; `TASK-489` records it per game and the constant is set from those aggregates. Until then the estimate omits it and the text says "at least" |
| The copy to the chosen folder | exact (sum of the selection) |

`engine.commit` has no default today, so without `TASK-471` a fresh install fails with `RF-ENGINE-008` before any dialog. `TASK-471` is therefore a prerequisite of every task that needs an engine, not an option. It sets the default to the commit of the built-in pin and adds `crates/reforgeon-core/tests/engine_default.rs` (the file name EPIC-026's `TASK-504` already expects), which fails when the default differs from the last `native-recomp` commit in `crates/reforgeon-engine/src/builtin_pin.toml` (the test reads that file through `CARGO_MANIFEST_DIR`, as the existing drift tests read the SDD) or when `engine_for` rejects it. After it, `simple_plan` reports `EngineNeed::NotConfigured` only when the user's own `engine.commit` value is not a pinned commit (the text says "This version of REFORGEON does not know the build tools you selected. Reset the setting or update REFORGEON."); a test reaches the consent dialog from a fresh data directory with no key set.

### 6.7 Screens, states and exact text

New screen **Home** (`Route::Home`), the first screen of the application and the one the Library's empty state points to. The Library, Game detail, Saves and the other screens stay. The Engine and Jobs screens move under one sidebar entry "Details" and stop being part of the first path (D-8). No C-level, state word from the evidence ladder, `RF-` code, engine name or stage number appears in the main text of Home; they appear only inside the Details control.

Layout, top to bottom: a header "Build a game from your disc"; a drop zone (step 1); a folder row (step 2); the Build button (step 3); the status area; the "Details" disclosure. Dark and light themes use the existing tokens; no literal colour or size.

Text is written for `@tr` in the plain text catalogue of the UI and keyed by `PlainKey`. Placeholders are `{...}`.

| State | When | Exact text (title, then body, then actions) |
| --- | --- | --- |
| Empty | Nothing chosen | "Choose your game disc". Zone: "Drop a disc image here, or click to choose one." Hint: "A disc image is a file copy of a PlayStation 2 disc, usually ending in .iso or .chd. Use only discs you own." Folder row: "Save the game in: no folder chosen yet" with "Choose folder". Build is disabled with the reason "Choose a disc and a folder to continue." |
| Dragging over (hover path known, OS drop only) | A file is above the window, `.iso` or `.chd` | "Drop the file to use it." |
| Dragging over, wrong type | A file with another extension is above the window | "This is not a disc image. Drop a .iso or .chd file." (drop is then refused with the invalid-file text) |
| Several files dropped | More than one `DroppedFile` in one gesture | "Only one disc can be built at a time. The first file was used." |
| Checking | `identify` is running | "Checking the disc..." with a progress bar and "Stop" |
| Disc recognised | Identification succeeded | "Found: {serial}, {region}, {format}, {size}." Title only if the record has one |
| Invalid file | `RF-DISC-001`, `-002`, `-007`, `-008` | "This file cannot be used. REFORGEON reads .iso and .chd disc images. Choose a different file." (`-001` adds: "Check that the file is not open in another program.") |
| Not a PlayStation 2 disc | `RF-DISC-003`, `-006` | "This does not look like a PlayStation 2 game disc. Choose the disc image of a PlayStation 2 game." |
| Damaged disc image | `RF-DISC-004`, `-005` | "The disc image looks damaged. Make a new copy of your disc and try again." |
| Unsupported disc | Analysis failed with an `RF-ELF-*` code | "REFORGEON could not read this game's main program. The disc image may be damaged, or this game is not supported yet. Nothing was changed." Action: "Choose another disc" |
| Already imported | `RF-LIB-002` | Notice, not an error: "This disc is already in your library. Using it as it is." If a build exists: "You already built this game. Building again saves a new copy." |
| Moved image | `AddOutcome::Relocated` | "This disc was found in a new place. Your library now uses this file." |
| Same serial, other image | `RF-LIB-006` with the detail `same serial, different image` | "A different image of this game is already in your library. Choose that image, or remove the old one in the Library first." |
| Folder refused: not found | `RF-OUT-001` (reason: missing, or not a folder) | "That folder does not exist. Choose another folder." |
| Folder refused: not local | `RF-OUT-001` (reason: network, device path or link) | "Choose a folder on a drive of this computer. Network and device paths are not supported." |
| Folder refused: semicolon in the path | `RF-OUT-001` (reason: unsupported character) | "This folder cannot be used, because its full path has a semicolon (;). Choose another folder. Nothing was added." |
| Folder synced online (notice, not a refusal) | The resolved folder is under a OneDrive folder | "This folder is synced online. The saved game would be uploaded to your OneDrive. You can choose another folder." |
| Folder name taken twice at once | `RF-OUT-001` (reason: name taken) | "Another program created a folder with the same name at the same moment. Nothing was replaced. Try again." |
| Drive cannot hold the files | `RF-OUT-001` (reason: drive cannot hold the files) | "This drive cannot hold files this large. Choose a drive formatted as NTFS or exFAT. Nothing was added." |
| A picker is open | The native dialog is showing | "Choose in the window that opened." (Build and both choose buttons are disabled meanwhile) |
| Folder refused: not writable | `RF-IO-002` | "REFORGEON cannot save in that folder. Choose a folder you can write to, such as Documents." |
| Folder refused: too long | `RF-OUT-002` | "That folder path is too long. Choose a shorter one, such as a folder near the top of a drive." |
| Low disk space (before start) | `RF-IO-003` from `simple_check_output` or the plan | "Not enough free space. This needs at least {needed} on drive {drive}, and {free} is free. Free some space or choose another folder." Actions: "Choose another folder", "Check again" |
| Download needed | First run | Dialog "Download needed". Body: "REFORGEON needs to download its build tools before it can build a game. This happens once. Download size: {size}. Disk space used afterwards: about {installed}. Files come from {hosts}; GitHub files come from GitHub's own download servers. Each file is checked before it is used. Those servers can see your internet address, like any download. Nothing about you or your games is sent." Disclosure "What will be downloaded" lists name, size, host. Actions: "Download and build" (default), "Not now" |
| Downloads turned off in settings | `network.allow_toolchain_download = false` | Same dialog; first line "Downloads are turned off in your settings." Primary action "Download this time and build", secondary "Not now"; the setting is not changed |
| Offline mode | `--offline` or `REFORGEON_OFFLINE` | "REFORGEON was started in offline mode, so it cannot download its build tools. Start it again without the offline option." Action: "OK" |
| Build tools not recognised | `engine.commit` holds a value that is not pinned (`TASK-471` makes the default valid) | "This version of REFORGEON does not know the build tools it is set to use. Update REFORGEON and try again." |
| Not available on this system | `Core::simple_support()` says no (section 12); shown at the top of Home as soon as it opens, before any disc is chosen; the disc zone and the choose buttons are disabled with this reason | "Building games has only been tested on Windows 11 with an Intel or AMD processor, and it is not available on this computer." |
| Preparing | Phase `prepare` | "Getting ready (first time only)". Line: "Downloading build tools: {done} of {total}", then "Unpacking build tools", then "Checking build tools". Note: "You can stop at any time. Files already downloaded are kept." Action "Stop" |
| Reading | Phase `read` | "Reading your disc..." with bytes progress |
| Checking the game | Phase `check` | "Checking the game..." |
| Building | Phase `build` | "Building the game: step {n} of 6, {name}." Names: 1 "Reading the disc files", 2 "Finding the game's main program", 3 "Converting the game's program", 4 "Searching for more program parts", 5 "Converting more program parts", 6 "Building the program". (No name says that the game is played or tried; step 4 runs the converted program without a picture to find code, which "searching" describes.) Elapsed time shown; no remaining-time estimate. Note: "This can take a long time. Keep this window open." |
| Saving | Phase `save` | "Saving to your folder..." with bytes progress. Note: "Do not remove the drive." |
| Stop confirmation | Stop during build or save | Dialog "Stop the build?" "The work done so far is discarded. Downloaded build tools are kept." Actions: "Keep building" (default), "Stop" |
| Cancelled | Job cancelled | "Stopped. Nothing was added to your folder." If cleanup failed: "Stopped. A temporary folder named {name} could not be removed. It is safe to delete it." Action: "Build again" |
| Failed (any) | Job failed | Title "The build did not finish." Body from the catalogue below. Actions: "Try again", "Details", "Copy details" |
| Finished | `simple-result` received | Title "The build finished." Body: "Saved in: {folder}. Size: {size}. Time: {elapsed}. The build tools reported no errors. Whether the game starts and plays correctly has not been checked. If it does not start, open Details." Then, always shown under the body: "This folder works only on this computer, and only while REFORGEON and its data are still installed here. It is made from your own disc and is for your use only: please do not share it. Saves made from this folder are kept apart from the saves REFORGEON keeps." When the folder has no start file: "No start file was made, because the data folder of REFORGEON has a name this version cannot use safely. Start the game from REFORGEON." When a leftover temporary folder was found: "A temporary folder named {name} from an earlier stopped build is in this folder. It is safe to delete." Actions: "Start the game" (default, decision R-4 of `docs/design/launcher-reforgeon.md`), "Open folder", "Build another" |
| Details | Always available | Disclosure "Details": the phase list with status and time, the last 500 log lines (bounded, as in the Jobs screen), the error code and message when failed, and "Copy details" |

"Start the game" runs the existing `run` job for the built game, from REFORGEON with its own saves and settings, not from the saved folder; the finished screen says "Start the game starts it from REFORGEON, with the saves REFORGEON keeps." It is offered with the sentence above and never labelled "Play" or "Ready", because no game is confirmed playable today (D-9). If the run ends with an error (`RF-ENGINE-006`) the text is "The game stopped with an error. Open Details to see what was reported."

Failure catalogue. The plain sentence for each code the flow can raise, taken from what the engine crate raises today (`RF-ENGINE-001` to `-009`, `RF-NET-001`, `-002`, `RF-IO-001`, `-003`), what the core raises (`RF-DISC-*` and `RF-ELF-*` are in the state table above; `RF-LIB-*`, `RF-IO-*`, `RF-CFG-*`) and the four codes of this epic; any other code uses the last row. `RF-ENGINE-010` to `-013` and `-020` to `-040` belong to the engine contract (SDD-030 section 12) and are not reused for anything else:

| Code | Plain text |
| --- | --- |
| `RF-NET-001` | "REFORGEON was started in offline mode, so it cannot download its build tools. Start it again without the offline option." |
| `RF-NET-002` | "The download failed. Check your internet connection and try again. Files already downloaded are kept." |
| `RF-NET-003` (reserved: the engine crate does not raise it today) | "The secure connection was refused. Check the date and time of this computer and any security software, then try again." |
| `RF-NET-004` | "A download is needed first. Press Build and agree to the download." |
| `RF-ENGINE-001` | "The build tools are not ready. Press Build to set them up." (On a system where building is unavailable the notice of `simple_support` comes first and this row is never reached) |
| `RF-ENGINE-002` | "A downloaded file did not pass its safety check and was discarded. Try again; if it happens again, check your connection and security software." |
| `RF-ENGINE-003` | "The build tools could not be unpacked. Free some disk space and try again." |
| `RF-ENGINE-004`, `RF-ENGINE-005` | "The build stopped with an error. This disc may not be supported yet. Open Details to see what the build tools reported." |
| `RF-ENGINE-006` | "The game stopped with an error. Open Details to see what was reported." |
| `RF-ENGINE-007` | "The build used too much time, memory or disk space and was stopped. Close other programs, free some disk space and try again." |
| `RF-ENGINE-008` | "This version of REFORGEON does not know the build tools it is set to use. Update REFORGEON and try again." |
| `RF-ENGINE-009` | "REFORGEON could not make or find its private copy of the disc. Check that the disc file can be read and that there is free space, then build again." |
| `RF-IO-001` | "A file could not be read or written. Check the drive and try again. Open Details for more." |
| `RF-IO-002` | "REFORGEON is not allowed to write there. Choose a folder you can write to." |
| `RF-IO-003` | "There is not enough free space. Free some space on drive {drive}, or choose another folder, then try again." |
| `RF-IO-006` | "REFORGEON cannot use its data folder. Check that the drive is connected and writable, then start REFORGEON again." |
| `RF-LIB-007` | "The disc file changed after it was chosen. Choose it again." |
| `RF-LIB-008` | "REFORGEON no longer knows where this disc image is. Choose the disc image again." |
| `RF-LIB-006` without the detail `same serial, different image` (a lock held past the timeout, or the game is busy) | "Another REFORGEON window or command is using this game. Close it and try again." |
| `RF-OUT-001` | The reason rows of the state table (missing, not a folder, not local, link, unsupported character, name taken, drive cannot hold the files) |
| `RF-OUT-002` | "That folder path is too long. Choose a shorter one, such as a folder near the top of a drive." |
| `RF-OUT-003` | "The build produced files that cannot be saved safely, so nothing was copied. Open Details." |
| cancelled (exit code 40, no `RF-` code) | The "Stopped" rows of the state table |
| any other | "Something went wrong. Open Details for the error code and the log, then try again." |

Every code the flow can raise has a row in a test table (`TASK-481`); a code added to the flow without a row fails the test, and a row for a code the flow cannot raise must be marked reserved in the table (as `RF-NET-003`) or the test fails. No row mentions a level, a state word or an engine name.

### 6.8 What happens to each setting

The settings screen shows two things only: **Appearance** (the existing theme choice, with its toggle in the shell kept) and **Updates** (the automatic-update toggle of EPIC-023 once that key exists, plus the version and the licence information that About already holds). The generic form generated from the registry (EPIC-008 D-13) is no longer rendered for global scope. All keys stay in the registry, the configuration file and `reforgeon config`. The table lists every key known on `release/v0.6.0`, the 29 added by EPIC-021, the keys planned by EPIC-013 and EPIC-023, and the one added here.

| Key | Treatment | Reason |
| --- | --- | --- |
| `ui.theme` | **Offered** (shell toggle and Appearance row) | Explicit request |
| `network.auto_update` (EPIC-023 D-2, planned; global, default `false`; the owner's example name `update.auto` was not used there) | **Offered** (Updates row) | Explicit request; the only other network use besides the consented download |
| An update channel | Not a key: EPIC-023 plans stable only | Nothing to show |
| `paths.output_dir` (new, hidden) | Automatic: remembered after a successful save; changed by the flow's folder step | The user chooses the folder every time in the flow |
| `paths.library_dirs` | CLI and config only | The flow imports one disc; folder scanning stays in `reforgeon library scan` |
| `engine.kind` | Automatic, fixed value `native-recomp` | Only one engine kind exists; EPIC-026 may add more behind the same key |
| `engine.commit` | Automatic once the follow-up default lands; override stays in CLI and config | Pin updates and tests need it; a user never should |
| `engine.jobs` | Automatic (`0`, the engine decides); CLI and config | Parallelism is a tuning choice; the plain flow cannot explain it |
| `network.allow_toolchain_download` | Not shown; replaced by the consent dialog; the key stays as a safety switch. When it is false the dialog offers "Download this time and build", which allows one run and changes nothing | Privacy rule (ADR-0005 decision 6): network off unless allowed; the dialog is the user-facing control. The default of the key is `true`, so the dialog is what makes the first download a deliberate click |
| `network.allow_patch_lookup` | CLI and config only; default off | Sends serial and executable CRC; not part of this flow |
| `run.backend` | Not shown; stays `auto` | Marked not applied: no control may be offered that does nothing (`settings.rs:176-181`) |
| `run.fullscreen` | Not shown | Not applied (`settings.rs:192-198`); the F1 menu will own it |
| `run.scale` | Not shown globally; per-game value kept in the game's own settings | Applied today (`launcher.rs:299`), but the F1 menu (EPIC-021) is the place to change picture size |
| `ui.language` | Not shown; automatic from the system language once a second language exists (EPIC-018); config and CLI meanwhile | A choice with one value is noise |
| `saves.backup_retention`, `saves.auto_backup` | Automatic defaults (5, on); CLI and config | Backups are automatic by design; the Saves tab of a game manages them explicitly |
| `overlay.*`, `video.*`, `audio.*` (29 keys, EPIC-021) | Not on the launcher settings screen; edited in the F1 menu and by `reforgeon config` | The menu is the requested home of these keys |
| `input.*` (EPIC-013, planned) | Unchanged: the Controls screen of EPIC-013 | A separate requested feature, not a global setting |

The per-game settings screen reached from a game's detail page is out of this epic's change set (D-7, kept as it is).

Coordination with EPIC-023. Its plan says the update toggle appears "in the generic settings screen" (`TASK-445`, `TASK-446`, which wait for EPIC-008 delivery 1). This epic removes that generic form from the global scope. Whichever lands second adapts: if `TASK-486` lands first, EPIC-023's app tasks put their toggle and "Check now" in the Updates row; if EPIC-023 lands first, `TASK-486` keeps its row and moves it into Updates. The orchestrator tells the agent of EPIC-023's app tasks before either starts.

### 6.9 Keyboard, screen reader, pad, themes

- **Focus order on Home**: sidebar, drop zone (a button that opens the browser), folder row (Choose folder), Build, status area, Details. Initial focus: the drop zone while empty, Build once both inputs are valid, "Start the game" when finished. A disabled Build is focusable and its accessible description states why it is disabled.
- **Keyboard**: Enter or Space on the drop zone opens the file chooser (the native dialog on Windows once `TASK-487` has landed, else the built-in browser); `F5` and `Ctrl+Enter` trigger Build when enabled (the existing `Build` action of EPIC-013); Escape closes the top layer (consent, browser, stop confirmation, Details) and never leaves the application. The typed path field is reachable by Tab and accepts a pasted path.
- **Layers**: the consent dialog, the stop confirmation, the browser and the Details drawer register in `router::LAYERS` (EPIC-013) with identifier, initial focus and return focus, so the no-trap test covers them.
- **Pad**: every action maps through the existing `Action` set and `Pad` seam (`Accept`, `Back`, `Build`); the browser is a list moved with Up and Down and entered with Accept. Pad events are ignored while a game runs, as EPIC-013 D-6 defines. Tests use the fake pad; real hardware is the EPIC-013 checklist.
- **Screen reader**: each state has an `accessible-label` and `accessible-description`; status changes use the existing live-region pattern of the Jobs screen (the status area announces phase changes, not every progress tick, at most once per phase and once per 10 percent). The drop zone's accessible name is "Choose a disc image" and its description repeats the empty text; drag-over is an announcement, not the only feedback.
- **Themes**: dark, light and the high-contrast value of `ui.theme`; the drop zone, error banners and progress use palette tokens only. A test renders each state in each theme and checks the contrast pairs the tokens test already holds.
- **Reduced motion**: the busy indicator is a static label plus the elapsed time when `--reduced-motion` is set.
- **Language**: all text is `@tr`; no string literal in Rust logic (the Rust side holds `PlainKey`s).

### 6.10 Additions to the shared definitions (before `TASK-471`, orchestrator)

The exact text is in `025-sdd-edits.md` next to this plan. Summary, with the registry checks of this review (all against `release/v0.6.0`, `epic/021-in-game-menu`, `epic/013-input-app`, `epic/024-macos` and the EPIC-023 plan branch):

| Where | Addition |
| --- | --- |
| SDD-000 job kinds | `simple-build` |
| SDD-000 events | `simple.phase` with `phase` (`prepare`, `read`, `check`, `build`, `save`), `index`, `of`, `status`, `duration_ms` |
| SDD-000 error code areas | `OUT` joins `DISC`, `ELF`, `ENGINE`, `LIB`, `SAVE`, `CFG`, `IO`, `NET`, `PATCH` (and `UPD` of EPIC-023) |
| SDD-000 error codes | `RF-OUT-001` (output folder refused; fixed reasons: missing, not a folder, not local, link, unsupported character, name taken, drive cannot hold the files), `RF-OUT-002` (path too long), `RF-OUT-003` (build output cannot be saved safely), all exit code 30; `RF-NET-004` (a download is needed and was not agreed), exit code 50. All four are free on every branch read. **`RF-ENGINE-010` is not used**: SDD-030 section 12 already defines it ("build failed in stage n", exit 21), and EPIC-024 D-10 decided that an unsupported system uses the registered `RF-ENGINE-001` (exit 20), so no engine code is added |
| SDD-000 exit codes | `RF-OUT-*` join the row of exit code 30; `RF-NET-004` joins the row of exit code 50 |
| SDD-000 settings | `paths.output_dir` (type `path`, global only, default empty, applied; hidden from the settings screen); and the `engine.commit` default, which SDD-000 already states |
| SDD-000 files | `reforgeon-export.json` (`schema_version` 1, section 10.2 table) and the folder layout of section 6.2 |
| SDD-030 | the download plan accessor (read-only) and the run-time needs of section 6.1; a rule that the start file's arguments are derived from `run_spec` |
| SDD-040 | `simple_support`, `simple_plan`, `simple_check_output`, `simple_build`, `JobRequest::SimpleBuild`, their result shape, the lock order of the job, the class of the job, and a rule that no cache cleanup may delete `cache/disc` |
| SDD-050 | `reforgeon make` and the exit mapping rows |

Existing consumers that must change in the same task as the contract, or the build breaks: the exhaustive match over `JobKind` and `EventBody` in the CLI renderers and the app job view; the exit-code function (`exit_code_for`) and its table test; the registry drift test that parses the SDD-000 table; the SDD-050 exit table test. New enum variants and optional fields do not change any serialised file read by an older version except `JobKind` in a stored job record, which an older launcher reads as an unknown kind (the job records are read-only history; `TASK-477` tests that a record with `simple-build` loads and lists, so a downgrade never fails to open).

### 6.11 Decisions

Decisions D-1, D-3, D-4 and D-5 were taken by the **maintainer**. D-2, D-6, D-7, D-8 and D-9 were adopted by the **orchestrator** from the recommendations because they are reversible; this review changed one of them (D-6) for a concrete reason. D-10 to D-14 were taken by this plan. D-15 and D-16 are new and wait for the maintainer only if their trigger happens.

| Id | Question | Decision | Taken by |
| --- | --- | --- | --- |
| D-1 | What is "the executable"? | A game folder with a start file that works on this computer only, depends on the launcher's data and is for the user's own use (section 6.2). The maintainer was told that one file holding the disc holds the whole game, that it is for the user's own use only, and that the project never distributes it. The one-file pack is tested by a separate later epic, `EPIC-027` (section 6.12), shipped only if it works, and it never blocks this epic. Every text in the application states the folder's limits | Maintainer |
| D-2 | Which memory card does a saved folder use? | Its own `saves/` inside the folder, so the start file never competes with the launcher's lock and backups for the same file; the file has the same name and format, so the Saves screen can import it | Orchestrator |
| D-3 | Native file dialog | `rfd` `=0.18.0`, `reforgeon-app` only, Windows first, Linux after a review of the portal backend; the built-in browser stays the fallback (section 6.5.1) | Maintainer |
| D-4 | OS file drop | Unstable windowing feature of the toolkit, one file, tested on synthetic events; typed path and browser remain (section 6.5) | Maintainer |
| D-5 | Free-space probe | `fs4` `=1.1.0`, `reforgeon-core` only, function `fs4::available_space` (section 6.5.2) | Maintainer |
| D-6 | Downloads turned off in settings | The dialog offers "Download this time and build", an informed one-run permission that leaves the setting unchanged. `--offline` and `REFORGEON_OFFLINE` always win. **Changed from the recommendation** ("Turn on downloads and continue", which wrote the setting): the setting is no longer shown anywhere in the launcher, so a click that changed it permanently could not be undone by the user | Orchestrator, refined by review |
| D-7 | Per-game settings | Unchanged in this epic; the global form is removed from the screen | Orchestrator |
| D-8 | Home and the other screens | Home is the first screen; Engine and Jobs move under "Details" | Orchestrator |
| D-9 | "Start the game" on a finished build | Offered, with the sentence that playing was not checked; never labelled "Play"; nothing on the screen suggests the game is playable | Orchestrator |
| D-10 | Existing output name | Never replaced; a numbered new folder each time | Plan |
| D-11 | Remember the last folder | Yes, after a successful save, in the hidden key `paths.output_dir` | Plan |
| D-12 | Pipeline shape | One core job over the existing bodies, not an app-side chain of jobs, because the CLI must do what the GUI does and a single job cancels, locks and fails as one unit | Plan |
| D-13 | Analysis in the flow | Runs, and a failure stops the flow before the long build | Plan |
| D-14 | Output name | The serial, never the title or a user string | Plan |
| D-15 | What if `TASK-470` shows that the folder does not run outside the data directory | The orchestrator stops the output tasks and asks the maintainer: (a) a start file that runs the build in place, or (b) a fork change first (section 6.1.2) | Maintainer, only if triggered |
| D-16 | Start file format | A generated ASCII batch file, never a shortcut or a launcher command (section 6.2.2) | Plan |

### 6.12 The follow-up epic: a one-file pack (`EPIC-027`, planning label)

Not part of this epic and not a dependency of it. The engine fork has a pack feature: a fully static runner (`PS2_WIN_STATIC`, `scripts/pack_runner.sh`) with a `PS2PACK1` bundle appended that holds the assets, the disc as virtual spans and the compiled libraries (fork `CMakeLists.txt:19-26`, `scripts/pack_runner.sh:1-7`, `runtime/include/ps2/disc_bundle.hpp`). The adapter never calls it, and `pack_runner.sh` expects `generated/<name>` in the engine root, where the adapter no longer leaves it (`manifest.rs:162-170`). The maintainer chose to test it separately and ship it only if it works. It would be one file that contains the disc and so the whole game; it is for the user's own use only, and this project never distributes it and offers no sharing.

`EPIC-027` must prove, with synthetic data first and the maintainer's own games after, each of these before anything ships:

1. **It runs on a computer that has no REFORGEON data and no compiler.** A clean Windows 11 account with no toolchain on `PATH` starts the file, runs the synthetic ELF for 120 frames and exits 0 (the same check as `docs/engine/smoke-without-disc.md`, from the pack).
2. **What it does when it needs a compiler at run time.** Today unseen code is compiled in the background by a compiler found through `find_compiler`. The pack must show, for the six owned games and for the synthetic program, whether run-time compilation occurs, what the file does when no compiler exists (continues, degrades, stops with a plain message) and what it needs to ship so it never needs one (all code translated before packing, or a bundled compiler, which is a redistribution question for `docs/engine/redistribution-review.md`). The answer is recorded as aggregates.
3. **Its size and drive limits**: the file size per game (it holds the whole disc, up to the size of a DVD image), behaviour on FAT32 (a file over 4 GiB cannot be written) and the free space needed while packing.
4. **Where it writes**: saves, logs and the extracted live libraries (`ensure_bundle_live_cache`, `bundle_writable_data_dir`), with nothing written outside a folder the user knows about.
5. **Start time**: the first start with the live-library extraction, recorded.
6. **The adapter work and its owner**: a pack step in `reforgeon-engine` that runs after the build, with the disc read from the sealed copy and never from the user's file, the atomic and cancellable write rules of section 6.3 of this plan, and the same hostile-folder matrix.
7. **The wording and the limits**: the README and every text say it is for the user's own use, contains the disc, and must not be shared; the project provides no way to share it.

It needs its own plan, its own task block (the next free block after EPIC-026's `TASK-490` to `TASK-529`, that is from `TASK-530`) and the maintainer's approval of the plan. If any item fails, nothing ships and this epic's folder output stays as it is.

## 7. Public contracts

`reforgeon_core` (new, re-exported from the crate root):

```rust
pub enum Support { Available, UnavailableOnThisSystem }
pub struct OutputCheck { pub folder: PathBuf, pub free_bytes: Option<u64>, pub needed_bytes: u64, pub synced_online: bool }
pub enum DownloadConsent { NotGiven, Given }   // Given allows this one run to download; it never overrides offline mode
pub struct SimpleRequest { pub image: PathBuf, pub output_parent: PathBuf, pub download: DownloadConsent }
pub struct DownloadItem { pub name: String, pub file: String, pub host: String, pub size_bytes: u64, pub cached: bool }
pub enum DownloadBlock { OfflineFlag, Configuration }
pub enum EngineNeed { Ready, Download { items: Vec<DownloadItem>, remaining_bytes: u64, installed_estimate_bytes: u64 }, NotConfigured, UnsupportedSystem }
pub struct SimplePlan { pub engine: EngineNeed, pub blocked: Option<DownloadBlock>, pub space: SpaceReport }
pub struct SpaceReport { pub needed_bytes: u64, pub free_bytes: Option<u64>, pub drive: String, pub estimate_is_partial: bool }
pub trait SpaceProbe { fn available(&self, path: &Path) -> Option<u64>; }
impl Core {
    pub fn simple_support(&self) -> Support;
    pub fn simple_check_output(&self, parent: &Path, image_bytes: u64) -> Result<OutputCheck, CoreError>;
    pub fn simple_plan(&self, image: &Path) -> Result<SimplePlan, CoreError>;
    pub fn simple_build(&self, req: SimpleRequest) -> Result<JobHandle, CoreError>;
}
```

`simple-result` (job result, JSON, `schema_version` 1): `game_id`, `build_id`, `output_dir` (absolute path, kept in memory by the app, redacted in reports), `folder_name`, `bytes`, `files`, `elapsed_ms`, `start_file` (bool), `synced_online` (bool), `leftover` (string or null), `warnings` (list of fixed sentences), `phases` (list of `{phase, status, duration_ms}`).

`reforgeon-export.json` (`schema_version` 1): `game_id`, `build_id`, `engine` (`kind`, `commit`, `toolchain_manifest_sha256`), `disc_sha256` (the image hash that names the private copy), `created_at`, `bytes`, `files`, `start_file` (bool), `needs_reforgeon_data_dir` (true). No host path.

`reforgeon_app` (new, crate-internal plus the `Backend` trait): `Backend::simple_support`, `simple_check_output`, `simple_plan`, `simple_build`, `open_folder`, `pick_file`, `pick_folder` (the last two return `None` when the dialog is cancelled, fails or is not compiled in), `FlowState` and `FlowEvent` in `src/flow.rs`, `PlainKey` in `src/view/plain.rs`, `FileDropSource` in `src/drop.rs`.

CLI: `reforgeon make <IMAGE> --out <FOLDER> [--allow-download] [--json]`; exit codes follow SDD-000 (the new codes are listed in section 6.10).

## 8. Tasks

Task rules: one objective, one independent commit, tests with or before the code, an exact verification command and an expected result. Commit message: Conventional Commits with the trailer `Refs: EPIC-025 TASK-NNN`. A task that needs a registered name waits until the section 6.10 additions are merged. Tests use synthetic images, the fake engine, fake backends and the fake pad only.

### 8.1 Tasks to execute

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-470` | LOCAL SMOKE, NO DISC, FIRST (needs the prepared engine and a graphics device on the maintainers' machine, no code from this epic): prove that a runner built from a synthetic ELF starts from a copy outside the data directory, through a start file written by hand from the template of section 6.2.1. Steps, all in a scratch folder outside the data directory: (1) build `ps2run.exe` from the 100-byte ELF of `docs/engine/smoke-without-disc.md`, as that document does; (2) copy only the files of the exact list of section 6.3 (`ps2run.exe`, `SDL2.dll`, and `dxcompiler.dll` and `dxil.dll` when present) to `native/`, create `game/` and `saves/`; (3) run the hand-written start file with a user `PATH` that does not hold the toolchain, then again with the toolchain first, then again from folders named `a b`, `a&b`, `a(b)`, `a^b`, `a%b`, `a!b`, `a;b,c=d` and `é` followed by a Unicode letter; (4) try `--disc` with a synthetic ISO that holds the ELF (built with the disc crate's test builder or by hand) and record whether the runner accepts it; (5) record the files the runner writes and where (`vu1-live`, `ee-live`, logs, `keys.ini`), the `PS2_*` and `CXX` variables it reads, which DLLs it loads (`dumpbin`-style import list from the toolchain's own tools, or the loader errors seen), and the names, types and sizes of everything in `native/` and `game/` of a synthetic build; (6) rename the data folder temporarily (never delete it) and confirm that the start file prints its plain message; restore it. Record aggregates and the three outcomes of section 6.1.2 | `docs/engine/export-smoke.md` (new). Nothing else: no crate, no fork file, no pin | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/engine/export-smoke.md` and the documented commands | The document lists the commands, the exact list of files, the aggregates (durations, exit codes, sizes) and one outcome of section 6.1.2; the runner exits 0 with `[ee] halted: frame limit reached` from the copy; every folder name of step 3 starts it with the expected arguments; the message of step 6 appears; no title, hash of a disc or path is recorded. If the outcome is 3 (does not run), the orchestrator stops `TASK-474` and `TASK-475` and asks the maintainer (D-15) |
| `TASK-471` | PREREQUISITE: give `engine.commit` a default equal to the built-in pin and keep it so | `crates/reforgeon-core/src/settings.rs`, `crates/reforgeon-core/tests/engine_default.rs` (new), `docs/engine/pin-record.md` (delete the "needed once" row text only when the default has landed) | `cargo test -p reforgeon-core --test engine_default --test settings_registry --test settings_registry_drift` | A fresh data directory reports `engine.commit` equal to the last `native-recomp` commit of `builtin_pin.toml` (the test parses that file itself and compares); `engine_for` accepts it; an invalid override still fails with `RF-ENGINE-008`; the registry and SDD drift tests pass. The default is a 40-digit constant in core, because `PinSet` has no accessor that lists its pins and `reforgeon-engine` is read-only here; the drift test is what keeps the constant honest. If `Default::Text` is not accepted for the commit kind the task adds the smallest variant that is |
| `TASK-472` | Add the hidden key `paths.output_dir` (new value kind `path`), the four error codes with their exit codes, and the output folder screening: screen, resolve, check that it is a directory (no writability probe: the `create_dir` of `TASK-474` is the probe, section 6.3), build a unique name from the serial, refuse with `RF-OUT-001` (including a `;` anywhere in the resolved path) and `RF-OUT-002`, return the OneDrive notice | `crates/reforgeon-core/src/settings.rs`, `src/error.rs`, `src/output/mod.rs`, `src/output/target.rs`, `src/lib.rs`, `tests/output_target.rs`, `tests/settings_output_dir.rs` | `cargo test -p reforgeon-core --test output_target --test settings_output_dir` and `cargo test -p reforgeon-core error` | Every folder row of the matrix of section 6.3 gives its code and creates nothing, except the row of a folder that denies creation, which `TASK-474` tests; a Unicode folder name works; names are `SERIAL`, `SERIAL (2)` and so on, case-insensitively; the key rejects a relative or screened path; the value is redacted in a report; the registry drift test passes with the new rows (they are in SDD-000 first) |
| `TASK-473` | Add the free-space seam (`SpaceProbe`), the estimate and the pre-check with `RF-IO-003`; the real probe is `fs4::available_space` | `crates/reforgeon-core/src/output/space.rs`, `src/lib.rs`, `crates/reforgeon-core/Cargo.toml`, `Cargo.lock`, `tests/output_space.rs` | `cargo test -p reforgeon-core --test output_space`, `cargo deny check`, `python -I tools/release/check_notices.py`, `git diff --stat Cargo.lock` | With a fake probe: shortfall refuses before any write, exact fit passes, unknown space passes with `estimate_is_partial`; a full disk during a fake write maps to `RF-IO-003`; the real probe returns a number for a temporary folder; `Cargo.lock` gains only `fs4` and the two crates it already shares are unchanged; the notice row exists |
| `TASK-474` | Select what to export from a build directory (the exact list, caps, link refusal) and copy it through staging with cancel, no overwrite, marker, retry on a locked rename, cleanup and atomic rename | `crates/reforgeon-core/src/output/select.rs`, `src/output/copy.rs`, `tests/output_copy.rs`, `tests/output_hostile.rs`, `tests/support/` | `cargo test -p reforgeon-core --test output_copy --test output_hostile` | A synthetic build tree copies byte for byte (compared by a helper that walks both trees itself); every copy, link, size, cancel, fault, rename and leftover row of the matrix of section 6.3 gives its result; existing files in the parent are never touched; the list is the one recorded by `TASK-470` |
| `TASK-475` | Generate the start file, the README and `reforgeon-export.json`; the character check that decides whether a start file is written; the sealed-copy check | `crates/reforgeon-core/src/output/start.rs`, `src/output/record.rs`, `crates/reforgeon-core/Cargo.toml` (one test helper binary that writes its arguments), `tests/output_start.rs`, `tests/start_exec.rs` (Windows only), `tests/golden/output-*` | `cargo test -p reforgeon-core --test output_start --test start_exec` | Goldens match, and the README golden holds the sentence about a semicolon in a moved or renamed folder; the arguments equal the adapter's `run_spec` for the same build after the three prefixes are replaced; a data folder with `%`, `!`, `^`, `&`, a quote or a non-ASCII character yields no start file and the README line of section 6.2.4; the default data folder uses `%LOCALAPPDATA%`; no other host path appears in any generated file; the real `cmd.exe` starts the helper with the expected arguments, working directory and `PATH` from every folder name of section 6.2.1, and the `nodata` message and exit code 1 appear when `LOCALAPPDATA` points to an empty folder |
| `TASK-476` | Add `Core::simple_support` and `Core::simple_plan`, with download items (host, size, cache state), block reason in two parts, space report, and the unsupported, not-recognised and ready cases | `crates/reforgeon-core/src/simple/mod.rs`, `src/simple/support.rs`, `src/simple/plan.rs`, `src/engine_service.rs` (read-only accessors), `src/lib.rs`, `tests/simple_plan.rs` | `cargo test -p reforgeon-core --test simple_plan` | With a test pin: items and sum equal the pin (with the built-in pin the sum is 360,947,417 bytes over 10 archives); verified items in `cache/downloads` are marked cached and excluded from the remaining size; `--offline` and `network.allow_toolchain_download=false` give the two block reasons; no connection is opened (a fake transport counts zero calls); an unpinned `engine.commit` gives `NotConfigured`; a non-Windows or non-x86-64 build gives `Unavailable` from `simple_support` and `UnsupportedSystem` from the plan |
| `TASK-477` | Add `JobKind::SimpleBuild`, `JobRequest::SimpleBuild`, `EventBody::SimplePhase`, extract the job bodies of identify, analyze, prepare and build into `pub(crate)` functions, and run the five phases in one job with consent, cancel, locks and state rules | `crates/reforgeon-core/src/simple/run.rs`, `src/state.rs`, `src/events.rs`, `src/identify.rs`, `src/analyze.rs`, `src/build.rs`, `src/engine_service.rs`, `src/scheduler.rs` (class mapping only), `tests/simple_build.rs`, `tests/simple_cancel.rs` | `cargo test -p reforgeon-core --test simple_build --test simple_cancel` and `cargo test -p reforgeon-core` | The fake engine path runs prepare, read, check, build, save in order; no consent gives `RF-NET-004` before any request; consent with the setting off downloads once and leaves the setting unchanged; consent never beats offline mode (`RF-NET-001`); `RF-LIB-002` continues; `RF-LIB-006` stops; the lock order of section 6.4 holds (a test takes the locks in the forbidden order and fails); cancel in each phase leaves the library state of `BuildJob::run` and no staging folder; the pre-existing core tests all still pass unchanged; every exhaustive match over `JobKind` and `EventBody` in the core compiles |
| `TASK-478` | Add `reforgeon make` with the plan printout, `--allow-download`, JSON output and exit codes, and update the CLI's exhaustive matches and exit table | `crates/reforgeon-cli/src/args.rs`, `src/commands.rs`, `src/backend.rs`, `src/core_backend.rs`, `src/exit.rs`, `src/handlers/make.rs`, `src/handlers/mod.rs`, `src/render/`, `tests/wired_make.rs`, goldens | `cargo test -p reforgeon-cli --test wired_make` and `cargo test -p reforgeon-cli` | Plan text and `--json` match goldens; without `--allow-download` and a download needed the exit code is 50 with `RF-NET-004`; with it the stream and exit codes match the matrix; `--offline --allow-download` gives 50 with `RF-NET-001`; the exit table test and the SDD-050 drift test pass with the new rows |
| `TASK-479` | End-to-end tests of the core and CLI flow with the fake engine and synthetic ISO and CHD, the hostile folder matrix, and the protection of the private disc copy: `private_disc` keeps an existing copy whose hash is right for a CHD image too | `crates/reforgeon-core/src/build.rs` (`private_disc` only), `crates/reforgeon-core/tests/simple_e2e.rs`, `tests/sealed_copy.rs`, `crates/reforgeon-cli/tests/wired_make_e2e.rs`, `tests/support/` | `cargo test -p reforgeon-core --test simple_e2e --test sealed_copy` and `cargo test -p reforgeon-cli --test wired_make_e2e` | ISO and CHD reach a finished folder; the image hash and timestamps are unchanged after success, failure and cancel; every hostile folder of section 6.3 is refused with its code and leaves the parent unchanged; a second run makes `SERIAL (2)` and leaves the first folder, including its `saves/`, unchanged; `library remove`, `library remove --everything`, a second build and a re-add of the same image delete nothing in `cache/disc`; a second build of a CHD game does not remove or rewrite an existing good copy (file identity and modification time equal); if `image_sha256` of a CHD can differ from the hash of its exported copy, the task stops and reports instead of changing `private_disc` |
| `TASK-480` | Extend the `Backend` seam and its fakes: `simple_support`, the three calls, `open_folder`, `pick_file`, `pick_folder`; implement `open_folder` without a shell (screen spec: `docs/design/launcher-reforgeon.md`, section 7.5, the `Ui` global) | `crates/reforgeon-app/src/backend.rs`, `src/opener.rs`, `src/bridge.rs`, `tests/common/fake_backend.rs`, `tests/backend_seam.rs`, `tests/layering.rs` | `cargo test -p reforgeon-app --test backend_seam --test layering` | The fake and the core backend expose the same calls; `open_folder` passes one argument, refuses a path that is not a reported output folder, and is tested through a fake spawner |
| `TASK-481` | Add the flow model (a pure state machine over the states of section 6.7) and the plain text catalogue (`PlainKey`, in the UI) (screen spec: `docs/design/launcher-reforgeon.md`, section 7.9, plain status words, and section 7.8, states and text per control) | `crates/reforgeon-app/src/flow.rs`, `src/view/plain.rs`, the UI text catalogue, `tests/flow_model.rs`, `tests/plain_text.rs`, `tests/literals.rs` | `cargo test -p reforgeon-app --test flow_model --test plain_text --test literals` | Every transition of the table is exercised; every code the flow can raise has a catalogue row (reserved rows are marked); no catalogue text contains `RF-`, `C0` to `C9`, a state word of the ladder, an engine name, "playable", "ready to play", "works" or "compatible", except the one approved sentence that starts "This folder works only on this computer" (decision R-3 of `docs/design/launcher-reforgeon.md`); every string is under `@tr` |
| `TASK-482` | Build the Home screen: platform notice, drop zone, folder row, Build button, the empty, checking, recognised, invalid, unsupported, already-imported, folder-refused and picker-open states, wired to the backend; add `Route::Home` and the router layers it needs (screen spec: `docs/design/launcher-reforgeon.md`, section 7.6, row Home, with sections 7.4 and 7.8) | the Home screen and window UI files, `src/controller.rs`, `src/router.rs`, `tests/home_screen.rs` | `cargo test -p reforgeon-app --test home_screen` | With the fake backend each state shows its exact text; on a system where `simple_support` says no, the notice shows before any disc is chosen and the choose controls are disabled with that reason; Build is disabled with its reason until both inputs are valid; the typed path works; choosing a valid pair enables Build |
| `TASK-483` | Add the consent dialog, the preparing, building and saving progress, the stop confirmation, cancel and resume, the synced-folder notice and the Details drawer (screen spec: `docs/design/launcher-reforgeon.md`, section 7.6, rows Download consent and Stop confirmation, with section 7.7, layers) | the Home and dialog screen files, `src/controller.rs`, `src/router.rs`, `tests/consent_flow.rs`, `tests/progress_flow.rs` | `cargo test -p reforgeon-app --test consent_flow --test progress_flow` | With a fake transport: no call before the click on "Download and build"; "Not now" and Escape leave zero calls; the three download cases (ready, downloads off, offline) show their texts; the dialog lists names, sizes and hosts equal to the pin and a total of 360,947,417 bytes on a clean cache; stop then retry shows a smaller remaining size; Details shows at most 500 lines |
| `TASK-484` | Add the finished, failed, cancelled and low-space states, "Open folder", "Start the game", "Build another" and the failure catalogue wiring (screen spec: `docs/design/launcher-reforgeon.md`, section 7.6, row Home (the result states), with section 7.8) | the Home screen file, `src/controller.rs`, `src/flow.rs`, `tests/finished_flow.rs`, `tests/failure_flow.rs` | `cargo test -p reforgeon-app --test finished_flow --test failure_flow` | Finished text states only the known facts, the limits sentence and the sharing sentence, never "playable" or "ready to play"; every code of the catalogue shows its row; "Open folder" calls the opener with the reported folder; "Start the game" is the primary action and has the initial focus, starts the run job, and the text says it starts from REFORGEON |
| `TASK-485` | Add the built-in file browser (files and folders), the keyboard and pad navigation of it, and the typed path fallback (screen spec: `docs/design/launcher-reforgeon.md`, section 7.7, layers (the built-in file browser)) | `crates/reforgeon-app/src/browser.rs`, the browser screen file, `src/controller.rs`, `src/router.rs`, `tests/browser.rs` | `cargo test -p reforgeon-app --test browser` | Lists only folders and `.iso` and `.chd` files, hides and never follows links, handles unreadable folders and names with non-ASCII characters, caps a folder at 5,000 entries, moves with arrows, enters with Enter, leaves with Escape, and returns the chosen path to the flow |
| `TASK-486` | Reduce the settings screen to Appearance and Updates and remove the global registry form; keep the per-game form (screen spec: `docs/design/launcher-reforgeon.md`, section 7.6, row Settings) | the Settings screen file, `src/view/settings.rs`, `src/controller.rs`, `tests/settings_screen.rs`, `tests/theme_toggle.rs` | `cargo test -p reforgeon-app --test settings_screen --test theme_toggle` | The global scope shows no row but theme and (when the key exists) `network.auto_update`; every key of the table in section 6.8 is accounted for by a test that lists the registry and fails on an unlisted key; the theme toggle still works |
| `TASK-487` | Native file and folder dialogs (`rfd`, asynchronous, Windows) and the file drop from the operating system (the toolkit's windowing feature): hover, leave and drop become flow events, one file per gesture; both behind the seam, both falling back to the typed path and the browser (screen spec: `docs/design/launcher-reforgeon.md`, section 7.6, row Home (the drop zone states), with section 7.7) | `crates/reforgeon-app/Cargo.toml`, `Cargo.lock`, `src/picker.rs`, `src/drop.rs`, `src/backend.rs`, `src/bridge.rs`, `src/controller.rs`, `tests/layering.rs`, `tests/drop_events.rs`, `tests/picker.rs` | `cargo test -p reforgeon-app --test drop_events --test picker --test layering`, `cargo deny check`, `python -I tools/release/check_notices.py`, `git diff Cargo.lock` | The winit event conversion is a pure function tested on synthetic events (several files give the "first file" text, a wrong extension gives the wrong-type text); the picker is tested through a fake that returns a path, nothing and a failure; the layering test allows exactly `unstable-winit-030` and no other `unstable-*` feature; `Cargo.lock` gains only `rfd`, `pollster` and `objc2-uniform-type-identifiers` 0.3.x plus the one dependency line of the toolkit, otherwise stop; the notice rows exist; the Linux backend and the system library it loads are recorded in the hand-off |
| `TASK-488` | Whole-flow input, screen reader and theme tests, and synthetic captures of the flow states in both themes for the landing page (screen spec: `docs/design/launcher-reforgeon.md`, section 7.10, what to test, with sections 7.4 and 7.6) | `crates/reforgeon-app/tests/flow_input.rs`, `tests/flow_a11y.rs`, `tests/flow_themes.rs`, `crates/reforgeon-app/examples/shots.rs`, `tests/shots_flow.rs` | `cargo test -p reforgeon-app --test flow_input --test flow_a11y --test flow_themes --test shots_flow` and `cargo run -p reforgeon-app --example shots -- --data-dir <scratch> --out <folder>` | The flow from empty to finished completes with key events only and again with fake pad events only; the no-trap test passes with the new layers; every state has an accessible label; each state renders in dark, light and high contrast; the captures `home-empty`, `home-chosen`, `home-consent`, `home-building` and `home-finished` exist in `-dark.png` and `-light.png`, made from fake data only (fake serial, no image path, no cover); a test fails if a capture text holds a host path or an `RF-` code; the orchestrator copies them to `site/src/assets/launcher/` |
| `TASK-489` | MANUAL (maintainer only, own games, ADR-0004): the checklist of section 21 with the six owned games, aggregates only | none (notes outside the repository; aggregates added to `docs/engine/`) | the checklist of section 21 | Aggregates recorded; no title hash, path, file name or content |

### 8.2 Order and blocking

`TASK-470` starts now: it touches no crate, so it does not wait for EPIC-021 and it can run while others finish. Nothing after it that depends on the folder (`TASK-474`, `TASK-475`, the finished text of `TASK-484`) starts before its outcome is recorded and is 1 or 2 (section 6.1.2).

Core and CLI, one agent, in numeric order: `TASK-471` to `TASK-479` start after the launcher half of EPIC-021 (integrated) and after the additions of section 6.10 are merged. EPIC-023 comes after M-A, so its core tasks (`TASK-430` to `TASK-444`, which touch `settings.rs`, `error.rs` and the SDD-000 registry) are sequenced after these. `TASK-471` is first among them because every task that needs an engine needs it. `TASK-473` and `TASK-487` are the only tasks that change `Cargo.lock`; they run `cargo deny check` and `check_notices.py`. The `025-sdd-edits.md` text is merged before `TASK-472`.

App, one other agent: `TASK-480` to `TASK-488` start after EPIC-013 is integrated and `TASK-479` is done, in numeric order; `TASK-488` last. `TASK-487` may be done at any time after `TASK-485`. `TASK-489` follows everything else.

## 9. Test strategy

- **Layers**: unit tests of the screening, naming, selection and text generation; fault-injection tests of the copy through a `CopyOps`-style seam (permission denied, full disk, a name created mid-copy, a failing cleanup, a source file that grows or shrinks); golden files for the start file, README, export record, plan text and CLI output; model tests of the flow state machine; UI tests with the testing backend and the fake backend; input tests with injected keys and the fake pad.
- **Fixtures** are built in test code: synthetic ISO and CHD images, a synthetic build directory (runner stub, two stub DLLs, a CMake-like tree, a `game/` folder), the fake engine of the existing suites and a test `PinSet` with three tiny archives. No retail data, no network (the transport is a fake that counts calls), no real engine.
- **Hostile input**: link, junction (Windows, through a seam), device and oversized entries in the build output; UNC, device, NT, verbatim, stream and device-name paths for the folder; names that exist as file, folder or link; trailing dot or space; very long and non-ASCII names; a growing disc image.
- **Independent oracles**: tree comparisons use a helper that walks the trees itself; the start file's arguments are compared with the adapter's `run_spec`, not with a second copy of the same literal; the download total is compared with the sum computed from `builtin_pin.toml` by the test itself; the generated start file is executed by the real `cmd.exe`.
- **One real check without a disc, first**: `TASK-470` runs a synthetic ELF through a hand-written start file on the maintainers' machine before any code of this epic exists. It is manual and recorded as aggregates; the automated tests never start the real engine.
- **Not covered, and why**: a real run of the exported folder with a real game, run-time compilation from the copy, the real size of build outputs, the real behaviour of `rfd` on Linux and of the portal, drops on a real Wayland session, a mapped network drive, real hardware pads. These are `TASK-489` and the EPIC-013 checklist.

## 10. Security

- Trust boundaries: the disc image, the build output (produced by a process), the chosen folder name and the dropped path are all untrusted. Every path from the user passes `screen_user_path`; paths from the build output are only read through an allow-list and never followed through links.
- The user's image is only read. The sealed private copy is never deleted by this epic, and `TASK-479` stops `private_disc` from replacing a good copy (it was replaced on every CHD build). Neither the export nor the start file ever refers to the user's original image.
- No overwrite or delete in user folders: the only deletion is the staging folder this job created, and only after `symlink_metadata` shows a plain folder with this job's marker and name. Tests compare a hash of the parent's tree before and after every outcome.
- The start file is generated text. Nothing from the user, the disc or the library is written into it; its three variable values are checked against a closed character set, and a value that fails gets no script, never an escaped one. It is run in tests by the real `cmd.exe` from every special folder name. It never asks for elevation.
- The path of the dropped, picked or typed file passes `screen_user_path` before any use. The native dialog and the drop are untrusted sources like the typed path.
- The OneDrive notice is a privacy notice: a synced folder would upload the saved game, which is made from the user's disc.
- `open_folder` starts a file manager with one absolute-path argument, no shell, only for a folder the job reported. It is the one new child process of the app and is reviewed as such.
- The consent dialog is the only entry to a download; the core independently refuses without `DownloadConsent::Given` (`RF-NET-004`) and under offline rules (`RF-NET-001`). A test proves that no transport call happens before consent.
- Errors never repeat a path (fixed sentences, as `PathRefusal::as_str`); the app shows the chosen folder because the user typed or picked it, sanitised by `view::text::sanitize`.
- Game folders hold recompiled code and are made from the user's disc: the README and the finished text say they are for the user only. Nothing is uploaded; there is no telemetry.
- No toolkit debug channel is enabled; the one feature change (`unstable-winit-030`) is isolated in `TASK-487` and `drop.rs`.
- Dependencies: `rfd` and `fs4` contain `unsafe` of their own (section 6.5.1); our crates keep `unsafe_code` forbidden or denied (ADR-0006 rule 2). The download of the build tools is the only network use of the flow; the download hosts see the user's internet address, and the consent dialog says so.

## 11. Performance

No hard budget for the long phases: preparation and build durations depend on the machine and the game and are recorded as aggregates by `TASK-489` (the first `engine prepare` took 379 s on 2026-11-28). The UI shows elapsed time and no estimate of the remaining time.

- The UI thread never touches files: every phase is a job; the browser lists folders in a job-like worker with a cap of 5,000 entries per folder.
- The copy streams in 64 KiB chunks; memory does not grow with file size (test with a 1 GiB sparse synthetic file where the file system allows it, otherwise a counting reader).
- Progress events from the copy and the hash are coalesced to at most 10 per second.

## 12. Cross-platform

- **Windows 11 x86-64** is the only platform with a toolchain pin (`pins.toolchain.windows`, x86-64 archives) and the platform of the acceptance evidence. UNC, device and verbatim non-disk forms are refused by `screen_user_path`; a mapped network drive resolves to a UNC form through `canonicalize` and is therefore expected to be refused, which no test proves (`TASK-489`, item 7). Long paths: refused above 240 characters.
- **Everything else says so before a disc is chosen.** `Core::simple_support()` returns `UnavailableOnThisSystem` unless the build is Windows on x86-64, so Linux, macOS (EPIC-024 D-10: `engine prepare` there already refuses with `RF-ENGINE-001`) and Windows on ARM64 (EPIC-024 ships a portable ARM64 launcher, which can open Home) show the notice at the top of Home when it opens, with the drop zone and both choose buttons disabled and the reason as their accessible description. The command `reforgeon make` prints the same sentence and exits 20. `simple_plan` returns `UnsupportedSystem` as a second guard. The output, naming, screening and copy code are portable and tested everywhere; the start file is Windows-only in this epic (no `start.sh` is generated). Drops: X11 and macOS only (Wayland has none in winit 0.30.13). Case-insensitive file systems: the unique-name check compares names without case.
- Line endings: the start file uses CRLF; README text is generated with CRLF on Windows.
- No platform is claimed as supported beyond what the evidence of that platform proves.

## 13. Acceptance criteria

Each criterion names a command and an outcome that someone other than the author can check without trusting the author's report: the outcome is a file the reviewer reads, a number the reviewer recomputes, or a test whose name is listed in the plan (the matrices of sections 6.2.1 and 6.3 list the cases). A reviewer who doubts a test deletes the line under test and sees the test fail.

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | Whole workspace passes | `cargo test --workspace` | Exit code 0, no failed or ignored test added by this epic |
| AC-4 | The folder runs outside the data directory (evidence for D-1) | the commands of `docs/engine/export-smoke.md`, read by the reviewer, then `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/engine/export-smoke.md` | The document records outcome 1 or 2 of section 6.1.2, the exact file list, the exit codes and the `[ee] halted: frame limit reached` line from the copy, for every folder name of the list; lint exits 0. The reviewer repeats step 3 for two folder names |
| AC-5 | A fresh install can build (`engine.commit`) | `cargo test -p reforgeon-core --test engine_default` | The default equals the last `native-recomp` commit that the test parses out of `builtin_pin.toml` by itself; changing the pin without the default fails the test |
| AC-6 | Three actions are enough (`FR-FLOW-001`) | `cargo test -p reforgeon-app --test flow_input` | A key-only run from the empty state to finished makes exactly: one file choice, one folder choice, one Build activation, one consent activation on a fresh data directory |
| AC-7 | No technical choice appears (`FR-FLOW-002`) | `cargo test -p reforgeon-app --test plain_text --test literals` | No Home text holds `RF-`, `C0` to `C9`, a state word, `engine`, `toolchain`, `job`, `playable`, `ready to play`, `works` or `compatible`, except the one approved sentence that starts "This folder works only on this computer" (decision R-3 of `docs/design/launcher-reforgeon.md`); Details holds the codes |
| AC-8 | Every code has a plain sentence (`FR-FLOW-002`) | `cargo test -p reforgeon-app --test plain_text` | Every code that `simple_build`, `simple_check_output` and the run job can raise (the test builds the list from the engine crate's own code table and the new constants) has a row; a reserved row is marked; no row is left without a code |
| AC-9 | The copy never overwrites or deletes user files (`FR-FLOW-003`) | `cargo test -p reforgeon-core --test output_copy --test output_hostile` | Parent tree equal before and after success, failure, cancel and every injected fault, compared by a helper that walks the tree itself |
| AC-10 | Nothing is left after failure or cancel (`FR-FLOW-003`) | `cargo test -p reforgeon-core --test output_copy --test simple_cancel` | No `reforgeon-part-*` folder remains except in the injected failing-cleanup case, where the result names it; a leftover of an earlier run is reported and never deleted |
| AC-11 | Hostile folders are refused (`FR-FLOW-003`) | `cargo test -p reforgeon-core --test output_target --test output_hostile --test simple_e2e` | Every row of the matrix of section 6.3 gives its code and writes nothing |
| AC-12 | The start file cannot be made to run anything else | `cargo test -p reforgeon-core --test output_start --test start_exec` | No byte of the file comes from the user, the disc or the library except the three checked values; the real `cmd.exe` starts the helper with the expected arguments from every folder name of section 6.2.1; a data folder name with a metacharacter yields no start file |
| AC-13 | The start file follows the adapter | `cargo test -p reforgeon-core --test output_start` | The arguments equal `run_spec` for the same build after the prefixes are replaced; adding an argument to `run_spec` in a test fails the test |
| AC-14 | The disc image and the private copy are safe | `cargo test -p reforgeon-core --test simple_e2e --test sealed_copy` | The original's hash, size and modification time are equal before and after every outcome; no operation of the test list deletes or rewrites a good file of `cache/disc` |
| AC-15 | Consent precedes any download (`FR-DIST-002`) | `cargo test -p reforgeon-core --test simple_plan --test simple_build` and `cargo test -p reforgeon-app --test consent_flow` | Zero transport calls before consent; `RF-NET-004` without it; `RF-NET-001` offline even with consent; with the setting off and the click, one run downloads and the setting is unchanged; the dialog lists names, sizes and hosts equal to the pin and a total of 360,947,417 bytes over 10 archives on a clean cache |
| AC-16 | Resume keeps verified files | `cargo test -p reforgeon-core --test simple_build` | After a cancel in the middle of preparation the next plan shows a smaller remaining size and the verified archives are not requested again |
| AC-17 | Space is checked (`FR-RECOMP-014`) | `cargo test -p reforgeon-core --test output_space --test simple_build` | A fake probe with too little space refuses with `RF-IO-003` before any download, copy or staging |
| AC-18 | The result claims only what is known (`FR-FLOW-004`) | `cargo test -p reforgeon-app --test finished_flow` | The finished text contains none of `playable`, `ready to play`, `works`, `compatible`, except the word "works" inside the approved limits sentence; it contains the folder, size, time, the limits sentence and the sharing sentence |
| AC-19 | The command line has the same flow (`FR-FLOW-005`) | `cargo test -p reforgeon-cli --test wired_make --test wired_make_e2e` | Same checks, same codes, exit codes match the matrix of SDD-050 |
| AC-20 | Unsupported systems are told first | `cargo test -p reforgeon-core --test simple_plan` and `cargo test -p reforgeon-app --test home_screen` | `simple_support` is `Unavailable` for every non-Windows or non-x86-64 value the test injects; Home shows the notice with no disc chosen and the choose controls disabled with the reason |
| AC-21 | Keyboard, pad, screen reader and themes | `cargo test -p reforgeon-app --test flow_input --test flow_a11y --test flow_themes` | Key-only and pad-only runs complete; every state and layer has an accessible name; dark, light and high contrast render every state |
| AC-22 | Settings screen is reduced | `cargo test -p reforgeon-app --test settings_screen` | Only theme and the update toggle in global scope; every registry key appears in the section 6.8 table in the test |
| AC-23 | Captures exist in both themes | `cargo run -p reforgeon-app --example shots -- --data-dir <scratch> --out <folder>` | Ten images (five states, two themes), none with a host path or a code |
| AC-24 | Dependencies are exactly the approved ones | `git diff Cargo.lock`, `cargo deny check`, `python -I tools/release/check_notices.py` | New packages: `fs4` (`TASK-473`); `rfd`, `pollster`, `objc2-uniform-type-identifiers` 0.3.x and one added line in the toolkit's entry (`TASK-487`); nothing else; `deny.toml` unchanged; four notice rows present |
| AC-25 | Existing jobs unchanged | `cargo test -p reforgeon-core` | All tests that existed before `TASK-477` pass unchanged |

## 14. Required evidence

Command outputs (summarised) for AC-1 to AC-25, the recorded outcome of `TASK-470`, test counts before and after, the dependency changes with exact versions and the `Cargo.lock` diff (or "none"), the ten captures of `TASK-488` (synthetic only), and the aggregates of `TASK-489`. Evidence is metadata only: no title hash, no host path, no file listing of a disc, no log of a real game.

## 15. Definition of done

- Every task committed separately, in order, each green on its own.
- Every acceptance criterion run again at the final commit and passing.
- No file outside the file scope changed (`git diff --stat` against the branch point shows only allowed paths).
- Public contracts of section 7 exist with exactly the listed names.
- `docs/` additions of section 6.10 present; CHANGELOG entry proposed in the hand-off (the orchestrator edits shared documents).
- Hand-off written; no background process left running.

## 16. Risks

| Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| The exported folder does not run (the list misses a runtime file, or the runner depends on its location) | Medium | High | `TASK-470` runs it from a copy before any code is written and records the exact list; there is no fallback that copies a whole folder silently; outcome 3 stops the output tasks and asks the maintainer (D-15); `TASK-489` starts folders of real games |
| The runner needs the toolchain at run time (the thread library, and the compiler for unseen code) | High | Medium | The start file puts the toolchain's compiler folder first on `PATH`; the baked compiler path is also found while the engine folder exists; both are the reason the folder works only on this computer, and the texts say so. The runner executable does not import the thread library (`TASK-470`); the compiler for unseen code stays. Run-time compilation from the copy is unproven until `TASK-489` |
| A launcher build removes or rewrites the private disc copy while a saved folder's game has it open (CHD games) | Medium | High | `TASK-479` makes `private_disc` keep a good copy and tests it; until that lands no output task is released |
| A synced folder (OneDrive) uploads the saved game | Medium | Medium | The notice of section 6.7 at the folder step; the README says the folder is for the user only |
| The folder name or the data folder name contains a character that breaks a batch file | Medium | Medium | Nothing user-controlled is written into the file; the three values are checked against a closed set; the real `cmd.exe` runs every special name in a test; otherwise no start file is made and the texts say so |
| A virus scanner or sync client holds a file when the final rename happens | Medium | Low | Retry up to five times, then fail with a plain message and remove the staging folder |
| Build output is large and the estimate is wrong | High | Medium | The estimate says "at least" until `TASK-489` measures it; a full disk is also handled by `RF-IO-003` and cleanup |
| `rfd` on Linux needs the portal service and `libdbus` at run time, and its build script panics without a backend feature | Medium | Low | Default features (portal, no GTK) keep the Linux build working; a failed or absent dialog returns `None` and the built-in browser opens; `TASK-487` records the backend and the library and stops if the CI image needs a new package |
| `unstable-winit-030` changes in a toolkit update | Low | Low | The pin is exact; the feature is isolated in one file with a pure conversion function; an update runs the `drop_events` test |
| Windows junctions and OneDrive folders behave as links | Medium | Medium | The chosen folder is resolved once and screened again; only the new folders are created through the resolved path; a junction to a share is refused; documented in the README of the task |
| A user starts the saved folder while the launcher runs the same game | Low | Low | The folder has its own card (D-2); nothing is shared except the read-only disc copy |
| Two sets of saves confuse the user | Medium | Low | The finished text, the README and the "Start the game" line say that the saved folder and the launcher keep separate saves; the card file can be imported by the Saves screen |
| The first-run download takes minutes and looks stuck | High | Low | Per-archive progress with bytes, elapsed time, a stop button and the note that files are kept |
| Plain text hides a real problem from the user | Medium | Medium | Details always shows the code, message and bounded log; "Copy details" gives them to a bug report |
| Core changes conflict with other core work (EPIC-021, EPIC-023) | Medium | Medium | The core part starts now that the launcher half of EPIC-021 is integrated, and EPIC-023 is sequenced after it; shared files (`settings.rs`, `lib.rs`, `events.rs`) are touched by small, separate commits |

## 17. Stop conditions

- A needed change in `crates/reforgeon-engine/`, `reforgeon-disc` or `reforgeon-analysis`, or in the engine fork.
- `TASK-470` ends in outcome 3 of section 6.1.2 (the folder does not run outside the data directory): stop `TASK-474`, `TASK-475` and the output wording, and report to the orchestrator for D-15.
- A dependency, a new `unsafe`, or a new Cargo feature other than the three approved ones (D-3, D-4, D-5), each at its exact version and in its one crate.
- `Cargo.lock` gains a package other than those listed in AC-24, or a second version of a crate it already holds.
- `cargo deny check` or `check_notices.py` reports anything for a new dependency.
- A change to `private_disc` that would alter the bytes, the name or the verification of the sealed copy, or a CHD whose image hash differs from the hash of its exported copy (`TASK-479` stops and reports).
- A contract change beyond section 6.10, or a name not in the shared definitions.
- A layering violation (the app calling a crate other than core, the core calling the app).
- Any step that would run the engine on a real game, read `games/`, `bios/` or `references/`, or open a retail image.
- The export would have to write outside the staging folder or delete a user file to pass a test.
- Three failed attempts at the same task.

## 18. Rollback

Each task is one commit and can be reverted alone in reverse order. The hidden key and the new job kind are additive; the old screens (Library, Detail, Jobs, Engine) are untouched in behaviour, so reverting the app tasks restores the previous launcher. The reduced settings screen (`TASK-486`) can be reverted on its own to bring back the generic form.

## 19. Parallelisation

Two agents never work on the same crate. Who may touch which crate, and when:

| Crate | Epic and agent now | When this epic may touch it |
| --- | --- | --- |
| `reforgeon-core`, `reforgeon-cli`, `reforgeon-engine` | EPIC-021 (`senior-c`, launcher half, integrated); EPIC-023 core tasks come after M-A and after these; EPIC-024 `TASK-466` (engine refusal, `senior-c`); EPIC-026 work on `reforgeon-engine` follows EPIC-021 and EPIC-025's core tasks | `TASK-471` to `TASK-479` start now; EPIC-040 delivery 2 follows them in the same crates. This epic never edits `reforgeon-engine` |
| `reforgeon-app` | EPIC-013 (`senior-d`); EPIC-040 delivery 1 (`main.rs` and the window file, integrated before `TASK-480`); EPIC-023 `TASK-445` and `TASK-446` (settings and update card); EPIC-018 strings | `TASK-480` to `TASK-488` only after EPIC-013 is integrated and `TASK-479` is done; the settings overlap with EPIC-023 is handled as written in section 6.8 |
| the engine fork | EPIC-016, EPIC-026 | never touched |
| no crate | none | `TASK-470` (a document) may start now, in parallel with anything |

The core agent works on `TASK-471` to `TASK-479` in order; during that time the app agent may finish EPIC-013 in `reforgeon-app` but does not start `TASK-480`. After `TASK-479` the app agent takes `TASK-480` to `TASK-488` in order, while the core agent is free (for EPIC-026 follow-ups or review, not for this crate pair). `TASK-487` waits for nothing but `TASK-485`; both its dependencies are approved. The orchestrator copies the captures into `site/` and edits shared documents (`025-sdd-edits.md`, `.agents/rules/dependencies.md`, `THIRD_PARTY_NOTICES.md`, `docs/prds/`).

## 20. Hand-off for review

The reviewer receives this plan, the acceptance criteria and the diff of one task at a time. Each hand-off lists the commands run with results, the tests added, the dependency and `Cargo.lock` state, and anything not verified. Open questions are in the table below. Decisions are in section 6.11: D-1, D-3, D-4 and D-5 are the maintainer's and taken; D-2, D-6 to D-9 are the orchestrator's (D-6 refined by this review); D-10 to D-14 and D-16 are taken by this plan; D-15 waits for the maintainer only if `TASK-470` ends in outcome 3. The separate decisions file lists them.

| Id | Question | Answered by |
| --- | --- | --- |
| Q-1 | Is the exact file list of section 6.3 complete for the runner (any other file beside it at run time, for example a thread library)? | `TASK-470` answered for a synthetic build: no other file; `TASK-489` for real games |
| Q-2 | Does the runner start from a copy of `native/` and `game/` outside the data directory with the start file's arguments, and with `--disc` on a synthetic ISO? | `TASK-470` (answered there before any code) |
| Q-3 | What is the real size of a build's listed output per game? | `TASK-489`; constants of `TASK-473` |
| Q-4 | Is `available_space` the right `fs4` function and does it follow the volume of a folder under a link? | Answered by this review: `fs4::available_space(path)`, volume found by `GetVolumePathNameW`, caller-scoped free bytes; the core passes the resolved folder (section 6.5.2). A mapped drive is still `TASK-489` |
| Q-5 | Which Linux backend does `rfd` 0.18.0 use by default and what does it need at build and run time? | Answered by this review: XDG desktop portal over D-Bus, no GTK, `libdbus-1` loaded at run time; recorded again by `TASK-487` |
| Q-6 | Does a start file run unseen code through the baked compiler path from the copy, and does the folder write only inside itself and its logs folder? | `TASK-470` for the synthetic part; `TASK-489` for real games |

## 21. Maintainer checklist (own six games, aggregates only)

Record numbers and yes or no. Never record a title hash, a path, a file name, a log line or any content. Name the games "game 1" to "game 6".

For each game, on Windows 11, with a fresh data directory for the first one and the same directory afterwards:

1. First run only: start the launcher, drop or choose a disc image, choose a folder, click Build. Record: whether the consent dialog appeared before any download, the total size it showed, the real elapsed time of preparation, the engine folder size and the download cache size on disk afterwards.
2. Stop the preparation once after about half of the archives and build again. Record: whether the remaining size shown was smaller and whether the total time was shorter than a full run.
3. Record per game: image format (ISO or CHD), image size, elapsed time of each of the five phases, the size and file count of the saved folder, the size of the private build folder, and the final outcome (finished or the code shown).
4. Open the folder with "Open folder", then start the start file from the saved folder with the launcher closed. Record: starts or not, and only if it starts, the first thing seen (a window, a black window, an error message) in one word. Do not record anything about the game's content. Close the game window by hand and record whether the start file ends without the text "The game stopped with an error". Also record yes or no: does `game/` hold anything besides generated tables, caches and logs (that is, any file whose size is close to a file of the disc), and does the folder write anything outside itself (check the data folder and the system temp folder for new files, by count only).
5. Start the game from the launcher with "Start the game". Record: starts or not. Then start the saved folder's start file again and record whether the two sets of saves are separate (yes or no).
6. Cancel a build once during the build phase and once during the save phase. Record: whether the chosen folder was left unchanged.
7. Choose a folder that cannot be written to, a folder on a network share and a folder with accented characters in its name. Record: the text shown for each, and whether the accented folder worked.
8. Build the same game a second time into the same folder. Record: the name of the new folder (`(2)`) and that the first one is unchanged.
9. Check low space once by choosing a nearly full drive, if one is available. Record the text shown.
10. Windows 11 keyboard-only: complete the flow without the mouse. Record where focus got lost, if anywhere. With a pad (if connected): record the same.
11. Switch between dark and light themes in each state of the flow. Record any unreadable text.
12. Rename the data folder of REFORGEON for a minute (do not delete it), start the start file and record the text shown in one line; rename it back and start the file again; record starts or not. Then build a CHD game while the saved folder's game of the same disc is running and record the result (finished, or the text shown).
13. Move a saved folder to another folder on the same computer and start it. Record: starts or not. Then rename a copy so that its path holds a semicolon and record the text shown, and rename another copy to hold `'`, `+`, `[`, `]`, `{`, `}`, `@` and `~` and record starts or not.
14. Choose a folder under OneDrive, if one is available. Record whether the notice appeared.

The aggregates go into `docs/engine/` as numbers only, and they set the space estimate constants of `TASK-473`.
