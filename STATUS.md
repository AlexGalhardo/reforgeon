# Status

Last updated: 2026-12-27.

## Where things stand

- The work is **paused** by the maintainer until the next session. No agent is running.
- Branch `release/v0.8.0-polish` (PR #19) is ahead of the remote: the commits of 2026-12-27 are **local only, not pushed**. `CHANGELOG.md` and the pull request description do not mention them yet.
- The biggest goal (maintainer): download the launcher, three clicks, a ready game executable. The goal of the current rounds is that every PlayStation 2 disc of the maintainer's library runs natively.
- No title is playable yet. A built game interprets the game's code (ADR-0022).
- Tag `v0.8.0` exists on the remote at an older commit (`6ec6f88`) with no GitHub release. The version stays `0.8.0`; the tag moves to the release commit when the maintainer confirms it.

## Done on 2026-12-27, integrated

| Work | Commits | Checked |
| --- | --- | --- |
| Stick range reaches 0 | `906be3e` | Unit test |
| Live controllers (`gilrs`) and sound output (`cpal`) in the player; CI libraries, notices, SBOM roots | `520ac37` | 15 tests, clippy, `check_notices`, `cargo deny` (licences, bans, sources). A 20-second release run of Dragon Ball Z BT3 named the Xbox 360 controller and opened the sound device without an error |
| GS picture: depth in local memory, integer sampling and fill rule, bilinear, fog, frame masks, display circuits, local copies, faster rasteriser | `af3e766` to `f77e9a0` | Orchestrator review of the code; 114 tests and clippy after integration |

Not checked: that a button press reaches a game, that sound is audible, that any picture is right, the CI on Linux with the new packages, and the full workspace tests after the integration.

## Waiting on branches, not reviewed

| Branch | Worktree | Content |
| --- | --- | --- |
| `fix/sdd060-iop-4` | `worktrees/ps2-iop` | senior-a: IOP emulation (R3000A, IRX loader, kernel services, SPU2 registers) |
| `fix/sdd060-speed-4` | `worktrees/ps2-speed` | senior-b: EE, kernel and vector unit corrections |
| `fix/sdd060-video-5` | `worktrees/ps2-video` | senior-c: DMAC, VIF and GIF audit, started from the integrated picture work |

## Resume here

1. `git status` in the three worktrees: a hand-off may have left unfinished work uncommitted. Do not discard it.
2. Review `fix/sdd060-speed-4`, then `fix/sdd060-iop-4`, then `fix/sdd060-video-5`. Cherry-pick onto the release branch for linear history. Expect conflicts in `lib.rs`, `ee.rs` and `events.rs`.
3. Run the three checks of `AGENTS.md`, then `python tools/ps2/triage.py <games-dir> --seconds 60 --jobs 4` and compare with the table below.
4. Build the release player and ask the maintainer to look at Dragon Ball Z BT3, Naruto UN5 and Sonic Riders. Agents do not open rendered frames.
5. Independent Opus review, then `CHANGELOG.md` and the pull request description (`.agents/workflows/release-pr.md`), then the push.

Read `.agents/skills/ps2-bringup/SKILL.md`, `docs/engine/ps2-bringup-lessons.md` and `.agents/workflows/ps2-parallel-bringup.md` first.

## Decisions of the maintainer, 2026-12-27

- **IOP emulation is authorised:** own Rust, no `unsafe`, no new dependency. System modules stay answered by the engine; the games' own modules run.
- **`gilrs` and `cpal`** in the player instead of SDL3 (ADR-0017 amendment).
- Still open: a JIT or ahead-of-time code. It needs `unsafe` and only pays off where the interpreter dominates.

## Title state before this round

Triage of 60 seconds per title at `f111902`, four at a time. The picture work alone did not change the class of any title (senior-c's run; the orchestrator did not repeat it). The library also holds one PSP and one Xbox image, which this engine does not run.

| Class | Titles |
| --- | --- |
| Draws | Dragon Ball Z Budokai Tenkaichi 3, Naruto Ultimate Ninja 5, Sonic Riders Zero Gravity, Gran Turismo 4 |
| Busy, draws almost nothing | God of War, God of War II, Ghost Rider, Need for Speed Underground 2, Need for Speed Most Wanted, Fantastic Four, Guitar Hero III, Marvel Ultimate Alliance 2, The Punisher, Crash of the Titans, Justice League Heroes |
| Idle, waits for ever | Marvel Ultimate Alliance, Hot Wheels Stunt Track Challenge, TMNT |
| Crash | FIFA Street 2 |

## Speed

Reported by senior-c for the picture work: same guest frames, three pairs of runs, median, shared machine. These are boot, menu and 2D scenes, not play.

| Title | Before | After |
| --- | --- | --- |
| Dragon Ball Z BT3 | 47 fps | 77 fps |
| Sonic Riders | 158 fps | 270 fps |
| Naruto UN5 | 19 fps | 21 fps |
| Gran Turismo 4 | 324 fps | 338 fps |

The interpreter now dominates Naruto. In the rasteriser, bilinear sampling costs most (about 26 ns per pixel against 11 for nearest), and the palette is rebuilt for every primitive.

## Open gaps

- **Player:** the memory card is kept in memory, so saves are lost. Rumble is not sent to the controller.
- **Graphics:** no VRAM-to-host transfer (`TRXDIR = 1`), mipmap levels, `AA1` or `SCANMSK`; lines do not follow the hardware stepping.
- **Privacy, decided:** the launcher only records runtime issues locally. Filing them as public GitHub issues is a manual step (`tools/telemetry/sync_github_issues.py --sync`).
- **Settings:** internal resolution and graphics back end have no effect; a build records level C3 although it only copies the player.
- **Limits:** a running game has no memory or time limit.
- **Launcher:** no keyboard focus or gamepad navigation, ignores `--reduced-motion`, and some texts still say "static recompiler".
- **Packages:** Linux, macOS and Windows ARM64 packages do not include the player.

## Development machine

- An antivirus can hold a freshly built build script open, and `cargo` then fails with `os error 32` or `os error 5`. Discarding that crate's output worked: `cargo clean --release -p cpal`, then build again.
- Free disk was 48 GB. Worktrees build only `-p reforgeon-ps2`.

## Not verified

The launcher buttons were never clicked, no installer was built locally and no rendered picture was looked at.
