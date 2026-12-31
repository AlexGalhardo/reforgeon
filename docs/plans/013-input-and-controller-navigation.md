# EPIC-013: Input and controller navigation

**Note of 2026-12-22:** this plan was written for the earlier launcher toolkit. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). Toolkit names, APIs and files below are historical; do not dispatch the app tasks as written.

## Summary

- Detailed plan, written on 2026-11-28 against `release/v0.4.0` and the EPIC-008 plan as finalised (tasks `TASK-210` to `TASK-226`; Q-7, Q-8 and Q-9 closed: the testing backend is a dev-dependency, `--reduced-motion` and `REFORGEON_REDUCED_MOTION` exist, Ctrl+Enter runs and F6 cycles regions). Reviewed by specialist-ui. Nothing in this file is implemented.
- Goal: the launcher is fully usable with a keyboard alone and with a gamepad alone, button prompts follow the device in use, the user can remap the controls a game receives and keep a mapping profile per game, and the formats that later epics need (mapping profile, input recording) exist and are validated.
- Three parts with different readiness. **Keyboard and focus** (the action layer, the keyboard flow tests, the no-trap test, prompts): startable once EPIC-008 delivery 1 is integrated, and independent of any gamepad crate. **Profiles and settings** (profile format and store in the core, `input.*` keys, the remap screen, per-game selection): startable after the SDD-000 additions of section 6.4. **Gamepad**: a seam (`Pad` trait) and a fake pad are startable; the real adapter needs the owner's approval of a gamepad crate (Q-1, recommendation `gilrs`, not yet approved) and is BLOCKED until then.
- What stays outside this epic by design: the in-game input handling of the engine (the engine's own controller code), applying a profile inside the running game (SDD-030 O-10 defines no input option; the runtime half is EPIC-021 and the fork, BLOCKED on B-1), and capture or replay of in-game input (the launcher never sees it; only the recording format and its validator are here).
- Twenty tasks in the block `TASK-250` to `TASK-269`: seventeen startable (`TASK-250` to `TASK-260`, `TASK-262`, `TASK-264`, `TASK-265`, `TASK-267`, `TASK-268`, `TASK-269`) and three waiting (`TASK-263` and `TASK-266` on Q-1, `TASK-261` on EPIC-021). `TASK-269` is the CLI side of profiles and recordings (ADR-0009: every GUI capability exists first in the CLI); the real-hardware checklist has no task id and is run with the hand-off of `TASK-263` and `TASK-266`.
- Seven new settings keys, two proposed file formats and the new `reforgeon input` commands are in section 6.4 and shall be added to `docs/sdds/000-shared-definitions.md` before `TASK-257` and `TASK-269`.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-013` |
| Name | Input and controller navigation |
| Phase | 2 Universal Launcher MVP (recording format: Phase 3) |
| Milestone | M2 |
| Priority | P2 |
| Size | L (keyboard and profiles M, gamepad M) |
| Owner role | Senior, launcher UI and input; Senior, Rust systems for the core parts |
| Status | `TODO` (waits for EPIC-008 delivery 1 and the section 6.4 additions; the gamepad adapter waits for Q-1, the only owner question that blocks work) |
| Depends on | `EPIC-008` delivery 1 (shell and router `TASK-217`, components including `ButtonPrompt` and `Dialog` `TASK-214`, testing backend), `EPIC-009` (settings store, registry), `EPIC-004` (engine request), `EPIC-005` (CLI parser, for `TASK-269`); linked: `EPIC-021` (Controls section, overlay hotkey and chord, snapshot), `EPIC-018` (accessibility), `EPIC-014` (recording evidence) |
| Crates touched | `crates/reforgeon-app/` (input module, remap screen), `crates/reforgeon-core/` (profile store, keys, recording format), `crates/reforgeon-cli/` (the `input` commands, `TASK-269`), `crates/reforgeon-engine/tests/` (fake engine entries only); `deny.toml` and `THIRD_PARTY_NOTICES.md` only in `TASK-263` |
| Branch | `epic/013-input-navigation` from the active release branch |
| Target release | planned `v0.5.0` (planning label; the roadmap row said `v0.3.0` before the GUI gate) |
| Wave | To be set by the orchestrator |
| Task identifier block | `TASK-250` to `TASK-269` (all twenty used). The roadmap hands `TASK-210` upward in blocks of 20: `008` takes `TASK-210` to `TASK-229`, `012` `TASK-230` to `TASK-249`, this epic `TASK-250` to `TASK-269`, then `015` to `020` follow in order |

## 2. Objective

After this epic a tester or a test can complete the flows library, game detail, settings, launch and back with key events only, and again with gamepad events only; every dialog closes with Escape and with the gamepad back input; connecting or disconnecting a controller leaves the focus where it was and switches the button prompts; the user can open a remap screen for the PS2 pad, bind each control to a key or a pad input, keep named profiles, and choose a profile (and a second one for a second player) per game; the core validates profiles and the new `input.*` settings; the chosen profile reaches the run request through the EPIC-021 snapshot where the stand-in engine records it; and an input recording format with a validator exists for the evidence of levels C5 and C6. The real effect inside a running game is not claimed by this epic.

## 3. Value

Closes the launcher side of the M2 input requirements and gives the TV mode of EPIC-008 delivery 2 a working gamepad path. It also gives EPIC-021's Controls section and EPIC-018's accessibility tests one shared input model instead of three.

## 4. Requirements covered

### 4.1 Closed or partly closed by this epic

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-INPUT-001` | The cross-screen keyboard flow test and the focus report (`TASK-253`); component reachability itself is EPIC-008 | none | none |
| `FR-INPUT-002` | Pad events become the same actions as keys; the flow test with injected pad events (`TASK-264`, `TASK-265`); the real adapter is `TASK-263` (Q-1) | none | none |
| `FR-INPUT-003` | A test opens every dialog of the router registry and closes it with Escape and with the pad back action (`TASK-254`, `TASK-265`) | none | none |
| `FR-INPUT-004` (launcher part) | Profile and device settings, the remap screen, per-game selection, the CLI commands for profiles (`TASK-269`), and the value in the run snapshot; the engine option is BLOCKED (SDD-030 O-10) | ADR-0002, ADR-0009 | SDD-000, SDD-030 |
| `FR-INPUT-005` | Connect and disconnect events keep focus and switch prompts (`TASK-255`, `TASK-264`) | none | none |
| `FR-INPUT-006` | `ActiveDevice` and `ButtonPrompt` switching (`TASK-255`) | none | none |
| `FR-INPUT-007` (launcher part) | `input.profile_p2` and two entries in the snapshot, recorded by the stand-in engine (`TASK-268`); the runtime effect is BLOCKED | ADR-0002 | SDD-000, SDD-030 |
| `FR-INPUT-008` (format part) | Recording format, writer, reader and validator with property tests (`TASK-267`); capture and replay need the runtime and are Phase 3 | ADR-0008 | none |
| `FR-COMPAT-006` (format part) | The recording file is the "input recording" evidence EPIC-006 already asks for; this epic defines the file and its checks, EPIC-006 keeps the rule | ADR-0008 | SDD-040 |

### 4.2 Left to other epics or blocked

| Item | Owner or reason |
| --- | --- |
| Applying a profile, vibration and deadzone inside the running game | The runtime half (EPIC-021 and the fork, B-1); the engine contract has no input option (SDD-030 O-10) |
| Capturing and replaying in-game input | Phase 3, after the runtime half; the launcher cannot see input that goes to the game window |
| Accessibility audit, text scale, localisation of prompts | EPIC-018 |
| Keyboard operation of each component | EPIC-008 (components and shell); this epic proves the whole flow |
| Steam Deck gyro, mouse-as-stick, touch input, adaptive triggers | Not scheduled |

## 5. Scope and out of scope

### 5.1 In scope

- Action layer: device-neutral actions, keyboard map, repeat and stick handling as pure Rust (`TASK-250`, `TASK-251`), synthetic key dispatch (`TASK-252`).
- Flow tests for keyboard, no-trap and prompts (`TASK-253` to `TASK-255`).
- Core: profile model, validation and store; `input.*` keys; reserved-key rule (`TASK-256` to `TASK-258`).
- Remap screen, per-game selection, snapshot entry, second player (`TASK-259` to `TASK-261`, `TASK-268`).
- Gamepad seam, fake pad, navigation, flow test, hot-plug and suppression rules (`TASK-262`, `TASK-264`, `TASK-265`); the real adapter and pad capture (`TASK-263`, `TASK-266`, BLOCKED on Q-1).
- Input recording format (`TASK-267`), the `reforgeon input` commands (`TASK-269`); the real-hardware checklist (no task id, BLOCKED on Q-1 and hardware).

### 5.2 Out of scope

- Any code inside the engine fork; the input handling of the game; haptics inside the game.
- A mapping editor for the in-game menu (EPIC-021 shows the active device and links here).
- Accessibility features other than input (EPIC-018) and the TV layout itself (EPIC-008 delivery 2).
- Import and export of profiles between machines (not scheduled; profiles are plain files a user can copy, with validation on load).
- A software keyboard, text entry by gamepad (open question O-7).

### 5.3 File scope

- `crates/reforgeon-app/src/input/` (new: `action.rs`, `keyboard.rs`, `repeat.rs`, `pad.rs`, `device.rs`, `remap.rs`), `crates/reforgeon-app/ui/screens/` (a remap screen), `ui/components/` (`ButtonPrompt` states only), `src/router.rs` (a registry of dialogs and a focus report, small), `tests/input_*.rs`, `tests/support/`.
- `crates/reforgeon-core/src/input_profile.rs` (new), `src/input_recording.rs` (new), `src/settings.rs` (keys), `src/lib.rs` (declare and re-export only), `tests/input_*.rs`.
- `crates/reforgeon-engine/tests/support/fake_engine.rs` and a test file (two profile entries, `TASK-268`); no change to `crates/reforgeon-engine/src/` unless EPIC-021's request field is not yet there (then wait; it is a stop condition).
- `crates/reforgeon-cli/src/` (a new `input` command module and its dispatch line) and `crates/reforgeon-cli/tests/input_cli.rs`, in `TASK-269` only.
- `deny.toml`, `THIRD_PARTY_NOTICES.md`, `crates/reforgeon-app/Cargo.toml` only in `TASK-263`, after Q-1. The Linux `libudev` development package for CI is added to `ci.yml` by the orchestrator (the same step as EPIC-008 section 6.3 item 4), not by this epic.
- Shared files: the root `Cargo.toml` is never edited. `Cargo.lock` changes only through `cargo` in `TASK-263`; the hand-off lists the crates added. Everything else is read-only.

## 6. Design

### 6.1 Decisions

| Id | Question | Decision |
| --- | --- | --- |
| D-1 | One path for keyboard and pad | Both devices produce the same `Action` values (`Up`, `Down`, `Left`, `Right`, `Accept`, `Back`, `SectionPrev`, `SectionNext`, `RegionNext`, `PageUp`, `PageDown`, `Menu`, `Search`, `Build`, `ToggleView`, `Run`). A pad action is turned into the synthetic key event that the same action would have produced on a keyboard (Accept is Enter, Back is Escape, `Build` is F5, `RegionNext` is F6, `Run` is Ctrl+Enter, `Search` is `/`, `ToggleView` is `G`, `SectionPrev` and `SectionNext` are Ctrl+Shift+Tab and Ctrl+Tab) and dispatched to the window. A flow that works with keys then works with the pad by construction, and the pad needs only mapping tests, not a second set of screen tests |
| D-2 | How synthetic events reach the UI | Through the toolkit's input-dispatch API. Whether it works at run time with the window backend and with the testing backend is not assumed: `TASK-252` is a spike with a test that records the answer; if it does not, the fallback is a forwarding callback on a root focus handler that every screen handles (a larger change, reported before continuing) |
| D-3 | Spatial navigation | Not built as a generic engine. Lists and grids of EPIC-008 move by index inside the component (a grid knows its column count). Between regions the pad has no Tab key, so the router of EPIC-008 declares for every region its neighbour in each direction (the order of EPIC-008 section 6.6); a direction pressed at the edge of a region moves focus to that neighbour, so a pad alone reaches the sidebar, toolbar, content and jobs tray. A test per screen (`TASK-265`) walks the neighbours and fails if any region is unreachable. `SectionPrev` and `SectionNext` switch sections (Library, Jobs, Engine, Settings), `RegionNext` cycles regions as F6 does. A generic geometric search is added only if the TV hub of EPIC-008 delivery 2 needs it, and then as its own task. Rationale: an index rule is testable and predictable; a geometric rule is not |
| D-4 | Pad action map (launcher) | Taken from the common input mapping of `docs/design/launcher-models.md`: D-pad or left stick: arrows; South (A, Cross): `Accept` (on Play it runs, so it is also the design's Run); East (B, Circle): `Back` (on the Library it does nothing, except in the A full-screen mode of EPIC-008 delivery 2, where it opens the menu); West (X, Square): `Build`; North (Y, Triangle): `Search`; left and right shoulder (LB, RB): `SectionPrev` and `SectionNext`; left and right trigger: `PageUp` and `PageDown`; Select (View, Back, Share): `ToggleView` (grid or list); Start: `Menu`. A user cannot remap launcher navigation in this epic (the remap screen is for the PS2 pad); the map is a table in `action.rs` with a test, and `ButtonPrompt` shows these labels |
| D-5 | Repeat and stick | A held direction repeats after 400 ms at 100 ms intervals; a stick counts as a direction above 0.5 and releases below 0.3 (hysteresis); a stick deadzone of 0.15 is applied before. All of it is pure functions over an injected clock (`TASK-251`), so tests need no sleeping |
| D-6 | The launcher must ignore the pad while a game runs | The pad crate reads every connected controller whatever window has focus. The launcher therefore processes pad events only while its own window is the active window (`WindowEvent::WindowActiveChanged`) and no run job is `running`. Otherwise a button pressed in the game would also move the launcher's focus, or open a dialog, behind the game. A test (`TASK-264`) injects events with the window inactive and with a run job active and asserts no action |
| D-7 | Hot-plug | `Connected` and `Disconnected` events never move focus. They update the list of devices and, if the disconnected device was the last used, switch prompts to the keyboard. A controller connected while the app is open starts working without a restart |
| D-8 | Prompt families | Prompts show the label of the last device used. For keyboard: key names. For a pad: a neutral set (`A`, `B`, `X`, `Y`) by default; `ui.prompts` can force `keyboard`, `xbox`, `playstation` or `generic`. Auto-detecting a controller family from its reported name is a heuristic and is allowed only as "auto", clearly labelled; a wrong guess is cosmetic. The remap screen always uses the PS2 pad names (Cross, Circle, Square, Triangle, L1, L2, R1, R2, L3, R3, Start, Select, D-pad, two sticks), which are the controls the game sees |
| D-9 | Gamepad crate | Recommendation: `gilrs` `0.11.2` (crates.io: licence `Apache-2.0/MIT`, published 2026-05-30, minimum Rust 1.84; observed 2026-11-28). It depends on `gilrs-core` `0.6.8`, which uses `libudev-sys` on Linux (a system `libudev` development package at build time, no vendored C), `objc2-io-kit` on macOS and the `windows` crate on Windows. Allowed only in `reforgeon-app`, behind the `Pad` trait so it can be replaced. Alternatives: SDL through a binding (a C library, rejected: ADR-0001 spirit and build weight), a hand-written XInput and evdev layer (needs `unsafe`, forbidden), no gamepad (fails `FR-INPUT-002`). This is Q-1; nothing but `TASK-263` and `TASK-266` depends on the answer |
| D-10 | Profile storage | A profile is one file `profiles/<name>.toml` under the data directory, schema version 1: a `[[bind]]` list of `{ control, source }`, where `control` is one of the 20 PS2 controls and `source` is `key:<KeyName>` or `pad:<button-or-axis>`; plus `deadzone` and `vibration` overrides. Names match `[A-Za-z0-9._-]{1,64}`, no leading dot, none of the Windows reserved device names; at most 64 binds and 64 KiB per file; unknown keys are rejected. A name is never used as a path component without this check, and the final path is verified to stay under `profiles/` (name-level confinement, as the scan of EPIC-009). The profile `default` always exists in code and is not a file |
| D-11 | Which settings select a profile | `input.profile` (per game or global, default `default`), `input.profile_p2` (per game, default empty), `input.device` (enum `auto`, `keyboard`, `gamepad`), `input.deadzone`, `input.vibration`, and for the launcher `ui.prompts` and `ui.gamepad_navigation`. The profile content is not copied into `settings.toml` |
| D-12 | How a profile reaches the game | Not through new command-line options (SDD-030 O-10 has none). Proposal: the core adds an `input` object to the run snapshot of EPIC-021 (`runtime-settings.json`, same per-run token and lifecycle, same deletion at run end): the resolved profile, the second profile and the device choice. The runtime reads it at start. This keeps one channel and one file lifecycle. It waits for EPIC-021 `TASK-376` and `TASK-377`. If the owner prefers a separate file, the format is the same and the lifecycle rules of EPIC-021 D-21 apply to it |
| D-13 | Reserved inputs | A profile may not bind F1 (the runtime keeps it reserved so the menu can always be opened, EPIC-021 D-5), the extra key that `overlay.hotkey` names, or the Guide button (the menu opens with Guide as well). The chord `overlay.gamepad_chord` (default `select+start`, EPIC-021 D-5) is detected by the runtime before the game sees it, so Select and Start may be bound singly, which the default PS2 mapping needs; the remap screen shows the note that the runtime delays Select toward the game by 300 ms. The core rejects a profile with a reserved source on load and the remap screen says which input is reserved. This is the reciprocal of the design rule "a key the game itself binds is rejected when chosen" (`docs/design/f1-menu.md`) |
| D-14 | Remap capture | The remap screen puts one control in capture mode: the next key or pad input within 5 seconds is the binding, Escape or the pad back input cancels (cancel never changes a binding), a conflict (the same source on two controls) asks to swap, replace or cancel with focus on Cancel. While in capture mode, all other input is consumed, a timeout returns to the list. The screen is fully operable by keyboard and by pad (the pad capture needs `TASK-266`) |
| D-15 | Input recording | A JSON Lines file: a header line `{ schema, build_id, engine_ref, frame_rate, controls }` and one line per frame that changes a control `{ frame, controls_down, axes }`, with caps (1,000,000 lines, 64 MiB, controls from the fixed set of 20, axes in -1.0 to 1.0, frames strictly increasing). No game content, no path, no disc hash. The validator rejects anything else. Only the format and validator are here; the writer used by the runtime and the replay are Phase 3 |
| D-16 | Where input is processed in the app | On the UI thread for keys (the toolkit delivers them there); the pad runs in a polling thread that only produces `PadEvent` values into a bounded channel (64 events, oldest dropped) and wakes the UI thread with the event-loop handle, as the bridge of EPIC-008 D-9 (one wake-up drains the channel). The thread sleeps between polls (at most 125 polls per second), is signalled to stop and joined when the window closes, and a test shows that no thread outlives the window |
| D-17 | CLI first | ADR-0009 and the UI rule require that the CLI can do everything the GUI does. The GUI's profile operations (list, show, bind, unbind, delete) and the recording validator therefore exist first as `reforgeon input` commands with `--json` (`TASK-269`), implemented over `Core::input_profiles()` and `validate_recording`. The names are added to SDD-000 first (section 6.4). `TASK-269` has no GUI dependency and may run right after `TASK-256` and `TASK-267` |
| D-18 | States and tokens of the new screen | The remap screen follows the EPIC-008 rules: only tokens and `@tr` strings, a visible `FocusRing` on every control, and the four states: loading (profiles being read), empty (only the built-in `default` profile exists, with the next action), error (`RF-CFG-002` with the file named, previous profile kept) and disabled (reset and delete on `default`, with a text reason). Each control has an accessible name equal to its visible label, a role and its state (for example the capture mode announces "waiting for input" as text, not only by colour). Prompts and bindings show text as well as glyphs, so no meaning is carried by colour or glyph alone (`NFR-A11Y-002`) |

### 6.2 Keyboard part (independent of the gamepad crate)

The keyboard map, the action layer, the focus report and the flow and no-trap tests (`TASK-250`, `TASK-252` to `TASK-255`) use only the UI toolkit and the code of EPIC-008. They can be integrated and released without any gamepad dependency. The shortcuts defined by EPIC-008 (Ctrl+1 to Ctrl+4, `/`, `G`, F5, F6 for region cycling, Escape) are kept and tested through the action layer, including the closed decision of EPIC-008 Q-9 and D-18 (F6 cycles regions on every screen, Ctrl+Enter runs on the detail view): the action layer implements exactly that and its test fails if the two differ.

### 6.3 Focus model

- Focus regions and layers come from the router of EPIC-008 (sidebar, toolbar, content, tray, dialogs). This epic adds one small registry: every dialog and layer registers an identifier, a close action and its initial focus. The registry is what the no-trap test enumerates, so a new dialog without a close route fails the test.
- `focus report`: a function that returns the name of the focused element (its accessible label) after each step of a flow. The flow tests assert the sequence.
- A pad action never reaches an element that a key could not reach; there is no pointer emulation in this epic.

### 6.4 Proposed additions to the shared definitions (before `TASK-257`)

The orchestrator adds these keys to `docs/sdds/000-shared-definitions.md` section 9.1, and the command table below to its CLI section (ADR-0009 item 3: a command is added to the shared definitions before it is implemented). No new error code: `RF-CFG-001`, `RF-CFG-002` and `RF-CFG-004` are reused; a profile that fails validation reports `RF-CFG-002` with the file named, and a missing profile name `RF-CFG-002`.

New commands (`TASK-269`), all with `--json`, no new exit code:

| Command | Effect | JSON result |
| --- | --- | --- |
| `reforgeon input profile list` | Names of the stored profiles and `default` | `{ profiles: [name] }` |
| `reforgeon input profile show <name>` | One profile | `{ name, schema, deadzone, vibration, binds: [{ control, source }] }` |
| `reforgeon input profile bind <name> <control> <source>` | Create the profile if missing and bind one control, with the same validation and reserved-input rule as the GUI | the profile as in `show` |
| `reforgeon input profile unbind <name> <control>` | Remove one bind | the profile as in `show` |
| `reforgeon input profile delete <name>` | Delete a profile file; `default` cannot be changed or deleted (`RF-CFG-002`) | `{ deleted: name }` |
| `reforgeon input recording validate <file>` | Validate an input recording file against section 6.4 caps | `{ lines, frames, controls_used }`, no content |

The settings keys:

| Key | Type | Default | Scope | Meaning |
| --- | --- | --- | --- | --- |
| `input.profile` | string, a profile name (D-10) | `"default"` | global and per game | Mapping profile for player 1 |
| `input.profile_p2` | string, a profile name or empty | `""` | per game | Mapping profile for player 2; empty means none |
| `input.device` | enum `auto`, `keyboard`, `gamepad` | `"auto"` | global and per game | Preferred device for the game; the engine contract defines no option yet, so `config list` marks it `not applied` until the runtime half exists |
| `input.deadzone` | integer, 0 to 50 (percent) | `15` | global and per game | Stick deadzone applied by the profile |
| `input.vibration` | boolean | `true` | global and per game | Vibration if the runtime supports it; `not applied` until then |
| `ui.prompts` | enum `generic`, `auto`, `keyboard`, `xbox`, `playstation` | `"generic"` | global | Style of button prompts in the launcher; `auto` guesses the controller family from its reported name and is labelled as a guess (Q-5 closed) |
| `ui.gamepad_navigation` | boolean | `true` | global | Navigate the launcher with a gamepad |

Profile file shape (`profiles/<name>.toml`):

```toml
schema = 1
deadzone = 15          # optional, overrides input.deadzone for this profile
vibration = true       # optional

[[bind]]
control = "cross"      # one of the 20 PS2 controls
source = "pad:south"   # or "key:KeyZ", "pad:axis-left-x+"
```

The 20 controls: `cross`, `circle`, `square`, `triangle`, `l1`, `l2`, `r1`, `r2`, `l3`, `r3`, `start`, `select`, `dpad-up`, `dpad-down`, `dpad-left`, `dpad-right`, `left-x`, `left-y`, `right-x`, `right-y`. Source names are the logical names of the pad crate's buttons and axes and of the key names of the toolkit plus letter and digit codes; the exact list is fixed in `TASK-256`.

Recording file shape (`input-recording.jsonl`):

```json
{ "schema": 1, "build_id": "<BuildId>", "engine_ref": "<commit>", "frame_rate": 60, "controls": 20 }
{ "frame": 120, "down": ["cross", "dpad-up"], "axes": { "left-x": 0.5 } }
```

### 6.5 Modules

- `action.rs`: `Action`, the pad map table, no toolkit types. `keyboard.rs`: key text to `Action`. `repeat.rs`: `Repeater` and `StickState` over a `Clock` trait.
- `pad.rs`: `trait Pad { fn poll(&mut self) -> Vec<PadEvent>; }`, `PadEvent` (`Connected`, `Disconnected`, `Button`, `Axis`), `FakePad` for tests. The `gilrs` adapter is a second implementation behind the same trait (`TASK-263`).
- `device.rs`: `ActiveDevice` (a UI global) set by the last event; the prompt text table.
- `remap.rs` and the remap screen: the capture state machine (pure Rust, tested without a window) and the screen.
- Core: `input_profile.rs` (`Profile`, `ProfileStore::list/get/put/remove`, validation, name rules), `input_recording.rs` (`RecordingHeader`, `read`, `validate`, caps).

## 7. Public contracts

Planned. Crate `reforgeon-core`:

```rust
// module input_profile
pub const PROFILE_SCHEMA: u32 = 1;
pub const MAX_BINDS: usize = 64;
pub const MAX_PROFILE_BYTES: usize = 64 * 1024;
pub struct Profile { pub name: String, pub binds: Vec<Bind>, pub deadzone: Option<u8>, pub vibration: Option<bool> }
pub struct Bind { pub control: Control, pub source: Source }
pub enum Control { Cross, Circle, /* ... the 20 controls */ RightY }
pub fn validate_name(name: &str) -> Result<(), CoreError>;            // RF-CFG-002
impl Core { pub fn input_profiles(&self) -> ProfileStore; }
// module input_recording (below); CLI: reforgeon input ... (section 6.4, TASK-269)
impl ProfileStore {
    pub fn list(&self) -> Result<Vec<String>, CoreError>;
    pub fn get(&self, name: &str) -> Result<Profile, CoreError>;
    pub fn put(&self, profile: &Profile, reserved: &ReservedInputs) -> Result<(), CoreError>; // atomic, RF-CFG-002 on conflict with reserved inputs
    pub fn remove(&self, name: &str) -> Result<(), CoreError>;
}

// module input_recording
pub const MAX_RECORDING_LINES: usize = 1_000_000;
pub const MAX_RECORDING_BYTES: u64 = 64 * 1024 * 1024;
pub fn validate_recording(reader: impl BufRead) -> Result<RecordingSummary, CoreError>;
```

Crate `reforgeon-cli`: the commands of section 6.4 (names and JSON shapes are contracts once SDD-000 holds them). Crate `reforgeon-app` (internal, not a public API): `Action`, `Pad`, `PadEvent`, `FakePad`, `Repeater`. A later epic may use only what is listed here; exact signatures are fixed by the tests of `TASK-250`, `TASK-256` and `TASK-262`.

## 8. Tasks

Task rules: one objective, one independent commit, tests with or before the code, an exact verification command and expected result. Commit trailer `Refs: EPIC-013 TASK-NNN`. Commands from the repository root.

### 8.1 Tasks

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-250` | Add the `Action` set, the keyboard map (including F5, F6, Ctrl+Enter, `/`, `G`, Ctrl+1 to Ctrl+4) and the pad map table of D-4 as pure Rust with table tests | `crates/reforgeon-app/src/input/action.rs`, `keyboard.rs`, `tests/input_actions.rs` | `cargo test -p reforgeon-app --test input_actions` | Every key and pad button maps to the expected action and to the synthetic key of D-1; unmapped keys map to none; the table has no duplicate source and equals the common input mapping of `docs/design/launcher-models.md` |
| `TASK-251` | Add `Repeater` and `StickState` over an injected `Clock`: initial delay 400 ms, interval 100 ms, stick thresholds 0.5 and 0.3, deadzone 0.15 | `crates/reforgeon-app/src/input/repeat.rs`, `tests/input_repeat.rs` | `cargo test -p reforgeon-app --test input_repeat` | Table of times and values: no repeat before 400 ms, repeats every 100 ms, release stops it, a stick at 0.4 does not trigger and at 0.6 does, hysteresis holds between 0.3 and 0.5 |
| `TASK-252` | Spike and implementation: dispatch an action as a synthetic key event to the window (`Window::dispatch_event`); record whether it works with the testing backend and the winit backend | `crates/reforgeon-app/src/input/`, `tests/input_dispatch.rs` | `cargo test -p reforgeon-app --test input_dispatch` | A synthetic `Down` moves focus in a test window exactly as the real key does; the hand-off states the result for winit (or reports the fallback of D-2) |
| `TASK-253` | Keyboard flow test with a focus report: library, detail, settings, launch and back with key events only | `crates/reforgeon-app/src/router.rs` (report), `tests/input_keyboard_flow.rs` | `cargo test -p reforgeon-app --test input_keyboard_flow` | The sequence of focused element names after each step equals the expected list; the flow completes; no mouse event is sent (`FR-INPUT-001`) |
| `TASK-254` | Dialog registry and the no-trap test: every registered dialog or layer closes with Escape and its focus returns to the opener (the `Dialog` of EPIC-008 `TASK-214`) | `crates/reforgeon-app/src/router.rs`, `tests/input_no_trap.rs` | `cargo test -p reforgeon-app --test input_no_trap` | All dialogs of the registry (import, remove, quit with a running job, capture mode, any added later) close with Escape; a registered dialog without a close route fails the test (`FR-INPUT-003`) |
| `TASK-255` | `ActiveDevice` and `ButtonPrompt` switching by last event; the prompt table for keyboard, generic, xbox and playstation styles; every prompt has a text label and an accessible name (D-18) | `crates/reforgeon-app/src/input/device.rs`, `ui/components/`, `tests/input_prompts.rs` | `cargo test -p reforgeon-app --test input_prompts` | A key event shows keyboard prompts, a pad event shows pad prompts, `ui.prompts` forces a style, the default is `generic`, disconnecting the last-used pad returns to the keyboard (`FR-INPUT-005`, `FR-INPUT-006`); no prompt is glyph only |
| `TASK-256` | Core: `Profile`, validation, name rules, atomic `ProfileStore`, caps (64 binds, 64 KiB), unknown keys rejected, the source name list | `crates/reforgeon-core/src/input_profile.rs`, `src/lib.rs`, `tests/input_profile.rs` | `cargo test -p reforgeon-core --test input_profile` | A golden profile round trips; names `..`, `a/b`, `CON`, a 65-character name and a leading dot are rejected; a file over 64 KiB, a 65th bind and an unknown key are rejected; the written path stays under `profiles/`; a crash between write and rename leaves the old file |
| `TASK-257` | Core: the `input.*` and `ui.prompts`, `ui.gamepad_navigation` keys in the registry with ranges and scope, and the drift test against SDD-000 | `crates/reforgeon-core/src/settings.rs`, `tests/settings_registry_drift.rs` | `cargo test -p reforgeon-core --test settings_registry_drift` | Seven new keys present and equal to the SDD table; a global-only key at game scope is `RF-CFG-004`; `input.device` and `input.vibration` are `not applied` |
| `TASK-258` | Core: reserved inputs (F1, the `overlay.hotkey` key and the Guide button, D-13) and conflict detection (the same source on two controls) in `ProfileStore::put` | `crates/reforgeon-core/src/input_profile.rs`, `tests/input_reserved.rs` | `cargo test -p reforgeon-core --test input_reserved` | A bind on F1, on the `overlay.hotkey` key or on Guide is rejected with the input named; `select` and `start` bound singly are accepted; a duplicate source is rejected; changing `overlay.hotkey` changes what is reserved |
| `TASK-259` | App: the remap screen and its capture state machine (list of 20 controls, capture with 5 s timeout, cancel, conflict dialog, reset to default), keyboard capture, and the four states of D-18 | `crates/reforgeon-app/src/input/remap.rs`, `ui/screens/` (the remap screen), `tests/input_remap.rs` | `cargo test -p reforgeon-app --test input_remap` | Binding by key works; Escape and timeout leave the binding unchanged; a conflict opens the dialog with focus on Cancel; the saved profile reloads equal; loading, empty, error and disabled states render with text; the whole screen is reachable by key events only, with names and roles |
| `TASK-260` | App: choose the profile for player 1 and device per game from the game detail settings; create, duplicate and delete profiles | `crates/reforgeon-app/ui/screens/`, `src/`, `tests/input_profile_select.rs` | `cargo test -p reforgeon-app --test input_profile_select` | The choice is stored through the settings store at game scope and shown with its source; deleting a profile used by a game asks for confirmation and falls back to `default` |
| `TASK-261` | Core and engine tests: add the `input` object (resolved profile, second profile, device, deadzone) to the EPIC-021 run snapshot. Waits for EPIC-021 `TASK-376` and `TASK-377` | `crates/reforgeon-core/src/runtime_settings.rs`, `tests/runtime_snapshot_input.rs` | `cargo test -p reforgeon-core --test runtime_snapshot_input` | With the stand-in engine, selecting a profile results in that profile in the snapshot the fake reads; no path or device id outside the profile appears; the snapshot rules of EPIC-021 D-21 still hold |
| `TASK-262` | App: the `Pad` trait, `PadEvent`, `FakePad` and the event-to-action conversion over `Repeater`; no gamepad dependency | `crates/reforgeon-app/src/input/pad.rs`, `tests/input_pad.rs` | `cargo test -p reforgeon-app --test input_pad` | A script of pad events yields the expected actions with timing; connect and disconnect events yield device-list changes and no action |
| `TASK-263` | BLOCKED on Q-1. Add the `gilrs` adapter (`=0.11.2` or the latest stable at the time, exact pin), the polling thread of D-16, `deny.toml` and `THIRD_PARTY_NOTICES.md` entries (per-crate exceptions only, never a global licence allowance). Run the real-hardware checklist of section 9 on Windows 11 | `crates/reforgeon-app/Cargo.toml`, `src/input/pad_gilrs.rs`, `deny.toml`, `THIRD_PARTY_NOTICES.md` | `cargo test -p reforgeon-app --test input_gilrs_map`, `cargo clippy -p reforgeon-app --all-targets -- -D warnings` and `cargo deny check` where installed | The pure mapping from `gilrs` button and axis codes to `PadEvent` passes its table; the dependency tree growth is recorded; the `reforgeon-app` lint and layering tests of EPIC-008 still pass (no own `unsafe`); the Linux build needs (`libudev` development package) are recorded for the orchestrator's CI step |
| `TASK-264` | App: pad navigation of the shell through `FakePad`: actions to synthetic keys, region neighbours (D-3), suppression when the window is inactive or a run job is running (D-6), hot-plug keeps focus (D-7), `ui.gamepad_navigation` off disables it, the pad thread stops with the window (D-16) | `crates/reforgeon-app/src/input/`, `tests/input_pad_nav.rs` | `cargo test -p reforgeon-app --test input_pad_nav` | Injected events with the window inactive or a run job running produce no focus change; connect and disconnect leave the focused element unchanged; with the setting off no action is produced; every region of every screen is reached by D-pad edges alone |
| `TASK-265` | Gamepad flow and no-trap tests with injected events only (the flows of `TASK-253` and the dialogs of `TASK-254`) | `crates/reforgeon-app/tests/input_pad_flow.rs` | `cargo test -p reforgeon-app --test input_pad_flow` | The same focus report as the keyboard flow; every dialog closes with the pad back action (`FR-INPUT-002`, `FR-INPUT-003`) |
| `TASK-266` | BLOCKED on Q-1. Pad capture in the remap screen: the next pad button or axis within 5 s is the binding; axis direction detection | `crates/reforgeon-app/src/input/remap.rs`, `tests/input_remap_pad.rs` | `cargo test -p reforgeon-app --test input_remap_pad` | With `FakePad` events: a button binds, an axis binds with its sign, cancel and timeout change nothing |
| `TASK-267` | Core: the input recording format, reader and validator, with caps and property tests | `crates/reforgeon-core/src/input_recording.rs`, `tests/input_recording.rs` | `cargo test -p reforgeon-core --test input_recording` | A golden recording validates; non-increasing frames, unknown controls, axes out of range, more than 1,000,000 lines, a header with a path or hash-like field and invalid UTF-8 are rejected; a property test over random lines never panics |
| `TASK-268` | Core and fake engine: `input.profile_p2` validation and the second entry in the snapshot; the stand-in records two profiles | `crates/reforgeon-core/src/`, `crates/reforgeon-engine/tests/support/fake_engine.rs`, `tests/input_two_players.rs` | `cargo test -p reforgeon-core --test input_two_players` | With two profiles configured the fake records two entries; an empty `input.profile_p2` records none; the same profile twice is allowed (`FR-INPUT-007`, launcher part) |
| `TASK-269` | CLI: the `reforgeon input profile list, show, bind, unbind, delete` and `reforgeon input recording validate` commands of section 6.4, human output and `--json`, over the core functions of `TASK-256`, `TASK-258` and `TASK-267`. Starts after the SDD-000 additions | `crates/reforgeon-cli/src/` (the `input` module), `tests/input_cli.rs` | `cargo test -p reforgeon-cli --test input_cli` | Each command prints the documented JSON shape; a bind on a reserved input or a bad name exits with the `RF-CFG-002` code; `default` cannot be deleted; a golden recording validates and a bad one fails with its line named; no path or content is printed beyond the file name argument |

Startable now (after EPIC-008 delivery 1 and the section 6.4 additions): `TASK-250` to `TASK-260`, `TASK-262`, `TASK-264`, `TASK-265`, `TASK-267`, `TASK-268`, `TASK-269`. Waiting: `TASK-261` (EPIC-021), `TASK-263` and `TASK-266` (Q-1). The real-hardware checklist of section 9 has no task id and needs Q-1 and a controller.

## 9. Test strategy

- **Pure Rust, no window**: action tables, repeat timing with an injected clock, remap state machine, profile validation, recording validation, property tests over random bytes for the recording and the profile parser. These carry most of the requirements and run in milliseconds.
- **Component and flow tests**: The toolkit's headless testing backend (an approved dev-dependency of `reforgeon-app` after EPIC-008 Q-7). The first step of EPIC-008 `TASK-217` records what it can query for focus; the flow tests of `TASK-253`, `TASK-254` and `TASK-265` assert only what it can, and the hand-off says what it could not.
- **Injected devices**: `FakePad` and synthetic keys. No test needs a controller or a display.
- **Real hardware** (a manual checklist, no task id, run with `TASK-263` and `TASK-266`, Windows 11): connect and disconnect while a screen is open, navigate with a controller, remap; recorded as aggregates (device family, pass or fail), never device identifiers.
- Not covered: Linux and macOS behaviour, controllers other than the two families tried, in-game effect of any profile, vibration, latency under load.
- Data: all synthetic; profiles and recordings are built in test code; no game data.

## 10. Security

- Profile names become file names, so they are validated (D-10) and the resolved path is checked to stay under `profiles/`; tests include traversal, separators, drive prefixes, device names, over-long names.
- Files are bounded: 64 KiB per profile, 64 binds, 1,000,000 lines and 64 MiB per recording; every parser rejects unknown fields instead of ignoring them.
- Device identifiers and names: used in memory to tell controllers apart and never logged, stored in settings or put in a report. The hand-off records only device families.
- The launcher ignores pad input while its window is inactive or a game runs (D-6), so a controller used for the game cannot drive the launcher (for example confirm a Remove dialog behind the game).
- Reserved keys (D-13) stop a profile from making the in-game menu unreachable.
- The pad polling thread is bounded (125 polls per second at most) and sends plain values; it holds no secrets.
- The third-party pad crate carries `unsafe` and build scripts as the toolkit stack does (EPIC-008 section 6.2); the review is part of Q-1.

## 11. Performance

- Targets, not measurements: a key or pad event reaches a focus change within one frame; the pad thread uses no measurable CPU when no event arrives (sleeps between polls); repeat timers add no allocation. No budget is claimed until the hardware checklist measures it; the timing of the repeater is proven by the injected-clock tests.
- Memory: the event queue between the pad thread and the UI is bounded (64 events); older events are dropped, never queued without bound.

## 12. Cross-platform

- Windows 11 x86-64 is the evidence platform. `gilrs-core` uses the `windows` crate there, `libudev-sys` on Linux (a system development package is needed to build) and IOKit on macOS; Linux and macOS are not claimed, and the Linux CI job must still compile the crate (risk R-3).
- Key names are logical (`KeyZ`, `Escape`), not scan codes; non-US layouts bind by the key the user pressed, and the profile stores the logical name, which can differ between layouts. This is recorded as a known limit.
- Controller button names (`south`, `east`) are position names, not Xbox or PlayStation names, so a profile works across families.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | Whole workspace passes | `cargo test --workspace` | Exit code 0, no failed or ignored test added by this epic |
| AC-4 | Keyboard-only flow | `cargo test -p reforgeon-app --test input_keyboard_flow` | Passes (`FR-INPUT-001`) |
| AC-5 | Pad-only flow with injected events | `cargo test -p reforgeon-app --test input_pad_flow` | Passes (`FR-INPUT-002`) |
| AC-6 | No focus trap | `cargo test -p reforgeon-app --test input_no_trap` | Passes for every registered dialog (`FR-INPUT-003`) |
| AC-7 | Prompts and hot-plug | `cargo test -p reforgeon-app --test input_prompts --test input_pad_nav` | Passes (`FR-INPUT-005`, `FR-INPUT-006`) |
| AC-8 | Profiles and keys | `cargo test -p reforgeon-core --test input_profile --test input_reserved --test settings_registry_drift` | Passes |
| AC-9 | Recording format | `cargo test -p reforgeon-core --test input_recording` | Passes |
| AC-10 | Layering: the app is the only crate with the toolkit or the pad crate | `cargo tree -p reforgeon-core --depth 1`, `cargo tree -p reforgeon-cli --depth 1` and `cargo test -p reforgeon-app --test layering` | No toolkit crate and no pad crate outside `reforgeon-app` |
| AC-11 | No `unsafe` in project code | `cargo clippy --workspace --all-targets -- -D warnings` (at the date of the plan the `reforgeon-app` crate ran under `deny`) and `cargo test -p reforgeon-app --test layering` | Exit code 0; the layering test finds no `unsafe` in `reforgeon-app`; a search for `unsafe` in `crates/reforgeon-core`, `crates/reforgeon-cli` and `crates/reforgeon-engine` finds no match |
| AC-12 | CLI profile and recording commands | `cargo test -p reforgeon-cli --test input_cli` | Passes (ADR-0009) |
| AC-13 | Real hardware (manual, after Q-1) | the checklist of section 9 | Recorded as aggregates; stated as not run when no hardware session happened |

## 14. Required evidence

Command outputs with test counts before and after; the focus report sequences of the two flow tests; the result of the `TASK-252` spike for the winit backend; the dependency change of `TASK-263` (crate, exact version, licence, number of crates added, Linux system packages needed); the list of keys compared with SDD-000; the output of the `reforgeon input` commands of `TASK-269`; and, if a session happened, aggregates from the real hardware checklist. Metadata only.

## 15. Definition of done

- Every task of 8.1 that is startable committed separately, in order, each green on its own; the waiting tasks stated as waiting with the reason.
- AC-1 to AC-12 run again at the final commit and passing; AC-13 stated as not run when no hardware session happened.
- No file outside the file scope changed; `Cargo.lock` unchanged except in `TASK-263`.
- Public contracts of section 7 exist with exactly the listed names.
- Hand-off written, with the SDD-000 and CHANGELOG proposals; no background process left running.

## 16. Risks

| Id | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R-1 | Synthetic key dispatch does not behave like a real key under the winit backend | Medium | The pad needs another route | `TASK-252` is a spike with a recorded answer; fallback of D-2 reported before continuing |
| R-2 | The pad crate is not approved | Medium | `FR-INPUT-002` has no real device | Everything but `TASK-261`, `TASK-263`, `TASK-266` and the hardware checklist is independent; keyboard and fake pad ship; Q-1 recommendation stands |
| R-3 | The pad crate needs a system library on Linux (`libudev` headers) that CI lacks | Medium | Linux CI fails | The orchestrator adds the package to the same CI step as EPIC-008 section 6.3 item 4 before `TASK-263` merges; `reforgeon-app` is not excluded from Linux; the `Pad` trait keeps the app compiling if the adapter is feature-gated |
| R-4 | The launcher reacts to a controller used for the game | Medium | A dialog confirmed behind the game | D-6 rule and its test; the manual checklist includes it |
| R-5 | Profile content cannot reach the game (no engine option) | High until the runtime half | The remap screen has no visible effect in game | The plan says so; the keys are marked `not applied`; the snapshot carries the profile; no "works" claim |
| R-6 | Wrong controller family guess changes prompts | Low | Cosmetic | `auto` is labelled; `ui.prompts` overrides |
| R-7 | Key names differ across keyboard layouts | Medium | A profile is odd on another layout | Logical names recorded as a known limit |
| R-8 | The flow tests find that the testing backend cannot query focus as needed | Medium | Weaker flow tests | Same spike as EPIC-008 `TASK-217`; the tests assert only what is queryable and the hand-off states the rest |

## 17. Stop conditions

The senior stops and reports (reason, what was tried, options, recommendation) when:

- A premise is false: the router, focus regions, `ButtonPrompt` or `Backend` of EPIC-008 do not exist as described.
- A change outside the file scope, a dependency outside the allow-list, or `unsafe` would be needed.
- A task still fails after three reasoned attempts (for `TASK-252`, after the fallback of D-2 is exhausted).
- A test would have to be disabled, skipped or weakened.
- A real controller, the real engine or game data would be needed.
- The section 6.4 additions are not yet in the shared definitions (`TASK-257` and later do not start).
- The EPIC-021 snapshot does not exist yet (`TASK-261` and `TASK-268` do not start).

## 18. Rollback

The branch is discarded before integration, or the integrated commits are reverted in reverse order. Unsafe after release: a user's `config.toml` or `settings.toml` that contains the new keys is rejected by an older version (unknown keys are `RF-CFG-001`), and `profiles/` files stay on disk. Mitigation: the keys are added in one release and not removed afterwards; profiles are plain files the user can delete.

## 19. Parallelisation

- Keyboard and pure-Rust tasks (`TASK-250`, `TASK-251`, `TASK-256`, `TASK-267`) are independent and can run first; `TASK-269` follows `TASK-256`, `TASK-258` and `TASK-267` and is the only task in `crates/reforgeon-cli/`; core tasks touch `reforgeon-core` and conflict with any other epic editing `settings.rs` at the same time (EPIC-010, 011, 018, 021 add keys); the orchestrator integrates one key-adding epic at a time and rebases the drift test.
- `reforgeon-app` tasks wait for EPIC-008 delivery 1 and are serial inside the crate (one senior at a time in `crates/reforgeon-app/`).
- EPIC-018 (accessibility) consumes the focus report and the prompt table; it follows `TASK-255`. EPIC-021 `TASK-376` must precede `TASK-261`.
- The orchestrator integrates first: the shared-definitions additions of section 6.4.

## 20. Hand-off for review

The reviewer receives this epic, its acceptance criteria, the public contracts, the diff against the branch point and the final commit. The hand-off lists the commits with the verification result of each, each acceptance criterion as pass or fail, the dependency change of `TASK-263` if Q-1 was answered, deviations with reasons, the open questions below and what was not verified (real controllers, any in-game effect, Linux and macOS).

Open questions for the owner:

- **Q-1 (open, new dependency)**: Approve `gilrs` (`0.11.2`, Apache-2.0 or MIT, observed 2026-11-28) for `reforgeon-app` only, behind the `Pad` trait? Recommended yes. Without it the pad stays a fake and `FR-INPUT-002` has no real device. Also needs the `libudev` package in CI.
- **Q-2 (closed, recommended answer)**: Profile content goes through the EPIC-021 snapshot (D-12), not a separate file.
- **Q-3 (closed, recommended answer)**: The launcher's own gamepad map (D-4, from the chosen design) is fixed in this epic and not remappable.
- **Q-4 (closed by EPIC-021 D-5)**: The default chord is `select+start`, as the existing runtime and the F1 design have it; the earlier `select+r3` proposal is withdrawn. The cost (a 300 ms Select delay toward the game) is EPIC-021 O-3 and is shown in the remap screen (D-13).
- **Q-5 (closed, recommended answer)**: The default is the neutral `generic` prompt set; `auto` detection is opt-in and labelled as a guess (section 6.4).
- **Q-6 (closed)**: The testing backend dev-dependency is approved (EPIC-008 Q-7).
- **Q-7 (closed, recommended answer)**: The pad cannot type text in this epic; a documented limit (search and path fields need a keyboard). An on-screen keyboard is a later epic if wanted.
- **Q-8 (closed, recommended answer)**: Profile import and export between machines is plain file copy of `profiles/<name>.toml`, validated on load.
