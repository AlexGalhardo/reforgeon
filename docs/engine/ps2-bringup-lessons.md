# PS2 bring-up: lessons so far

What already went wrong in `crates/reforgeon-ps2` and which approaches were set aside, so that later work does not repeat them. The procedure is in the [`ps2-bringup`](../../.agents/skills/ps2-bringup/SKILL.md) skill; the parallel workflow is in [`ps2-parallel-bringup.md`](../../.agents/workflows/ps2-parallel-bringup.md).

## Bugs found, by symptom

| Symptom | Cause |
| --- | --- |
| Every title hangs after binding a service | The SIF `REND` reply layout was off by one field |
| Endless retries right after loading a library | The library version check (function `0xFF`) answered the wrong release |
| Title waits forever on a file call | FILEIO 3.x results are asynchronous and were never delivered |
| Semaphores misbehave | Wrong syscall numbers, and `CreateSema` read `init_count` at the wrong offset |
| Words written to the scratchpad vanish or change | Scratchpad access aliased the timer registers |
| Bugs far from their cause | Unhandled instructions ran as silent no-ops; `MTSAB`/`MTSAH` ran as multiplies |
| Broken geometry | `XGKICK` and `XTOP` swapped, VU1 branch without delay slot, wrong `ITOF`/`FTOI`, VIF1 `UNPACK` out of step |
| `sceCdSearchFile` repeats forever | The result was written to the reply buffer, not to the address inside the request |
| The same sector is read over and over | `sceCdGetError` answered 1 (aborted) instead of 0 |
| Title decides the disc is not ready | `sceCdNCmdDiskReady` answered 1 instead of 2 |
| Threads are created and never start; main thread sleeps forever | COP0 `Status.IE` started clear, so the kernel library refused `StartThread` without any syscall |
| Random memory cleared when a thread starts | `ReferThreadStatus` did not report the stack, which the library uses to build the first context |
| Endless retries of `open`, or no disc reads at all | No file below the root was ever found: the HLE passed `\`-separated paths to `reforgeon-disc`, which splits on `/` |
| Title polls CDVD S-command `0x0C` forever | `sceCdStatus` got the default answer 1, which means the tray is open |
| Wrong file names such as `<file>\<other file>` | A probe with a relative path and no device succeeded; it must fail |
| Picture black or noise although primitives are drawn | GS memory was addressed linearly: data uploaded in one format or buffer width is sampled in another |
| Depth buffer overwritten by 2D draws | `TEST.ZTE = 0` must neither test nor write depth |
| Depth cleared through a frame buffer has no effect | Z formats swap the block halves of the page; a plain colour layout does not match |
| Sprites shifted or smeared by one texel | Pixels are sampled at integer positions; the far edge of the fill rule is excluded |
| Picture cropped or doubled | `DISPLAY` `MAGH`/`MAGV` scale the circuit; `DW`/`DH` are in video clocks, not pixels |
| VU0 microprogram read as `VIFcode`s | The library sets `CHCR.TTE` with a byte store, which was dropped |
| Packet garbled when two GIF paths overlap | Each path needs its own `GIFtag` |

The `Status.IE` fix alone took one title from 1 to 147,812 drawn primitives. A single wrong answer of the kernel can look like a graphics problem. The path fix took another from 2 to 274,833, and the drive status a third from 0 to 147,828.

The default answer of an unhandled RPC (1) is a real status code in several services: check what 1 means before trusting a title to ignore it.

## Mistakes in how we worked

- **Counting retries as progress.** `disc_reads` jumped from 4 to 1,186 and every read was the same sector. Check that sectors and calls advance.
- **Looking only for missing features.** Most hangs came from a wrong answer to a call the engine did handle.
- **Truncating tool output** and then concluding that something never happened. Print the whole list before saying a syscall is absent.
- **Editing versioned files with scripts.** Use the editor tools; never revert with `git checkout -- <file>`.
- **Too short a triage.** At 600 frames (10 seconds of guest time) a title that drew 147,812 primitives in a longer run showed 2. Bound triage by wall-clock time and give it a high frame limit.
- **Trusting one benchmark run.** The development machine is loaded by other programs. Repeat and report the spread, and do not stop the maintainer's programs.

## Optimisations that did not help

Measured on the interpreter: LTO, `codegen-units`, turning overflow checks off and changing the event quantum made no measurable difference. What helped was moving the syscall arm out of the instruction step, which shrank its stack frame from 520 to 48 bytes.

## Approaches set aside

| Approach | Status | Why |
| --- | --- | --- |
| Rewrite PCSX2 or `ps2-native-recomp` in Rust | Rejected by the maintainer, 2026-12-22 | Current versions are GPL-3.0 and are read as reference only, never translated (ADR-0021), and translating more than 76,000 lines of C++ only reaches where the original already is |
| Run the latest `ps2-native-recomp` as a separate program | Not chosen by the maintainer, 2026-12-22 | It is the fastest route to playable titles by its author's reports, which were not verified here; the maintainer chose the Rust engine only |
| Agents split by title | Rejected before trying | Titles share the engine: conflicts and repeated work |

The choice is recorded in the [amendment to ADR-0015](../adrs/0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime). The fate of the engine fork and the replanning of EPIC-025 and EPIC-026 are still open.

## Current limits

As of 2026-12-22 no title is playable. Titles that compute a lot run at about 8 to 10 guest frames per second, so speed blocks play even where boot and picture work.
