# EPIC-008: GUI shell with import and build flow

**Note of 2026-12-22:** this plan was written for the earlier launcher toolkit. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)) and licensed `AGPL-3.0-or-later` ([ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md)). Toolkit names, APIs and files below are historical; do not dispatch them as written.

## Summary

- The GUI design gate (roadmap blocker B-2) is resolved by the owner decision of 2026-11-28: model B (Shelf) is the product, model A (Arena) is its full-screen TV and gamepad mode on the same tokens and components, plus model C's status line and evidence ladder. This epic details delivery 1: the desktop shell of model B.
- New crate `crates/reforgeon-app/` (binary `reforgeon-app`), the only crate that depends on the UI toolkit. It calls `reforgeon_core::Core` exactly as the CLI does and holds no business logic. Delivery 1 has 17 tasks (`TASK-210` to `TASK-226`), one commit each, all tests on synthetic data and the fake engine.
- Screens: library (grid and list, search, filters, sort, empty and first-run states), game detail with the evidence ladder, import by path, jobs (build and run progress with cancel), engine status, settings shell (registry-driven), plus the persistent sidebar, status line and jobs tray.
- Dependency approved by the owner: the UI toolkit of that time at an exact stable pin, `=1.19.1`, in `reforgeon-app` only. Section 6.2 holds its licence review and supply-chain note.
- Not in delivery 1 and reserved (`TASK-227` to `TASK-229`): native file picker, drag and drop, the download-consent dialog with a prepare button, and the A TV mode (which gets its own detailed delivery 2). Each waits on a decision or a core accessor listed in section 6.8 and section 19.
- Preconditions listed in section 6.3 (the proposed `unsafe_code` lint decision, the Linux CI package step, the SDD-000 names for the app flags, the dependency rule wording) are orchestrator work that happens before `TASK-210`. A throwaway spike run on 2026-11-28 proved that the toolkit's generated code does not compile under `unsafe_code = "forbid"` and does under `deny` (section 6.2, D-15).
- Four requirements the summary form listed need core work that does not exist (display name and cover, several builds with an active one, a download plan for consent) and are moved out in section 4.3, recorded as roadmap blocker B-11. Nothing in this file is implemented yet.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-008` |
| Name | GUI shell with import and build flow |
| Phase | 1 First Native Execution |
| Milestone | M1b |
| Priority | P0 for M1b |
| Size | L |
| Owner role | Senior, launcher UI and UX |
| Status | `TODO` (gate resolved; waits for the section 6.3 repository changes, which include the acceptance of the proposed lint decision; the open questions block only the reserved tasks) |
| Depends on | `EPIC-005` delivery 2, `EPIC-006`, `EPIC-007` delivery 2, `EPIC-009` library and CLI parts (all integrated), and the GUI design gate (resolved) |
| Crates touched | `crates/reforgeon-app/` (new) and, for `TASK-211` only, `deny.toml`, `THIRD_PARTY_NOTICES.md`. `.github/workflows/` and `docs/` are changed by the orchestrator before dispatch (section 6.3) |
| Branch | `epic/008-gui-shell` from the active release branch |
| Target release | `v0.4.0` (planned; the roadmap row said `v0.2.0` before the gate was resolved) |
| Wave | To be set by the orchestrator for the `v0.4.0` train |
| Task identifier block | `TASK-210` to `TASK-229` (`TASK-210` to `TASK-226` used, `TASK-227` to `TASK-229` reserved); delivery 2 takes the next free block when it is detailed |

## 2. Objective

After delivery 1 a user on Windows 11 can start `reforgeon-app` and, without a terminal: add a disc image by typing or pasting its path, see it in the library with its shared game state and compatibility level, search, filter and sort the library as a grid or a list, open a game to read its identity and the evidence behind its level, start an analysis or a build with live stage progress, elapsed time and the tail of the engine log, cancel it, start and stop the game, see why a build failed with the registered error code, see the engine status, and read and change settings. Every one of these actions is a call that the CLI also makes. Closing the application never stops a build silently: a running job is announced and cancelled through the core.

## 3. Value

It is the M1b exit: the same vertical slice as the CLI for a player who does not use a terminal (`FR-VISION-009`), and the base on which controller navigation (EPIC-013), accessibility and localisation (EPIC-018), the GUI half of settings, saves, cheats and mods stand. Delivering it as a component library on one set of tokens is what makes the later TV mode a second layout rather than a second application.

## 4. Requirements covered

### 4.1 Closed or partly closed by delivery 1

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-IMPORT-001` (GUI part) | Import by path (typed or pasted) through `Core::identify` then `Core::library_add`. File picker and drag and drop are reserved (`TASK-227`, `TASK-228`, section 6.8), so this requirement stays partly open | ADR-0009 | SDD-040, SDD-050 |
| `FR-IMPORT-008` (GUI part) | The detail view and the library mark an entry whose image is missing or changed and offer to add the image again from its new path (`library_add` relocates the same game and hash) | none | SDD-040 |
| `FR-LIB-002` | State names rendered verbatim from `GameState::to_string`; a table-driven test over every state | none | SDD-000 |
| `FR-LIB-006` | Grid and list, search by name and serial, filters by state, level and region, sort; test with 20 fixture entries | none | SDD-000 |
| `FR-LIB-007` (partly) | Detail view: identity, state, level, last build, last played, settings entry point, reports, and the Saves, Patches and Mods sections shown as empty with the epic that owns them. Saves, patches and mods content waits for EPIC-010 to EPIC-012 | none | SDD-040 |
| `FR-VISION-009` (partly) | Import by path, build, run, manage, without a terminal; the clean-profile walk-through of its acceptance needs the file picker and the real engine (B-1) | ADR-0009 | none |
| `FR-RECOMP-009` (GUI part) | Jobs page: stage list from `build.stage`, elapsed time, bounded log tail from `job.log` | ADR-0002 | SDD-000 section 7 |
| `FR-RUN-003` (GUI part) | The core refuses a missing or changed image with an `RF-LIB-NNN` code and starts no process; the GUI shows the code and offers to add the image again | none | SDD-040 |
| `FR-RUN-006` (GUI part) | A Stop action on a running game calls `JobHandle::cancel`; the core asks the game to close and then ends the process tree | ADR-0008 | SDD-040 |
| `FR-COMPAT-010` | Badge and state of each game, level to state mapping from SDD-000; table-driven test for every level | none | SDD-000 |
| `NFR-PERF-004` | Virtualised list and grid; first-screen model construction measured at 1000 entries against 10 | none | none |
| `NFR-A11Y-001` to `NFR-A11Y-004` (the parts that the shell itself can carry) | Accessible name, role and state for every interactive control, text plus glyph for levels and job states, visible focus, reduced motion from a flag or an environment variable (D-17; operating-system detection only if the toolkit exposes it, so `NFR-A11Y-004` stays partly open), high-contrast theme; the audit, the screen-reader pass and the 200 percent text test stay with EPIC-018 | none | none |

### 4.2 Already provided by the core (no task here, only consumed)

| Capability | Where |
| --- | --- |
| Library, states, levels, `library_add` outcomes (`added`, `relocated`) | `LibraryStore`, `Core::library_add`, `AddOutcome` |
| Jobs, progress, logs, cancel | `Core::subscribe`, `Subscription`, `JobHandle` (`cancel`, `wait`) |
| Analyse, build, run, report, scan | `Core::analyze`, `build`, `run`, `report`, `scan_library` |
| Settings with sources and reset | `registry()`, `SettingsStore` get, set, unset, resolve |
| Engine status, prepare | `Core::engine_status`, `Core::engine_prepare` |
| Error code and exit code of every failure | `HasErrorCode`, `ERROR_TABLE`, `lookup` |

### 4.3 Moved out or blocked

| Requirement | Reason | Owner or unblocked when |
| --- | --- | --- |
| `FR-LIB-008` display name and cover from a local file | The core has a `title` field but no operation to set it and no cover storage | Roadmap blocker B-11 (core accessors needed by the GUI): a core and CLI task first, not yet scheduled; then the GUI |
| `FR-LIB-009` several builds, active build, delete an inactive build with disk usage | The core has no active-build selection or build deletion | B-11, same |
| `FR-DIST-002` consent dialog before the first download | `Core::engine_status` carries no list of archives, origins and sizes; they are in `reforgeon_engine::PinSet` but there is no core accessor, and `PinSet::builtin()` is empty until the fork exists (B-1) | B-11: a read-only core accessor for the download plan (question Q-4); then `TASK-229` |
| `FR-IMPORT-001` file selection and drag and drop | A file dialog and an external file-drop API both need decisions (Q-1, Q-2) | `TASK-227`, `TASK-228`. The requirement is recorded as partly open in `docs/prds/traceability.md` until both are done |
| `FR-SET-005`, `FR-SET-007` completion | Per-key forms for language, text scale and the audit belong to EPIC-009 GUI parts and EPIC-018. Delivery 1 ships the generic registry-driven editor only | EPIC-009 reserved tasks, EPIC-018 |
| Language, text scale and per-game graphics screens | They need EPIC-018 and the EPIC-009 reserved tasks; no task of this epic owns them (the reserved block holds three tasks) | EPIC-009 reserved tasks, EPIC-018 |
| `FR-INPUT-002`, `FR-INPUT-005`, `FR-INPUT-006` | Gamepad mapping needs `gilrs`, not on the allow-list (Q-3) | EPIC-013 |
| Saves, patches, mods, cheats screens | Core features do not exist | EPIC-010 to EPIC-012 |
| A TV mode | Delivery 2 (section 6.9) | After delivery 1 and the gamepad decision |

## 5. Scope and out of scope

### 5.1 In scope

- Crate, manifest, licence files, dependency governance (`TASK-210`, `TASK-211`).
- Token generator, generated token globals and the drift test (`TASK-212`).
- Component library of model B with every state (`TASK-213`, `TASK-214`).
- The core bridge, view models and their tests (`TASK-215`, `TASK-216`).
- Shell, library, import by path, game detail, jobs, run, engine status, settings shell (`TASK-217` to `TASK-224`).
- Focus, accessibility and reflow pass, and the end-to-end evidence (`TASK-225`, `TASK-226`).

### 5.2 Out of scope

- Any change to `reforgeon-core`, `reforgeon-cli` or another existing crate. A missing capability is reported (section 6.8), never added here.
- A native file dialog, drag and drop, the download-consent dialog (reserved, section 6.8).
- Controller input, key remapping, and the gamepad-to-focus mapping (EPIC-013), localisation files and the accessibility audit (EPIC-018), settings screens beyond the generic editor (EPIC-009 GUI tasks), saves, cheats, mods, installer.
- The A TV mode and its tokens (delivery 2).
- Cover art of any kind. The covers are the neutral generated gradients of the design, with the game number or serial; no image of any game is shipped or downloaded.
- Showing or recording the user's disc content. The window shows what `LibraryEntry` and the job events carry.

### 5.3 File scope

- `crates/reforgeon-app/` entirely: `Cargo.toml`, `build.rs`, `src/`, `ui/`, `tests/`, `tools/` (the token generator), `LICENSE`, and the bundled font files under `ui/fonts/` with their licence texts.
- `deny.toml` and `THIRD_PARTY_NOTICES.md`, in `TASK-211` only.
- Shared files: the root `Cargo.toml` is never edited (`members = ["crates/*"]` picks the crate up). `Cargo.lock` changes only through `cargo`, for the dependencies of section 6.2, and the hand-off lists the change and the resulting crate count.
- Everything else is read-only, including `docs/` and every other crate. A change outside the file scope is a stop condition.

## 6. Design

### 6.1 Divergences and decisions

| Id | Divergence or gap | Decision |
| --- | --- | --- |
| D-1 | The summary form said the choice was among three directions and the scope referred to "the chosen direction" | Model B is the product; A is the TV mode; C contributes the status line, the evidence ladder and the inverse-block focus option for high contrast (`docs/design/launcher-models.md`, recommendation). Delivery 1 builds B only, but writes every component against tokens that already have the TV size set (D-6), so that delivery 2 adds a layout and not a rewrite |
| D-2 | `.agents/rules/dependencies.md` says no GPL, LGPL or AGPL code is linked, and ADR-0001 rule 3 says the same; ADR-0001 rule 2 says the application is GPL-3.0 because it links the toolkit under GPLv3 | ADR-0001 rule 2 is the explicit exception and wins for `reforgeon-app` and for the toolkit's own crates only. The rule text in the dependencies file is updated by the orchestrator to name the exception. No other copyleft crate is allowed, and `deny.toml` is changed per crate, not globally (`TASK-211`) |
| D-3 | The workspace package licence is `MIT OR Apache-2.0`, set in the root manifest that this epic must not edit | The `reforgeon-app` manifest sets `license = "GPL-3.0-only"` itself and does not inherit it. The crate carries its own `LICENSE` file with the GPLv3 text. The crate is a leaf: nothing depends on it, and a test (`TASK-210`) proves the permissive crates do not depend on the toolkit |
| D-4 | The design tokens are W3C DTCG JSON; FigCraft exports no UI code (`docs/design/README.md`) | A small generator, not hand-copying (section 6.4). A hand-written copy of about 60 colour values in three modes, plus ten level badges in three modes, would drift silently from `docs/design/tokens/b/`. The generator is a standard-library Python script under `crates/reforgeon-app/tools/` that writes committed token files, and a Rust test fails if the committed files differ from the JSON. Python is already the language of the design tools; it is not a build dependency (the generated files are committed, so `cargo build` needs no Python) |
| D-5 | `docs/design/design-system-b.md` lists "Inter" and "Liberation Mono" as bundled fonts | Both are SIL OFL fonts. They are bundled as files under `ui/fonts/` and loaded by the toolkit's font import, with their licence texts in the repository and in `THIRD_PARTY_NOTICES.md`. Binary size increase is recorded in the hand-off. If the owner prefers system fonts, the design's metrics change (Q-5) |
| D-6 | Model A is a mode on the same components | Every size token a component uses (control height, tile size, radius, focus ring) is read from the `Metrics` global, which has a `desktop` set now and gets a `tv` set in delivery 2. No component hard-codes a size. The focus ring is a component (`FocusRing`) whose style is also read from tokens |
| D-7 | The GUI must contain no business logic, but it needs to filter, sort and compute view fields | Presentation logic is allowed and is kept out of the UI files in a plain Rust module `view` (no toolkit types) so it is unit tested without a window: row building, search, filter, sort, the level-to-state words, text sanitising, log ring buffer, elapsed-time formatting. Anything that decides a library or job fact (state transitions, validation, hashing, settings precedence) stays in the core. Where the core exposes only a computation the CLI also does (for example `image_present` is `Path::is_file` in the CLI backend), the app repeats the same one-line check and the hand-off lists it as a candidate for a core accessor |
| D-8 | The event bus is lossy under load (`Subscription::is_lagging`) | Events are hints, the library store is the truth. The UI reads `Core::library().list()` at start and after every terminal event, on a lag signal and when a screen becomes visible; progress, stage and log events only update the job view. A lost progress event never leaves a wrong game state |
| D-9 | UI objects are not `Send`; the core runs jobs on its own threads | One bridge thread per window reads the `Subscription` and moves plain-data messages to the UI thread with the event-loop handle. UI callbacks call the core and return at once; a core call that can block (`library_add`, `analyze`, `build`, `run`, `engine_prepare` return a `JobHandle` and are quick; `library().list()` and `settings` reads are file reads) runs on the bridge or a short-lived worker, never inside a paint. `TASK-215` asserts at compile time that `Core` can be shared across threads and stops if it cannot. The bridge thread owns the `Subscription` and ends when the window closes (it is signalled, drops the subscription and is joined); a test in `TASK-215` proves that no thread or subscription outlives the window object |
| D-10 | The mock rule: "claiming UI correctness from a mock" is forbidden | Unit and view-model tests use a fake backend for speed, but acceptance criteria that claim behaviour (AC-6 to AC-9) run the real `Core` on a temporary data directory with the fake engine of the core tests, driving the real component tree through the testing backend. Screenshots from a real window are evidence of appearance only |
| D-11 | `FR-IMPORT-008` and `FR-RUN-003` say "offer relocation" | Relocation is `library_add` of the same image at its new path, which the core already treats as `relocated` for the same `GameId` and hash. The GUI offers "Add the image again" and opens the import flow with the game's serial shown. It never edits `image_path` itself |
| D-12 | The design's first-run screen shows an "I own this disc" switch | There is no such setting key and none is invented. The first-run and import screens show the ownership statement as text. If the maintainers want a persisted acknowledgement it needs a key in SDD-000 first (Q-6) |
| D-13 | Delivered scope of settings | The settings shell is generated from `registry()` (name, type, choices, range, default, scope, `applied` flag) and uses `SettingsStore` get, set, unset and resolve with the source shown. Keys the engine does not apply carry the same "not yet applied" note as the CLI. The `ui.theme` value is applied live; `ui.language` is shown and stored but not applied (EPIC-018) |
| D-14 | UI strings | Every string is written with `@tr("...")` in the UI files and a function in the `view` module for text built in Rust, from the first task. The toolkit's `gettext` feature is not enabled: it pulls `gettext-rs` and the C `gettext-sys` library into the build (measured: two extra crates, one of them a vendored C library, on top of the base tree). EPIC-018 chooses the translation mechanism (the toolkit's bundled translations from `.po` files do not need that library). Until then `@tr` passes the English text through |
| D-15 | `unsafe` is forbidden workspace-wide (ADR-0006) and the toolkit's generated code is not compatible with `forbid` | Spike of 2026-11-28 (section 6.2): the generated code carries its own `#[allow(unsafe_code)]`, which `forbid` rejects (`E0453`), so `forbid` cannot compile that UI; with `unsafe_code = "deny"` the same crate builds and own `unsafe` is still an error. The decision is the proposed the lint decision (amends ADR-0006): `reforgeon-app` alone declares its own `[lints]` tables with `unsafe_code = "deny"` (a crate cannot combine `workspace = true` with an override, so the clippy table is copied and a test compares it with the workspace table); the project's own code in `src/` and `build.rs` has no `unsafe` and no `allow(unsafe_code)`; the generated UI is included in one module `ui` that also allows the restriction clippy lints the generated code trips (`unwrap_used`, `expect_used`, `panic`, `todo`) and `pedantic`. `TASK-210` cannot start before the lint decision is Accepted (section 6.3) |
| D-16 | Integration tests in `tests/` cannot import modules of a binary-only crate | The crate has a library target: `src/lib.rs` holds `view`, `backend`, `bridge`, `state`, `router` and the `ui` module with the included generated code; `src/main.rs` is a thin binary (argument parsing and the event loop). Every `--test` command of section 8 then works. The window's UI file re-exports the gallery component, so one build step serves the application and the tests |
| D-17 | Reduced motion (Q-8, closed) | The launch flag `--reduced-motion` and the environment variable `REFORGEON_REDUCED_MOTION` (any value other than empty or `0`) set `Motion.reduced`. The operating-system setting is read only if the toolkit version exposes it, and `TASK-217` records whether it does; if not, `NFR-A11Y-004` stays partly open and says so. The flag, the variable and `--offline` are added to SDD-000 by the orchestrator before dispatch (ADR-0009 item 3, section 6.3) |
| D-18 | Shortcuts (Q-9, closed) | F6 cycles the regions on every screen; Run on the detail view is Ctrl+Enter; F5 builds; Escape closes the top layer |

### 6.2 Dependency record, licence review and supply chain

Observed on 2026-11-28 from the crates.io registry and a throwaway resolution outside the repository (nothing was built or run). This review was made for the toolkit used then and no longer describes the project's dependencies or licence.

| Crate | Version | Source and date | Notes |
| --- | --- | --- | --- |
| the UI toolkit | `=1.19.1` | crates.io `max_stable_version` 1.19.1, published 2026-11-24; the previous stable releases are 1.19.0 (2026-11-16) and 1.18.1 (2026-09-21); no pre-release is used | Declared minimum Rust 1.95; the workspace sets 1.100.1 |
| its build crate | `=1.19.1` | crates.io, published 2026-11-24 | Build dependency, compiles the UI files in `build.rs` |
| the testing backend | `=1.19.1` (dev only) | crates.io, published 2026-11-24 | The headless testing backend of section 9. Q-7 closed by the owner on 2026-11-28: it is part of the approved toolkit family and allowed as a dev-dependency of `reforgeon-app` only |

Toolkit features: `default-features = false` and the candidate set `std`, `compat-1-2`, `backend-winit`, `renderer-femtovg`, `accessibility`. The spike below compiled exactly this set with that pin on Windows. `TASK-210` confirms that it also builds a window, adds the testing backend for tests, and records the final set; the default set also enables `renderer-software` and `system-tray`, which are not needed. These features are never enabled in any build: `mcp` (embedded debug server), `live-preview`, `system-testing`, any `unstable-*`, and `gettext` (D-14). The first three open a local control channel or reload code and have no place in a release binary.

Spike evidence (2026-11-28, outside the repository, in a scratch crate with the pinned toolkit, the feature set above, `edition = 2024`, one UI file with one translated text, and a `build.rs` that compiles it, Cargo 1.99.0 on Windows 11; downloads from crates.io only):

| Variant | Lint setting and source | Command | Result |
| --- | --- | --- | --- |
| A | `unsafe_code = "forbid"`, the generated code included at the crate root | `cargo check` | Fails: `error[E0453]: allow(unsafe_code) incompatible with previous forbid`, raised in the generated `app.rs` (macro `ItemTreeVTable_static!`) |
| B | `forbid`, the include inside `#[allow(unsafe_code)] mod ui` | `cargo check` | Fails with two `E0453` errors: an outer allow cannot override `forbid` |
| C | `unsafe_code = "deny"`, the include inside `#[allow(unsafe_code)] mod ui` | `cargo check` | Passes |
| D | `deny` plus an `unsafe` block of the crate's own code outside the module | `cargo check` | Fails: `error: usage of an unsafe block` |
| E | `deny`, the include at the crate root with no `allow` at all | `cargo check` | Passes: the generated code allows itself, so the project needs no `allow(unsafe_code)` |
| F | E plus the workspace clippy tables (`pedantic` warn; `unwrap_used`, `expect_used`, `panic`, `todo` deny) and a `build.rs` without `unwrap` | `cargo clippy --all-targets -- -D warnings` | Fails with 24 errors in the generated code (19 `unwrap()` on `Option`, 3 on `Result`, 2 `panic`) |
| G | F with `#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::pedantic)] mod ui { /* generated code */ }` | `cargo clippy --all-targets -- -D warnings` | Passes; adding an own `unsafe` block and an own `unwrap()` outside the module then fails with 4 errors, so the project's own code stays checked |

The tree, measured with `cargo tree -e normal --prefix none` sorted and de-duplicated, gave 320 entries on Windows (versions counted separately, the root included), against the "about 248" distinct crates of the earlier measurement below. `TASK-210` records one number by one stated method.

Licence review. Statements are an engineering reading of the licence texts, not legal advice.

- The toolkit is offered under three options at the user's choice: Royalty-free 2.0, GPLv3, and a commercial licence. The crates.io metadata of 1.19.1 offers `GPL-3.0-only` or two of the toolkit's own licences (checked on 2026-11-28; 14 crates of the toolkit family carry the same expression).
- This project uses it under the GPLv3 option only, as ADR-0001 decides and the UI rule of that time stated. The reasons stand: under GPLv3 there is no attribution duty and no embedded-use or API-exposure restriction; Royalty-free 2.0 carries those restrictions and was not analysed for use in one binary with GPL code. The commercial option is not used.
- The toolkit's GPL grant is `GPL-3.0-only`. The application is therefore distributed as `GPL-3.0-only` as a whole (D-3). That satisfies ADR-0001 rule 2, which says GPL-3.0. A "GPL-3.0-or-later" label for the application would not be honest while the toolkit is only `-only`.
- The project's own permissive crates (`MIT OR Apache-2.0`) may be linked into a GPL application; the reverse never happens. `reforgeon-app` is a leaf and no other crate may depend on it or on the toolkit. The UI files are part of the GPL application and live only in `crates/reforgeon-app/`; none is placed in a permissive crate.
- GPLv3 obligations for distributing the application: provide the corresponding source and the licence text. The About view shows the application licence, the toolkit notice and the link to the source (`TASK-224`); `THIRD_PARTY_NOTICES.md` lists the new components (`TASK-211`).
- Transitive licences, from a throwaway resolution of the pinned toolkit with default features across all targets (552 packages): mostly `MIT`, `Apache-2.0` and their combinations; 27 `Unicode-3.0`; 5 `BSD-3-Clause`; 2 `BSL-1.0`; and single crates under `CC0-1.0 OR Apache-2.0`, `0BSD OR MIT OR Apache-2.0`, `Unlicense`, `ISC` and `BSD-2-Clause`. One expression is `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (an OR with permissive options, so the permissive option is taken). No copyleft-only crate other than the toolkit's own 14 appeared, with `gettext` off. `deny.toml` today allows `MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`; `TASK-211` adds `BSL-1.0`, `CC0-1.0`, `0BSD` and `Unlicense` only if `cargo deny check` reports them, and adds `GPL-3.0-only` as a per-crate exception for the toolkit crates and `reforgeon-app` only, never as a global allowance.
- Fonts: Inter and Liberation Mono are SIL Open Font Licence 1.1. They may be bundled and redistributed with the application; the licence text accompanies them. They are data, not linked code.

Supply-chain note.

- Size: with the candidate features, the dependency tree has about 248 distinct crates on the Windows target (`cargo tree`, 2026-11-28), of which 14 are the toolkit's own, 15 are `windows*` crates, and the rest are the window, font, text-shaping, rendering and accessibility stack (`winit`, `femtovg`, `glutin`, `fontdb`, `accesskit` and the ICU data crates). The Linux target resolves to about 350 crates (the measurement included `gettext`, which the plan does not enable), adding the Wayland and X11 stacks. The core and CLI trees today are far smaller, so this crate multiplies the tree; that is the main supply-chain cost of the decision and the owner has accepted it.
- `cargo deny check` (advisories, bans, licences, sources) runs in CI already (`deny.yml`); registry and git sources stay restricted to crates.io. `TASK-211` runs it locally if the tool is installed and otherwise records that the CI run is the check.
- Build scripts and `unsafe`: the toolkit stack and its dependencies contain build scripts and `unsafe`; these are third-party and outside the lint, which covers only the workspace's own crates. The review of that risk is the maintainers' acceptance of the dependency. CI runs `cargo clippy --workspace` and `cargo test --workspace` on `ubuntu-latest`, so the Linux system packages are a precondition of this epic, handled in section 6.3 and not left to the senior (risk R-2).
- Updates: the toolkit publishes roughly one minor release every two to three months. The pin is exact; an update is a separate commit with a reviewed changelog and a green test run (`.agents/rules/dependencies.md`).

### 6.3 Repository changes required before `TASK-210`

The orchestrator makes these changes (shared files outside this epic's scope) and confirms before dispatch. Items 1 to 6 are preconditions of `TASK-210`:

1. `docs/plans/00-roadmap.md`: B-2 resolved, EPIC-008 status and target release, and the dependency pin rows for the toolkit crates (done in the commit that details this epic).
2. `.agents/rules/dependencies.md`: add the toolkit, its build crate and (dev) its testing backend to the approved list for `reforgeon-app` only, and name the ADR-0001 rule 2 exception to the copyleft sentence (D-2).
3. The lint decision for the generated code (proposed with this plan) is accepted by the maintainers; it amends ADR-0006 rule 1 for `reforgeon-app` (D-15). The ADR index and the ADR-0006 text are then updated. Until it is Accepted `TASK-210` does not start.
4. `.github/workflows/ci.yml` (the `clippy` and `test (ubuntu-latest)` jobs): a step before the build that installs the system packages the window stack needs on Ubuntu, so `reforgeon-app` stays in the Linux workspace jobs and is not excluded. Candidate list, to be confirmed on the runner by one trial run: `libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev libxcb1-dev libxcursor-dev libxrandr-dev libxi-dev libegl1-mesa-dev libgl1-mesa-dev`. `deny.yml` needs none (it builds nothing). `TASK-210` records any package the final feature set did not need. The Windows test job needs nothing.
5. `docs/sdds/000-shared-definitions.md`: the `reforgeon-app` launch options `--data-dir`, `--offline` and `--reduced-motion`, and the environment variable `REFORGEON_REDUCED_MOTION` (D-17, section 7).
6. Closed owner decisions recorded in the roadmap: Q-7, Q-8 and Q-9 (section 20). Blocker B-11 is in the roadmap (done with this plan) and `docs/prds/traceability.md` carries the partly-open note for `FR-IMPORT-001` (done with this plan).

### 6.4 Tokens to UI code

Source of truth: `docs/design/tokens/b/` (`color.light.json`, `color.dark.json`, `color.high-contrast.json`, `dimension.json`, `typography.json`, `motion.json`, `shadow.json`).

- Generator: `crates/reforgeon-app/tools/gen_tokens.py` (standard library, run as `python -I`) reads the DTCG files and writes four committed files under `crates/reforgeon-app/ui/tokens/` (colours, metrics, typography, motion). A header comment names the generator and the source files; no one edits them by hand.
- Colours: one exported global `Palette` with a `mode` property of the enum `ThemeMode { light, dark, high-contrast }` and one `out property <color>` per token (`bg-base`, `surface-default`, `text-primary`, `accent-default`, `focus-ring`, `status-danger`, and so on, the DTCG path with `/` replaced by `-`). Each is a three-way conditional on `mode`. The ten compatibility levels are `level-fg-<n>` and `level-bg-<n>` in the same way, plus a function `level-glyph(n)` and `level-name(n)` generated from the design table. A fourth, resolved mode `system` is mapped to `light` or `dark` in Rust from the operating system setting; the `Palette.mode` property only ever holds the three palette modes.
- Dimensions: a global `Metrics` with `space-1` to `space-24`, `radius-*`, `size-*` and the focus-ring width and offset, as `length` properties. It carries a `tv` boolean that delivery 2 makes meaningful (D-6); in delivery 1 it is false and every size has only the desktop value. Layouts use `Metrics` values and flexible containers, never fixed widths for text, so that the 200 percent text test of EPIC-018 and the 1280 by 720 reflow are not blocked by this epic.
- Typography: a global `Type` with the nine text styles as size, line height, weight and family properties. The families `Inter` and `Liberation Mono` come from the bundled font files.
- Motion: a global `Motion` with the durations and easings and a `reduced` boolean that sets every duration to zero and the focus scale to one. `reduced` is set by `--reduced-motion` or `REFORGEON_REDUCED_MOTION` (D-17), and from the operating system only if the toolkit exposes it.
- Shadows are written as `drop-shadow-*` values on the components that need them. The design notes that the spread-shadow focus ring was never rendered in a window (`docs/design/README.md`, not verified): `TASK-213` implements the ring as two nested rectangles with the offset gap, which needs no spread shadow, and records how it looked.
- Drift test (`TASK-212`): a Rust integration test parses the DTCG files with `serde_json` (already allowed) and checks, for every token, that the generated file contains the exact value under the expected name, and that no generated name lacks a token. It also computes the contrast ratio on the generated palette values for the text pairs listed in `design-system-b.md` (4.5 to 1), the large-text and focus-ring pairs (3 to 1) and the ten level badge pairs, in each of the three modes including high contrast, so a token edit that breaks contrast fails the build. If the Python generator is not run after a token edit, this test fails.
- Why not hand-write: 36 colour tokens times three modes, ten level pairs times three modes, plus sizes and styles is over 200 values that change whenever the design is revised. Why not a Rust generator in `build.rs`: it would put `serde_json` and a parsing step into the build of every checkout and make the UI inputs invisible in review. Committed output keeps the tokens reviewable and the build offline.

### 6.5 Crate layout and the core boundary

```text
crates/reforgeon-app/
  Cargo.toml            toolkit crates, reforgeon-core (path), testing backend (dev); GPL-3.0-only; own [lints] tables (D-15)
  build.rs              compiles the UI files, returns the Result (no unwrap)
  LICENSE               GPLv3 text
  tools/gen_tokens.py   DTCG to the token files of ui/tokens/
  ui/
    app                 the window: shell, router, layers; re-exports Gallery for tests
    gallery             every component in every state (tests only)
    tokens/             generated: colors, metrics, typography, motion
    components/         Button, FocusRing, Tag, CBadge, ProgressBar, Toggle, SearchField, NavItem,
                        GameTile, ListRow, Tab, Toast, Dialog, StageList, LogView, ButtonPrompt
    screens/            library, detail, import, jobs, engine, settings, first-run
    fonts/              Inter, Liberation Mono and their licence texts
  src/
    lib.rs              module tree for tests and the binary; the `ui` module with the generated code (D-15, D-16)
    main.rs             thin binary: arguments, opens Core, builds the window, runs the event loop
    backend.rs          trait Backend (the calls of section 6.6) and CoreBackend over reforgeon_core::Core
    bridge.rs           the event pump thread (D-9) and the library refresh rule (D-8)
    view/               pure Rust view models and logic of D-7 (no toolkit types)
    state.rs            UI model objects built from view rows
    router.rs           routes, layer stack, focus regions
  tests/                layering and lint-table, view model, token drift, component, focus and end-to-end tests
```

The boundary: `reforgeon-app` depends on `reforgeon-core` only among workspace crates (the layering command of AC-5 checks this), calls the same `Core` methods the CLI calls, and renders what comes back. The `ui` module is the only place with extra clippy allows (D-15). The `Backend` trait is the app's own seam for tests; its production implementation is a thin delegate and contains no decision. It is not a second API of the core and it is never exposed.

Calls the GUI makes, all existing: `Core::open`, `Core::open_report`, `Core::subscribe`, `Core::library().list/get/remove`, `Core::identify`, `Core::library_add`, `Core::analyze`, `Core::default_build_options` with `Core::build`, `Core::run_options` with `Core::run`, `Core::report`, `Core::evidence_records` (read), `Core::engine_status`, `Core::settings()` get, set, unset, resolve and `registry()`, `Core::scan_library` (a "Scan library folders" button, which `paths.library_dirs` defines), `JobHandle::cancel`, and `BuildManifest::read` for the last build. Failures are shown with the registered code and its message from `lookup`, so a code the GUI has never seen still renders.

### 6.6 Screens, states and focus order

All screens follow `launcher-models.md` (model B) and the exported frames of `development/launcher-ui/launcher-b/` (local only). The shell is the sidebar (Library, Jobs, Engine, Settings, the filters, the offline switch), the toolbar of the current screen and the jobs tray at the bottom. The status line of model C is the sidebar footer (engine reference and state, network mode) plus the tray (running job, stage, percent).

Every screen defines these states, each with a test: loading (skeleton or "working" text, no moving element when reduced motion is on), empty (what the screen is for and the next action), error (registered code, message, the retry or fix action), and disabled (controls that need a state they do not have, with a text reason, not focusable). Cancelled is shown as cancelled, never as failed.

| Screen | Content in delivery 1 | Empty, error and disabled states |
| --- | --- | --- |
| Library | Grid (7 columns at 1920 px, 4 at 1280 px) and list, search by name or serial, sort, filters by state, compatibility group and region with counts, "Add disc" button, jobs tray. Tile: generated cover, title, serial, level badge. The grid is a virtualised list whose rows are chunks of tiles; the view model rebuilds the chunks when the column count changes with the width class | Empty library shows the first-run panel (ownership statement as text per D-12, path field, folder scan button). A filtered empty result says which filters apply and offers to clear them. An index that the core reports as `RF-LIB-003` or recovered shows the message from `OpenReport` at the top. "Add disc" is disabled while a modal is open |
| Import | Dialog: path field (typed or pasted), "Check" runs `identify`, shows serial, region, title, format and the identity result, then "Add to library" runs `library_add`; outcomes `added`, `relocated`, already present | Unreadable, unsupported and not-a-PS2 images show the `RF-DISC-*` code and message; an empty field disables Check; Add is disabled until Check succeeded for that path; progress with cancel while a job runs |
| Game detail | Breadcrumb, cover, title, serial, region, state tag, level badge, actions Play, Build or Build again, Settings, Remove; tabs Overview, Builds, Saves, Patches, Mods, Reports; Overview has the evidence ladder (C1 to C9 with the evidence file or the next requirement), last build card and identity card | Play is disabled without a successful build and says why; a missing or changed image shows the `RF-LIB-NNN` condition and "Add the image again"; Saves, Patches and Mods show an empty state naming the later epic; Remove opens a confirmation dialog with focus on Cancel |
| Jobs | List of jobs of this session (queued, running, succeeded, failed, cancelled) and the selected job: six-stage list with glyph and word, elapsed time, bounded log tail, Cancel, Copy log | No job: empty state. Failed job: stage, code, message and the CLI hint text of the code. Cancel is disabled when the job is terminal. The log keeps the last 500 lines of 512 characters at most |
| Engine | Engine reference and state from `engine_status`, offline and download switches (settings), tools state | No pinned engine (`RF-ENGINE-008`, expected until B-1): the explanatory empty state and no prepare button. A prepare action is not shown until `TASK-229` exists, because consent must come first (FR-DIST-002) |
| Settings | Category list and a generic form from `registry()`: boolean as toggle, enum as segmented choice, integer as stepper with the range, string and list as text entry; each row shows the effective value, its source (`default`, `global`, `game`, `env`, `flag`), a Reset action (`unset`) and the "not yet applied" note; per-game scope from the game detail; About (licence, toolkit notice, source link, version) | A value that fails validation shows the `RF-CFG-002` message and keeps the previous value; a global-only key is not offered in per-game scope; an unreadable file shows `RF-CFG-003` with the file named |

Initial focus and tab order (desktop; arrow keys move inside a group, Tab and Shift+Tab move between groups, F6 cycles the regions, Escape closes the top layer and never leaves the application):

| Screen | Order | Initial focus |
| --- | --- | --- |
| Library | Sidebar navigation, filters, toolbar (search, sort, view toggle, Add disc), grid or list, jobs tray | The grid (the last focused tile, otherwise the first) |
| Game detail | Breadcrumb, Play, Build, Settings, Remove, section tabs, the cards (the ladder is read-only and skipped) | Play, or Build when Play is disabled |
| Jobs | Job list, stage list (read-only, skipped), Copy log, Cancel | The selected job |
| Import | Path field, Check, Add, Cancel | The path field |
| Dialogs | The primary action, except a destructive one, whose initial focus is Cancel | As stated |

Shortcuts (from the design, with the closed decisions D-18): Ctrl+1 to Ctrl+4 switch section, `/` or Ctrl+F searches, `G` toggles grid and list, F5 builds, F6 cycles the regions on every screen, Ctrl+Enter runs on the detail view, Escape goes back. Tab between regions, arrow keys inside a group and F6 are custom focus code written in `TASK-217`; its first step is a spike that proves the testing backend can send keys and read the focused element, and records what it cannot query (section 9). The mapping to gamepad buttons is EPIC-013; in delivery 1 the focus model must not assume a mouse (every focus handler is reachable from key events only), which is the precondition for that mapping.

### 6.7 State and event handling

- Startup: `Core::open` (the same call as the CLI); an index or file problem found by `OpenReport` is shown as a banner, never hidden. Orphaned jobs recovered at start are listed in the Jobs screen as failed with `RF-LIB-006` and the detail "interrupted".
- Jobs: starting a job stores the `JobId` and a view model in the session job list; events are matched by `job_id`. The terminal event (`job.finished` or `job.failed`) is the only thing that ends a job's display; a job that never receives one for 120 seconds while the core still lists it as running stays running (no invented timeout in the UI).
- Close: with a running job the window asks to cancel jobs or stay open. A cancel waits for the terminal event; the window then closes. The child process tree is the core's responsibility.
- No secrets and no disc content in the view model: the title and serial come from `LibraryEntry`; strings that come from a disc or the engine are sanitised for display by the same rule the CLI uses (strip or escape control and direction-changing characters, bound the length), and are rendered as plain text, never as markup.

### 6.8 Reserved tasks and what each waits for

| Task | Subject | Waits for |
| --- | --- | --- |
| `TASK-227` | "Browse..." button for the import dialog with a native file dialog | Q-1: approval of a file-dialog crate. Recommendation: `rfd`, a small MIT crate that uses the platform dialog; its Linux backends need review. Alternative: no picker, path entry only |
| `TASK-228` | Drag and drop of an image file onto the window | Q-2: whether to enable the toolkit's unstable windowing feature to receive the window system's file-drop event (the feature is named unstable; the exact version is pinned, so the risk is on an update). Alternative: wait for a stable file-drop API in the toolkit |
| `TASK-229` | Download consent dialog (archives, origins and sizes, explicit agreement) and a Prepare action wired to `Core::engine_prepare` | Q-4: a read-only core accessor for the engine download plan, and B-1 for a pin to exist. Until then the Engine screen has no Prepare button |

### 6.9 Delivery 2: the A TV mode (outline, not startable)

A separate delivery that follows delivery 1 and gets its own detailed block, because the component library, the tokens and the focus model it needs are the output of delivery 1. Outline for planning, to be confirmed against the code at that time:

1. TV token set: `Metrics.tv` size values and the A focus ring (4 px white ring, 4 px gap, glow, scale 1.06) from `docs/design/tokens/a/`, generated by the same generator into the same globals, with the `Palette` dark and high-contrast modes of A where they differ from B.
2. A full-screen layout with the top tabs, hero, large tiles and the permanent button-prompt bar, built from the same components; the sidebar layout is not reused.
3. Mode switch: a setting or a launch option (the key must exist in SDD-000 first) and an entry from the menu; Escape or B opens the menu in full screen as the design says.
4. Gamepad: the mapping of `gilrs` events to focus actions and the prompt switching are EPIC-013 and need Q-3. Delivery 2 can ship keyboard-driven TV mode first; it is not complete for FR-INPUT until EPIC-013.
5. Tests: focus order per screen in TV mode, 1280 by 720 reflow, and the contrast checks of the A token pairs through the same drift test.

## 7. Public contracts

`reforgeon-app` is a binary and a leaf; it exposes no library API. The contracts other epics rely on are these:

- Binary `reforgeon-app`, started without a subcommand; the data directory follows the same resolution as the CLI (`--data-dir` and `REFORGEON_DATA_DIR`, SDD-000 section 6.1 and 9.2). The application accepts `--data-dir <path>`, `--offline` (same meaning as in the CLI) and `--reduced-motion` (with the environment variable `REFORGEON_REDUCED_MOTION`, D-17) and no other flags. The three names are in SDD-000 before dispatch (section 6.3).
- UI token globals `Palette`, `Metrics`, `Type`, `Motion` (section 6.4) and the component names of section 6.5; EPIC-013 and EPIC-018 and delivery 2 extend them and shall not rename them.
- The rule that every interactive component takes focus from key events, shows `FocusRing` when it has focus, and has an accessible label equal to its visible label.
- The generator command: `python -I crates/reforgeon-app/tools/gen_tokens.py`, which must be a no-op on a clean checkout (the drift test).
- The only SDD-000 change is the set of names of section 6.3 item 5. Any later new name (a settings key for TV mode, for example) is added there first by the orchestrator.

## 8. Tasks

Every task is one commit with the trailer `Refs: EPIC-008 TASK-NNN`, tests with or before the code, commands from the repository root. Every screen task (`TASK-218` to `TASK-224`) also adds, in its own test file, the focus-order test and the empty, error and disabled state tests of its screen, so focus is verified where the screen is built and `TASK-225` only checks what crosses screens. Tasks run in the order listed unless a dependency says otherwise; `TASK-210` to `TASK-226` start only after section 6.3 is confirmed.

### 8.1 Tasks to execute

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-210` | Create the crate once the section 6.3 items are in place: manifest with the exact pins of section 6.2, the candidate toolkit features and the own `[lints]` tables of D-15, `build.rs` returning the `Result`, the library and binary targets of D-16, a window that opens the real `Core`, `LICENSE`, `license = "GPL-3.0-only"`. Record the final feature set, the crate count by one stated method, the Linux packages the build really needed, and the clippy allows the `ui` module needs. The layering test asserts: no other workspace crate depends on `reforgeon-app` or the toolkit; `reforgeon-app` depends on `reforgeon-core` only among workspace crates; the forbidden features of section 10 are absent; the pins and the `Cargo.lock` versions are exactly `1.19.1` with no pre-release; `unsafe_code` is `deny` and the clippy table equals the workspace table; no `unsafe` and no `allow(unsafe_code)` in `src/` or `build.rs` outside comments | `crates/reforgeon-app/Cargo.toml`, `build.rs`, `src/lib.rs`, `src/main.rs`, the window's UI file, `LICENSE`, `tests/layering.rs` | `cargo build -p reforgeon-app`, `cargo clippy -p reforgeon-app --all-targets -- -D warnings`, then `cargo test -p reforgeon-app --test layering` | All pass; `cargo tree -p reforgeon-core -e normal` and `-p reforgeon-cli` contain no toolkit crate and no `reforgeon-app` |
| `TASK-211` | Dependency governance: `deny.toml` per-crate `GPL-3.0-only` exception for the toolkit crates and `reforgeon-app`, and any extra permissive licences reported; `THIRD_PARTY_NOTICES.md` entries for the toolkit (with the licence option used), the fonts and the new permissive transitive licences | `deny.toml`, `THIRD_PARTY_NOTICES.md` | `cargo deny check` (or the CI `Deny` job if the tool is not installed locally) | Zero errors; a bare `GPL-3.0-only` global allowance does not exist in `deny.toml`; the notices file lists every new licence family |
| `TASK-212` | Token generator and the generated token files of `ui/tokens/`, plus the drift and contrast test of section 6.4 | `crates/reforgeon-app/tools/gen_tokens.py`, `ui/tokens/`, `tests/tokens.rs` | `python -I crates/reforgeon-app/tools/gen_tokens.py` then `git diff --exit-code crates/reforgeon-app/ui/tokens` and `cargo test -p reforgeon-app --test tokens` | The generator changes nothing on a clean tree; the test passes; editing one token in a scratch copy makes it fail |
| `TASK-213` | Component library of model B, part 1, each with every state the design lists (default, hover, focus, pressed, disabled, selected): Button (four variants), FocusRing, Tag, CBadge (C0 to C9, sizes md and sm), ProgressBar (determinate, indeterminate), Toggle, SearchField, NavItem, Tab. Every interactive component exposes an accessible name equal to its visible label, a role, and its state (checked, selected, value text). No literal colour, size, duration or string outside the tokens and `@tr` | `crates/reforgeon-app/ui/components/`, the gallery file, `tests/components_basic.rs`, `tests/literals.rs` | `cargo test -p reforgeon-app --test components_basic --test literals` | The gallery has every component in each state and the tests find them by name and role; `literals` (AC-4) finds no colour literal, no pixel literal outside the token files, no quoted user text outside `@tr` in `ui/components` and `ui/screens` |
| `TASK-214` | Component library of model B, part 2, same rules: GameTile, ListRow, Toast, Dialog (focus kept inside and returned to the opener on close), StageList, LogView (bounded), ButtonPrompt; the gallery is then complete | `crates/reforgeon-app/ui/components/`, the gallery file, `tests/components_data.rs` | `cargo test -p reforgeon-app --test components_data --test literals` | Every component of section 6.5 is in the gallery in each state; Dialog restores focus to the opener; `literals` still passes |
| `TASK-215` | The core bridge: `Backend` trait, `CoreBackend`, the event pump thread and the refresh rule (D-8, D-9), a compile-time check that `Core` is shareable across threads, and a fake backend used by tests | `crates/reforgeon-app/src/backend.rs`, `bridge.rs`, `tests/bridge.rs` | `cargo test -p reforgeon-app --test bridge` | A fake event sequence updates the job model in order; a dropped (lagging) subscription triggers a library re-read; a terminal event ends the job once |
| `TASK-216` | View models in `view/`: library rows (title fallback to serial, state word, level code, name and glyph, region, image-present), search, filter, sort, the level-to-state words, text sanitising, log ring buffer, elapsed formatting. Snapshot tests of the row and job view models as JSON | `crates/reforgeon-app/src/view/`, `tests/view_*.rs`, `tests/snapshots/` | `cargo test -p reforgeon-app --test view_library --test view_jobs --test view_text` | Table-driven tests over every game state and every level; the 20-entry fixture gives the expected visible set for each search, filter and sort; the sanitiser and ring buffer tests pass |
| `TASK-217` | Shell and navigation: window, sidebar, toolbar slot, jobs tray, router, layer stack, focus regions, Ctrl+1 to Ctrl+4, Escape, F6 region cycle, banner for `OpenReport` problems. First step, a recorded spike: what the testing backend can do for focus (send Tab and key events, read the focused element and its accessible name) and whether the toolkit exposes the operating-system reduced-motion setting; the result is written in the hand-off and fixes the scope of AC-10 | `crates/reforgeon-app/ui/app`, `src/router.rs`, `tests/shell.rs` | `cargo test -p reforgeon-app --test shell` | Keyboard-only navigation visits every region in the order of section 6.6; Escape closes the top layer first and never exits; the spike result is stated |
| `TASK-218` | Library screen: virtualised grid and list, search, filters with counts, sort, view toggle, empty library and filtered-empty states, scan button | `crates/reforgeon-app/ui/screens/library`, `src/state.rs`, `tests/library_screen.rs` | `cargo test -p reforgeon-app --test library_screen` | With a real `Core` on a temporary directory and 20 fixture games, the visible set matches the view-model snapshot for each search, filter and sort; NFR-PERF-004 check in AC-9 passes |
| `TASK-219` | Import by path: the dialog, `identify` then `library_add`, every outcome and every `RF-DISC-*` failure with code and message, cancel while running | `crates/reforgeon-app/ui/screens/import`, `src/`, `tests/import_flow.rs` | `cargo test -p reforgeon-app --test import_flow` | A synthetic ISO is added and appears in the library as `imported`; the same image again is reported as already present; a path moved and added again is `relocated`; a bad image shows its code; the image bytes are unchanged |
| `TASK-220` | Game detail: identity, state and level, the evidence ladder, last build card from `BuildManifest::read`, tabs with empty states, remove dialog with focus on Cancel, image missing or changed condition with "Add the image again" | `crates/reforgeon-app/ui/screens/detail`, `src/`, `tests/detail_screen.rs` | `cargo test -p reforgeon-app --test detail_screen` | One fixture per level (C0 to C9) shows the badge and state of the shared table; each section is populated or marked empty; removing asks first and leaves the image file untouched |
| `TASK-221` | Jobs: analyse and build start (default options from the core), the jobs page, six-stage list from `build.stage`, progress, elapsed, bounded log tail, Cancel, failure display with code, message and CLI hint, tray summary | `crates/reforgeon-app/ui/screens/jobs`, `src/`, `tests/jobs_screen.rs` | `cargo test -p reforgeon-app --test jobs_screen` | With the fake engine: a build shows six stage pairs in order, then `built`; a stage-3 failure shows its `RF-ENGINE-*` code and `build-failed`; cancel ends the job as cancelled and the game returns to its previous state |
| `TASK-222` | Run: Play and Stop, the running state, `run.exited` result, refusal of a missing or changed image with the code and the add-again offer | `crates/reforgeon-app/ui/screens/detail` (actions), `src/`, `tests/run_flow.rs` | `cargo test -p reforgeon-app --test run_flow` | With the stand-in executable of the core tests: Play shows `running` then the previous state with the exit status; Stop ends it; a moved or altered image starts no process and shows an `RF-LIB-NNN` code |
| `TASK-223` | Engine screen: status from `engine_status`, offline and download switches through the settings store, the no-pin state | `crates/reforgeon-app/ui/screens/engine`, `src/`, `tests/engine_screen.rs` | `cargo test -p reforgeon-app --test engine_screen` | With a prepared fake engine the screen shows its reference and ready; with no pin it shows `RF-ENGINE-008` explanation and no Prepare button; the switches write `config.toml` through the store |
| `TASK-224` | Settings shell from `registry()`: generic rows, source and reset, per-game scope from the detail view, `ui.theme` applied live, the "not yet applied" note, the About view | `crates/reforgeon-app/ui/screens/settings`, `src/`, `tests/settings_screen.rs` | `cargo test -p reforgeon-app --test settings_screen` | Every registry key renders with its source; set, invalid value (`RF-CFG-002`, previous value kept) and unset behave as `config set` and `config unset` do; switching theme changes `Palette.mode` for all three modes |
| `TASK-225` | Cross-screen accessibility and reflow checks only: one table-driven test that walks every screen and layer and confirms the order of section 6.6, no focus trap, a non-empty accessible name and a role for every focusable element, level and job state never colour only, zero animation durations with reduced motion, the high-contrast mode with the inverse-block focus option, and the 1280 by 720 reflow. Fixes are limited to `ui/` and `src/router.rs` | `crates/reforgeon-app/tests/a11y.rs`, `ui/` fixes | `cargo test -p reforgeon-app --test a11y` | Passes for every screen and mode the testing backend can query; what it cannot query (shown focus ring, real reflow pixels) is listed in the hand-off and covered by the manual screenshots of `TASK-226` |
| `TASK-226` | End-to-end evidence and hand-off material: the full import, analyse, build, run and settings flow through the real `Core` and fake engine in the headless testing backend; real-window screenshots of every screen and state on Windows 11 for the reviewer (local, not committed); notes for the CHANGELOG and the roadmap | `crates/reforgeon-app/tests/e2e.rs` | `cargo test -p reforgeon-app --test e2e` and a manual `cargo run -p reforgeon-app` session | The test passes; the screenshots exist for library (light, dark, high contrast), detail, jobs, engine, settings, first run, a dialog and an error state |

### 8.2 Reserved identifiers (not startable)

| Task | Subject | Condition |
| --- | --- | --- |
| `TASK-227` | Native file picker | WAITING for the owner (Q-1) |
| `TASK-228` | Drag and drop | WAITING for the owner (Q-2) |
| `TASK-229` | Download consent dialog and Prepare action | WAITING for a core accessor (Q-4) and the engine pin (B-1) |

## 9. Test strategy

Layers, all with synthetic data (disc images built in test code with the disc crate's builders, the fake engine and the stand-in executable of the core tests; no retail data, no real engine):

- Unit and snapshot tests of `view/` as plain Rust, with JSON snapshots of rows, jobs and filters. These run in milliseconds and carry the table-driven requirements (`FR-LIB-002`, `FR-LIB-006`, `FR-COMPAT-010`).
- Token drift and contrast tests (`TASK-212`): the committed token files equal the DTCG tokens, and the text pairs keep their ratios.
- Component and screen tests with the toolkit's testing backend (dev only, approved with the toolkit family, Q-7 closed), which runs the real component tree without a window or a display and so works in CI on Linux and Windows without GUI automation: find elements by accessible label and role, send key events, read properties, check focus order. This is the layer that proves keyboard reachability, states and focus order, within what the backend can query; `TASK-217` records that limit first. What it cannot show (a visible ring, pixel layout) is covered by the manual screenshots of `TASK-226` and is not claimed by a test.
- End-to-end (`TASK-226`): the real `Core` on a temporary data directory and the fake engine, driven through the real UI tree. The checks are state transitions and displayed values, not pixels.
- No GUI automation of a real window in CI, no screenshot comparison in CI (renderer and font differences make pixel goldens brittle). Real-window screenshots are manual evidence of appearance, recorded in the hand-off and kept local.
- Not covered and why: gamepad behaviour (EPIC-013), screen-reader output (the accessibility feature is enabled and names, roles and states are tested, but no screen reader was run), 200 percent text (EPIC-018), the operating-system reduced-motion setting unless the toolkit exposes it (D-17), Linux and macOS windows (Linux compiles and runs the headless tests in CI only), and the real engine (B-1).

## 10. Security

- Trust boundary: the GUI is a client of the core in the same process. It adds no network access of its own; every download is a core job gated by the settings and by consent (reserved `TASK-229`).
- Untrusted text: titles, serials, engine log lines and error messages are sanitised and bounded before they reach a `Text` element, which renders plain text. Caps: log tail 500 lines of 512 characters, title 120 characters, error message 400 characters. Tests inject control characters, bidirectional overrides and over-long strings (`TASK-216`).
- No toolkit debug channel in any build: the `mcp`, `live-preview` and `system-testing` features stay off; `TASK-210` adds a test that reads the manifest and fails if any of them or `gettext` or an `unstable-*` feature is present (the reserved `TASK-228` changes the last rule if approved).
- Paths: the image path is displayed only for the user's own entries and is never written to a log or an event by the app. The app does not write to the image's directory.
- Never stored or logged: image contents, the log tail beyond the session (it lives in memory only), clipboard content except an explicit Copy log action.
- Destructive actions (Remove) need a confirmation with focus on Cancel; Remove calls the core with the scope the user picked and the dialog says what is kept (the user's image).

## 11. Performance

- `NFR-PERF-004`: the grid and the list are virtualised views (the grid as chunked rows, section 6.6) and the models hold plain rows. AC-9 asserts a deterministic property with the testing backend: the number of tile elements instantiated for 1000 entries is at most the visible rows times the columns plus one buffer row, and is not more than twice the number at 10 entries once the view is full. The time to build the first screen models at 1000 entries against 10 is measured by the same test command and recorded in the hand-off, not asserted, because a wall-clock ratio is unreliable on shared runners; the requirement wording on time is therefore verified by the instance count and the measurement together.
- Startup and first-frame time: no budget at this stage; recorded in the hand-off as a measurement on the author's machine, without a claim.
- Events: the UI thread handles at most one update per job every `PROGRESS_INTERVAL` of the bus plus terminal events; log lines are batched per frame. Memory: the log ring buffer is bounded (section 10); the job list keeps the last 50 jobs of the session.

## 12. Cross-platform

- Evidence platform: Windows 11 x86-64 (real window, screenshots, the manual session). Linux x86-64: the crate must compile in CI (`NFR-DIST-002`); its system-library needs are recorded (risk R-2). macOS ARM64: not built or run; no claim.
- Paths: displayed and edited as the platform gives them; the import field accepts the platform's separators; a path with spaces or non-ASCII characters is tested on the Windows host.
- Line endings and fonts: the bundled fonts remove the dependence on system fonts; the generated token files use LF and are committed with the repository's attributes.
- Window system: the default backend choice is the winit backend; the renderer is `femtovg` (OpenGL). A machine without a usable OpenGL driver is not covered; whether to add the software renderer as a fallback is Q-10.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | Whole workspace passes | `cargo test --workspace` | Exit code 0, no failed or ignored test added by this epic |
| AC-4 | No literal visual values or user text in components and screens | `cargo test -p reforgeon-app --test literals` | Zero colour literals, zero pixel literals outside `ui/tokens/`, zero quoted user text outside `@tr` in `ui/components` and `ui/screens` |
| AC-5 | Layering and licence structure | `cargo test -p reforgeon-app --test layering` and `cargo tree -p reforgeon-cli -e normal` | `reforgeon-core`, `reforgeon-cli` and every other crate have no toolkit crate and no `reforgeon-app` in their trees; `reforgeon-app` depends on `reforgeon-core` only among workspace crates; the manifest of `reforgeon-app` says `GPL-3.0-only` |
| AC-6 | Tokens equal the design | `python -I crates/reforgeon-app/tools/gen_tokens.py && git diff --exit-code crates/reforgeon-app/ui/tokens` and `cargo test -p reforgeon-app --test tokens` | No diff; test passes, including the contrast pairs |
| AC-7 | Library requirements (`FR-LIB-002`, `FR-LIB-006`, `FR-COMPAT-010`) | `cargo test -p reforgeon-app --test view_library --test library_screen` | Every state and level renders its shared word and glyph; the 20-entry fixture passes every search, filter and sort |
| AC-8 | Import, build, run and cancel work through the real core (`FR-IMPORT-001` path part, `FR-RECOMP-009`, `FR-RUN-003`, `FR-RUN-006`) | `cargo test -p reforgeon-app --test import_flow --test jobs_screen --test run_flow --test e2e` | States and events as in tasks `TASK-219`, `TASK-221`, `TASK-222`, `TASK-226`; the image bytes and modification time are unchanged after the whole flow |
| AC-9 | Virtualised list and grid (`NFR-PERF-004`) | `cargo test -p reforgeon-app --test library_screen -- perf` | Instantiated tiles bounded as in section 11 at 10 and at 1000 entries; the model build times are printed for the hand-off |
| AC-10 | Keyboard reachability and focus order, accessible names and roles, reduced motion, within what the testing backend can query (`TASK-217` spike) | `cargo test -p reforgeon-app --test a11y --test shell` and the screen tests of `TASK-218` to `TASK-224` | Order of section 6.6 for every screen; no unlabeled focusable element; no focus trap; zero durations with reduced motion; the hand-off lists what the backend could not check |
| AC-11 | Dependency governance | `cargo deny check` and `cargo test -p reforgeon-app --test layering` | Both exit 0; the exceptions in `deny.toml` are per crate and no bare `GPL-3.0-only` is allowed globally; the manifest and `Cargo.lock` hold exactly the versions of section 6.2, no pre-release |
| AC-12 | No unsafe in the project code and no debug channel | `cargo clippy -p reforgeon-app --all-targets -- -D warnings` and `cargo test -p reforgeon-app --test layering` | Clippy passes with `unsafe_code = "deny"` in force, so any own `unsafe` fails; the layering test finds no `unsafe` and no `allow(unsafe_code)` in `src/` or `build.rs` and none of the forbidden toolkit features |
| AC-13 | Real run | `cargo run -p reforgeon-app` on Windows 11 with a temporary data directory | Reviewer-visible screenshots of the states listed in `TASK-226`; the application closes cleanly with no process left behind |
| AC-14 | Linux CI builds the crate | The `clippy` and `test (ubuntu-latest)` jobs of `ci.yml` on the integration branch, with the package step of section 6.3 item 4 | Both green; the packages installed are the ones recorded by `TASK-210` |

## 14. Required evidence

- The command outputs of every acceptance criterion, summarised, and test counts for `reforgeon-app` (the crate starts at zero).
- Dependency changes with exact versions, the final toolkit feature set, and the crate count of the Windows tree after `TASK-210` by the one stated method (the spike measured 320 entries with `cargo tree -e normal --prefix none`, section 6.2), plus the list of crates that need system libraries on Linux and the AC-14 CI result.
- Screenshots (local, not committed) of the real window for each state in `TASK-226`, with the OS, display scale and theme noted; no game art appears (generated covers only).
- The result of the lint check (D-15): `cargo clippy -p reforgeon-app --all-targets -- -D warnings` under `unsafe_code = "deny"`, the clippy allows the `ui` module needed, and the layering test result; plus the measured binary size with and without the bundled fonts.
- A note of every place where the view layer repeats a check the CLI also makes (D-7), as candidates for core accessors.
- Evidence is metadata only: no image content, no disc hash, no host path.

## 15. Definition of done

- Every task committed separately, in order, each green on its own.
- Every acceptance criterion run again at the final commit and passing.
- No file outside the file scope changed (`git diff --stat` against the branch point shows only `crates/reforgeon-app/`, `deny.toml`, `THIRD_PARTY_NOTICES.md` and `Cargo.lock`).
- The contracts of section 7 exist with exactly the listed names.
- The reserved tasks are still reserved and each open question of section 20 that blocks them is recorded.
- Hand-off written; no background process (window, test server) left running.
- Documentation and CHANGELOG entry proposed in the hand-off (the orchestrator edits shared documents), including the roadmap row, the dependency-pin row and the `.agents/rules/dependencies.md` wording.

## 16. Risks

| Id | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R-1 | The generated UI code does not compile under the project lints | Low (measured) | High | The spike of section 6.2 shows `forbid` fails and `deny` passes; the lint decision sets `deny` for `reforgeon-app` only; the clippy allows are on the `ui` module only; the layering test fails if own `unsafe` or an `allow(unsafe_code)` appears. If a later toolkit version needs a wider allow, that is a stop condition and a change of the lint decision, not a local relaxation |
| R-2 | CI runs the workspace build on Linux, where the window stack needs system development packages; the Deny and other jobs may react to a few hundred new crates | High | Medium | The orchestrator adds the package step to `ci.yml` before `TASK-210` (section 6.3 item 4); `reforgeon-app` is not excluded from the Linux jobs; AC-14 proves it; the packages not needed are removed after the trial |
| R-3 | The shadow-based focus ring and gradient covers do not look as designed in a window (never rendered, `docs/design/README.md`) | Medium | Medium | The ring is built from nested rectangles; the gradient is a toolkit gradient fill; `TASK-213` and `TASK-226` compare against the exported frames and record differences instead of tuning the tokens |
| R-4 | `Core` is not shareable across threads as assumed (D-9) | Low | High | Compile-time assertion in `TASK-215`; stop condition |
| R-5 | The testing backend cannot query focus, tab traversal or a visible ring as needed | Medium | Medium | The `TASK-217` spike measures it first; AC-10 is limited to what it can query; the rest is stated in the hand-off and covered by manual screenshots, never claimed as tested |
| R-6 | The GUI repeats logic the core should own (D-7), and the copies drift | Medium | Medium | The list of repeats in the evidence; each is a candidate for a small core accessor decided by the orchestrator |
| R-7 | Bundled fonts raise the binary size or have licence text gaps | Low | Low | OFL texts shipped and listed in `THIRD_PARTY_NOTICES.md`; size measured; system-font fallback is Q-5 |
| R-8 | The roadmap says M1b needs the clean-profile walk-through of `FR-VISION-009`, which needs the file picker and the real engine | High | Medium | Stated in section 4.1: that requirement stays partly open until `TASK-227` and B-1 |
| R-9 | A toolkit update changes behaviour or licence options | Low | Medium | Exact pin; ADR-0001 revisit trigger "the toolkit changes its licence options"; updates are separate commits |

## 17. Stop conditions

The senior stops and reports (reason, what was tried, options, recommendation) instead of improvising when:

- A premise of this epic is false (a cited core function, type or event does not match the repository), or the section 6.3 items are not in place.
- The generated UI code needs a wider lint allow than the lint decision grants, or `Core` cannot be shared across threads (R-4), or a precondition of section 6.3 is missing.
- A change outside the file scope, a dependency beyond section 6.2, a toolkit feature beyond the candidate set (other than `TASK-210`'s recorded adjustment within it), or a new licence in the tree that `cargo deny` does not accept would be needed.
- A capability the GUI needs is missing in the core (section 4.3 and 6.8): report it, never add it here and never reimplement it in the app.
- A task still fails after three reasoned attempts at its cause.
- A test would have to be disabled, skipped or weakened to pass, or a check would be satisfied by a mock where the criterion asks for the real core.
- Real game data, a network access or the real engine would be needed.

## 18. Rollback

Discard the branch before integration. After integration, revert the task commits in reverse order. The crate is a leaf: removing `crates/reforgeon-app/` and its `Cargo.lock` entries returns the workspace to its previous state, and `deny.toml` and `THIRD_PARTY_NOTICES.md` revert with `TASK-211`. Nothing the app writes is app-specific: games, settings and jobs are ordinary core records, so removing the application loses no user data.

## 19. Parallelisation

- `TASK-210` and `TASK-211` come first and alone, after the section 6.3 items; `TASK-212`, `TASK-213` and `TASK-215` then touch disjoint directories (`tools/` and `ui/tokens/`, `ui/components/`, `src/`) and may run side by side with different seniors, but `TASK-213` needs the tokens of `TASK-212`, so it starts after it; `TASK-214` follows `TASK-213`, and `TASK-216` follows `TASK-215`; screens `TASK-218` to `TASK-224` all touch `ui/app` or `src/state.rs`, so they run one at a time in the listed order.
- Never two seniors in `crates/reforgeon-app/` at the same time unless their directories are disjoint as above. EPIC-010 to EPIC-012 do not touch this crate. EPIC-013 and EPIC-018 start after the final commit of this delivery.
- Delivery 2 (section 6.9) and the reserved tasks wait for delivery 1 and their conditions.

## 20. Hand-off for review

The reviewer receives this epic, the acceptance criteria, section 7 and the diff of `epic/008-gui-shell` against its branch point. The hand-off lists:

- The commits, one per task, with the verification result of each.
- Each acceptance criterion as pass or fail with the command output summary.
- The dependency changes with exact versions, the final feature set and the crate counts.
- Deviations from the epic with the reason.
- What was not verified: gamepad behaviour, screen readers, 200 percent text, Linux and macOS windows, the real engine and real disc images, rendering of the shadow focus ring against the design.

Open questions for the owner:

| Id | Question | Needed by |
| --- | --- | --- |
| Q-1 | Approve a file-dialog crate for the Browse button? Recommended: `rfd`, exact latest stable pin, after a licence and system-library review. Without it the import is by path only | `TASK-227` |
| Q-2 | Enable the toolkit's unstable windowing feature to receive file drops, accepting the risk on a toolkit update (the pin is exact), or wait for a stable file-drop API? | `TASK-228` |
| Q-3 | Approve `gilrs` for gamepad input (EPIC-013 and the TV mode) and decide whether it is allowed in `reforgeon-app` only | EPIC-013, delivery 2 |
| Q-4 | Add a read-only core accessor for the engine download plan (archives, origins, sizes) so the consent dialog can list them before any download? Recommended yes, as a small core task | `TASK-229` |
| Q-5 | Bundle Inter and Liberation Mono (OFL) as the design says, or use system fonts and accept different metrics? Recommended: bundle | `TASK-213` |
| Q-6 | Should the first-run "I own this disc" acknowledgement be a persisted setting? The plan renders it as text only (D-12) | None; reversible |
| Q-7 | CLOSED 2026-11-28 by the owner: the testing backend `=1.19.1` is a dev-dependency of `reforgeon-app` as part of the approved toolkit family | none |
| Q-8 | CLOSED 2026-11-28 by the owner: `--reduced-motion` and `REFORGEON_REDUCED_MOTION`; operating-system detection only if the toolkit exposes it (D-17) | none |
| Q-9 | CLOSED 2026-11-28 by the owner: F6 cycles regions on every screen; Run on the detail view is Ctrl+Enter (D-18) | none |
| Q-10 | Add `renderer-software` as a fallback for machines without OpenGL, at the cost of a larger binary? | `TASK-210` |
| Q-11 | `.agents/rules/dependencies.md` and ADR-0001 rule 3 forbid linked copyleft code while rule 2 makes the app GPL through the toolkit. Confirm that the exception is limited to the toolkit's crates (D-2), and that the application is `GPL-3.0-only` because the toolkit's grant is `-only` (D-3) | `TASK-210`, `TASK-211` |
| Q-12 | Accept the lint decision (the `deny` lint for `reforgeon-app` only, backed by the spike of section 6.2)? | `TASK-210` (section 6.3 item 3) Answered 2026-11-28: accepted (D-042). |

Review severities: BLOCKER, CRITICAL, HIGH, MEDIUM, LOW, NIT, PRE-EXISTING. Approval applies to one commit.
