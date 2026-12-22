# EPIC-030: Launcher redesign in FigCraft, evolving model B

**Note of 2026-12-22:** this plan was written for the earlier launcher toolkit. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The delivery 2 component tasks are historical and are not to be dispatched as written.

## Summary

- Redesigns the launcher for the simple flow (drop the disc image, choose a folder, Build, Play), the REFORGEON brand, more than one console and more than one build target.
- It **evolves model B (Shelf)**, the model the maintainer chose and that was implemented in the launcher of that time. One proposal, not three: the maintainer decided this on 2026-11-28.
- It follows the same process as the first design gate: tokens and screens are built in FigCraft by the scripts in `docs/design/tools/`, exported to PNG into the local-only folder, documented in `docs/design/`, and **nothing is implemented in the launcher before the maintainer approves the screens**.
- Delivery 1 is the design and its approval. Delivery 2 applies the approved tokens and components to `reforgeon-app`; the screens of the simple flow themselves are built by EPIC-025's app tasks on top of them.
- No game art, console logo or trademark appears in any file. Placeholders only.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-030` |
| Name | Launcher redesign in FigCraft, evolving model B |
| Phase | M-A |
| Milestone | M-A |
| Priority | P1 |
| Size | M |
| Owner role | Launcher UI and UX |
| Status | Delivery 1 integrated (`0397d9c`); the maintainer approved the screens on 2026-11-28 (`TASK-600`, recorded in `docs/design/README.md`). Delivery 2 `TODO` |
| Depends on | 008 delivery 1 (done); the plan of 025 (sections on the flow); 028 for delivery 2 only |
| Crates touched | Delivery 1: none (`docs/design/`). Delivery 2: `crates/reforgeon-app/ui/` tokens and components |
| Branch | `epic/030-launcher-redesign` |
| Target release | with EPIC-025 |
| Wave | delivery 1 in parallel with 028 and 029 |
| Task identifier block | `TASK-590` to `TASK-609` |

## 2. Objective

An approved set of screens and tokens, version 2 of design system B, that covers the simple flow, a library with more than one console, target choice and the key-file prompt, plus the same tokens and components available in the launcher.

## 3. Value

The current screens were designed for a technical workflow with levels and settings. The maintainer wants a flow a non-technical person completes without reading. The design must exist before EPIC-025's app tasks start, or they will be built twice.

## 4. Requirements covered

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| Simple flow of EPIC-025 (decisions D-1 to D-9 of `025-decisions.md`) | Screens of `TASK-594` | none | `025-sdd-edits.md` |
| `NFR-A11Y-002`, `NFR-A11Y-004` (colour never the only cue; reduced motion) | Token and contrast checks of `TASK-592` | none | `docs/design/design-system-b.md` |
| ADR-0015 terms (guest, target, export) | Console badge and target picker of `TASK-595` | `ADR-0015`, `ADR-0018` | `SDD-000` |
| ADR-0016 key file | Prompt screen of `TASK-596` | `ADR-0016` | none |

## 5. Scope and out of scope

### 5.1 In scope

- Design system B version 2: brand colours and logo placement, the existing light, dark and high-contrast modes, type, spacing, motion; only the tokens that must change.
- Screens at 1920x1080 with a 1280x720 check: first run, drop and identify, choose folder, building, ready to play, library (grid and list) with a console badge, game page with a "Details" control that holds every technical item, engine preparation and consent, settings reduced to what a player needs, error states of the flow, the target picker, the key-file prompt.
- States: empty, loading, error, offline, long build, cancelled.
- A written specification per screen for the implementation.
- Delivery 2: token files and component updates in the launcher, with the existing component tests updated.

### 5.2 Out of scope

- Three alternative directions.
- The TV mode (model A) redesign; it keeps its tokens until a later epic.
- The in-game menu (EPIC-021) and the website.
- Implementing the simple-flow screens (EPIC-025 `TASK-480` to `TASK-488`).
- Touch layouts for Android: the launcher does not run there (ADR-0018).

### 5.3 File scope

- `docs/design/` (documents, `tokens/b/`, `tools/`).
- The local-only folder for `.figcraft` files and PNG exports (ignored by Git).
- Delivery 2: `crates/reforgeon-app/ui/` tokens, components and their tests. Not `controller.rs`, not screens.

## 6. Design

Principles carried over from `docs/design/research.md` (P1 to P12) and the maintainer's instructions of 2026-11-28:

1. **One primary action per screen.** Drop zone, then folder, then Build, then Play. No settings in the flow.
2. **No jargon in the flow.** No compatibility levels, evidence, engine references or stage names on the main path. They live behind one "Details" control and in the documents.
3. **The console is detected, never asked.** It appears as a text badge on the game, with a neutral glyph. No console logo.
4. **Target is a quiet choice.** "This computer" is preselected. "Android" is listed as not available yet until EPIC-034 delivers it, and then says plainly that the result is a package to move to a phone.
5. **Honest states.** A build takes minutes: show the stage in plain words, elapsed time, and a cancel action. Never a fake percentage.
6. **Keys and consent in plain language.** The key-file prompt says what is missing, that the project cannot provide it, and where to place it. The engine download asks once, with size and origin.
7. **Same components, new arrangement.** Reuse the 16 components of design system B; add or change a component only when a screen needs it.

Process, as in `docs/design/README.md`: `tools/tokens.py` writes the token files and the contrast report; `tools/build_ds.py b` and a new `tools/build_launcher_v2.py` drive FigCraft headless through its MCP server; screens are exported with the FigCraft command line; documents are generated or written in `docs/design/`. Every text token pair passes WCAG AA.

## 7. Public contracts

| Contract | Change |
| --- | --- |
| `docs/design/tokens/b/*.json` | Version 2 values; a changelog section in `design-system-b.md` |
| `docs/design/launcher-reforgeon.md` | New: screens, navigation map, focus order, states, copy |
| Token globals and components of `reforgeon-app` | Delivery 2: values and, where listed, new properties. No callback of the controller changes |

## 8. Tasks

Commit trailer: `Refs: EPIC-030 TASK-NNN`.

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-590` | Audit: list every screen and component of the current launcher against the simple flow; mark keep, change, remove | `docs/design/launcher-reforgeon.md` (audit section) | markdownlint | A table with one row per screen and component |
| `TASK-591` | Check the FigCraft version and the driver still work headless; record versions | `docs/design/README.md` | `python -I docs/design/tools/build_ds.py b` | The design-system file is rebuilt with no manual step |
| `TASK-592` | Design system B version 2 tokens and contrast report | `docs/design/tokens/b/`, `docs/design/tools/tokens.py` | `python -I docs/design/tools/tokens.py` | Token files written; every text pair at 4.5:1 or more; report in the document |
| `TASK-593` | Component changes in FigCraft (drop zone, stage list in plain words, console badge, target picker, key-file notice) with all states | `docs/design/tools/build_ds.py`, `design-system-b.md` | `python -I docs/design/tools/build_ds.py b` | Components page exported; states default, hover, focus, pressed, disabled |
| `TASK-594` | Simple-flow screens: first run, drop and identify, choose folder, building, ready, error and cancel | `docs/design/tools/build_launcher_v2.py`, `screens_b2.py` | `python -I docs/design/tools/build_launcher_v2.py` | PNG exports of each screen in light and dark, plus one high-contrast check |
| `TASK-595` | Library with console badge, game page with Details, target picker | same | same | PNG exports; the same 18 placeholder games as the first gate, now from two guests |
| `TASK-596` | Engine preparation with consent, key-file prompt, reduced settings | same | same | PNG exports |
| `TASK-597` | 1280x720 check and keyboard and gamepad focus order for every screen | `launcher-reforgeon.md` | markdownlint | Focus order tables; the small-size exports |
| `TASK-598` | Copy deck: every string of the flow in plain English, with the Portuguese keys left for the localisation epic | `launcher-reforgeon.md` | markdownlint | One table per screen |
| `TASK-599` | Implementation specification: per screen, the components, properties, callbacks and states | `launcher-reforgeon.md` | markdownlint | EPIC-025 app tasks can be written against it without the design files |
| `TASK-600` | **Manual, maintainer:** review the exports; approve, or list changes | none | the review checklist | Approval recorded in `docs/design/README.md` with the date |
| `TASK-601` | Apply the review changes and re-export | as above | as above | The approved set |
| `TASK-602` | Delivery 2: token values in the launcher | `crates/reforgeon-app/ui/` token globals | `cargo test -p reforgeon-app tokens` | Token test compares the launcher values with `tokens/b/*.json` |
| `TASK-603` | Delivery 2: new and changed components with their states | `crates/reforgeon-app/ui/components/` | `cargo test -p reforgeon-app components` | Component tests pass in the headless backend |
| `TASK-604` | Delivery 2: component gallery updated; screenshots for the review | gallery example | `cargo run -p reforgeon-app --example gallery -- --check` | Exit 0 |
| `TASK-605` | Delivery 2: hand the screen specification to EPIC-025 and update its app tasks' references | `025-simple-build-flow.md` (references only) | markdownlint | Every app task of EPIC-025 names its screen section |

`TASK-606` to `TASK-609` are spare.

## 9. Test strategy

- Token round trip: the variables exported back from FigCraft match the token files.
- Contrast computed by the token tool for every text pair, per mode.
- Delivery 2: the existing headless component tests, plus the token comparison.
- Not covered: screen readers and 200 percent text scaling, which stay with the deferred EPIC-018.

## 10. Security

The FigCraft driver runs headless and confined to the design folder and the local-only folder; its online sharing is never used. No real cover, title or serial enters a design file.

## 11. Performance

No budget. Delivery 2 must not add a second renderer or font.

## 12. Cross-platform

The design is for desktop windows from 1280x720. Fonts are the embedded ones, so the result is the same on Windows, Linux and macOS.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | The design builds from scripts with no manual step | the three tool commands of section 8 | Files and exports regenerated |
| AC-2 | Contrast | `python -I docs/design/tools/tokens.py` | Every text pair at 4.5:1 or more in every mode |
| AC-3 | Documents are clean | markdownlint | 0 errors |
| AC-4 | No trademark or game art | release content check on the tree | Passes |
| AC-5 | Maintainer approval | `TASK-600` | Recorded with the date |
| AC-6 | Delivery 2 gates | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p reforgeon-app` | Exit code 0 |

## 14. Required evidence

The list of exported screens, the contrast report, the approval record, and for delivery 2 the test counts before and after.

## 15. Definition of done

Delivery 1: tasks `590` to `601` done and AC-1 to AC-5 pass. Delivery 2: tasks `602` to `605` done and AC-6 passes. Delivery 2 does not start before AC-5.

## 16. Risks

| Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| The design tool changed since the first gate | Medium | Medium | `TASK-591` first; pin the version in the document |
| The simple flow hides something a user needs when a build fails | Medium | High | Error states are designed as first-class screens (`TASK-594`) |
| The redesign drifts into a new visual direction | Medium | Medium | Scope: evolve B; the audit decides what changes |
| Design and EPIC-025 disagree on the flow | Low | High | `TASK-599` and `TASK-605` |

## 17. Stop conditions

Stop and report when: FigCraft cannot be driven headless; a screen needs a capability the toolkit does not have (record it with the toolkit version); the flow in `025-decisions.md` is contradicted by a design need; a real game asset would be needed.

## 18. Rollback

Delivery 1 is documents and token files: revert the commits. Delivery 2 reverts to the version 1 token values; no stored user data depends on it.

## 19. Parallelisation

Delivery 1 touches no crate and runs beside 028 and 029. Delivery 2 shares `crates/reforgeon-app/ui/` with EPIC-025's app tasks: it is integrated first.

## 20. Hand-off for review

UI review receives this epic, the documents and the exports. Review covers contrast, focus order, plain language and the absence of jargon on the main path. Approval of delivery 1 is the maintainer's.
