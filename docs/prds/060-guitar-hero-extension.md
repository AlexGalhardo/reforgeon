# PRD 060: Guitar Hero III extension

## Summary

- An optional extension, independent of the core, planned for Phase 7: custom songs loaded from a user folder.
- It is blocked today: the title builds but stalls at start-up after its audio-streaming IOP module loads (spike S1).
- The extension depends on runtime work, tracked as a Phase 3 investigation; it never gates the MVP.
- The project ships tools, not songs, charts, audio or models; charts and songs are copyrighted.
- This PRD holds 12 requirements (`FR-GH-001` to `012`).

## Context

Guitar Hero III is SLUS-21672 in its NTSC-U edition. Today's custom-song workflow rebuilds the disc image outside the platform and has a hard song limit (`docs/research/guitar-hero.md`). A recompiled build could, as hypotheses not yet verified, load song packs from a folder and move the song table to host memory.

## Dependencies

- Level C6 for the title through the core (EPIC-015 resolves the stall).
- The mod mechanisms of PRD 050 (data-file replacement, memory patches, later function hooks).
- Licence rule: code of projects under GPL or AGPL is not copied into the project's crates; calling their tools as external programs is acceptable (see ADR-0021).

## Out of scope

- Bundling songs, charts, audio, cover art or model weights.
- Any other Guitar Hero edition until tested.

## Requirements

Each requirement is one testable statement. Milestones M1 to M5 and phases are defined in PRD 000; priorities are must, should or could. Epic identifiers are provisional and are fixed in the roadmap stage. Traceability to decisions, design documents and verification is in `traceability.md`.

| ID | Requirement | Milestone | Priority | Epics | Acceptance criterion |
| --- | --- | --- | --- | --- | --- |
| `FR-GH-001` | The extension shall be separately installable and optional, and shall add no code or dependency to the core crates. | Phase 7 | must | EPIC-020 | The core builds and passes its tests with the extension absent, and `cargo tree` of the core crates lists no extension crate. |
| `FR-GH-002` | The extension shall activate only for a game whose `GameId` is on its supported list, initially SLUS-21672. | Phase 7 | must | EPIC-020 | For a fixture game with another `GameId`, the extension's screens are absent and its commands return an unsupported-game error. |
| `FR-GH-003` | The extension shall be offered for a build only when its latest report records at least level C6, and the extension work shall stay blocked until the runtime stall is resolved. | Phase 7 | must | EPIC-020, EPIC-015 | For a fixture report at level C3, the extension is shown as blocked with the reason; at C6 it is offered. |
| `FR-GH-004` | The project shall investigate the start-up stall of Guitar Hero III after its audio-streaming IOP module loads, shall log every use of a disassembly excerpt of IOP middleware under the time-box, and shall record the result in the compatibility report. | Phase 3 | should | EPIC-015 | An investigation record exists with the root cause or the statement that the time-box ended without one, plus the log of each excerpt use. |
| `FR-GH-005` | The extension shall load custom songs from a folder chosen by the user and shall ship no song, chart, audio or cover art. | Phase 7 | must | EPIC-020 | The release-content check finds no song data; a synthetic fixture pack in a user folder is listed by the extension. |
| `FR-GH-006` | The extension shall apply song changes through the mod mechanisms (data-file replacement, memory patches or hooks) and shall not modify the disc image. | Phase 7 | must | EPIC-020, EPIC-012 | After a run with a song pack, the image hash is unchanged and the pack is passed to the engine through the mod options. |
| `FR-GH-007` | The extension shall import charts in a documented community chart format and shall do so without copying code from projects whose licence forbids it. | Phase 7 | should | EPIC-020 | A synthetic chart fixture converts into the game's chart structure; the dependency and licence check passes with no copyleft source copied. |
| `FR-GH-008` | The extension shall provide a song library view with add, remove and per-song metadata, and an import flow with progress and error messages. | Phase 7 | should | EPIC-020, EPIC-008 | A GUI test adds and removes a fixture pack and finds the import progress and an error message for an invalid pack. |
| `FR-GH-009` | The extension shall provide an audio-latency offset setting and shall persist it per game. | Phase 7 | should | EPIC-020, EPIC-009 | A changed offset survives restart and is passed to the game or to the extension's audio path. |
| `FR-GH-010` | The extension shall not remove the vanilla song limit unless a feasibility record shows the change is safe for existing saves. | Phase 7 | could | EPIC-020 | The feasibility record exists before any limit-removal change merges; saves made before the change load afterwards. |
| `FR-GH-011` | The extension shall bundle no machine-learning model weights, and any optional chart-generation feature shall be off by default, local and declare the licence of each model it can use. | Phase 7 | could | EPIC-020 | The release-content check finds no weights; enabling the feature lists each model with its licence. |
| `FR-GH-012` | The extension shall tell the user that songs and charts must be ones the user has the right to use. | Phase 7 | should | EPIC-020, EPIC-018 | The import flow shows the notice before the first import and a test finds it in the localisation catalogue. |

## Open points

- The audio container of the PS2 edition, and the licences of candidate chart-generation models, are not verified.
- Song-limit removal is a hypothesis; `FR-GH-010` allows it only after a feasibility record.

## References

References: `docs/research/index.md`, `docs/research/spike-s1.md`, `docs/adrs/0001-project-license.md`; shared names are defined in `docs/sdds/000-shared-definitions.md`.
