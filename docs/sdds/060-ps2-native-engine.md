# SDD-060: Native Rust PlayStation 2 engine (`reforgeon-ps2`)

## Summary

- Status: Implemented (active iterative bring-up, recorded 2026-12-21).
- `reforgeon-ps2` is REFORGEON's own `#![forbid(unsafe_code)]` Rust static recompiler and PlayStation 2 runtime. No third-party emulator code is copied or linked; other projects are reference only (ADR-0021).
- Since 2026-12-22 the launcher builds a game by packaging the prebuilt `reforgeon-player`, with no compiler (ADR-0022).
- It pairs with `reforgeon-disc` (read-only ISO 9660 / CHD access, LSN lookup, and bounded sector reads) and `reforgeon-input` (DualShock 4, DualSense, and Xbox mapped to DualShock 2 ports 1–4).
- All core PS2 hardware subsystems exist and are unit-tested (`27` lib tests in `reforgeon-ps2`, `96` in `reforgeon-disc`, `8` in `reforgeon-input`): EE R5900 CPU (incl. full MMI0–MMI3, FPU, COP0/COP2, Timers T0–T3), EE Kernel HLE, DMAC, VIF1, VU1, GS (4 MiB VRAM, textures, 32-bit Z-buffer, alpha blend), SIF / 2 MiB IOP RAM / CDVD / PADMAN, and SPU2 (48-voice 4-bit ADPCM mixer).
- Commercial boot progress is measured empirically via the metadata-only `trace_boot` tool and standalone `--smoke-seconds` runs; as of 2026-12-21, commercial boot ELF execution reaches live DMAC/GIF/VIF1 VRAM uploads (`14,752` VRAM writes, `7,400` GIF quadwords, `4` VIF1 transfers, `0` unimplemented instructions) on tested titles, while full 3D commercial gameplay remains in progress.
- This document serves as the canonical engineering reference and onboarding guide for future human contributors and AI agents extending `reforgeon-ps2`.

## 1. Purpose, scope and non-negotiable rules

`reforgeon-ps2` turns a user-owned PlayStation 2 disc image (`.iso` or `.chd`) into a standalone native Rust desktop executable whose runtime executes the game without shipping disc images, BIOS, keys, assets, or copyleft code.

Every contributor and AI agent working on this crate shall follow these binding rules:

1. **Our own code:** Start from public PlayStation 2 hardware documentation (EE Core Instruction Set, EE User's Manual, VU User's Manual, GS User's Manual, SPU2 specifications) and empirical metadata telemetry. Other PS2 projects, copyleft ones such as PCSX2 included, may be read as reference ([ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md)); never copy or translate their source, and name in the commit what informed a change.
2. **Memory safety:** Keep `#![forbid(unsafe_code)]` across `reforgeon-ps2`, `reforgeon-disc`, and `reforgeon-input`. Never panic (`unwrap`/`expect`/unchecked indexing) on guest-controlled memory, addresses, or disc bytes.
3. **No game data in the repository:** Never commit, paste, or log disc contents, BIOS dumps, file listings, disassembly, or proprietary assets. Diagnostics emit aggregate hardware metadata only (PCs, syscall IDs, SIDs, CIDs, transfer counts, FPS).
4. **Evidence over claims:** Every hardware fix shall be accompanied by a unit test that fails without the fix and a verified `trace_boot` or standalone `--smoke-seconds` run.

## 2. Crate and module architecture

```mermaid
flowchart LR
    disc["reforgeon-disc<br/>ISO 9660 / CHD<br/>locate_file, read_sectors"] --> sif["sif.rs<br/>SIF + 2 MiB IOP RAM<br/>CDVD, FILEIO, LOADFILE, PADMAN"]
    input["reforgeon-input<br/>DS4, DualSense, Xbox, Keys"] --> sif
    elf["elf.rs<br/>MIPS ELF32 loader"] --> ee["ee.rs<br/>R5900 CPU + Kernel HLE<br/>32 MiB RAM, Timers, INTC"]
    r5900["r5900.rs<br/>R5900 decoder"] --> ee
    r5900 --> recomp["recompiler.rs<br/>CFG discovery, Rust lifter,<br/>standalone GPUI runner"]
    ee <--> sif
    ee --> dmac["dmac.rs<br/>DMAC Ch1 VIF1, Ch2 GIF, Ch6 SIF1"]
    dmac --> vif["vif.rs<br/>VIF1 unpacker (13 formats)"]
    vif --> vu["vu.rs<br/>VU1 Micro/DataMem + XGKICK"]
    vu --> gs["gs.rs<br/>GS 4 MiB VRAM, Z-buffer,<br/>Textures/CLUT, Alpha, BMP"]
    dmac --> gs
    dmac --> sif
    ee --> spu2["spu2.rs<br/>SPU2 2 MiB RAM<br/>48-voice 4-bit ADPCM mixer"]
    gs --> recomp
    spu2 --> hw["hw.rs<br/>Ps2Machine container"]
    ee --> hw
```

| Module | Path | Responsibility |
| --- | --- | --- |
| `elf` | `crates/reforgeon-ps2/src/elf.rs` | Bounds-checked MIPS ELF32 parser and executable word iterator |
| `r5900` | `crates/reforgeon-ps2/src/r5900.rs` | Typed MIPS R5900 instruction decoder (MIPS-III, MMI, COP0, FPU, COP2) |
| `ee` | `crates/reforgeon-ps2/src/ee.rs` | `EeState` (32 MiB RAM, 16 KiB Scratchpad, MMIO, instruction execution) and `KernelHle` syscalls |
| `events` | `crates/reforgeon-ps2/src/events.rs` | Guest clock in EE cycles: vertical blank, timers T0–T3, alarms, DMA completion, GS events and interrupt delivery |
| `sched` | `crates/reforgeon-ps2/src/sched.rs` | Priority scheduler without time slicing; blocking and idle |
| `mmi` | `crates/reforgeon-ps2/src/mmi.rs` | 128-bit multiply, divide, shuffle and `HI`/`LO` transfers |
| `dmac` | `crates/reforgeon-ps2/src/dmac.rs` | `DmacState` normal/chain DMA engine for `VIF0`, `VIF1`, `GIF`, `SIF1`, `fromSPR` and `toSPR` |
| `vif` | `crates/reforgeon-ps2/src/vif.rs` | `Vif1State` packet parser (`STCYCL`, `OFFSET`, `BASE`, `ITOP`, `STMOD`, `MARK`, `STMASK`, `STROW`, `STCOL`, `MPG`, `MSCAL`/`MSCALF`/`MSCNT`, `DIRECT`/`DIRECTHL`, and all 13 `UNPACK` formats) |
| `vu` | `crates/reforgeon-ps2/src/vu.rs` | `Vu1State` 16 KiB MicroMem + 16 KiB DataMem dual-issue Upper/Lower executor with `XGKICK` streaming to `GsState` |
| `gs` | `crates/reforgeon-ps2/src/gs.rs` | `GsState` 4 MiB VRAM, 32-bit Z-buffer, `GIFtag` (`PACKED`/`REGLIST`/`IMAGE`/`A+D`), rasterizer (`POINT`/`LINE`/`SPRITE`/`TRIANGLE`), textures (`PSMCT32`/`24`/`16`, `PSMT8`/`4` CLUT, `TFX`), alpha test/blend, and 32bpp top-down BMP scanout |
| `sif` | `crates/reforgeon-ps2/src/sif.rs` | `SifState` MMIO/kernel regs, 2 MiB IOP RAM, 2-descriptor `SifSetDma`, `SIF0` `REND`/`SET_SREG` replies, and HLE for `FILEIO`, `IOPHEAP`, `LOADFILE` (`SifLoadElf`), `CDVD` (`INIT`/`SCMD`/`NCMD`/`SEARCHFILE`), and `PADMAN` |
| `spu2` | `crates/reforgeon-ps2/src/spu2.rs` | `Spu2State` 2 MiB Sound RAM, 48 voices, 4-bit PS2 ADPCM 16-byte block decoder (5 predictor filters), pitch accumulator, ADSR envelope, and 48 kHz stereo mixer |
| `hw` | `crates/reforgeon-ps2/src/hw.rs` | `Ps2Machine` top-level container wiring `EeState`, `Spu2State`, `PadBank`, and 8 MiB memory card buffer |
| `recompiler` | `crates/reforgeon-ps2/src/recompiler.rs` | 6-stage native Rust static recompiler (ISO mount, ELF parse, CFG function discovery, Rust translation unit emission, standalone GPUI Kit Windows 11 binary build) |
| `video` | `crates/reforgeon-ps2/src/video.rs` | 10 desktop monitor aspect-ratio presets (`Auto`, `16:9`, `16:10`, `21:9`, `32:9`, `4:3`, `5:4`, `3:2`, `24:10`, `32:10`, `17:9`) and HUD helpers |
| `telemetry` | `crates/reforgeon-ps2/src/telemetry.rs` | `IssueRecorder`, `PerfMonitor` (DWM-aware EMA FPS / frame-spike detector), and panic hook writing local JSONL + `LATEST_ISSUES.md` |

## 3. Emotion Engine CPU, memory map and ABI invariants

Future agents modifying `ee.rs` shall preserve these verified PlayStation 2 EE invariants:

### 3.1 Address translation

| Virtual range | Physical mapping | Purpose |
| --- | --- | --- |
| `0x0000_0000..0x0200_0000` | Direct `ram[0..32 MiB]` | Cached main EE RAM |
| `0x2000_0000..0x2200_0000` | `addr & 0x01FF_FFFF` | Uncached main EE RAM mirror |
| `0x3000_0000..0x3200_0000` | `addr & 0x01FF_FFFF` | Uncached Accelerated (`UCAB`) main EE RAM mirror (used heavily by GIF/VIF/SIF libraries) |
| `0x7000_0000..0x7000_4000` | `scratchpad[0..16 KiB]` | EE fast Scratchpad RAM (`SPR`) |
| `0x8000_0000..0x8200_0000` | `addr & 0x01FF_FFFF` | `KSEG0` kernel RAM (holds syscall table at `0x8001_0000`) |
| `0x1000_0000..=0x1000_1830` | `timer_*[0..4]` | EE Timers `T0..T3` (`COUNT`, `MODE`, `COMP`, `HOLD`); `Tn_MODE` bits 10 (`EQUF`) and 11 (`OVFF`) are write-1-to-clear |
| `0x1000_5000` / `0x1000_6000` | `vif1` / `gs` | Direct 32-bit/128-bit `VIF1` and `GIF` FIFO ports |
| `0x1000_8000..=0x1000_E030` | `dmac` | DMAC channel and global control registers |
| `0x1000_F000` / `0x1000_F010` | `intc_stat` / `intc_mask` | `INTC_STAT` (write-1-to-clear) and `INTC_MASK` (write-1-to-toggle) |
| `0x1000_F200..=0x1000_F260` | `sif` | SIF `MSCOM`, `SMCOM`, `MSFLAG`, `SMFLAG`, `CTRL`, `BD6` |
| `0x1200_0000..=0x1200_1080` | `gs` | Privileged GS registers (`PMODE`, `SMODE2`, `DISPFB1/2`, `DISPLAY1/2`, `BGCOLOR`, `CSR`) |

### 3.2 MMI opcode groups (critical pitfall)

The R5900 primary opcode `0x1C` (`MMI`) dispatches four SIMD sub-tables by `funct = word & 0x3F` and `sub = (word >> 6) & 0x1F`. Do **not** swap `MMI1` (`0x28`), `MMI2` (`0x09`), and `MMI3` (`0x29`):

- `funct = 0x08` (**`MMI0`**): `PADDW`, `PSUBW`, `PCGTW`, `PMAXW`, `PADDH/B`, `PSUBH/B`, `PADDSW/H/B`, `PSUBSW/H/B`, `PEXTLW (0x12)`, `PPACW (0x13)`, `PEXTLH/B`, `PPACH/B`, `PEXT5 (0x1E)`, `PPAC5 (0x1F)`.
- `funct = 0x28` (**`MMI1`**): `PABSW/H`, `PCEQW/H/B`, `PMINW/H`, `PADDUW/H/B`, `PSUBUW/H/B`, `PEXTUW/H/B`, `QFSRV (0x1B)`.
- `funct = 0x09` (**`MMI2`**): `PMFHI (0x08)`, `PMFLO (0x09)`, `PINTH (0x0A)`, `PCPYLD (0x0E)`, `PAND (0x12)`, `PXOR (0x13)`.
- `funct = 0x29` (**`MMI3`**): `PMTHI (0x08)`, `PMTLO (0x09)`, `PINTEH (0x0A)`, `PCPYUD (0x0E)`, `POR (0x12)`, `PNOR (0x13)`, `PCPYH (0x1B)`.
- Scalar `MMI`: `MADD (0x00)`, `MADDU (0x01)`, `PLZCW (0x04)`, `MFHI1..MTLO1 (0x10..=0x13)`, `MULT1/MULTU1/DIV1/DIVU1 (0x18..=0x1B)`, `MADD1/MADDU1 (0x20..=0x21)`, and packed shifts `PSLLH/PSRLH/PSRAH/PSLLW/PSRLW/PSRAW (0x34..=0x3F)`.

`POR` (`0x29/0x12`) and `PCPYUD` (`0x29/0x0E`) are emitted by `ee-gcc` for 128-bit register moves and `memcpy` loops; misrouting them silently corrupts game decompression and struct copies.

### 3.3 EE Kernel HLE syscall ABI pitfalls

| Syscall | Name | Critical ABI requirement |
| --- | --- | --- |
| `0x10..0x1F` | `Add/Remove/Enable/Disable` `Intc`/`Dmac`, alarms | Store handlers with their `$gp`; deliver each interrupt when its cause happens, on an interrupt stack below 1 MiB, only while `Status.EIE` is set; handlers never switch threads |
| `0x20..0x3A` | Thread scheduler | Lowest priority number runs; no time slicing; `WakeupThread` before `SleepThread` is counted; return sentinel `0x0000_0FF4` ends a thread |
| `0x40..0x49` | Semaphores | `CreateSema` reads `ee_sema_t.init_count` (+8) and `max_count` (+4). `WaitSema (0x44)` and `SignalSema (0x42/0x43)` return `sid`; `PollSema (0x45/0x46)` returns `sid` or `-1`; `ReferSemaStatus` is `0x47/0x48`. `WaitSema` with no token blocks, and the CPU idles until an interrupt when nothing can run |
| `0x74` / `0x83` | `SetSyscall` / `FindAddress` | Store handlers in `0x8001_0000 + num * 4` so `libkernel` `FindAddress(0x8000_0000, 0x8008_0000, ...)` resolves syscall table slots |
| `0x77` / `0x79` / `0x7A` | `SifSetDma` / `SifSetReg` / `SifGetReg` | Preserve `sys_regs[0..4]` (`SUBADDR`, `MAINADDR`, `RPCINIT`); negative syscall IDs (`-1..-127`) map via `raw_v1.unsigned_abs()` without `i8` truncation so `0x83` and `0xFC` remain positive |
| `0x7C` | `Deci2Call` | Must return `-1` (`0xFFFF_FFFF`) on retail profiles so games do not spin forever awaiting a DevKit DECI2 TTY response |
| `0xFC` / `0xFD` | `SetAlarm` / `ReleaseAlarm` | Fire pending alarm callbacks via `invoke_callback3(func, id, time, arg)` on an isolated interrupt stack (`0x01F8_FF00`, return sentinel `0x0000_0FF0`) |

## 4. SIF, IOP 2 MiB RAM, CDVD and PADMAN protocol

1. **Two-descriptor `sceSifCallRpc` transfers:** Guest `SifSetDma` sends either a 2-descriptor array (`[send_buf -> iop_dst, SifRpcCallPkt_t -> sub_addr]`) or two consecutive 1-descriptor calls. `SifState::execute_sif_set_dma` mirrors all transfers into 2 MiB `iop_ram`, distinguishes SIF system commands (`cid` in `0x8000_0000..=0x8000_0020`) from raw RPC data, and retains the raw payload in `last_send_payload` for `handle_rpc_call`.
2. **Exact SID preservation:** Many PS2 RPC service IDs are odd (`SID_FILEIO = 0x8000_0001`, `SID_IOPHEAP = 0x8000_0003`, `SID_CDVD_SCMD = 0x8000_0593`, `SID_CDVD_NCMD = 0x8000_0595`, `SID_CDVD_SEARCHFILE = 0x8000_0597`). `SifState` maps synthetic IOP server pointers (`0x0004_0000 + N * 0x100`) to exact 32-bit SIDs via `server_handles: BTreeMap<u32, u32>` rather than bit-tagging bit 0.
3. **IOP reset & `sceSifInitCmd` handshake:** When a game resets the IOP (`SIF_CMD_RESET = 0x8000_0003`) and calls `sceSifInitCmd` (`SIF_CMD_INIT = 0x8000_0002`), `SifState` keeps `SMFLAG` ready (`0x0006_0000`), restores `SUBADDR` / `RPCINIT`, and posts a `SIF_CMD_SET_SREG (0x8000_0001, index = 0, value = 1)` packet into `MAINADDR` (`sys_regs[1]`) triggering `DMAC 5`. This unblocks `while (sceSifGetSreg(0) == 0)` in Sony `libkernel`.
4. **Real ISO 9660 LSN sector reads:** `SID_CDVD_SEARCHFILE` calls `DiscImage::locate_file` to return exact `(lsn, size)` in `sceCdlFILE`; `SID_CDVD_NCMD` (`sceCdRead` / `sceCdReadDVDV`) calls `DiscImage::read_sectors` directly into EE RAM; `SID_LOADFILE` RPC `1` (`SifLoadElf`) loads secondary ELF segments directly from the mounted disc image.
5. **Live `PADMAN` DMA injection:** `SifState::write_pad_state` writes the 32-byte DualShock 2 `padButtonStatus` packet (status `0x00`, mode `0x79`, active-low buttons, right/left sticks, L2/R2 pressures) to both 128-byte `libpad` double-buffer slots (`+0` and `+128`).

6. **`SIF0` replies:** RPC completions use the `SifRpcRendPkt_t` layout (16-byte header, `rec_id`, `pkt_addr`, `rpc_id`, `client`, `cid`, `server`, `buf`, `cbuf`), are queued, and each one is written to `MAINADDR` right before its `DMAC 5` handler runs.

7. **Library version:** `LOADFILE` and `FILEIO` function `0xFF` answer with the four-digit release tag embedded in the program (`PsIIlibkernl3000`); any other answer makes the library retry forever.
8. **Asynchronous `FILEIO` (3.x):** the `0xFF` call passes an EE buffer. Later calls carry `{semaphore, result pointer, result size, flags}` before the arguments; the IOP writes `{semaphore, result pointer, result size, 0, result}` to the buffer and sends command `0x8000_0011`.

## 5. Diagnostic and bring-up workflow for future AI agents

When unblocking a new commercial title or investigating a hang/visual regression, follow this loop:

1. **Run the metadata-only boot tracer** (never commit or paste game data):

   ```bash
   REFORGEON_TRACE_STEPS=5000000 cargo run --release -p reforgeon-ps2 --example trace_boot -- <path-to-local-iso>
   ```

   Set `REFORGEON_TRACE_CALLS=1` to also print the last guest calls and syscalls (addresses and arguments only).

2. **Read the telemetry lines in order:**
   - `unimpl=[...]`: Fix any missing R5900/MMI/FPU/COP2 instructions first.
   - `BAD_PC=...`: Indicates a corrupted jump target, wrong branch-likely/delay-slot behavior, wrong memory mirror, or an unpopulated RPC receive buffer.
   - `threads=[...]`: Check if `T1` is blocked on `sem=Some(N)` (look for an unfired `SetAlarm`, `INTC` timer, or `SIF0`/`DMAC 5` completion).
   - `hot=[...]` + `syscalls=[...]`: Identify which MMIO register (`0x1000_xxxx` / `0x1200_xxxx`), syscall, or `SIF` SID/CID is spinning.
   - `dma_gif`, `dma_vif1`, `vu1_kick`, `gif_qw`, `gs_prims`, `vram`: Measure visual pipeline progression.
3. **Add a clean-room unit test** in the affected module (`ee.rs`, `sif.rs`, `dmac.rs`, `vif.rs`, `vu.rs`, `gs.rs`, `spu2.rs`, or `reforgeon-disc`) that reproduces the missing hardware behavior without game data.
4. **Verify a full standalone native binary** end-to-end:

   ```bash
   cargo run --release -p reforgeon-ps2 --example forge_iso -- <iso> <local-out-dir> "<Title>"
   cargo build --release --manifest-path <local-out-dir>/native-rust-src/Cargo.toml
   ```

   Launch the generated binary with `--smoke-seconds 4 --report-json <report.json>` and confirm exit code `0`, healthy FPS, and `Open issues: 0` in `development/runtime-issues/LATEST_ISSUES.md`.
5. **Run all workspace gates before committing:**

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   python -I tools/release/check_old_names.py
   python -I tools/release/check_content.py . --kind tree
   ```

## 6. Verified status and remaining milestones toward full 3D commercial playability

### Verified locally (2026-12-21)

- Clean-room unit tests: `27/27` in `reforgeon-ps2`, `96/96` in `reforgeon-disc`, `8/8` in `reforgeon-input`, `17/17` in `reforgeon-app`, `0` clippy warnings across the workspace.
- Standalone native binary smoke suite: tested commercial titles compile cleanly in `--release` and run at desktop VSync (~74–75 FPS) with `0` open runtime telemetry issues.
- Commercial boot depth: tested titles execute with `0` unimplemented instructions, complete IOP reset + `sceSifInitCmd` + `DMAC 5` `SIF0` handshakes, register `INTC` GS/VBlank/Timer handlers, and submit live `DMAC GIF` / `VIF1` / `GS` VRAM uploads (`14,752` VRAM writes, `7,400` GIF quadwords, `4` VIF1 transfers recorded on a commercial title).

### Planned next engineering layers (priority order for future agents)

1. **Complete `CDVD` async callbacks & custom IOP RPC coverage:** Support asynchronous `sceCdRead` completion callbacks (`sceCdCallback`), `CDVD` `0x8000_059C` power/read extensions, `MCMAN`/`MC2` persistent 8 MiB card files, and clean HLE or IOP-side execution for game-specific IOP audio/streaming modules.
2. **Full `GS` VRAM swizzling & GPU-accelerated backend:** Add PS2 page/block/column VRAM swizzling (`PSMCT32`, `PSMCT16`, `PSMT8`, `PSMT4`, `PSMZ32`/`24`/`16`), bilinear filtering, mipmaps, render-to-texture, and a hardware-accelerated `wgpu` backend to keep 3D scenes at 60 FPS at 1x–4x internal scale.
3. **Full `COP2` (`VU0` macro/micro) & remaining `DMAC` channels:** Complete `VU0` macro-mode instructions (`VADD`, `VMUL`, `VMADD`, `VDIV`, `VSQRT`, `VCLIP`, `VITOF`/`VFTOI`), `DMAC` Ch0 (`VIF0`), Ch5 (`SIF0` chain), and Ch8/Ch9 (`fromSPR`/`toSPR`).
4. **Live host audio output for `SPU2`:** Connect `Spu2State::mix_frames` to an allow-listed low-latency host audio output stream and wire IOP `SPU2` DMA4/DMA7/MMIO registers.
5. **True static block lifting in `recompiler.rs`:** Expand `emit_lifted_function` from conservative single-step stubs into full basic-block native Rust codegen with direct branch/call dispatch to multiply EE throughput for 3D games.
