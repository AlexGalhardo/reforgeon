# Status

Last updated: 2026-12-31.

## Where things stand

- Branch `release/v0.8.0-polish` (PR #19) is at `1ff245a` (plus this status update), ahead of `origin/release/v0.8.0-polish`: **local only, not pushed**. `CHANGELOG.md` and the pull request description do not mention the 2026-12-27..31 commits yet.
- All three previously waiting senior branches (`fix/sdd060-speed-4`, `fix/sdd060-video-5`, `fix/sdd060-iop-4`) are now **reviewed, integrated with linear history**, and verified together on `release/v0.8.0-polish`.
- **Full 60-second library triage doubled drawing titles from 4 -> 8** (`error=2 crash=2 idle=1 busy=8 draws=8`, saved locally in `development/triage-20261231.txt`).
- IOP-mixed SPU2 stereo audio is now wired to `cpal` in `crates/reforgeon-player` via `Ps2Machine::take_audio_samples()`.
- IOP kernel `thfpool` (fixed-length memory pools) and empty-bus `usbd` library exports were just implemented and committed at `1ff245a` (`187/187` unit tests passing, `clippy -D warnings` clean, release `trace_boot`/`bench_boot` built) — **not yet triaged against the library**.
- The three local worktrees (`worktrees/ps2-speed`, `worktrees/ps2-video`, `worktrees/ps2-iop`) are still on disk for reference/benchmarking against `f77e9a0` and can be removed once speed benchmarking and the GT4 bisect are complete.
- The maintainer's goal: download the launcher, three clicks, a ready game executable, focusing strictly on PlayStation 2 on Windows 11 for now.
- Tag `v0.8.0` exists on the remote at an older commit (`6ec6f88`) with no GitHub release. The version stays `0.8.0`; the tag moves to the release commit when the maintainer confirms it.

## Done and integrated on `release/v0.8.0-polish`

| Work | Commits | Checked |
| --- | --- | --- |
| Stick range reaches 0 | `906be3e` | Unit test |
| Live controllers (`gilrs`) and sound output (`cpal`) in the player; CI libraries, notices, SBOM roots | `520ac37` | 15 tests, clippy, `check_notices`, `cargo deny` |
| GS picture: depth in local memory, integer sampling and fill rule, bilinear, fog, frame masks, display circuits, local copies, faster rasteriser | `af3e766` to `f77e9a0` | Orchestrator review; 114 tests and clippy |
| Integrated `fix/sdd060-speed-4`: gap counters, VU0 `VCALLMSR`/byte access, upper-64-bit preservation, EE div-by-zero, `ERET` + COP0 interrupt gating, VBlank latency, EE FPU number set, cache + `GetCop0` syscalls, `BC0F`/`BC0T`, VIF `i`-bit interrupts, delayed `D_STAT` completion | `9a3bbad` to `5e05302` | Cherry-picked (omitted reverted pair and superseded partial MFIFO); tests + clippy |
| Integrated `fix/sdd060-video-5`: GIF per-path packet isolation, `MSKPATH3`, VRAM readback + `SIGLBLID`, VIF registers & double buffering, resumable DMA, MFIFO, stall control, EE DMA/VIF/GIF routing, lessons doc | `5c639b9` to `5333b28` | Conflict in `ee.rs` resolved keeping both `speed-4` and `video-5`; tests updated and passing |
| Integrated `fix/sdd060-iop-4` + wired live `cpal` audio: clean-room IOP R3000A emulator (`src/iop/*`), IRX loader, kernel services, SPU2 register file + DMA, whole `SifSetDma` transfers, `padPortOpen`-only registration, `Ps2Machine::take_audio_samples()` -> `AudioOutput::push()` | `2b68ac5` to `3d7efac` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `reforgeon-ps2` 185/185 tests + player/input/disc tests; 60s library triage (`development/triage-20261231.txt`) |
| IOP `thfpool` (`CreateFpl`/`DeleteFpl`/`AllocateFpl`/`pAllocateFpl`/`ipAllocateFpl`/`FreeFpl`/`ReferFplStatus`) + empty-bus `usbd` (`4..=18`) for wheel/USB IRX drivers | `1ff245a` | `cargo fmt --all --check`, `cargo clippy -p reforgeon-ps2 --all-targets -- -D warnings`, `reforgeon-ps2` 187/187 tests, release `trace_boot`/`bench_boot` built. **Triage re-run pending.** |

## Triage state at `3d7efac` (60s per title, 4 jobs, `development/triage-20261231.txt`)

`error=2 crash=2 idle=1 busy=8 draws=8` (the 2 `error` entries are PSP and Xbox images in `F:\PS2 Games`).

| Class | Title | FPS | Prims | Disc Reads | Last RPC / Notes |
| --- | --- | ---: | ---: | ---: | --- |
| **Draws** | Dragon Ball Z - Budokai Tenkaichi 3 | 30.8 | 472,305 | 278 | `0x8000131E#0`; IPU gaps (`0x10002000`/`2010`, `0x10007010..1C`); pad via DBC |
| **Draws** | Naruto Shippuden - Ultimate Ninja 5 | 11.6 | 243,162 | 27 | `0x80000593#12`; speed bottleneck |
| **Draws** | TMNT *(was `idle`)* | 6.7 | 191,628 | 387 | `0x12345678#8`; speed bottleneck |
| **Draws** | Crash of the Titans *(was `busy`)* | 5.8 | 63,383 | 94 | `0x00000012#16`; speed bottleneck |
| **Draws** | Sonic Riders - Zero Gravity | 75.4 | 54,102 | 41 | `0x53465356#32768`; IPU gaps (`0x10002000`/`2010`, `0x10007010..1C`) |
| **Draws** | Gran Turismo 4 | 133.8 | 1,687 | 4 | `0x046D046D#12` (wheel) + `read:0xFFF00000*2324` |
| **Draws** | Justice League Heroes *(was `busy`)* | 291.2 | 182 | 0 | `0x80000595#9` |
| **Draws** | Need for Speed - Most Wanted *(was `busy`)* | 448.7 | 164 | 33 | `0x046D046D#12` (`LgDev_tb_rb_Driver` needed `thfpool` + `usbd`, fixed at `1ff245a` — retest!) |
| **Crash** | Hot Wheels - Stunt Track Challenge *(was `idle`)* | 8.6 | 8 | 3 | `pc=0x001FA010`, `read:0x10003C10*4` (`VIF1_FBRST`); commercial `LIBSD`/`SDRDRV`/`CDVDSTM`/`STREAM` boot on IOP |
| **Crash** | FIFA Street 2 | 8.6 | 37 | 145 | `pc=0x00322740`, `0x80000593#4` (huge progress: 145 disc reads, 37 prims); `libmtap` version mismatch |
| **Idle** | Marvel - Ultimate Alliance | 302.2 | 0 | 1 | `0x00012114#6`; missing module on disc |
| **Busy** | Need for Speed - Underground 2 | 1841.9 | 0 | 24 | `0x046D046D#12` (wheel — retest after `1ff245a`!) |
| **Busy** | The Punisher | 1950.3 | 0 | 12 | `0x80000100#1`; loops checking pad buffer after `padPortOpen` |
| **Busy** | Marvel - Ultimate Alliance 2 | 11.3 | 2 | 24 | `0x80000100#1`; stops after `padPortOpen` |
| **Busy** | Fantastic Four | 8.8 | 3 | 0 | `0x80000001#0`; `LIBSD`/`SDRDRV`/`STREAM`/`FMODEX` boot on IOP (`62,661` audio samples); disc `open` returns `-1` for `COOKED/...` |
| **Busy** | Ghost Rider | 17.1 | 17 | 22 | `0x00525446#5`; flag in memory never written |
| **Busy** | Guitar Hero III | 7.6 | 0 | 1 | `0x80000006#0`, `read:0xFFF00000*2`; module paths on `host0:` |
| **Busy** | God of War / God of War II | 8.1 / 8.0 | 2 / 0 | 0 | `0x00123456#0`; requested module paths not on disc |
| **Busy** | *Simpsons.iso (root)* | - | 161 | 8 | `0x046D046D#12`; `LIBSD`/`SDRDRV`/`RADSOUND` boot on IOP; `LGDEVW.IRX` hit missing `usbd:4` (fixed at `1ff245a` — retest!) |

## Resume here (next session checklist)

Read `.agents/skills/rust-best-practices/SKILL.md`, `.agents/skills/rust-review/SKILL.md`, `.agents/skills/ps2-bringup/SKILL.md`, and `docs/engine/ps2-bringup-lessons.md` first.

1. **Test `1ff245a` (`thfpool` + `usbd`) immediately**:
   - Release `trace_boot` and `bench_boot` are already built at `target/release/examples/`.
   - Run `trace_boot` on `Need for Speed - Most Wanted`, `Need for Speed - Underground 2`, `Gran Turism 4`, and `C:\dev\simpsons\Simpsons.iso` to verify `LgDev_tb_rb_Driver` initializes, registers `0x046D046D`, and unblocks them.
2. **Implement SIO2 hardware + IOP `dmacman` + DualShock 2 serial protocol (highest cross-title impact)**:
   - Unblocks: live controller input in **Dragon Ball Z BT3** (`dbcman` + `ds2u_d` / `libpad2`), pad state/frame counters in **The Punisher** and **Marvel Ultimate Alliance 2**, and `libmtap` version mismatches in **Simpsons**, **Fantastic Four**, and **FIFA Street 2**.
   - Hardware design already researched in this session:
     - `dmacman` IOP library (`crates/reforgeon-ps2/src/iop/`): ordinals `4..=35` per `ps2sdk` `dmacman.h` (`sio2man` imports `28: sceSetSliceDMA`, `32: sceStartDMA`, `33: sceSetDMAPriority`, `34: sceEnableDMAChannel`, `35: sceDisableDMAChannel`).
     - SIO2 MMIO registers `0x1F80_8200..=0x1F80_8280` (`CmdQueue[16]`, `PortCtrl0/1[4]`, `DATAIN` `0x8260`, `DATAOUT` `0x8264`, `CTRL` `0x8268`, `STAT6C`/`CmdStat` `0x826C`, `STAT70`/`PortStat` `0x8270`, `STAT74`/`FifoStat` `0x8274`, `TXPOS` `0x8278`, `RXPOS` `0x827C`, `ISTAT` `0x8280`) + IOP IRQ `17`.
     - IOP DMA channels 11 (`SIO2in`, `0x1F80_1540`, IOP IRQ `44`) and 12 (`SIO2out`, `0x1F80_1550`, IOP IRQ `45`).
     - Clean-room DualShock 2 serial state machine (commands `0x40..0x4F`, modes `0x41`/`0x73`/`0x79`/`0xF3`) fed by `DualShock2State` via `SifState::write_pad_state` -> `Iop::set_pad_state`.
     - Remove `sio2man`/`padman`/`mtapman`/`dbcman`/`ds2*` from `ANSWERED_MODULES` when loaded from disc/buffer (keep `mcman`/`mcserv` in `ANSWERED_MODULES` because `mcman` requires `secrman`; games using `rom0:PADMAN` automatically fall back to existing HLE in `sif.rs`).
3. **Investigate & fix remaining title blockers**:
   - **Gran Turismo 4 `read:0xFFF00000*2324`** (also seen `2x` in Guitar Hero III): bisect among `cec4bf4`, `3f2eb1d`, `88eaec1` (`note_unmapped` masks non-MMIO addresses with `addr & 0xFFF0_0000`, so `0xFFF00000` is a negative/invalid `0xFFFx_xxxx` pointer read).
   - **Hot Wheels (`read:0x10003C10*4`, crash at `0x001FA010`)** and **FIFA Street 2 (crash at `0x00322740`)**.
   - **Fantastic Four (`cdrom0:\COOKED/... = -1`)**: inspect why disc opens return `-1`.
   - **IPU (`0x10002000`/`0x10002010`, `0x10007010..1C`)**: blocks intro movies in **Dragon Ball Z BT3** and **Sonic Riders**.
4. **Benchmark speed vs `f77e9a0` (`STATUS.md` step 3)**:
   - Measure **Naruto UN5** and **Sonic Riders** (3 runs each) against `f77e9a0` to confirm whether DMA changes regressed speed, and profile Naruto/TMNT/Crash hotspots.
5. **Full triage, playable release build, review & push**:
   - Run full 60s triage (`python tools/ps2/triage.py "F:\PS2 Games" --seconds 60 --jobs 4`).
   - Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
   - Build `--release -p reforgeon-player` (and launcher if requested) for the maintainer to test **Dragon Ball Z BT3**, **Naruto UN5**, **Sonic Riders**, **TMNT**, **Crash of the Titans**, **Gran Turismo 4**, etc. with live controller and sound on Windows 11. (Agents never open rendered frames.)
   - Remove the 3 integrated worktrees (`worktrees/ps2-{speed,video,iop}`), run independent Rust review (`.agents/skills/rust-review/SKILL.md`), update `docs/engine/ps2-bringup-lessons.md`, `docs/sdds/060-ps2-native-engine.md`, ADR note on answered vs emulated IOP modules, `CHANGELOG.md`, and push `release/v0.8.0-polish` (PR #19).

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
- **IPU:** missing, so FMV movies cannot play. **VIF stall** after an `i`-bit interrupt is not modelled.
- **Sound:** `ADSR` registers, volume sweeps, and reverb are ignored in `Spu2State`.
- **Privacy (decided):** launcher only records runtime issues locally; filing public GitHub issues is manual (`tools/telemetry/sync_github_issues.py --sync`).
- **Settings/Launcher/Packages:** internal resolution/graphics backend settings have no effect yet; no memory/time limit on running games; launcher lacks keyboard focus/gamepad nav and `--reduced-motion`; non-x64-Windows packages do not bundle the player yet.

## Development machine notes

- Antivirus can hold a freshly built build script open (`os error 32` / `os error 5`). Cleaning that crate (`cargo clean --release -p cpal`) and rebuilding resolves it.
- Worktrees build only `-p reforgeon-ps2`.

## Not yet verified

- Visual inspection of rendered game frames (maintainer only), audible sound output on real speakers, live button presses reaching games, full `cargo test --workspace` after `1ff245a`, triage after `1ff245a`, Linux CI with new packages, and launcher UI clicks / Windows installer build.
