# EPIC-025: decisions

Status after the review of 2026-11-28. Details and evidence are in `025-simple-build-flow.md` (section 6.11 and the sections it names). Decisions by the maintainer are final; the orchestrator's decisions are reversible and were adopted from the recommendations; the plan's own decisions stand unless the maintainer objects.

## Decided by the maintainer

| Id | Decision |
| --- | --- |
| D-1 | The first version saves a **game folder with a start file**. It works only on this computer, depends on the launcher's data and is for the user's own use. A separate, later epic (`EPIC-027`, planning label, plan section 6.12) tests the one-file pack and ships it only if it works; it never blocks EPIC-025. The maintainer was told that one file holding the disc holds the whole game, that it is for the user's own use only, and that the project never distributes it. Every text in the application states the folder's limits |
| D-3 | `rfd` `=0.18.0` (MIT), `reforgeon-app` only, Windows first, Linux only after its backend is reviewed. Checked: latest stable, MIT, Rust 1.92, three new lock packages, no advisory, no `deny.toml` change |
| D-4 | A windowing feature of the launcher toolkit of that time, in `reforgeon-app` only. Checked: no new package, **one added dependency line** in the toolkit's entry of `Cargo.lock`, the layering test must allow this one name |
| D-5 | `fs4` `=1.1.0` (`MIT OR Apache-2.0`), `reforgeon-core` only; the function is `fs4::available_space`. Checked: latest stable, Rust 1.75, one new lock package |

## Adopted by the orchestrator (reversible)

| Id | Decision | Note from the review |
| --- | --- | --- |
| D-2 | The saved folder has its own `saves/`; same card name and format, so the Saves screen can import it | Unchanged |
| D-6 | Downloads turned off in settings: the dialog offers a one-run permission, "Download this time and build". `--offline` and `REFORGEON_OFFLINE` always win | **Changed from the recommendation** (which wrote the setting): the setting is no longer shown anywhere in the launcher, so a permanent change by a click could not be undone there. The click is now informed and one-run; nothing is stored |
| D-7 | The per-game settings screen is kept as it is | Unchanged |
| D-8 | Home is the first screen; Engine and Jobs move under "Details" | Unchanged |
| D-9 | "Start the game" is offered on a finished build, never labelled "Play", with the sentence that playing was not checked; nothing suggests the game is playable | The text also says it starts from REFORGEON with its own saves, not from the saved folder |

## Taken by the plan

| Id | Decision |
| --- | --- |
| D-10 | An existing output name is never replaced; a numbered new folder each time |
| D-11 | The last folder is remembered after a successful save, in the hidden key `paths.output_dir` |
| D-12 | One core job for the whole pipeline |
| D-13 | Analysis runs in the flow and a failure stops it before the long build |
| D-14 | The folder is named by the serial |
| D-16 | The start file is a generated ASCII batch file; never a shortcut or a launcher command |

## Waiting for the maintainer, only if triggered

| Id | Trigger | Options |
| --- | --- | --- |
| D-15 | `TASK-470` (the synthetic smoke check, first task, needs no code) shows that the folder does not run outside the data directory in any variant inside this epic's scope | (a) a start file that runs the build in place inside the data directory, so the folder also stops working when a build is deleted from the launcher; (b) a change in the fork first (EPIC-016 or EPIC-026) |

## Not a decision, but needed

- Approve the merge of the SDD edits of `025-sdd-edits.md` before `TASK-472`, the two rows of `.agents/rules/dependencies.md` and the four notice rows of plan section 6.5.4.
- Confirm the planning labels `EPIC-027` (one-file pack, from `TASK-530`) and the order for `reforgeon-core`: EPIC-021 (its launcher half is integrated), then EPIC-025 core, then the EPIC-023 core tasks after M-A (roadmap section 6.4).
