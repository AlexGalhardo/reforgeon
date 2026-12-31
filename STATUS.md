# Status

Last updated: 2026-12-31.

## Where things stand

- Branch `release/v0.8.0-polish` (PR #19) is at `ec21188` (plus this `STATUS.md` commit), **pushed to `origin/release/v0.8.0-polish`**. `CHANGELOG.md` and the pull request description still need updating before release sign-off.
- **Drawing PS2 titles jumped from 8 -> 17 / 20** (`16` actively rendering/progressing + `1` early-draw/idle: Justice League Heroes draws `788` prims then goes `idle=true` waiting on RPC `0x000163A5#96`; only `3` PS2 titles remain not yet drawing: **Hot Wheels**, **Ghost Rider**, **Fantastic Four**).
- Major hardware milestones landed in clean-room safe Rust (`#![forbid(unsafe_code)]`, full `cargo test --workspace` passing including `206/206` `reforgeon-ps2` tests, `fmt` & `clippy --workspace --all-targets -- -D warnings` clean, `check_content` & `check_old_names` clean):
  - **SIO2 hardware + IOP `dmacman` + DualShock 2 serial protocol** (`4ab9ff1`) — live controllers reach commercial `sio2man`/`padman`/`dbcman`/`ds2u_d` stacks.
  - **64-bit `GS_IMR` + VIF1 `i`-bit hardware stalling until `FBRST.STC`** (`731a152`, `c4d0938`) — unblocked **FIFA Street 2** (`21,575` prims, `9.32M` VU1) and **Hot Wheels** past VIF1 deadlock.
  - **Clean-room PS2 IPU + DMAC `fromIPU` (ch3) / `toIPU` (ch4)** (`3c7b7cd`) — ISO/IEC 13818-2 Annex B VLCs, separable 8x8 IDCT, BT.601 YCbCr->RGBA, all 10 IPU commands (`BCLR..SETTH`), `INTC 8`. Eliminated all IPU gaps on **Simpsons** (`268,901` prims) and **Hot Wheels**.
  - **Sony `crt0` `boot_arg` in `SetupThread` (`0x3C`) + SPU2 `STATX` mode bits + IOP `sysclib:35` (`strtok`) + custom `fileio_driver`** (`7768f38`) — unblocked **God of War** (`230,291` prims, `137.9M` VU1), **God of War II** (`102,636` prims, `327.0M` VU1), and **Guitar Hero III** (`1,691` prims, `634` disc reads) in a single commit.
- Three local worktrees (`worktrees/ps2-speed`, `worktrees/ps2-video`, `worktrees/ps2-iop`) are still on disk for speed benchmarking vs `f77e9a0` and GT4 `0xFFF00000` bisect; remove them once those checks finish.
- The maintainer's goal: all 20 local PlayStation 2 titles running 100% natively on Windows 11 (live graphics, audio, controller input, persistent saves, playable FPS), strictly focusing on PS2 on Windows 11 first (PSP and non-PS2 images are out of scope for this milestone per ADR-0015 / ADR-0016).
- Tag `v0.8.0` exists on the remote at an older commit (`6ec6f88`) with no GitHub release. The version stays `0.8.0`; the tag moves to the release commit when the maintainer confirms it.

## Done and integrated on `release/v0.8.0-polish`

| Work | Commits | Checked |
| --- | --- | --- |
| Stick range reaches 0; live `gilrs` controllers & `cpal` sound in player | `906be3e`, `520ac37` | 15 tests, clippy, `check_notices`, `cargo deny` |
| GS picture: depth in VRAM, fill rule, bilinear, fog, masks, display circuits, faster rasteriser | `af3e766` to `f77e9a0` | Orchestrator review; 114 tests and clippy |
| Integrated `speed-4`, `video-5`, `iop-4` + wired live `cpal` audio | `9a3bbad` to `3d7efac` | Workspace fmt/clippy, `185/185` `reforgeon-ps2` tests, 60s triage |
| IOP `thfpool` + empty-bus `usbd` (`4..=18`) for wheel/USB IRX drivers | `1ff245a` | `187/187` tests; unblocked NFS MW, NFS UG2, Simpsons |
| SIO2 MMIO/IRQ17, IOP `dmacman`, DMA ch11/12, DualShock 2 serial protocol | `4ab9ff1` | Unit tests + clippy; unblocked The Punisher, Marvel UA 2 |
| 64-bit `GS_IMR` writes + VIF `STAT.INT`/`FBRST.STC` + `KE_NOFILE`/DVD-9 DualInfo/ProDG | `731a152`, `90849cb` | Unit tests + clippy; unblocked Marvel UA |
| Restore IOP `SUBADDR` & send `SIF_CMD_CHANGE_SADDR` on SIF init/reset | `34d5369` | `196/196` tests; advanced Ghost Rider (`17` prims, `291k` VRAM, `22` disc reads) |
| VIF + DMAC `i`-bit hardware stalling until `FBRST.STC` resumes | `c4d0938` | `197/197` tests; unblocked FIFA Street 2 (`21,575` prims, `9.32M` VU1) & Hot Wheels past deadlock |
| Clean-room PS2 IPU (`ipu/mod.rs`, `ipu/vlc.rs`) + DMAC `fromIPU`/`toIPU` | `3c7b7cd` | `200/200` tests; eliminated IPU gaps on Simpsons & Hot Wheels |
| `SetupThread` `crt0` `boot_arg`, SPU2 `STATX` `ATTR[5:0]`, IOP `sysclib:35` (`strtok`), custom `fileio_driver` | `7768f38` | `204/204` tests, fmt/clippy clean; unblocked **God of War**, **God of War II**, **Guitar Hero III** |
| Route IOP-registered `0x8000_0010+` SIF commands, IPU `BDEC` `SCD`/`BSTOP`/`IPU_CMD` readback, opt-in IPU/IOP tracing | `ec21188` | Full `cargo test --workspace` (`206/206` `reforgeon-ps2`), workspace clippy/fmt, `check_content`, `check_old_names` |

## Tracer tools ready for immediate next-session use

Run `cargo build --release -p reforgeon-ps2 --example trace_boot --example bench_boot` (or use existing `target/release/examples/trace_boot.exe` if unchanged):
1. `REFORGEON_TRACE_HW=1`: prints DMAC/VIF1/GIF/GS/IPU registers, IOP registered `cmds`, and `ipu.trace_log` (first 48 non-`FDEC`/error IPU ops).
2. `REFORGEON_TRACE_IOP=1`: prints the last 64 IOP HLE kernel calls (preserved across `Iop::reset()`).

## Current PS2 library status (20 PS2 titles total; 2 non-PS2 images in folder excluded)

*Latest full 60s triage was at `3d7efac`; titles marked with `*` were verified individually with `bench_boot` after later commits up to `7768f38`.*

| Status | Count | Titles & Verified Evidence |
| --- | ---: | --- |
| **Drawing (active 3D/2D)** | **16** | **DBZ BT3** (`472k` prims), **Simpsons*** (`268,901` prims, `0` IPU gaps), **Naruto UN5** (`243k` prims), **God of War*** (`230,291` prims, `137.9M` VU1, `323` reads, `0` gaps), **TMNT** (`191k` prims), **God of War II*** (`102,636` prims, `327.0M` VU1, `475` reads, `0` gaps), **Crash of the Titans** (`63k` prims), **Sonic Riders** (`54k` prims), **FIFA Street 2*** (`21,575` prims, `9.32M` VU1, `227` reads, `0` gaps), **Guitar Hero III*** (`1,691` prims, `634` reads, `600` frames, `0` gaps), **Gran Turismo 4** (`1,687` prims, `read:0xFFF00000` still to bisect), **NFS Most Wanted***, **NFS Underground 2***, **The Punisher***, **Marvel Ultimate Alliance***, **Marvel Ultimate Alliance 2*** |
| **Early draw -> idle** | **1** | **Justice League Heroes*** (`788` prims, `5,131` VU1, `600` frames in `1.7s`, then `idle=true` at `pc=0x0034E4A8`, `disc_reads=1`, `vram=0`, `last_rpc=0x000163A5#96`) |
| **Not yet drawing (3 remaining)** | **3** | **Hot Wheels** (`16` prims, `540k` VRAM, `52` reads; `ipu ops=[BCLR=10, IDEC=0, BDEC=9, VDEC=18, FDEC=1.52M, SETIQ=4, SETVQ=1, CSC=0, PACK=0, SETTH=1]`, **`ecd=5`, `scd=0`** -> hits `ECD` inside the first `9` `BDEC` or `18` `VDEC` calls, triggering `libmpeg` `FDEC` recovery scan); **Ghost Rider** (`17` prims, `291k` VRAM, `22` reads, `600` frames, `idle=true`: first 4 `sceSifSendCmd(cid=0)` succeed, 5th `cid=0` gets no reply from IOP `@2B900` where `T18`/`T19` wait on `Event 9` and `T29(pri=126)` is `Ready`); **Fantastic Four** (`3` prims, `0` reads, `600` frames, `idle=true`: `10,711` `SifSetDma` calls, `iop cmds=[0, 1]`, `T70(pri=17 Ready pc=2630C)` inside `FMODEX.IRX` may be starving lower-priority IOP threads `T17(pri=30)`/`T68(pri=40)`) |

## Resume here (next session checklist)

Read `.agents/skills/rust-best-practices/SKILL.md`, `.agents/skills/rust-review/SKILL.md`, `.agents/skills/ps2-bringup/SKILL.md`, and `docs/engine/ps2-bringup-lessons.md` first. Also check `development/runtime-issues/LATEST_ISSUES.md` (currently 1 open issue: GT4 frame spike `82.9 ms` at `PC=0x01027CC0`).

1. **Run the already-built `target/release/examples/trace_boot.exe` with the new tracers on the 4 remaining blockers (immediate, zero rebuild needed!):**
   - **Hot Wheels** (`REFORGEON_TRACE_STEPS=1100000000 REFORGEON_TRACE_HW=1`): reads `ipu.trace_log` showing the exact `VDEC`/`BDEC` command where `ecd=1` fires! Fix that IPU edge case, add unit test, and verify Hot Wheels decodes FMV -> menus.
   - **Ghost Rider** (`REFORGEON_TRACE_STEPS=100000000 REFORGEON_TRACE_HW=1 REFORGEON_TRACE_IOP=1`): reads last 64 IOP kernel calls from `@2B900` to see why the 5th `cid=0` command never sets `Event 9` / replies.
   - **Fantastic Four** (`REFORGEON_TRACE_STEPS=120000000 REFORGEON_TRACE_HW=1 REFORGEON_TRACE_IOP=1`): reads last 64 IOP calls from `FMODEX.IRX` (`T70 pri=17 Ready`) to see why it spins/starves lower-priority threads and why `disc_reads == 0`.
   - **Justice League Heroes** (`REFORGEON_TRACE_STEPS=50000000 REFORGEON_TRACE_HW=1 REFORGEON_TRACE_IOP=1 REFORGEON_TRACE_CALLS=1`): inspect why it goes `idle=true` after `last_rpc=0x000163A5#96` and `disc_reads=1`.
2. **Commit the IPU + SIF fixes (with unit tests)** once verified and clean up any temporary diagnostic fields if not needed.
3. **Investigate Gran Turismo 4 `read:0xFFF00000*2324` & `LATEST_ISSUES.md` frame spike (`82.9 ms`)**:
   - Bisect `read:0xFFF00000` among `cec4bf4`, `3f2eb1d`, `88eaec1` and fix root cause.
4. **Native Windows 11 playability polish**:
   - Persist the 8 MiB memory card (`Ps2Machine::memcard`) to disk per title in `crates/reforgeon-player` (currently RAM-only).
   - Verify live controller input (`gilrs`), SPU2 audio streaming (`cpal`), and any GS rendering gaps across all 20 titles.
5. **Performance benchmarking & optimization toward playable 30-60 FPS**:
   - Benchmark solo drawing titles (especially **God of War** `3.3 fps`, **God of War II** `5.7 fps`, **Naruto UN5**, **TMNT**, **Crash**, **Sonic Riders**, **DBZ BT3**) vs `f77e9a0` (3 runs each), profile EE/VU1/GS/IOP hotspots, optimize within `#![forbid(unsafe_code)]`.
6. **Full 20-disc verification, cleanup, docs, `rust-review`, & release build**:
   - Run full 60s triage across all 20 PS2 discs (`F:\PS2 Games` + `Simpsons.iso`).
   - Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `python -I tools/release/check_old_names.py`, `python -I tools/release/check_content.py . --kind tree`.
   - Build `--release -p reforgeon-player` and `reforgeon-app`, smoke-test, re-check `development/runtime-issues/LATEST_ISSUES.md`.
   - Remove obsolete `worktrees/ps2-{speed,video,iop}` after bisect/benchmarking.
   - Update `docs/engine/ps2-bringup-lessons.md`, `docs/sdds/060-ps2-native-engine.md`, `CHANGELOG.md` (`[Unreleased]`), run `rust-review` self-review pass, and push when maintainer approves.

## Decisions of the maintainer, 2026-12-27

- **IOP emulation is authorised:** own Rust, `#![forbid(unsafe_code)]`, no new dependency. System modules stay answered by the engine where needed (e.g., `mcman`/`mcserv`, `fileio`, `cdvdman`, `loadfile`); games' own modules run.
- **`gilrs` and `cpal`** in the player instead of SDL3 (ADR-0017 amendment).
- Still open: a JIT or ahead-of-time code (needs `unsafe`, only pays off where the interpreter dominates).

## Speed baseline (before integration, reported by senior-c)

| Title | Before GS picture | After GS picture (`f77e9a0`) | Integrated (`3d7efac`, 4-way parallel triage) |
| --- | --- | --- | --- |
| Dragon Ball Z BT3 | 47 fps | 77 fps | 30.8 fps (shared 4-job load; re-benchmark solo) |
| Sonic Riders | 158 fps | 270 fps | 75.4 fps (shared 4-job load; re-benchmark solo) |
| Naruto UN5 | 19 fps | 21 fps | 11.6 fps (shared 4-job load; re-benchmark solo) |
| Gran Turismo 4 | 324 fps | 338 fps | 133.8 fps (shared 4-job load; re-benchmark solo) |

## Open gaps

- **Player:** memory card is kept in RAM (saves not persisted yet); rumble is not sent to the controller.
- **Graphics:** no mipmap levels, `AA1`, or `SCANMSK`; lines do not follow hardware stepping.
- **Sound:** `ADSR` registers, volume sweeps, and reverb are ignored in `Spu2State`.
- **Privacy (decided):** launcher only records runtime issues locally; filing public GitHub issues is manual (`tools/telemetry/sync_github_issues.py --sync`).
- **Settings/Launcher/Packages:** internal resolution/graphics backend settings have no effect yet; no memory/time limit on running games; launcher lacks keyboard focus/gamepad nav and `--reduced-motion`; non-x64-Windows packages do not bundle the player yet.

## Development machine notes

- Antivirus can hold a freshly built build script open (`os error 32` / `os error 5`). Cleaning that crate (`cargo clean --release -p cpal`) and rebuilding resolves it.
- Worktrees build only `-p reforgeon-ps2`.

## Not yet verified

- Visual inspection of rendered game frames (maintainer only), audible sound output on real speakers, live button presses reaching games, full 60s 20-disc triage after `ec21188`, Linux CI with new packages, and launcher UI clicks / Windows installer build.
