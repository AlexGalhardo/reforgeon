# Status

Last updated: 2026-12-22. The maintainer ended the session before the work was finished.

## Where things stand

- Branch `release/v0.8.0-polish` (PR #19). About 24 commits are **local only, not pushed** (`git log origin/release/v0.8.0-polish..HEAD`).
- The maintainer asked for an independent review by an Opus agent (high effort) that fixes what it finds, **before** these commits are pushed. That review has **not** run.
- The biggest goal (maintainer): download the launcher, three clicks, a ready game executable.
- No title is playable yet. Titles that compute a lot run at about 10 guest frames per second.
- Tag `v0.8.0` already exists on the remote at an older commit (`6ec6f88`) with no GitHub release: move it or release as `0.8.1` (maintainer decides).

## Start here

1. Read `.agents/skills/ps2-bringup/SKILL.md`, `docs/engine/ps2-bringup-lessons.md` and `.agents/workflows/ps2-parallel-bringup.md`. Launching parallel agents still needs the maintainer's yes.
2. Review and integrate the unmerged branches below. All of them are **unreviewed**; two agents were stopped mid-work.
3. Finish removing the external engine.
4. Run the Opus review, regenerate the changelog section (`.agents/workflows/release-pr.md`), push, update the pull request.

## Unmerged work

| Branch | Where | State |
| --- | --- | --- |
| `fix/sdd060-iop` | `worktrees/ps2-iop` | 4 commits: tracer output, asynchronous `FILEIO` results through the passed pointer, IOP module releases for `libdbc`/`libpad`/`libmc`, second disk-ready server. **Plus an uncommitted change in `sif.rs`** |
| `fix/sdd060-speed` | `worktrees/ps2-speed` | 1 commit `7ab00d8`: skip guest busy-wait loops. Its speed gain was not reported; a benchmark was still running |
| `wip/remove-external-engine` | branch only, no worktree | Unfinished removal of `reforgeon-engine` (core partly rewritten). Not built, not tested. CLI and app not done |
| `fix/sdd060-video` | `worktrees/ps2-video` | Already integrated; worktree can be removed |

## Done in this session (on the release branch)

- **Three clicks:** `crates/reforgeon-player` ships next to the launcher; building a game copies it under the game's name and writes `<name>.reforgeon.json` (ADR-0022). No Rust, no Microsoft build tools, no download. **The maintainer still has to confirm ADR-0022**: the executable is the shared engine plus settings, not code compiled for that game.
- Release packaging and installer include the player.
- Licence is `AGPL-3.0-or-later` (ADR-0021). Other PS2 projects may be read as reference; their code is never copied or translated.
- PlayStation 2 runtime is the own Rust engine (ADR-0015 amendment); the launcher is GPUI Kit (ADR-0020). Slint removed from the documentation (release history keeps it).
- Engine fixes: kernel starts with interrupts enabled (threads now start), CDVD file search, error and ready answers, `ReferThreadStatus` stack fields, lowest free file descriptor, DMA tag transfer to the VIFs, CSM1 palettes, alpha-test `AFAIL`.
- Tools: `tools/ps2/triage.py`, examples `gfx_boot` and `package_game`.
- Seniors pinned to Sonnet 5.6 high, specialists to Opus 5.6 high.

## Verified

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| `cargo test --workspace` | 2064 passed, 1 failed; the failure (`data_dir_an_engine_prepared_again_is_not_reset_by_a_later_start`) passes when run alone |
| Release tooling tests | 409 passed |
| Portable package built locally (15 MB), extracted, The Punisher built with its player and run without Rust on `PATH` | exit 0, window at 60 fps, 14,742 primitives |

Not verified: the launcher buttons were not clicked; no installer was built; `cargo deny` was not rerun after the last edit of `deny.toml`; no rendered picture was looked at.

## Title state

Counts from the picture fixes (metadata only, 30 s or 36,000 frames per title, loaded machine):

- Now draw: God of War (first non-black pixels), The Punisher, Gran Turismo 4 (primitives, picture still black), Sonic Riders, NFS Most Wanted (few).
- No GIF traffic: God of War II, Guitar Hero III, Justice League Heroes, Marvel Ultimate Alliance, Naruto, NFS Underground 2.
- Only screen clears: The Simpsons, Crash, Ghost Rider, Dragon Ball Z, Fantastic Four, Ultimate Alliance 2.

These were measured before the `fix/sdd060-iop` commits. Run `python tools/ps2/triage.py <games-dir>` after integrating them.

## Open gaps

- Speed is the largest wall.
- The launcher has no keyboard focus or gamepad navigation and ignores `--reduced-motion` (`.agents/rules/gpui-kit.md`).
- Graphics: PACKED descriptors `0x06`-`0x09`, `0x0C`, `0x0D` ignored; `TEXA`, `FBMSK`, VRAM-to-VRAM transfers and swizzling missing.
- Some user-facing texts (`site/content`, `docs/architecture/overview.md`) still describe the external engine.
- `embed-resource` is not listed in `.agents/rules/dependencies.md`.
