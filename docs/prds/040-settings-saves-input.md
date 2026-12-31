# PRD 040: Settings, saves and input

## Summary

- Covers global and per-game settings, saves management (milestone M3) and input handling for the launcher and for games.
- Settings live in `config.toml` and `games/<GameId>/settings.toml`, are validated, and follow a stated precedence.
- Saves are per game, outside `builds/`, backed up and restored only with confirmation, and never included in shared artefacts.
- Gamepad focus handling in the GPUI Kit launcher is project work and has to be verified on it.
- This PRD holds 25 requirements (`FR-SET-001` to `007`, `FR-SAVE-001` to `010`, `FR-INPUT-001` to `008`).

## Configuration keys

`paths.library_dirs`, `engine.kind`, `engine.commit`, `engine.jobs`, `network.allow_toolchain_download` (default true until an offline installer exists), `network.allow_patch_lookup` (default false), `run.backend` (`dx12`, `vulkan`, `metal`, `auto`), `run.scale`, `run.fullscreen`, `ui.language`, `ui.theme`. Environment variables: `REFORGEON_DATA_DIR`, `REFORGEON_OFFLINE`, `REFORGEON_LOG`.

## Out of scope

- Cloud saves and save sharing.
- Steam Deck and handheld layouts (outside the MVP).

## Requirements

Each requirement is one testable statement. Milestones M1 to M5 and phases are defined in PRD 000; priorities are must, should or could. Epic identifiers are provisional and are fixed in the roadmap stage. Traceability to decisions, design documents and verification is in `traceability.md`.

| ID | Requirement | Milestone | Priority | Epics | Acceptance criterion |
| --- | --- | --- | --- | --- | --- |
| `FR-SET-001` | The CLI shall provide `config get`, `set` and `list` over `config.toml`, and shall reject an unknown key with exit code 2. | M1 | must | EPIC-009, EPIC-005 | `reforgeon config set engine.jobs 2` followed by `get` returns 2; `config set nonsense 1` returns exit code 2 and changes nothing. |
| `FR-SET-002` | The platform shall validate every setting against its type and range and shall report an invalid value with an `RF-CFG-NNN` code without changing the file. | M1 | must | EPIC-009 | Setting `run.backend` to an unknown name returns an `RF-CFG-NNN` code and the file hash is unchanged. |
| `FR-SET-003` | The platform shall resolve each setting by the precedence command-line flag, environment variable, per-game setting, global setting, default, and shall report the source of the effective value. | M2 | must | EPIC-009 | A table-driven test sets a value at each level and checks the effective value and its reported source. |
| `FR-SET-004` | The platform shall store per-game overrides in `games/<GameId>/settings.toml` and shall limit them to the keys declared overridable in the shared definitions. | M2 | must | EPIC-009 | Writing a non-overridable key into a per-game file is rejected with an `RF-CFG-NNN` code. |
| `FR-SET-005` | The GUI shall provide global and per-game settings screens that show the effective value and its source and allow reset to default. | M2 | must | EPIC-009, EPIC-008 | A GUI test changes a per-game value, sees the source change to `game`, resets it and sees the source return to `global`. |
| `FR-SET-006` | The platform shall reject, at the time of setting, a graphics backend that does not exist on the current platform. | M2 | should | EPIC-009 | On Windows, `config set run.backend metal` is refused; `dx12` and `vulkan` are accepted. |
| `FR-SET-007` | The platform shall apply `ui.language` and `ui.theme` to the GUI, with themes light, dark, system and high-contrast. | M2 | should | EPIC-009, EPIC-018 | A GUI test switches each theme and language value and checks that the relevant tokens and labels change. |
| `FR-SAVE-001` | The platform shall keep each game's memory cards under `games/<GameId>/saves/` and shall pass the card path to the game at launch. | M3 | must | EPIC-010 | A run with the stand-in records a memory-card path under the game's `saves/` folder. |
| `FR-SAVE-002` | The platform shall keep saves outside `builds/`, so that rebuilding or deleting a build leaves saves intact. | M3 | must | EPIC-010 | Deleting every build of a fixture game leaves the contents of `saves/` unchanged. |
| `FR-SAVE-003` | The platform shall list a game's memory cards and backups with size and modification time in the CLI and the GUI. | M3 | must | EPIC-010, EPIC-005, EPIC-008 | The listing for a fixture with two cards and three backups shows all five entries with size and time. |
| `FR-SAVE-004` | The platform shall create a timestamped backup of a memory card on request and before the first launch after a build changes, and shall keep a configurable number of backups. | M3 | should | EPIC-010 | Requesting a backup creates a file equal in content to the card; with retention 3, a fourth backup removes the oldest. |
| `FR-SAVE-005` | The platform shall restore a backup only after the user confirms and only after making a backup of the current card. | M3 | must | EPIC-010 | A restore without confirmation changes nothing; a confirmed restore leaves a new backup of the previous card. |
| `FR-SAVE-006` | The platform shall import a memory-card image from, and export it to, a file chosen by the user, in the card format documented for the engine. | M3 | should | EPIC-010 | Exporting and re-importing a fixture card yields a byte-identical card. |
| `FR-SAVE-007` | The platform shall check a card file for size and format before launch and, when it is invalid, offer restoration from the latest backup without replacing the file silently. | M3 | should | EPIC-010 | A truncated fixture card blocks the launch with an `RF-IO-NNN` code and an offer to restore; the file is unchanged until the user accepts. |
| `FR-SAVE-008` | The platform shall exclude saves from diagnostic bundles and shared reports, and shall delete saves only after an explicit confirmation naming them, including when a game is removed. | M3 | must | EPIC-010 | A bundle of a fixture game contains no file from `saves/`; `library remove` leaves `saves/` unless the confirmation flag names it. |
| `FR-SAVE-009` | The platform shall refuse to modify a memory card while its game is running. | M3 | must | EPIC-010, EPIC-007 | Backup restore and import attempts during a `running` state fail with an `RF-LIB-NNN` code and change nothing. |
| `FR-SAVE-010` | The platform shall provide quick saves when the engine contract exposes them, and shall state in the interface when it does not. | M3 | could | EPIC-010 | With a stand-in that declares quick-save support, a quick save is created and listed; with one that does not, the interface shows the unavailable notice. |
| `FR-INPUT-001` | The GUI shall be fully operable with the keyboard alone, with a visible focus indicator and a logical focus order. | M2 | must | EPIC-013, EPIC-018 | A GUI test completes the flows library, detail, settings, launch and back using only key events, and reports the focused element after each step. |
| `FR-INPUT-002` | The GUI shall be operable with a gamepad for library navigation, opening a game, changing settings and returning, through focus handling implemented by the project. | M2 | must | EPIC-013 | With only a gamepad (or injected gamepad events) connected, a tester or test completes the flows library, detail, settings, launch and back. |
| `FR-INPUT-003` | The GUI shall not trap focus: every dialog shall be closable by the back or cancel input of the keyboard and the gamepad. | M2 | must | EPIC-013, EPIC-018 | A test opens every dialog and closes it with Escape and with the gamepad back input. |
| `FR-INPUT-004` | The platform shall let the user choose the input device and a mapping profile per game and shall pass the choice to the engine through the options defined in the engine contract. | M2 | should | EPIC-013, EPIC-009 | With the stand-in engine, selecting a profile results in the matching option on its command line; the profile is stored in the per-game settings. |
| `FR-INPUT-005` | The GUI shall detect a controller connected or disconnected while it is open, keep the focus and update the shown button prompts. | M2 | should | EPIC-013 | Injected connect and disconnect events leave the focus unchanged and switch the prompts between keyboard and gamepad. |
| `FR-INPUT-006` | The GUI shall show button prompts that match the active device. | M2 | could | EPIC-013, EPIC-018 | A GUI test shows keyboard prompts with a keyboard event and gamepad prompts with a gamepad event. |
| `FR-INPUT-007` | The platform shall support a second controller for titles that need two players, as far as the engine contract allows. | M2 | could | EPIC-013, EPIC-004 | The stand-in records two device options when two profiles are configured. |
| `FR-INPUT-008` | The platform shall record and replay input sessions, so that an input recording can serve as evidence for levels C5 and C6. | Phase 3 | should | EPIC-014, EPIC-013 | Replaying a recording against a fixture reaches the recorded checkpoints, whose frame statistics match the recorded ones within the stated tolerance. |

## Open points

- The precedence of settings and the list of keys that a game may override are not in the project decisions; they are proposed here and must be fixed in the shared definitions.
- Whether the engine supports quick saves, input remapping and a second controller is not known; the requirements are conditional on the engine contract.

## References

References: `docs/research/index.md`, `docs/research/spike-s1.md`, `docs/adrs/0001-project-license.md`; shared names are defined in `docs/sdds/000-shared-definitions.md`.
