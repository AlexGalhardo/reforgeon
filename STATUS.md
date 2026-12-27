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

All three branches are committed, their worktrees are clean and no process is running. Everything in this section comes from the seniors' reports; the orchestrator has not reviewed the code or repeated the runs.

| Branch (worktree) | Head | Content | Tests reported |
| --- | --- | --- | --- |
| `fix/sdd060-speed-4` (`worktrees/ps2-speed`) | `76f0766` | senior-b: `ERET`, interrupt gating, `BC0F`/`BC0T`, FPU number set, division by zero, upper register halves, VU0 `VCALLMSR` and memory access, kernel calls, counters of what is not implemented; also VIF i-bit interrupts, `D_STAT` timing and MFIFO | 99 pass |
| `fix/sdd060-iop-4` (`worktrees/ps2-iop`) | `2758102` | senior-a: IOP emulation (`src/iop/`: R3000A, IRX loader, kernel services, SIF), SPU2 registers and transfers | 112 pass |
| `fix/sdd060-video-5` (`worktrees/ps2-video`) | `63c8626` | senior-c: resumable DMA, stall control, MFIFO, VIF registers and double buffering, `MSKPATH3`, GIF paths kept apart, VRAM readback, lessons document | 142 pass |

Conflicts, from a trial merge of each pair and the reports:

- **Speed and video both implement MFIFO and `DMAE`** (`dmac.rs`, `ee.rs`). senior-c suggests: take the `dmac.rs` of the video branch; keep the `D_STAT` delay around `run_dma_channel` in `kick_dma`, `events.rs` and the VIF interrupt and `CODE` work of the speed branch; drop its MFIFO arms in `ee.rs`; then run the tests of both.
- **Speed and IOP** both change `events.rs`.
- **IOP and the release branch** conflict in the player's `main.rs`. The IOP now mixes the sound itself and `Ps2Machine.spu2` became `spu2()`, so the branch removes the player's `mix_frames` call. Do not just take that side: `520ac37` sends the result of that call to the sound device. The player has to take the samples that the IOP mixed (`pcm_stereo`) and push those, or the games are silent.

## Resume here

1. Review and integrate in this order: `fix/sdd060-speed-4`, `fix/sdd060-video-5`, `fix/sdd060-iop-4`, with cherry-picks for linear history and the conflict notes above.
2. Run the three checks of `AGENTS.md`, then `python tools/ps2/triage.py <games-dir> --seconds 60 --jobs 4`. No branch had a triage at its head, and the last IOP commit changes how every title sends modules.
3. Measure Naruto UN5 and Sonic Riders against `f77e9a0`, three runs per side: senior-c saw lower speed after the DMA work and could not confirm it.
4. Find which of `cec4bf4`, `3f2eb1d` and `88eaec1` makes Gran Turismo 4 read `0xFFF00000` repeatedly.
5. Build the release player and ask the maintainer to look at Dragon Ball Z BT3, Naruto UN5 and Sonic Riders, and to try the controller and the sound. Agents do not open rendered frames.
6. Independent Opus review, then `CHANGELOG.md` and the pull request description (`.agents/workflows/release-pr.md`), then the push.
7. Still owed: an ADR note on which IOP modules are answered and which are emulated, the update of SDD-060, and the speed results below in the lessons document.

Read `.agents/skills/ps2-bringup/SKILL.md`, `docs/engine/ps2-bringup-lessons.md` and `.agents/workflows/ps2-parallel-bringup.md` first.

## Blocker per title

Each result was measured on the named branch alone, in single 60-second runs before its last commits. The branches have never run together.

| Title | Result on a branch | Next blocker |
| --- | --- | --- |
| Crash of the Titans | IOP: 1 to 150,707 primitives, now draws | Not looked at after that |
| TMNT | IOP: 2 to 151,179 primitives, now draws, at 1.5 fps | Speed |
| Need for Speed Most Wanted | Speed: 34 to 164 primitives | Wheel driver imports `thfpool` 4 |
| Justice League Heroes | Speed: 0 to 182 primitives | Not looked at |
| Dragon Ball Z BT3, Sonic Riders | More primitives on all branches | IPU missing (movies); Dragon Ball Z reads pads through DBC, which has no input path |
| Naruto UN5 | More primitives on all branches | Speed |
| Gran Turismo 4 | Unchanged primitives | See step 4 above |
| Hot Wheels Stunt Track Challenge | IOP: its stream module runs and the renderer starts, then it halts | Its watchdog reports VIF1 busy; retry with the video branch |
| God of War, God of War II | Unchanged | Waits on server `0x00123456`; the module paths it asks for are not on the disc |
| Guitar Hero III | Unchanged | Module paths on `host0:` |
| Marvel Ultimate Alliance | Unchanged | A module is not found on the disc; waits on `0x00012114` |
| Marvel Ultimate Alliance 2, The Punisher | Unchanged | Stop after opening a pad; the pad state is a guess |
| Fantastic Four | Unchanged | File opens from the disc answer -1 |
| FIFA Street 2 | Unchanged | One-frame watchdog, then `BREAK`; retry with the IOP and video branches |
| Ghost Rider | More calls, still 17 primitives | A flag in memory is never written |
| Need for Speed Underground 2 | Unchanged | Its own IOP modules, not confirmed |

Missing for several titles: the pad state, frame counter and buffer layout. senior-a suggests running the disc's own `SIO2MAN` and `PADMAN` on the IOP, with SIO2 registers and DMA 11 and 12, so that the module writes the layout. The IPU has no owner yet.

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

No interpreter speed-up was kept. A shorter load and store path gained 40% on synthetic code and nothing clear on real titles, and was reverted. Predecoded basic blocks were 5% slower on FIFA Street 2 and 2% faster on God of War, and were not committed. Event checks cost at most about 7%. Use a profiler before the next attempt.

The interpreter now dominates Naruto. In the rasteriser, bilinear sampling costs most (about 26 ns per pixel against 11 for nearest), and the palette is rebuilt for every primitive.

## Open gaps

- **Player:** the memory card is kept in memory, so saves are lost. Rumble is not sent to the controller.
- **Graphics:** no mipmap levels, `AA1` or `SCANMSK`; lines do not follow the hardware stepping. VRAM-to-host transfers exist only on the video branch.
- **IPU:** missing, so movies cannot play. **VIF stall** after an i-bit interrupt is not modelled.
- **Sound:** `ADSR` registers, volume sweeps and reverb are ignored on the IOP branch.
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
