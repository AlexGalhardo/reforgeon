# Roadmap of REFORGEON

## Summary

- **Direction since 2026-11-28 ([ADR-0015](../adrs/0015-universal-platform-direction.md)):** REFORGEON is a universal recompilation platform by architecture. The work is ordered by milestones M-A to M-G (section 2.1): PlayStation 2 playable on Windows, then the in-game menu and the launcher update, then PlayStation 2 on Linux and macOS, then console-independent contracts, then PlayStation 2 as an Android build, then PlayStation Portable, then PlayStation Portable on the other targets.
- **Change of 2026-12-22:** the PlayStation 2 runtime is the own Rust engine ([SDD-060](../sdds/060-ps2-native-engine.md)) and the launcher is GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The work towards M-A is the bring-up of titles in that engine. EPIC-016, EPIC-025, EPIC-026, EPIC-032 to 034 (engine fork) and the Slint tasks of the interface epics are not to be dispatched as written; they await replanning.
- **Active queue before that change:** EPIC-028 (rename, alone and first), then EPIC-026 deliveries 0 and 1, EPIC-025, EPIC-030 and EPIC-029 towards M-A. Section 6.4 has the graph and what runs side by side. Epics 028 to 040 were planned on 2026-11-28. EPIC-030 delivery 1 is integrated and its screens are approved. The maintainer set a playable game (M-A) as the focus of `v0.8.0`; `v0.7.0` does not wait for it.
- **Deferred until M-A is done:** EPIC-012 (mods), EPIC-015 and EPIC-020 (rhythm title), EPIC-018 (accessibility and localisation), EPIC-019 (MCP server). EPIC-021 (runtime half) and EPIC-023 follow M-A directly.
- The bullets below and sections 2.2, 3 and 9 to 11 are the record of the plan up to `release/v0.6.0`.
- Record of the plan up to `release/v0.6.0`: ten numbered phases, twenty-six epics (thirty-nine with 028 to 040), what each depends on, what runs side by side, what blocks, and which epic delivers each requirement of the first release. One epic is one file of this folder (`NNN-<slug>.md`, format of `templates/epic.md`).
- The first release train is `release/v0.1.0`: milestone M1a, the vertical slice through the command line (identify, analyse, prepare the engine, build, run, report), with no GUI. Milestone M1b, the GUI import and build flow, is unblocked: the GUI design gate was resolved on 2026-11-28 (model B with model A as TV mode) and EPIC-008 is detailed and its delivery 1 is integrated, so `reforgeon-app` exists (`release/v0.5.0`).
- Wave A (parallel, disjoint crates): EPIC-002 `reforgeon-disc`, EPIC-003 `reforgeon-analysis`, EPIC-004 `reforgeon-engine`, EPIC-007 delivery 1 `reforgeon-core`, EPIC-005 delivery 1 `reforgeon-cli`. Wave B follows Wave A and has an internal order (section 6.2).
- Detailed epics: 001 (done), 002 to 009, 014 (008 detailed on 2026-11-28 after the GUI design gate). No summary-form epic remains (010 to 023 are all detailed; EPIC-023 launcher auto-update detailed on 2026-11-28, `TASK-430` to `TASK-449`; EPIC-020 detailed on 2026-11-28, `TASK-410` to `TASK-429`). EPIC-025 (simple build flow, `TASK-470` to `TASK-489`) and EPIC-026 (native engine, `TASK-490` to `TASK-529`) are draft plans of 2026-11-28; neither is started and both are `TODO`. The task blocks and their state are in section 5. EPIC-016 is also detailed from 2026-11-28 (`TASK-290` to `TASK-309`, twenty tasks of which five are manual, local-smoke or blocked).
- Statuses below follow the commits of `release/v0.6.0`, not reports. No platform is claimed as supported; "supported" means proven by a real test on that platform.

## 1. How the work runs

- Branches: `epic/NNN-description` from `release/v0.1.0`; one worktree per senior under `worktrees/`; only the orchestrator integrates and pushes. History is linear. Every commit ends with `Refs: EPIC-NNN TASK-NNN`.
- A senior reads the whole epic, checks that what the epic says about the code is still true (otherwise stops and reports), then works the tasks in order: test, code, verification command, commit. Three reasoned attempts without a solution is a stop condition, never a reason to weaken a test.
- Review is independent: the reviewer receives only the epic, its acceptance criteria and contracts, the diff and the final commit, and approves one specific commit. The orchestrator reruns the acceptance commands; a hand-off is a claim, not evidence.
- Status values: `TODO`, `IN PROGRESS (<agent>, <date>)`, `BLOCKED (<reason>)`, `DONE (<date>, <commits>)`. Only the orchestrator writes the status column, in the same commit that integrates the epic.
- Shared files: the root `Cargo.toml` is edited by no epic. `Cargo.lock` is changed only by `cargo` when an epic adds an allowed dependency to its own crate manifest; at integration the orchestrator resolves any `Cargo.lock` conflict by regenerating the file with `cargo build --workspace` and checks that every version equals the pin table of section 7. `docs/sdds/000-shared-definitions.md`, this roadmap and `CHANGELOG.md` are edited by the orchestrator only.
- Allowed dependencies (exact stable versions, no pre-release): `serde`, `serde_json`, `toml`, `clap`, `sha2`, `thiserror`, `ulid`, `chd`; dev-only `proptest`, `tempfile`. Anything else is a blocker.
- Tests use only synthetic, redistributable fixtures built in test code. No retail data. Agents never read the local-only folders. No task executes the third-party engine or downloads anything; the engine adapter is developed against a fake engine binary that prints the same stage lines.
- Commit budget: the release branch holds about 90 commits (verify the platform limit when cutting). The first release adds EPIC-002 to 007 to the foundation: 84 task commits plus integration commits, under the cap. EPIC-014 (13 commits) goes to the next train unless the count allows it.

## 2. Phases

### 2.1 Current direction: milestones M-A to M-G

Decided by ADR-0015. A milestone is reached only with the evidence named in its last column. A step starts when the one before it is done or blocked with a recorded reason; work in new crates with a disjoint file scope may start early when capacity is idle, but never takes priority over an earlier step.

| Milestone | Outcome | Epics | Evidence that closes it |
| --- | --- | --- | --- |
| M-A | One PlayStation 2 title playable on Windows through the launcher's simple flow | 028, 026 (deliveries 0 and 1), 025, 030, 029 | The maintainer's 15-minute play session with a controller, and a report at level C6 (`TASK-585`, `TASK-586`) |
| M-B | In-game menu works in games; the launcher updates itself when the user turns it on | 021 (runtime half), 023 | The acceptance criteria of both epics |
| M-C | PlayStation 2 builds and runs on Linux, then on macOS | 032, 033, 024 (phase 2) | A play session and a C6 report on each system (`TASK-655`, `TASK-675`) |
| M-D | Console-independent contracts: console registry, engine contract version 2 | 031 | A fake second console and a fake export target work end to end; an existing data directory migrates |
| M-E | PlayStation 2 exported as an Android package | 034 | First a measured go or no-go (`TASK-687`); after a go, a play session on the phone and a C6 report for `android-arm64` |
| M-F | One PlayStation Portable title playable on Windows | 035, 036, 037, 038 | A play session and a C6 report (`TASK-816`, `TASK-817`) |
| M-G | PlayStation Portable on Linux, macOS and Android | 039 | A play session and a C6 report per target |

No third console is planned; it needs a new ADR after M-F. A no-go in M-E is a recorded result: Android then starts with PlayStation Portable in M-G.

### 2.2 Previous phases (record up to `release/v0.6.0`)

These ten phases organised the work until 2026-11-28. They are superseded by section 2.1 and kept because the epic table and older documents refer to them.

| Phase | Name | Goal | Exit criteria | Epics |
| --- | --- | --- | --- | --- |
| 0 | Foundation and Research | Decisions, specifications, spike on an existing engine, buildable workspace | Workspace builds with gates green (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`); ADRs, PRDs and SDDs written; spike S1 published; this roadmap and the Wave A epics written | 001 |
| 1 | First Native Execution | M1 through an existing engine run as an external process: identify, analyse, prepare, build, run, report | Any title of the test set reaches gameplay (level C6, evidence recorded) through the project's own CLI on Windows 11 with the pinned engine; the report states level, engine reference and fallback fraction; the user's image is unchanged; `release/v0.1.0` integrated with the acceptance criteria of every epic passing | 002 to 008, 016 |
| 2 | Universal Launcher MVP | Milestones M2 to M5, each usable alone: library and settings, saves, cheats and patches, mods | M2: library with global and per-game settings and controller navigation; M3: saves management; M4: patches from user-supplied files, online lookup opt-in per game; M5: data mods and memory patches; accessibility requirements met on shipped screens | 009 to 013, 017 (partly), 018 |
| 3 | Compatibility Expansion | All six test titles measured, compatibility lab, fork fixes, Guitar Hero III investigation | Every title of the test set has a recorded level with evidence and either reaches C6 or has a documented blocker; per-title compatibility pages generated from stored reports; differential harness usable | 006 (extensions), 014, 015, 016 (fixes) |
| 4 | Rust Recompilation Infrastructure | Own Rust engine components, only behind the gate | The gate criteria (G1 to G8 of the architecture overview) approved as an ADR; a component replaces a mature one only after parity and a measured gain | none yet |
| 5 | Modern Runtime | Long-term renderer and runtime improvements | Renderer decision ADR after measurement of the frame-time split; measured gains on the test set | none yet |
| 6 | Modding and Extensions | Function hooks, plugins, MCP server | Plugin model ADR accepted; plugin permission model tested; MCP server is a thin wrapper over the same core API | 012 (hooks and plugins), 019 |
| 7 | Guitar Hero III Extension | Rhythm-title extension independent of the core | Extension runs without changes to universal crates; data policy respected | 020 |
| 8 | Advanced Compatibility and Optimization | Stability and performance | Level C7 evidenced on the titles that reached C6; performance budgets met and measured | none yet |
| 9 | Public Platform | Public name (REFORGEON, chosen 2026-11-28), distribution, updates, public compatibility database | Name reviewed for trademark and legal issues; installer and update flow decided and tested; compatibility database policy decided | 017, 023 |

Phases 0 and 1 are the only ones with scheduled epics. Epics are added to later phases when the previous phase is done or blocked.

## 3. Milestones

| Milestone | Content | Release train | Epics |
| --- | --- | --- | --- |
| M1a | Vertical slice from the CLI: identify, analyse, library, engine, build, run, report, config, doctor; God of War II as the reference title | `release/v0.1.0` | 001 to 007 (and 016 for the real pin) |
| M1b | GUI import and build flow over the same core | `release/v0.4.0` (planned) | 008 delivery 1 (model B desktop shell); the A TV mode is delivery 2 |
| M2 | Library and settings (global and per game), controller navigation, accessibility | planned `v0.3.0` | 009, 013, 018 |
| M3 | Saves management | planned `v0.4.0` | 010 |
| M4 | Cheats and patches from user-supplied files | planned `v0.5.0` | 011 |
| M5 | Mods: data replacement and memory patches | planned `v0.6.0` | 012 |

Release numbers after `v0.1.0` are planning labels, not commitments. A requirement marked M1 in `docs/prds/traceability.md` whose epic list includes EPIC-008 is split: the command-line part belongs to M1a and the GUI part to M1b.

## 4. Epic table

Owner roles follow the senior profiles of the agent workflow. Sizes: S up to one day, M up to three days, L up to one week. Priorities: P0 critical path of the first release, P1 needed for the first release or its acceptance, P2 and P3 later.

| ID | Name | Phase | Milestone | Priority | Size | Owner role | Depends on | Crates touched | Status | Target release |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [EPIC-001](001-workspace-foundation.md) | Workspace foundation | 0 | M1a | P0 | M | Rust systems | none | all five crates (scaffold) | DONE | v0.1.0 |
| [EPIC-002](002-disc-identification.md) | Disc identification | 1 | M1a | P0 | L | Rust systems | 001 | `reforgeon-disc` | DONE (2026-11-28, `006dffa` to `620460b`) | v0.1.0 |
| [EPIC-003](003-executable-analysis.md) | Executable analysis | 1 | M1a | P1 | L | Rust systems | 001 | `reforgeon-analysis` | DONE (2026-11-28, `47e8245` to `65025b9`) | v0.1.0 |
| [EPIC-004](004-engine-adapter.md) | Engine adapter and toolchain | 1 | M1a | P0 | L | Rust systems | 001 | `reforgeon-engine` | DONE (2026-11-28, `b159a7e` to `2241f6c`) | v0.1.0 |
| [EPIC-005](005-cli.md) | Command-line interface | 1 | M1a | P0 | M | Rust systems | 001; delivery 2: 007 delivery 2, 006 | `reforgeon-cli` | DONE (delivery 1 integrated 2026-11-28, `848d778` to `01ec224`; delivery 2 `42d44b4` to `7e50d91` and `93ac2c8` to `b31a74f`) | v0.1.0 |
| [EPIC-006](006-compatibility-report.md) | Compatibility report | 1 | M1a | P1 | M | Rust systems | 007 delivery 2 | `reforgeon-core` (report module) | DONE (2026-11-28, `7979c1d` to `611a861`) | v0.1.0 |
| [EPIC-007](007-library-store-and-jobs.md) | Library store and jobs | 1 | M1a | P0 | L | Rust systems | 001; delivery 2: 002, 003, 004 | `reforgeon-core` | DONE (2026-11-28; delivery 1 `af61542` to `975c164`, delivery 2 `0361c96` to `cbb8f17`) | v0.1.0 |
| [EPIC-008](008-gui-shell-import-build-flow.md) | GUI shell with import and build flow | 1 | M1b | P0 for M1b | L | Slint UI | 005, 006, 007, GUI design gate | `reforgeon-app` (new) | DELIVERY 1 DONE (`release/v0.5.0`, `TASK-210` to `TASK-226`); `TASK-227` to `TASK-229` and the TV mode (delivery 2) are open | v0.4.0 |
| [EPIC-009](009-settings.md) | Settings | 2 | M2 | P1 | M | Rust systems, Slint UI | 007, 004, 005; GUI parts 008 | core, cli (app after the GUI gate) | DONE for the library and CLI parts (2026-11-28, `release/v0.2.0`, `c143ab8` to `523886a`); TASK-204 to TASK-209 blocked (D-033, SDD-030 O-10, GUI) | v0.2.0 (library and CLI); GUI later |
| [EPIC-010](010-saves.md) | Saves | 2 | M3 | P2 | M | Rust systems | 007, 004, 005 | core, cli | DONE for the core and CLI parts (`release/v0.6.0`, `TASK-150` to `TASK-167`, `fb90fc6` to `254958f`, later fixes up to `63d2e76`; the plan has no app task; no save was checked on a real engine run) | v0.6.0 |
| [EPIC-011](011-cheats-and-patches.md) | Cheats and patches | 2 | M4 | P2 | L | Rust systems | 007, 004, 005 | core, cli | DONE for the core and CLI parts (2026-11-28, `release/v0.4.0`, `d3877c3` to `749c790`; GUI, engine consumption and online provider stay blocked: B-1 to B-8 of the plan) | v0.4.0 |
| [EPIC-012](012-mods.md) | Mods | 2 and 6 | M5 | P3 | L | Rust systems, security | 007, 011, 010, 004; real engine application needs 016 | core, engine, cli | DEFERRED until M-A is done (ADR-0015, 2026-11-28). Before: TODO (detailed plan reviewed and finalized by specialist-security 2026-11-28, `TASK-230` to `TASK-247`; archive install, plugins and hooks, real-engine application blocked; not scheduled) | v0.6.0 |
| [EPIC-013](013-input-and-controller-navigation.md) | Input and controller navigation | 2 | M2 | P2 | L | Slint UI and input, Rust systems | 008 delivery 1, 009, 004, 005; linked 021, 018 | `reforgeon-app`, core (profiles, keys, recording format), cli (`input` commands), engine tests | PARTLY DONE (`release/v0.6.0`, app part only: `TASK-250` to `TASK-255`, `262`, `264`, `265`, `57bb151` to `d501c5a`; the shell navigates by pad events through a fake pad, there is no real controller support; `TASK-256` to `TASK-261`, `263` and `266` to `269` are open; the gamepad adapter waits for owner question Q-1) | v0.6.0 (app part); the rest not assigned |
| [EPIC-014](014-oracle-and-differential-harness.md) | Oracle and differential test harness | 3 | none | P2 | M | Rust systems | 001 | `reforgeon-oracle` (new) | DONE (2026-11-28, `release/v0.2.0`, `da613a8` to `63d8225`, `d33e9e3`) | v0.2.0 (v0.1.0 if the commit cap allows) |
| [EPIC-015](015-gh3-runtime-investigation.md) | Guitar Hero III runtime investigation | 3 | none | P2 | L | Runtime | 004, 006, 014, 016 | core, engine, oracle, cli (the fork is outside the workspace) | DEFERRED until M-A is done (ADR-0015, 2026-11-28). Before: TODO (detailed plan 2026-11-28, `TASK-270` to `TASK-289`; `270` to `283` startable on the fake engine; `284` to `289` are manual sessions for the owner, BLOCKED on B-1 and the disc smoke check) | not assigned |
| [EPIC-016](016-engine-fork-maintenance-and-attribution.md) | Engine fork maintenance and attribution | 1 and 3 | M1a (pin) | P1 | M | Platform, C++ | maintainer decisions | fork repository, notices | PIN DONE (`release/v0.5.0`, `TASK-290` to `TASK-307`: the fork snapshot is pinned and a real `engine prepare` passed on Windows without a disc); `TASK-308` is a manual owner session; `TASK-309` waits for the review of the fork branches after they are pushed | before the v0.1.0 smoke check |
| [EPIC-017](017-distribution-and-installer.md) | Distribution and installer | 9 (parts earlier) | M2, phase 9 | P3 | L | Platform | 008, 016 | packaging, `tools/release/`, workflows, no crate | PARTLY DONE (`release/v0.5.0`, `TASK-310` to `TASK-322`; `release/v0.6.0`, `TASK-324`, `6d3cca8` to `719ab32`: the per-user installer is built and tested only on the GitHub runner, never on a real Windows machine; `TASK-328` replaced by EPIC-023 `TASK-430`); `TASK-323` is open; `TASK-325` and `TASK-326` are manual | v0.5.0 (checks and portable archive, planned); installer at phase 9; updates in EPIC-023 |
| [EPIC-018](018-accessibility-and-localisation.md) | Accessibility and localisation | 2 | M2 | P2 | L | Slint UI and UX | 008 delivery 1, 009, 013; linked 021, 020 | `reforgeon-app`, core (three keys) | DEFERRED until M-A is done (ADR-0015, 2026-11-28). Before: TODO (detailed plan, reviewed by specialist-ui; startable after EPIC-008 delivery 1, EPIC-013 `TASK-255` and the SDD-000 additions; owner questions Q-2 and Q-3 open, only for the `.po` reader and the extraction tool) | v0.5.0 (planned) |
| [EPIC-019](019-mcp-server.md) | MCP server | 6 | phase 6 | P3 | L | Rust systems | 005, 007, 006; `rmcp` and `tokio` approved (D-038, 2026-11-28); 011 for `library_add` (`reforgeon_core::user_path::screen`) | `reforgeon-mcp` (new), narrow edits to core and cli | DEFERRED until M-A is done (ADR-0015, 2026-11-28). Before: TODO (detailed plan reviewed and finalized by specialist-security 2026-11-28, `TASK-350` to `TASK-365`; not scheduled before the GUI, D-038) | not assigned |
| [EPIC-020](020-gh3-extension.md) | Guitar Hero III extension | 7 | phase 7 | P3 | L | Runtime, UI | 015, 012, 008; linked 009, 018, 021 | extension (`extensions/gh3/`, outside the core workspace) | DEFERRED until M-A is done (ADR-0015, 2026-11-28); integrated code stays. Before: PARTLY DONE (`release/v0.5.0`, `TASK-410` to `TASK-415`, `420`, `423` to `425`); `416` to `419` wait for precondition P-1, the rest as in the plan | not assigned |
| [EPIC-021](021-in-game-menu.md) | In-game menu (F1 overlay) | 2 and 5 | after M2 | P2 | L | Rust systems (launcher half), runtime and C++ (runtime half) | 009, 004, 005, 007; runtime half 016 (B-1); linked 013, 018, 008 | core, engine (request, fake engine), cli tests; fork repository (runtime half) | PARTLY DONE (`release/v0.6.0`, launcher half only: `TASK-370` to `TASK-384`; the menu does not open in games and its 29 settings are not applied yet; runtime half `TASK-385` to `TASK-389` BLOCKED on B-1) | v0.6.0 (launcher half); runtime half not assigned |
| [EPIC-022](022-website.md) | Project website (landing page and documentation) | cross-cutting | none | P2 | M | Documentation | none | none (`site/`, workflows) | DONE (2026-11-28, `release/v0.4.0`; site live at <https://alexgalhardo.github.io/reforgeon/> since the rename of 2026-11-28; it was at `.../PS2-REFORGE/` before; landing redesign, changelog page and the rename, `TASK-405` to `TASK-409`, in `release/v0.6.0`) | v0.5.0 (planned) |
| [EPIC-023](023-launcher-auto-update.md) | Launcher auto-update | 9 | phase 9 | P3 | L | Runtime and platform; Slint UI for the two app tasks | 008 delivery 1 (app tasks), 009, 004, 007; 017 `TASK-321` (sign job); supersedes 017 Q-5 and Q-6 | `reforgeon-core` (update module), `reforgeon-engine` (HTTPS fetch helper), `reforgeon-app`, `tools/release/`, `release.yml`; `minisign-verify` approved for core | PARTLY DONE (`release/v0.6.0`: only `TASK-430`, ADR-0012 and the update design, `09fc0e6`, and `TASK-447`, the manifest and the update key file check, `8a5fe47` to `6a84cf8`; the update module, the app tasks and the key ceremony do not exist; detailed plan 2026-11-28, owner questions Q-1 to Q-9 closed as recommended, `TASK-430` to `TASK-449`; `431` to `444` startable, `445` and `446` after EPIC-008 delivery 1, `448` after 017 `TASK-321`, `449` manual owner session; default off, offline wins) | not assigned (planned after v0.5.0) |
| [EPIC-024](024-macos-support.md) | A download for every system and architecture (macOS Apple Silicon first) | 9 (CI earlier) | after `v0.6.0` M1 session | P2 | M | Platform and infrastructure | 017 (`tools/release`), 008 (app); takes over 017 `TASK-329` (Linux and macOS packages) | none in delivery 1 (CI jobs, new files in `tools/release/`, `docs/release/`); crate patches routed to 004 and 008 owners | PARTLY DONE (`release/v0.6.0`, delivery 1 only, `TASK-450` to `TASK-464`, `7d91ed7` to `01cda9b`; delivery 1: plan, six-target assessment, deployment target, Mach-O/PE/ELF checkers, native CI jobs for the five new targets, three packagers with content checks, M1 checklist; phase 2 `TASK-465` and `TASK-466` waits for other agents; every new target is "experimental, untested on real hardware", never "supported") | `v0.6.0` |
| [EPIC-025](025-simple-build-flow.md) | Simple build flow in the launcher | 2 | M1b follow-up (planning label) | P1 | L | Rust systems (core and CLI), Slint UI and input (app) | 004, 005, 007, 008 delivery 1, 009, 010, 016; 021 (launcher half, integrated); 013 (app files free); EPIC-023 no longer blocks it (it comes after M-A); linked 018, 022, 024, 026 | `reforgeon-core` and `reforgeon-cli` (`TASK-471` to `TASK-479`), then `reforgeon-app` (`TASK-480` to `TASK-488`); `TASK-470` touches no crate | TODO (draft plan 2026-11-28, reviewed; nothing implemented; `TASK-470` is a synthetic smoke check startable now; the launcher half of EPIC-021 and the app part of EPIC-013 are integrated; the core part can start; EPIC-023 comes after M-A and is rebased onto it; the app part waits for the core part; the maintainer's open decision D-15 applies only if `TASK-470` fails) | v0.7.0 (planning label) |
| [EPIC-026](026-native-engine.md) | Native engine | engine maintenance, then 4 | none | P1 for deliveries 0 and 1 | set per task | Compiler and runtime, separate specialist review | deliveries 0 and 1: ADR-0014, ADR-0001, ADR-0003, notice work of 016; independent of 025 | none in deliveries 0 and 1; delivery 2: `reforgeon-engine`, then `reforgeon-core` | TODO (draft plan 2026-11-28, reviewed; nothing implemented; maintainer decisions 1 to 3 answered on 2026-11-28 (one import commit, see `026-decisions.md`); ADR-0014 is Accepted and ADR-0013 is accepted in part; the project licence has not changed and no PCSX2 code is ported) | not assigned |
| [EPIC-028](028-rename-to-reforgeon.md) | Rename technical identifiers to reforgeon | M-A | M-A | P0 | M | Platform and infrastructure | an empty queue | all crates, `extensions/gh3`, `tools/`, workflows, `site/`, `docs/` | `TASK-550` to `566` integrated; `TASK-567` is open and belongs to the maintainer | `v0.7.0` |
| [EPIC-029](029-first-playable-ps2-title.md) | First playable PlayStation 2 title on Windows | M-A | M-A | P0 | L | Runtime and hardware; Rust systems | 028; 025 for the play session; 016; 026 deliveries 0 and 1 only if an engine fix is needed | core, engine, cli, app (narrow), engine source | TODO (planned 2026-11-28) | the release that follows EPIC-025 |
| [EPIC-030](030-launcher-ui-redesign.md) | Launcher redesign in FigCraft, evolving model B | M-A | M-A | P1 | M | Slint UI and UX | 008 delivery 1, the plan of 025; 028 for delivery 2 | delivery 1: none (`docs/design/`); delivery 2: `reforgeon-app` tokens and components | Delivery 1 integrated and its screens approved on 2026-11-28; delivery 2 TODO | with EPIC-025 |
| [EPIC-031](031-console-registry-and-engine-contract-v2.md) | Console registry and engine contract version 2 | M-D | M-D | P1 | L | Rust systems; compiler and recompilation | 028, 029; 026 delivery 1 for the engine-side emitter | disc, analysis, engine, core, cli, app; `engine/` | TODO (planned 2026-11-28) | after M-C |
| [EPIC-032](032-ps2-engine-on-linux.md) | PlayStation 2 engine on Linux | M-C | M-C | P1 | M | Platform and infrastructure | 029, 028, 024 delivery 1 | engine, core (doctor), `tools/release/`, workflows | TODO (planned 2026-11-28) | after M-B |
| [EPIC-033](033-ps2-engine-on-macos.md) | PlayStation 2 engine on macOS (Apple Silicon) | M-C | M-C | P1 | M to L | Platform and infrastructure | 032 through `TASK-646`, 029, 024 | engine, core (doctor), `tools/release/macos/`, workflows, engine source | TODO (planned 2026-11-28; maintainer question Q-1 on notarisation open) | after EPIC-032 |
| [EPIC-034](034-android-export-ps2.md) | Android export for PlayStation 2 | M-E | M-E | P1 | L, uncertain | Platform and infrastructure; runtime | M-C, 031 delivery 2, 026 delivery 1 | engine, core, cli, app (narrow), `engine/`, `platforms/android/` | TODO (planned 2026-11-28; starts with a measured go or no-go) | not assigned |
| [EPIC-035](035-psp-disc-identity-and-decryption.md) | PlayStation Portable disc images, identity and decryption | M-F | M-F | P2 | M | Rust systems; security review mandatory | 031 delivery 1, 028 | disc (new modules), new `reforgeon-psp-crypto`, core | TODO (planned 2026-11-28; may start early when capacity is idle) | not assigned |
| [EPIC-036](036-mips-recompilation-kit.md) | MIPS recompilation kit in Rust (Allegrex first) | M-F | M-F | P2 | L | Compiler and recompilation | 028; 035 for the end-to-end test | new `reforgeon-mips`, `reforgeon-recomp`, `reforgeon-interp` | TODO (planned 2026-11-28; may start early when capacity is idle) | not assigned |
| [EPIC-037](037-psp-runtime-and-host.md) | PlayStation Portable runtime: system services and host layer | M-F | M-F | P2 | L | Runtime and hardware; platform | 031, 035, 036; ADR-0006 Proposed part accepted | new `reforgeon-psp-runtime`, `reforgeon-host-sdl`, `reforgeon-psp-runner`, `reforgeon-psp-engine`; oracle; core registration | TODO (planned 2026-11-28) | not assigned |
| [EPIC-038](038-psp-graphics-and-audio.md) | PlayStation Portable graphics, audio and the first playable title | M-F | M-F | P2 | L, uncertain | Runtime and hardware; platform | 037 | new `reforgeon-psp-ge`, `reforgeon-host-ffmpeg`; PSP runtime and runner | TODO (planned 2026-11-28) | not assigned |
| [EPIC-039](039-psp-on-linux-macos-android.md) | PlayStation Portable on Linux, macOS and Android | M-G | M-G | P2 | L | Platform and infrastructure; runtime | 038, 032, 033, 034 (or its no-go record) | PSP engine adapter, the two FFI crates, PSP runtime, `platforms/android/`, `tools/release/`, workflows | TODO (planned 2026-11-28) | not assigned |
| [EPIC-040](040-launcher-feedback.md) | Launcher feedback of v0.6.0 | M-A | M-A | P1 | M | Slint UI; Rust systems | 028; delivery 2 also 025 core and 030 delivery 2 | `reforgeon-app`, `run_utility` in `reforgeon-engine`, `tools/release/`; delivery 2: core, cli, app | TODO (planned 2026-11-28 from the maintainer's manual test; delivery 1 is started by `senior-d`; the name rule of delivery 2 is the orchestrator's reading and waits for the maintainer) | delivery 1 in `v0.7.0` |

EPIC-005 and EPIC-007 are delivered in two parts each (section 6) and keep one epic number, one branch name per delivery, and one status that becomes DONE when the second part is integrated.

## 5. Task identifier blocks

Task identifiers are globally unique and never reused.

| Epic | Block | Used | Tasks |
| --- | --- | --- | --- |
| 001 | `TASK-001` to `TASK-009` | 9 | done |
| 002 | `TASK-010` to `TASK-029` | 15 (`010` to `024`) | Wave A |
| 003 | `TASK-030` to `TASK-049` | 15 (`030` to `044`) | Wave A |
| 004 | `TASK-050` to `TASK-069` | 15 (`050` to `064`) | Wave A |
| 005 | `TASK-070` to `TASK-089` | 14 (`070` to `083`) | `070` to `079` Wave A; `080` and `081` B2; `082` and `083` B3 |
| 006 | `TASK-090` to `TASK-099` | 10 | Wave B2 |
| 007 | `TASK-100` to `TASK-119` | 15 (`100` to `114`) | `100` to `111` Wave A; `112` to `114` B1 |
| 014 | `TASK-120` to `TASK-139` | 13 (`120` to `132`) | integrated in `release/v0.2.0` |
| 010 | `TASK-150` to `TASK-169` | 18 (`150` to `167`); `168` and `169` spare | core and CLI parts integrated in `release/v0.6.0` |
| 011 | `TASK-170` to `TASK-189` | 16 (`170` to `185`); `186` to `189` reserved | detailed plan, approved; core and CLI parts integrated in `release/v0.4.0` |
| 009 | `TASK-190` to `TASK-209` | 14 (`190` to `203`); `204` to `209` reserved, blocked | integrated in `release/v0.2.0` |
| 008 | `TASK-210` to `TASK-229` | 17 (`210` to `226`); `227` to `229` reserved, waiting | delivery 1; delivery 2 (TV mode) takes the next free block when detailed |
| 012 | `TASK-230` to `TASK-249` | 18 (`230` to `247`); `248` and `249` reserved, blocked | detailed plan; `v0.6.0` train |
| 015 | `TASK-270` to `TASK-289` | 20 (all) | `270` to `283` startable (synthetic data, fake engine); `284` to `289` manual sessions for the owner, BLOCKED on B-1 and the disc smoke check |
| 016 | `TASK-290` to `TASK-309` | 20 (all) | `290`, `292` to `305` automated or document tasks, `291` and `309` orchestrator push steps, `306` and `307` local smokes, `308` owner-only disc smoke |
| 017 | `TASK-310` to `TASK-329` | 19 (`310` to `328`); `329` reserved | `310` to `322` and `328` startable; `324` after `310` (Inno Setup re-verified), `326` after `324`; `323` waits for B-1; `327` deferred (no offline installer, Q-2); `325` is a manual session on Windows 11; Q-1 to Q-8 closed 2026-11-28 |
| 019 | `TASK-350` to `TASK-369` | 16 (`350` to `365`) | detailed plan; after the GUI gate |
| 020 | `TASK-410` to `TASK-429` | 20 (all) | moved from `TASK-390` to `TASK-409`, which EPIC-022 (website) uses; `410` to `425` startable (`416` to `419` after P-1, `421`, `422`, `424` after their dependencies), `426` and `428` BLOCKED reserved, `427` and `429` manual |
| 021 | `TASK-370` to `TASK-389` | 20 (all) | `370` to `384` launcher half, integrated in `release/v0.6.0`; `385` to `389` runtime half, BLOCKED on B-1 |
| 013 | `TASK-250` to `TASK-269` | 20 (all) | `250` to `255`, `262`, `264`, `265` (app part) integrated in `release/v0.6.0`; `256` to `260`, `267`, `268`, `269` (CLI commands) startable; `261` waited for EPIC-021, whose launcher half is now integrated; `263`, `266` wait for the gamepad crate decision (Q-1); the real-hardware checklist has no task id |
| 018 | `TASK-330` to `TASK-349` | 19 (`330` to `348`); `349` reserved | `330` to `343`, `345` and `348` startable; `344` waited for EPIC-021, whose launcher half is now integrated; `346` and `347` are manual sessions on Windows 11 |
| 022 | `TASK-390` to `TASK-409` | 20 (all) | all delivered (`release/v0.4.0` and `release/v0.6.0`); `401` to `404` logo, favicon, repository links, README; `405` to `409` landing redesign, changelog page |
| 023 | `TASK-430` to `TASK-449` | 20 (all) | `430` and `447` integrated in `release/v0.6.0`; `431` to `444` startable (`431` before `436`, `433` and `434` before `440`); `445`, `446` after EPIC-008 delivery 1; `448` after EPIC-017 `TASK-321`; `449` manual (key ceremony, then rehearsal on two signed releases) |
| 024 | `TASK-450` to `TASK-469` | 20 (all) | `450` to `464` integrated in `release/v0.6.0`; `465` and `466` phase 2 (wiring after the installer branch, crate patches); `467` manual (owner, M1 session first); `468` BLOCKED (Apple Developer account, Q-1); `469` reserved (the engine on other platforms) |
| 025 | `TASK-470` to `TASK-489` | 20 (all) | `470` smoke check with a synthetic ELF, no crate; `471` to `479` core and CLI; `480` to `488` app; `489` manual (the maintainer's machine); `EPIC-027` (one-file pack, from `TASK-530`) is a planning label only and has no row |
| 026 | `TASK-490` to `TASK-529` | 40 (all) | deliveries 0 and 1 first (source and notice preparation, import, repeatable build and test commands); later deliveries (licence switch, security and measurements, PCSX2 pilots) each need their own approval |
| 027 | `TASK-530` to `TASK-549` | none yet | planning label of the one-file pack (EPIC-025 section 6.12); no plan file |
| 028 | `TASK-550` to `TASK-569` | 18 (`550` to `567`); `568`, `569` spare | all startable when the queue is empty; `567` is the maintainer's manual check |
| 029 | `TASK-570` to `TASK-589` | 17 (`570` to `586`); `587` to `589` reserved for findings | `571` to `577` do not need EPIC-025; `570` is the same work as `TASK-471` of EPIC-025 and only verifies it; `585` is the maintainer's play session |
| 030 | `TASK-590` to `TASK-609` | 16 (`590` to `605`); `606` to `609` spare | `590` to `601` design; `600` is the maintainer's approval; `602` to `605` Slint, after approval |
| 031 | `TASK-610` to `TASK-639` | 21 (`610` to `630`); `631` to `639` reserved | `610` to `619` delivery 1; `620` to `630` delivery 2; `628`, `629` wait for the engine import |
| 032 | `TASK-640` to `TASK-659` | 17 (`640` to `656`); `657` to `659` spare | `655` is the maintainer's play session on Linux |
| 033 | `TASK-660` to `TASK-679` | 17 (`660` to `676`); `677` to `679` spare | `665` manual experiment on a Mac; `673` only if Q-1 is "yes"; `675` play session |
| 034 | `TASK-680` to `TASK-709` | 26 (`680` to `705`); `706` to `709` spare | `680` to `687` go or no-go; `688` to `705` only after a go |
| 035 | `TASK-710` to `TASK-729` | 17 (`710` to `726`); `727` to `729` spare | `711` is a dependency request that can stop the epic |
| 036 | `TASK-730` to `TASK-759` | 23 (`730` to `752`); `753` to `759` reserved | `730` to `741` delivery 1; `742` to `752` delivery 2 |
| 037 | `TASK-760` to `TASK-789` | 26 (`760` to `785`); `786` to `789` reserved | three deliveries: kernel, host, engine |
| 038 | `TASK-790` to `TASK-819` | 28 (`790` to `817`); `818`, `819` spare | three deliveries: software, hardware, audio and media; `816` play session |
| 039 | `TASK-820` to `TASK-839` | 19 (`820` to `838`); `839` spare | three deliveries, one per target |
| 040 | `TASK-840` to `TASK-859` | 13 (`840` to `843`, `845` to `853`); `844` dropped and never reused; `854` to `859` spare | `840` to `843` delivery 1; `845` to `851` and `853` delivery 2; `852` is the maintainer's check |

## 6. Dependencies, critical path and parallelism

### 6.1 Dependency graph

```mermaid
flowchart TD
    E001[EPIC-001 foundation DONE]
    E002[EPIC-002 disc]
    E003[EPIC-003 analysis]
    E004[EPIC-004 engine adapter]
    E007A[EPIC-007 delivery 1 core foundation]
    E005A[EPIC-005 delivery 1 CLI infrastructure]
    E007B[EPIC-007 delivery 2 core orchestration]
    E005B["EPIC-005 delivery 2: CLI wiring, identify to run, config, doctor"]
    E006[EPIC-006 compatibility report]
    E005C[EPIC-005 report wiring and end-to-end matrix]
    E014[EPIC-014 oracle harness]
    E016[EPIC-016 fork pin and attribution]
    SMOKE["v0.1.0 acceptance smoke check, maintainers machine"]
    GATE{{"GUI design gate"}}
    E008[EPIC-008 GUI shell, M1b]
    E009[EPIC-009 settings]
    E013[EPIC-013 input]
    E018[EPIC-018 accessibility]
    E010[EPIC-010 saves]
    E011[EPIC-011 patches]
    E012[EPIC-012 mods]
    E015[EPIC-015 GH3 investigation]
    E020[EPIC-020 GH3 extension]
    E017[EPIC-017 distribution]
    E019[EPIC-019 MCP]
    E021[EPIC-021 in-game menu]
    E023[EPIC-023 launcher auto-update]
    E025[EPIC-025 simple build flow]
    E026[EPIC-026 native engine]

    E001 --> E002 & E003 & E004 & E007A & E005A & E014
    E002 & E003 & E004 & E007A --> E007B
    E007B --> E006
    E007B & E005A --> E005B
    E005B & E006 --> E005C
    E005C --> SMOKE
    E016 --> SMOKE
    E005C & E006 & E007B & GATE --> E008
    E008 --> E009 --> E013 --> E018
    E007B --> E010 & E011
    E011 --> E012
    E010 --> E012
    E004 & E006 & E014 & E016 --> E015
    E015 & E012 & E008 --> E020
    E008 & E016 --> E017
    E008 & E009 & E017 --> E023
    E004 -.HTTPS fetch and extractor reuse.-> E023
    E005C & E007B --> E019
    E009 & E004 --> E021
    E016 -.runtime half.-> E021
    E013 & E018 -.linked.- E021
    E004 & E005C & E007B & E008 & E009 & E010 & E016 --> E025
    E013 --> E025
    E016 -.notice work.-> E026
    E025 -.independent.- E026
```

### 6.2 Parallelism plan

**Wave A (first autonomous session, five seniors in parallel, disjoint crates).** Each senior works in its own worktree and branch from `release/v0.1.0`. Nobody edits another epic's crate, the root `Cargo.toml`, or any shared document.

| Senior | Epic | Branch | Worktree | File scope |
| --- | --- | --- | --- | --- |
| `senior-a` | EPIC-002 disc identification | `epic/002-disc-identification` | `worktrees/senior-a` | `crates/reforgeon-disc/` |
| `senior-b` | EPIC-003 executable analysis | `epic/003-executable-analysis` | `worktrees/senior-b` | `crates/reforgeon-analysis/` |
| `senior-c` | EPIC-004 engine adapter and toolchain | `epic/004-engine-adapter` | `worktrees/senior-c` | `crates/reforgeon-engine/` |
| `senior-d` | EPIC-007 delivery 1 core foundation | `epic/007-library-store-and-jobs` | `worktrees/senior-d` | `crates/reforgeon-core/` |
| `senior-e` | EPIC-005 delivery 1 CLI infrastructure | `epic/005-cli-infrastructure` | `worktrees/senior-e` | `crates/reforgeon-cli/` |

The assignment of names to epics is a recommendation; the orchestrator may swap it. EPIC-005 delivery 1 is restricted to infrastructure that needs no new API of the other crates: complete argument parsing, the human and JSON output layer, the event writer, exit-status handling, `config` and `doctor` handlers behind a `Backend` trait, and `--data-dir`, `--offline` and `REFORGEON_LOG` resolution. EPIC-007 delivery 1 stops before identify, analyze, engine, build and run. Why the five can run together: each crate uses from the others only what already exists (`GameId` from `reforgeon-disc`, kept stable by EPIC-002); every new cross-crate name is introduced in Wave B.

Recommended integration order at the end of Wave A (each branch rebased on the release branch, one at a time, gates rerun after each): EPIC-003, EPIC-002, EPIC-004, EPIC-005 delivery 1, EPIC-007 delivery 1. Review runs per branch before integration.

**Wave B (after Wave A is integrated).** Wiring needs the Wave A contracts, and two of its pieces share a crate, so it has an internal order.

| Step | Epic and tasks | Crate | May run with |
| --- | --- | --- | --- |
| B1 | EPIC-007 delivery 2: `TASK-112` to `TASK-114` (identify, library add, analyze, engine service, build and run jobs, orphan recovery) | `reforgeon-core` | EPIC-014 |
| B2 | EPIC-006 compatibility report (`TASK-090` to `TASK-099`) and EPIC-005 delivery 2 first part: wiring of `identify`, `analyze`, `library`, `engine`, `build`, `run`, `config`, `doctor` (`TASK-080`, `TASK-081`) | `reforgeon-core` report module, `reforgeon-cli` | each other (disjoint crates) |
| B3 | EPIC-005 delivery 2 second part: `report` wiring, removal of the interim marker, exit-code matrix and goldens (`TASK-082`, `TASK-083`) | `reforgeon-cli` | nothing |
| spare | EPIC-014 oracle harness | `reforgeon-oracle` (new) | any step with a free slot |

Never two agents in the same crate at the same time: EPIC-006 and EPIC-007 both touch `reforgeon-core`, hence B1 before B2.

**After Wave B.** Release acceptance on `release/v0.1.0` (section 9). Then M1b waits for the GUI design gate; phase 2 epics are detailed when their dependencies are integrated.

### 6.3 Critical path

`EPIC-001` then, in parallel, EPIC-004 (largest Wave A epic), EPIC-002 and EPIC-007 delivery 1, then EPIC-007 delivery 2, then EPIC-006, then EPIC-005 report wiring and the matrix, then the acceptance smoke check, which also needs the pin from EPIC-016. The longest chain through code is 004 and 002 and 003 into 007 delivery 2 into 006 into 005 delivery 2. EPIC-016 is the longest chain overall because it depends on maintainer decisions, not on agents.

### 6.4 Queue of the current direction

Sections 6.1 to 6.3 describe the first release train and are a record. This section is the queue since 2026-11-28.

```mermaid
flowchart LR
    E028[028 rename] --> E026[026 engine import<br/>deliveries 0 and 1]
    E028 --> E025[025 simple build flow]
    E028 --> E029[029 first playable title]
    E030[030 redesign, delivery 1] --> E025
    E028 --> E040[040 launcher feedback]
    E040 -. delivery 1 before .-> E030b[030 delivery 2]
    E025 -. core tasks before delivery 2 .-> E040
    E025 --> E029
    E026 -. engine fixes .-> E029
    E029 --> MA((M-A))
    MA --> E021[021 in-game menu, runtime half]
    MA --> E023[023 auto-update]
    MA --> E032[032 Linux]
    E032 --> E033[033 macOS]
    E021 --> MB((M-B))
    E023 --> MB
    E033 --> MC((M-C))
    MA --> E031[031 registry and contract v2]
    E026 --> E031
    E031 --> MD((M-D))
    MC --> E034[034 Android export, PlayStation 2]
    MD --> E034
    E034 --> ME((M-E))
    E031 --> E035[035 PSP disc and keys]
    E028 --> E036[036 MIPS kit]
    E035 --> E037[037 PSP runtime]
    E036 --> E037
    E037 --> E038[038 PSP graphics and audio]
    E038 --> MF((M-F))
    MF --> E039[039 PSP other targets]
    E034 -. pipeline or no-go .-> E039
    E039 --> MG((M-G))
```

| Step | Runs side by side | Must be sequenced | Why |
| --- | --- | --- | --- |
| Start | 028 alone; 030 delivery 1 (documents only) | everything else waits for 028 | The rename touches every file |
| Towards M-A | 026 deliveries 0 and 1 (engine repository and `engine/`), 025 core tasks, 029 tasks `571` to `573`, 040 delivery 1 (app, `run_utility`, release tools) | 025 app tasks after 030 delivery 2; 040 delivery 1 before 030 delivery 2, 040 delivery 2 after the 025 core tasks; 029 `TASK-570` after `TASK-471`, `TASK-585` after 025; shared files `settings.rs`, `error.rs` and the shared definitions one epic at a time | Disjoint crates, shared core files |
| After M-A | 021 runtime half (engine source), 023, 032, 036 (new crates) | 032 before 033 in the preparation code; 023 and 032 around the engine crate's fetch helper | Same files in `reforgeon-engine` |
| Towards M-D | 031 delivery 1, 033, 036 | 031 delivery 2 after 032 and 033 are integrated; 035 after 031 delivery 1 | The contract and the preparation code share the engine crate |
| Towards M-E and M-F | 034 delivery 0 (one engineer and the maintainer), 035, 036, 037 delivery 1 and 2 | 037 delivery 3 after 031; 038 after 037 | New crates are free; the registry is shared |
| M-G | the three deliveries of 039 | their shared pin file and mapping module | One table per target |

Critical path to M-A: 028, then 025 (with 030 feeding its app tasks), then the play session of 029. EPIC-026 is on the path only if the control title needs an engine fix that should land in the imported tree.

At most five seniors work at once, never two on one crate or shared file (`.agents/rules/orchestration.md`).

## 7. Dependency pins

Versions observed on the crates.io index on 2026-11-28 as the latest stable releases. Each senior verifies that the version is still the latest stable on the day of the work (never a pre-release) and uses it in an exact form in the manifest of the crate that needs it; the same version is used by every crate.

| Crate | Observed stable version | Used by (first use) |
| --- | --- | --- |
| `serde` (derive feature) | 1.0.229 | 003, 004, 005, 007, 014 |
| `serde_json` | 1.0.154 | 003, 004, 005, 007, 014 |
| `toml` | 1.2.3 | 004, 007, 014 |
| `sha2` | 0.11.2 | 002, 003, 004 |
| `chd` | 0.4.0 | 002 |
| `ulid` | 3.0.0 | 007 |
| `thiserror` | 2.0.21 | not used in this release train (hand-written errors, as the foundation does) |
| `clap` | 4.6.10 | not used (hand-written parser kept, EPIC-005 D-1) |
| `proptest` (dev) | 1.12.0 | 002, 003, 004, 007, 014 |
| `tempfile` (dev) | 3.27.0 | 002, 004, 005, 007, 014 |
| `minisign-verify` | 0.3.0 (published 2026-09-25, MIT, no dependencies, observed 2026-11-28 on crates.io); exact pin `=0.3.0`, owner-approved on 2026-11-28 for `reforgeon-core` only (signature verification of launcher updates; `TASK-431` re-checks `unsafe` and build scripts) | 023 |
| `slint` | 1.19.1 (published 2026-11-24, observed 2026-11-28 on crates.io); exact pin `=1.19.1`, owner-approved for `reforgeon-app` only, used under GPLv3 (ADR-0001) | 008 |
| `slint-build` (build) | 1.19.1, same pin | 008 |
| `i-slint-backend-testing` (dev) | 1.19.1, same pin; approved by the owner on 2026-11-28 as part of the Slint family, dev-dependency of `reforgeon-app` only (EPIC-008 Q-7 closed) | 008 |

## 8. Blockers and decisions needed

Record format as in `.agents/rules/plans.md`: reason, options, recommendation. A blocked epic stays `BLOCKED` while the orchestrator moves to another.

| Id | Blocker | Affects | Options | Recommendation |
| --- | --- | --- | --- | --- |
| B-1 | The fork of the engine does not exist as a pinned artifact: no fork location, snapshot archive hash or toolchain hashes are fixed, so `PinSet::builtin()` is empty and a real `engine prepare` cannot run | EPIC-004 (real use), EPIC-016, the v0.1.0 smoke check | Create the fork and record the pin (EPIC-016); or pin the upstream commit of spike S1 temporarily with the maintainers' own hashes | Maintainers create the fork first (ADR-0003); until then all engine behaviour is tested with the fake engine |
| B-2 | GUI design gate: the maintainers must choose among three visual directions (console experience, modern gaming launcher, technical recompilation studio) | EPIC-008 and everything that depends on it (M1b, M2 screens) | Choose one, reject all, or combine | RESOLVED 2026-11-28 by the owner: model B (Shelf) is the product, model A (Arena) is the TV and gamepad mode on the same tokens and components, plus model C's status line and evidence ladder (`docs/design/`). `slint` approved at the latest stable release with an exact pin, only in `reforgeon-app` (and `slint-build`); see EPIC-008 section 6.2 |
| B-3 | Interrupt handling (`FR-CLI-009`): a Ctrl-C handler needs `unsafe` (forbidden) or a crate outside the allow-list | EPIC-005 | Add a reviewed dependency; accept default process termination plus start-up recovery (SDD-050 section 4.4) | Accept start-up recovery for v0.1.0 and review a small dependency for v0.2.0; mark `FR-CLI-009` as partly open |
| B-4 | Reading the reference emulator's savestates needs a zip and decompression dependency outside the allow-list | EPIC-014 (excluded from its scope), EPIC-015 | Approve a crate after review; own minimal reader; memory comparison through the live protocol only | Use the live protocol only until a need is shown |
| B-5 | Download and archive handling for `prepare`: system `curl` and `tar` (planned) versus Rust crates (SDD-030 O-5) | EPIC-004 real downloads | Keep system tools; approve an HTTP and archive crate | Keep system tools for v0.1.0; their command lines are tested, execution is a local smoke check |
| B-6 | Windows job objects and memory limits need isolated `unsafe` (ADR proposed in SDD-030 section 8, open question O-12) | EPIC-004 hardening | Write the ADR and allow one isolated module; keep the safe default | Safe default for v0.1.0; ADR before phase 2 |
| B-7 | Independent R5900 decoder as an oracle for `classify_word` (not on the allow-list) | EPIC-003 verification depth | Dependency review of a development-only crate; keep table tests and properties | Keep tests and properties for now |
| B-8 | Registry additions that the SDDs ask for: Proposed flags of SDD-050 (`--recursive`, `--state`, `--everything`, `--jobs`, `--rounds`, `--frames`, `--no-explore`, `--attest`, `--note`, `--include-image-hash`, `--bundle`), a code for "same serial, different image" and for "job interrupted", warning codes `RF-ELF-W01` to `W05` | EPIC-005, 006, 007 | Register in SDD-000 before the first use; or leave out | The orchestrator registers the ones the maintainers want after reading the Wave A hand-offs |
| B-9 | The `chd` crate may not read a synthetic CHD or a CD-style CHD as SDD-010 expects (open question O-1) | EPIC-002 | Fixture produced locally with a trusted tool from synthetic data; own minimal reader as a separate epic | Decide after the EPIC-002 hand-off |
| B-10 | Diagnostic bundle archive format (a directory is written until decided) | EPIC-007 `doctor` | Approve an archive crate or use a system tool | Directory until needed |
| B-11 | Core accessors needed by the GUI that do not exist: set a display name and a cover from a local file (`FR-LIB-008`), several builds with an active build and deletion of an inactive build with disk usage (`FR-LIB-009`), and a read-only download plan of the engine (archives, origins, sizes) for the consent dialog (`FR-DIST-002`) | EPIC-008 (these GUI parts, moved out in its section 4.3), and the core and CLI side that the CLI-first rule requires | One core and CLI epic or task block for the three accessors; or one each when the need arises | Schedule one small core and CLI task block after EPIC-008 delivery 1 starts, in the order download plan (unblocks `TASK-229`), then builds, then title and cover; until then the three requirements are open and the GUI shows no control for them. **2026-11-28:** EPIC-040 delivery 2 owns the title and cover part; the other two stay open |

### 8.1 Decisions and approvals needed for the current direction

Recorded on 2026-11-28. Each blocks only the work named in its row.

| Id | Decision or approval | Blocks | Recommendation |
| --- | --- | --- | --- |
| N-1 | Confirm the go or no-go criterion of the Android measurement (EPIC-034 section 6.1) | EPIC-034 `TASK-680` | Accept the proposed table: 90 percent of full speed is a go, below 50 percent is a no-go |
| N-2 | Enrol in the vendor's developer programme to sign and notarise the macOS launcher (EPIC-033 Q-1) | EPIC-033 `TASK-673`; the first release that calls macOS supported | Yes, before that release |
| N-3 | Bundle identifier (EPIC-024 Q-3; Proposed in ADR-0019) | EPIC-028 `TASK-561` final value | `io.github.alexgalhardo.reforgeon` |
| N-4 | Accept the Proposed part of ADR-0006 (`unsafe` in runtime and FFI crates) | EPIC-037 `TASK-771` | Accept with the rules ADR-0017 restates |
| N-5 | Dependency approvals, each with its record: cipher and integrity-code crates (035), an independent decoder as development-only oracle (036), SDL3 (037), `wgpu` and FFmpeg (038), the Android NDK and packaging tools (034) | the named tasks | Approve after each dependency review |
| N-6 | Decisions 4, 7, 9 and 10 of `026-decisions.md` (engine snapshots, date of the licence switch and legal advice, prebuilt libraries, the fork's fate) | The later deliveries of EPIC-026 | As recommended there |
| N-7 | Choice of the PlayStation Portable control title, from measured statistics | EPIC-038 `TASK-813` | The title with the least missing work |
| N-8 | A spending or time limit for unattended work sessions | every unattended session | Set one before the first session of this queue |

## 9. First release: `release/v0.1.0`

Contents: EPIC-001 to 007 integrated (EPIC-014 only if the commit count allows). Release gates, rerun by the orchestrator on the release branch:

| Gate | Command | Expected |
| --- | --- | --- |
| Format | `cargo fmt --all --check` | Exit code 0 |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| Tests | `cargo test --workspace` | Exit code 0, no ignored test added |
| Layering | `cargo tree -p reforgeon-cli --depth 1` | `reforgeon-core` is the only workspace dependency |
| No `unsafe` | search for `unsafe` in `crates/` | No match |
| Dependencies | `cargo tree --workspace --depth 1` and `deny.toml` check when `cargo-deny` is configured | Only the allow-list at the pinned versions |
| Fake-engine slice | the end-to-end test of `TASK-083` | Passes: identify, library add, analyze, engine prepare (local artifacts), build, run, report with the fake engine |
| Documentation | `CHANGELOG.md` entry under `[Unreleased]` merged into `0.1.0`; documents named in the hand-offs updated | Done by the orchestrator |

Acceptance smoke check (local only, by the maintainers, on their own legitimately owned images; results recorded as aggregates and levels, never as hashes or paths): after EPIC-016 provides the real pin, run `reforgeon engine prepare`, then identify, library add, analyze, build, run and report for the control title and record the level reached. This check, repeated until a title reaches level C6 through the CLI, is the exit criterion of phase 1; `v0.1.0` can be tagged when the code is complete and the gates pass, and the phase-1 exit is declared separately with its evidence.

The release is cut with the release skill: preflight, changelog, annotated tag, CI, verification on the remote. Only the orchestrator pushes.

## 10. Resolved inconsistencies between sources

Found while writing the epics. "Wins" names the source the epics follow; the orchestrator updates the losing document after the Wave A hand-offs.

| Id | Inconsistency | Resolution | Where applied |
| --- | --- | --- | --- |
| I-1 | Error codes: SDD-010, SDD-020, SDD-030 and SDD-040 define numbers and meanings that differ from the registry in SDD-000 section 8.1 | SDD-000 wins; mapping tables in each epic; cancellation has no code | 002, 003, 004, 007 |
| I-2 | Three shapes of the `Engine` trait: the skeleton in the code, SDD-000 section 13.3, SDD-030 section 4 | SDD-030 wins (owning document); names shared with SDD-000 kept | 004 D-1 |
| I-3 | Layering rule says disc, analysis and engine do not depend on each other, yet `reforgeon-engine` already depends on `reforgeon-disc` for `GameId`, and SDD-020 and SDD-030 would add more edges | The existing edge is kept for `GameId` only; no new edge; `reforgeon-analysis` takes no `GameId`; the private disc copy is created by core, not by the engine | 003 D-4, 004 D-4 |
| I-4 | `analysis.json` shape differs between SDD-000 section 11.4 and SDD-020 section 5.6 | SDD-020 blocks inside the SDD-000 envelope fields; serialisation isolated in one module | 003 D-5, 007 `TASK-112` |
| I-5 | `identity.json` fields differ between SDD-000 section 11.3 and SDD-010 section 5.6 (region spelling, `tool_version` versus `reforge_version`, extra fields) | SDD-000 wins; extras optional | 002 D-2, 007 D-4 |
| I-6 | `build-manifest.json` keys differ between SDD-000 section 11.5 and SDD-030 section 9.4 | SDD-000 key names win; SDD-030 extras as optional keys | 004 D-3 |
| I-7 | Report file names and shape differ between SDD-000 sections 4 and 11.6 and SDD-040 section 10 | SDD-000 wins; one pair per build | 006 D-1, D-2 |
| I-8 | Event payload examples in SDD-050 use other field names than SDD-000 section 7.2 | SDD-000 is normative | 005 D-2 |
| I-9 | Where the code-to-exit mapping lives: SDD-000 section 13.6 says core, SDD-050 section 7 says the CLI | Core owns the table; the CLI has a typed `ExitStatus` | 005 D-8, 007 D-2 |
| I-10 | `library remove` confirmation: SDD-000 says it asks; `FR-CLI-006` says the CLI never prompts | The requirement wins: refuse without `--yes`, never prompt | 005 D-4 |
| I-11 | `docs/prds/traceability.md` maps `FR-SET-001` and `FR-SET-002` (M1) to EPIC-009, but `config` ships in M1a | The settings store and resolver are implemented in EPIC-007; EPIC-009 keeps the effects, GUI and later keys; the orchestrator updates the traceability table | 007 D-9, 009 |
| I-12 | SDD-050 specifies `clap`; the code has a tested hand-written parser | Keep the parser; `clap` stays allowed but unused | 005 D-1 |
| I-13 | `config.toml`: SDD-000 says unversioned with unknown keys rejected; SDD-040 says versioned with unknown keys preserved. Ranges of `engine.jobs` and `run.scale` differ | SDD-000 wins | 007 D-6, D-7 |
| I-14 | Usage errors: SDD-000 has `RF-CFG-004`; SDD-050 asks for an `RF-CLI` area; the foundation binary prints `RF-CLI-001` | `RF-CFG-004` for usage; `RF-CLI-001` survives only as an interim marker removed in EPIC-005 delivery 2 | 005 D-5 |
| I-15 | `unsafe` is forbidden in all crates, while the brief asks for a job object and SDD-030 notes the tension | Safe default (system utilities); ADR proposed; blocker B-6 | 004 |
| I-16 | The report requires a build (file named by `BuildId`), while SDD-040 allowed reports at C1 or C2 | A game without a build cannot be reported (`RF-LIB-004`); recorded in EPIC-006 | 006 D-1 |

## 11. Traceability matrix for the first release

Chain: Requirement, ADR, SDD, Epic, Task, Verification, Evidence. The full list of 213 requirements with ADR, SDD, epic and verification method is `docs/prds/traceability.md`; this table groups the requirements whose milestone is M1 and states, per group, the tasks and the commands that verify them. Rows with a GUI part list it as M1b. The evidence is always the reviewer's rerun of the verification command at the integrated commit, summarised in the hand-off; "local smoke" means a check by the maintainers on their own images, recorded as aggregates.

| Requirement | ADR | SDD | Epic | Tasks | Verification | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| `FR-IMPORT-001` (CLI part) | none | 010, 040 | 002, 007, 005 | `TASK-016`, `TASK-112`, `TASK-080` | `cargo test -p reforgeon-cli --test wired_library` | Test output; GUI part is EPIC-008 (M1b) |
| `FR-IMPORT-002` | none | 010 | 002 | `TASK-016`, `TASK-023` | `cargo test -p reforgeon-disc --features test-support identify` | Rename test and property test pass |
| `FR-IMPORT-003` | ADR-0002 | 010, 030 | 002, 004 | `TASK-018`, `TASK-056` | `cargo test -p reforgeon-disc --features test-support --test read_only` and `cargo test -p reforgeon-engine --test disc_protection` | Source hash, size and modification time unchanged |
| `FR-IMPORT-004` | none | 010, 050 | 002, 005 | `TASK-010`, `TASK-022`, `TASK-083` | `cargo test -p reforgeon-cli --test matrix` | Exit codes 10, 11, 12 reached by fixtures |
| `FR-IMPORT-005` | none | 010 | 002 | `TASK-017` | `cargo test -p reforgeon-disc --features test-support hash` | Vector, memory-bound and progress tests pass |
| `FR-IMPORT-006` | none | 010, 040 | 007 | `TASK-105` | `cargo test -p reforgeon-core library` | Duplicate add leaves one entry |
| `FR-LIB-001` to `FR-LIB-005`, `NFR-LIB-001` | none | 000, 040, 050 | 007, 005 | `TASK-105` to `TASK-107`, `TASK-080` | `cargo test -p reforgeon-core library state` | Table tests of every state transition |
| `FR-RECOMP-001` | ADR-0004 | 020 | 003, 005 | `TASK-039`, `TASK-040`, `TASK-112` | `cargo test -p reforgeon-analysis --features test-support --test golden` | Golden `analysis` blocks, privacy test |
| `FR-RECOMP-002` | ADR-0002, 0003, 0005 | 010, 020 | 002, 003 | `TASK-014`, `TASK-032` | `cargo test -p reforgeon-disc --features test-support iso9660` and `cargo test -p reforgeon-analysis --features test-support parse_elf` | Tests pass |
| `FR-RECOMP-003`, `FR-RECOMP-004` | ADR-0005 | 030 | 004 | `TASK-052`, `TASK-061`, `TASK-062` | `cargo test -p reforgeon-engine --test prepare --test verify` | Hash match and mismatch paths |
| `FR-RECOMP-005` to `FR-RECOMP-008`, `FR-RECOMP-010`, `FR-RECOMP-011` | ADR-0002, 0003, 0005 | 030, 040 | 004, 007 | `TASK-053`, `TASK-058`, `TASK-059`, `TASK-113` | `cargo test -p reforgeon-engine --test build` and `cargo test -p reforgeon-core --test build_job` | Stage events, manifest golden, failure classification |
| `FR-RECOMP-009` (CLI part) | ADR-0002, 0003, 0005 | 050, 040 | 005 | `TASK-081` | `cargo test -p reforgeon-cli --test wired_engine` | Six stage pairs streamed; GUI part is EPIC-008 |
| `FR-RECOMP-012`, `FR-RECOMP-013` | ADR-0002 | 030, 010 | 004 | `TASK-056`, `TASK-057`, `TASK-054` | `cargo test -p reforgeon-engine --test disc_protection --test launcher --test process` | No original path in any command line; scrubbed environment |
| `FR-RECOMP-014`, `FR-RECOMP-015` | ADR-0002, 0003, 0005 | 030, 050 | 004, 005 | `TASK-062`, `TASK-081` | `cargo test -p reforgeon-engine --test prepare` and `cargo test -p reforgeon-cli --test wired_engine` | Offline refusal exits 50 |
| `FR-RECOMP-016`, `FR-RECOMP-017` | ADR-0003, 0005 | 030, 040 | 007 (M2), 016 | none in this release | Not in v0.1.0 | Blocked by B-1 and later milestones |
| `FR-RUN-001`, `FR-RUN-002`, `FR-RUN-005`, `FR-RUN-007`, `FR-RUN-010` | ADR-0002, 0008 | 030, 040, 050 | 004, 007, 005 | `TASK-060`, `TASK-114`, `TASK-081` | `cargo test -p reforgeon-engine --test run` and `cargo test -p reforgeon-core --test run_job` | Run job events and exit mapping |
| `FR-RUN-008`, `FR-RUN-009` | ADR-0004, 0008 | 030, 040 | 004, 006 | `TASK-054`, `TASK-098` | `cargo test -p reforgeon-engine --test process` and `cargo test -p reforgeon-core --test report_job` | No telemetry; run summaries in the report |
| `FR-COMPAT-001` to `FR-COMPAT-006`, `FR-COMPAT-008`, `FR-COMPAT-009` | ADR-0004, 0008 | 000, 040, 050 | 006, 004, 005 | `TASK-090` to `TASK-099`, `TASK-082` | `cargo test -p reforgeon-core --test report_privacy --test report_job` | Goldens, privacy scan, level rejection tests |
| `FR-SET-001`, `FR-SET-002` | none | 000, 040, 050 | 007, 005 (see I-11) | `TASK-110`, `TASK-077`, `TASK-081` | `cargo test -p reforgeon-core settings` and `cargo test -p reforgeon-cli handlers::config` | Precedence matrix, config round trip |
| `FR-CLI-001` to `FR-CLI-006`, `FR-CLI-008`, `FR-CLI-010`, `FR-CLI-011` | ADR-0009, 0002, 0004 | 050, 000 | 005 | `TASK-070` to `TASK-079`, `TASK-083` | `cargo test -p reforgeon-cli` | Stream, event, exit-code and golden tests |
| `FR-CLI-007` | ADR-0009 | 040, 050 | 001, 005 | `TASK-007`, `TASK-076` | `cargo tree -p reforgeon-cli --depth 1` | `reforgeon-core` is the only workspace dependency |
| `FR-CLI-009` | ADR-0002 | 050, 030 | 005, 004 | `TASK-055`, `TASK-083` | cancel marker test only | Partly open: blocker B-3 |
| `FR-CLI-013` | ADR-0009 | 050 | 005 | `TASK-070` | `cargo test -p reforgeon-cli commands` | Reference rendered from the table; freshness check not scheduled |
| `NFR-SEC-001`, `NFR-SEC-002` | ADR-0006 | 010, 020 | 001, 002, 003 | `TASK-008`, `TASK-022`, `TASK-023`, `TASK-042`, `TASK-043` | `cargo test -p reforgeon-disc --features test-support --test limits --test properties` and `cargo test -p reforgeon-analysis --features test-support --test hostile --test properties` | Limit and property tests |
| `NFR-SEC-003` | ADR-0006 | 010, 040 | 002 | `TASK-014`, `TASK-101` | `cargo test -p reforgeon-disc --features test-support iso9660::dir` and `cargo test -p reforgeon-core -- layout` | Names never become host paths; confinement tests |
| `NFR-SEC-004`, `NFR-SEC-007` | ADR-0006, 0001 | none | 001 | `TASK-001`, `TASK-008` | search for `unsafe`; `cargo deny` once configured | No match |
| `NFR-SEC-005`, `NFR-SEC-006` | ADR-0002, 0005, 0008 | 030 | 004 | `TASK-054`, `TASK-055`, `TASK-062` | `cargo test -p reforgeon-engine --test process --test cancel --test prepare` | Confinement and verification tests |
| `NFR-PRIV-001` | ADR-0004 | 030, 040 | 004 | `TASK-054` | `cargo test -p reforgeon-engine --test process` | Update check disabled, no inherited variables |
| `NFR-PRIV-002`, `NFR-PRIV-003` | ADR-0004 | 050, 040, 020 | 005, 006, 003 | `TASK-041`, `TASK-097`, `TASK-083` | `cargo test -p reforgeon-analysis --features test-support --test privacy`, `cargo test -p reforgeon-core --test report_privacy`, `cargo test -p reforgeon-cli --test golden` | Privacy scans pass |
| `NFR-PERF-001` to `NFR-PERF-003` | ADR-0008 | 030 | 004, 014, 006 | none in this release | local smoke only | Measured on the maintainers' machine after B-1; aggregates only |
| `FR-DIST-001` to `FR-DIST-004` | ADR-0005 | 030, 050 | 004 | `TASK-062`, `TASK-054`, `TASK-056` | `cargo test -p reforgeon-engine --test prepare --test process` | Nothing system-wide, verified archives, no elevation |
| `FR-DIST-012` | ADR-0003, 0005 | 030 | 016 | none in this release | inspection | Blocked by B-1 |
| `NFR-DIST-001`, `NFR-DIST-003` | ADR-0005, 0001 | 040, 030 | 001, 007, 004 | `TASK-008`, `TASK-101` | `cargo test -p reforgeon-core -- layout` | Everything inside the data directory |
| `FR-VISION-001` to `FR-VISION-007`, `FR-VISION-010` | ADR-0001 to 0005, 0008, 0009 | 000, 030, 040, 050 | 001, 004, 005, 006 | see the rows above | the release gates of section 9 | Gates rerun by the orchestrator |
| `FR-VISION-008` | ADR-0008 | none | 014 | `TASK-124` | `cargo test -p reforgeon-oracle --features test-support client` | Spare slot; read-only oracle client |
| `FR-COMM-001` to `FR-COMM-007`, `FR-COMM-012` | ADR-0001, 0003, 0007 | none | 001, 016 | `TASK-008` | inspection of repository documents and workflows | Inspection record in the hand-off; fork items blocked by B-1 |

Requirements whose milestone is M2 or later (library scanning, settings effects, saves, patches, mods, installer, accessibility, MCP, Guitar Hero extension) are covered by their detailed epics (010 to 022) and are not part of this release. `FR-COMPAT-007` (level C7) is validated by a rule in EPIC-006 but needs real evidence in a later milestone.
