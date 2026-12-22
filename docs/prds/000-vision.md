# PRD 000: Vision

## Summary

- REFORGEON (the official name chosen by the maintainer on 2026-11-28; the project was called PS2-REFORGE before) is planned as a desktop platform that turns a PlayStation 2 disc image the user owns into a native PC program on the user's machine, and manages those programs.
- It is written in Rust with a GPUI Kit launcher (ADR-0020); PlayStation 2 recompilation and runtime are the project's own Rust engine (ADR-0015, amendment of 2026-12-22).
- It is not a faster emulator: the research shows that every generic recompiler still emulates the GS, vector units, IOP and SPU2. The value is a per-game native build, modding and extensions, and honest compatibility reports.
- The MVP is five milestones (M1 to M5) in Phase 1 and Phase 2; the exit criterion of Phase 1 is any test-set title at level C6 through the project's CLI.
- The project distributes no disc image, BIOS, game asset, generated code or recompiled binary.
- This PRD holds 12 requirements (`FR-VISION-001` to `FR-VISION-012`).

## Direction update (2026-11-28)

[ADR-0015](../adrs/0015-universal-platform-direction.md) widens this vision. It is recorded here so that this PRD and the ADR do not contradict each other; the requirements table below is unchanged.

- **Scope.** The platform is universal by architecture: PlayStation 2 first, PlayStation Portable next, other consoles only by a later ADR. Where the text below says "PlayStation 2 disc image", read it as the first guest console, not the only one.
- **Targets.** Windows, then Linux and macOS, each proven by a real test. Android is a build target: the desktop launcher exports a package for the user's own device (ADR-0018). The non-goal "handhelds" below now means only that the launcher itself does not run on a handheld or phone.
- **Milestones.** The sections "MVP milestones" and "Phases" below describe the previous plan and are superseded by the milestones M-A to M-G of ADR-0015 and by `docs/plans/00-roadmap.md`. M-A replaces M1 as the first exit criterion: one PlayStation 2 title built through the launcher's simple flow and played by the maintainer with a controller for 15 minutes on Windows.
- **Deferred.** Mods (M5), the rhythm-title extension (Phase 7), the MCP server and accessibility and localisation work are deferred until M-A is done. Their requirements stay in this PRD set with their identifiers.
- **Licence.** The maintainers accepted the move to GPL-3.0-or-later (ADR-0013); it has not taken effect.

## Vision

A person who owns a PlayStation 2 disc can import it, let the platform prepare and build a native program on that person's own computer, and then play, configure, save, patch and mod it from one launcher. Everything that depends on the game stays on the user's machine.

The platform is planned, not implemented: no code exists yet. Statements below use "shall" for requirements and "planned" for everything else.

## Audience

- **General players** with legitimately owned discs on Windows 11 and a mid-range discrete GPU. They need a full launcher and should not need a terminal.
- **Modders and patch authors**, who need a stable data-file and memory-patch mechanism, and later function hooks and plugins.
- **Compatibility testers and contributors**, who need honest levels (C0 to C9), reproducible reports and a CLI with JSON output.
- **Automation users and AI agents**, who need the same operations through the CLI first and an MCP server later, without access to game content.

## Positioning

Positioning against a general emulator such as PCSX2:

| Aspect | General emulator | REFORGEON (planned) |
| --- | --- | --- |
| Unit of work | Runs any disc through one interpreter or JIT | Builds one native program per game, on the user's machine, in minutes |
| Compatibility | Broad, mature | Narrow, reported per title and per level with evidence |
| Speed | The reference | Not promised faster; measured against PCSX2 on the same scene and machine |
| Modding | Patches and texture replacement | Data-file replacement and memory patches in the MVP; function hooks and plugins later |
| Role of PCSX2 | Product | Oracle and performance reference only |

Positioning against the engine's own application. The first engine ships a graphical application with a self-update and an optional patch lookup against a third-party server. The platform does not replace the engine; it uses it as an external process and adds what the engine's application does not: a library, per-game settings, saves management, mods, compatibility reports, a CLI with JSON output, protection of the user's disc image, and opt-in-only network use. It never starts the engine's graphical application or its self-update.

## Non-goals

- Distributing or downloading disc images, BIOS images, game assets, generated game code or recompiled binaries.
- Replacing PCSX2 as a general-purpose emulator, or promising better performance or compatibility than it.
- Handhelds, integrated GPUs and TV appliance images in the MVP.
- Online play, accounts, cloud saves, telemetry or advertising.
- Per-game logic in universal code: per-game data lives in data files under the game's directory.
- Supporting a platform that has not been proven by a real test on it.

## MVP milestones

| Milestone | Content | Exit evidence |
| --- | --- | --- |
| M1 | Vertical slice: identify, analyse, prepare engine, build, run, report, from the CLI and a GUI import and build flow, with God of War II as reference | One test-set title at C6 through the CLI; PRD 020 and 030 M1 requirements pass |
| M2 | Library and settings, global and per game | PRD 010 and 040 M2 requirements pass |
| M3 | Saves management | PRD 040 saves requirements pass |
| M4 | Cheats and patches from user-supplied files; online lookup opt-in per game | PRD 050 cheat requirements pass |
| M5 | Mods: data-file replacement and memory patches | PRD 050 mod requirements pass |

## Phases

| Phase | Name | Relation to this PRD set |
| --- | --- | --- |
| 0 | Foundation and Research | Research and documentation; workspace foundation |
| 1 | First Native Execution | M1 through an existing engine |
| 2 | Universal Launcher MVP | M2 to M5 |
| 3 | Compatibility Expansion | All test titles, compatibility lab, engine fork fixes, Guitar Hero III investigation |
| 4 | Rust Recompilation Infrastructure | Gated; own-engine work only after the gate criteria |
| 5 | Modern Runtime | Runtime improvements; no requirements yet |
| 6 | Modding and Extensions | Function hooks, plugins, MCP server, modding guidelines |
| 7 | Guitar Hero III Extension | PRD 060 |
| 8 | Advanced Compatibility and Optimization | Process sandboxing evaluation |
| 9 | Public Platform | Installer, updates, signing, public documents |

## Requirements

Each requirement is one testable statement. Milestones M1 to M5 and phases are defined in PRD 000; priorities are must, should or could. Epic identifiers are provisional and are fixed in the roadmap stage. Traceability to decisions, design documents and verification is in `traceability.md`.

| ID | Requirement | Milestone | Priority | Epics | Acceptance criterion |
| --- | --- | --- | --- | --- | --- |
| `FR-VISION-001` | The platform shall build a native program from a user-supplied PlayStation 2 disc image on the user's own machine, with no pre-built game binary provided by the project. | M1 | must | EPIC-004, EPIC-005 | On a clean data directory, `reforgeon build <GameId>` ends with exit code 0 and creates `builds/<GameId>/<BuildId>/` containing an executable; the release archive contains no game-derived executable. |
| `FR-VISION-002` | The project shall not distribute disc images, BIOS images, game assets, generated game code or recompiled game binaries in any release artefact, repository or documentation. | M1 | must | EPIC-017, EPIC-001 | A release-content check lists every file of each artefact and fails on any file outside an allow-list of project code, notices and pinned manifests; the check passes on the M1 artefacts. |
| `FR-VISION-003` | The platform shall run the recompilation engine as a separate operating-system process behind a contract owned by the project. | M1 | must | EPIC-004 | `reforgeon engine status` reports the engine kind and commit; a test that kills the engine process mid-build leaves the core process alive and the job in state `failed`. |
| `FR-VISION-004` | The platform shall reach compatibility level C6 on at least one title of the test set through the project's own command-line interface, which is the exit criterion of the first phase. | M1 | must | EPIC-005, EPIC-006, EPIC-004 | `reforgeon report <GameId>` writes a report whose highest evidenced level is C6 or higher for at least one test-set title and whose level record names the engine reference. |
| `FR-VISION-005` | The platform shall deliver the five milestones M1 to M5 so that each milestone is usable on its own, without the later milestones. | M1 | must | EPIC-001, EPIC-017 | For each milestone tag, the milestone acceptance suite listed in the roadmap passes on a build of that tag, and the release notes of the tag list its requirements. |
| `FR-VISION-006` | The project shall publish a compatibility level for a title only together with a report that carries the evidence for that level. | M1 | must | EPIC-006 | A documentation check fails when a compatibility page states a level that has no matching report file referenced from it. |
| `FR-VISION-007` | The platform shall never record or present a run-time fallback to an emulator as a successful static recompilation. | M1 | must | EPIC-006 | A report fixture with a non-zero fallback fraction shows that fraction beside the level, and the report schema rejects a level record without the fallback field. |
| `FR-VISION-008` | Every performance figure published by the project shall state the PCSX2 measurement taken on the same scene and the same machine, and the project shall make no performance promise beyond the budget in NFR-PERF. | M1 | must | EPIC-014 | A documentation check fails on any performance figure that does not link to a benchmark record containing both measurements. |
| `FR-VISION-009` | The platform shall offer a full graphical launcher for general players that covers import, build, run and management of games without a terminal. | M2 | must | EPIC-008, EPIC-007 | On a clean Windows 11 profile, a tester imports a disc, builds it and starts it using only the graphical launcher, following the user guide, with no terminal opened. |
| `FR-VISION-010` | After the one-time preparation of the engine, the platform shall import, analyse, build and run a game without any network access. | M1 | must | EPIC-004, EPIC-005 | With the network disabled and `--offline` set, `reforgeon identify`, `analyze`, `build` and `run` for a prepared title all finish with exit code 0. |
| `FR-VISION-011` | The Guitar Hero III extension shall be optional and independent of the core, so that the core builds and passes its tests without it. | Phase 7 | must | EPIC-020 | A continuous-integration job builds and tests the workspace with the extension excluded and passes; no core crate depends on the extension. |
| `FR-VISION-012` | The project shall keep the own recompilation engine behind a gate, so that no component of the external engine is replaced before the gate criteria are met. | Phase 4 | should | EPIC-014, EPIC-016 | A decision record that lists measured gate criteria exists before any own-engine crate is created, and `engine.kind` accepts only registered engine kinds. |

## Test set

God of War II (SCUS-97481, control title), Justice League Heroes (SLUS-21304), Guitar Hero III: Legends of Rock (SLUS-21672), God of War (SCUS-97399), Dragon Ball Z: Budokai Tenkaichi 3 (SLUS-21678) and Marvel: Ultimate Alliance (SLUS-21374). Current levels and evidence are in `docs/research/game-compatibility.md` and `docs/research/spike-s1.md`; the MVP does not depend on Guitar Hero III.

## References

References: `docs/research/index.md`, `docs/research/spike-s1.md`, `docs/adrs/0001-project-license.md`; shared names are defined in `docs/sdds/000-shared-definitions.md`.
