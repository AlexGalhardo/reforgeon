# References

Inventory of the external projects this project studies, tests against or may depend on. Consulted on 2026-11-28.
Licence observations are engineering notes, not legal advice. See [ADR-0001](adrs/0001-project-license.md) for the licence decision and the provenance rule.

## Reuse policy

- Reference code is never copied indiscriminately. Translating code to Rust does not remove licence obligations.
- No code without an explicit licence, no proprietary code, no leaked code.
- Disc images, BIOS, firmware, keys and game assets are never distributed.
- Reference sources are kept outside the repository and are never built or executed without a specific decision.
- Since 2026-12-22 ([ADR-0021](adrs/0021-agpl-licence-and-own-rust-engine.md)) other projects, copyleft ones included, may be read as reference. Their code is not copied, translated or linked, and a commit names the reference that informed it. The restrictions in the tables below were written under the earlier, narrower reading rule.
- Each reference has one integration decision: direct dependency, FFI, external process, fork, upstream contribution, independent implementation, or discard.

## In use since 2026-12-22

The launcher depends on GPUI Kit (`gpui-kit` 1.0.0, Apache-2.0) through crates.io ([ADR-0020](adrs/0020-launcher-ui-in-gpui-kit.md)). The PlayStation 2 engine is the project's own code; the sources below that describe a C++ engine as a choice record the state of their date.

## Acquired for study

| Reference | Licence | Commit | Languages | Modules of interest | Restrictions | Integration decision |
| --- | --- | --- | --- | --- | --- | --- |
| [exoteric33/ps2-native-recomp](https://github.com/exoteric33/ps2-native-recomp) | MIT | `955a125621` (2026-11-28) | C++, Python, WGSL | EE translator, HLE kernel, IOP interpreter, VU1 recorder/translator, GS compute renderer, build driver | One month old, single main author, largely AI-assisted; provenance checked by audit of the pinned commit only; C++ | External process for spike S1 and the first vertical slice; read as design reference; no code copied |
| [snuri00/ps2-web-recomp](https://github.com/snuri00/ps2-web-recomp) | MIT | `d8a0a45227` (2026-11-12) | C++, Python, WGSL | Original recompiler and runtime design notes, WebAssembly path | Superseded by its descendant for native use | Read as design reference; not a dependency |
| [jpd002/Play-](https://github.com/jpd002/Play-) | BSD-2-Clause style (License.txt) | `1f27232772` (2026-10-24) | C++, C/C++ headers, docs | HLE BIOS (PS2OS), IOP HLE modules, IPU, SPU2, GS handlers | C++; any adapted table or snippet needs the BSD notice and an ADR | Read as behaviour reference; independent Rust implementation |
| [unknownbrackets/ps2autotests](https://github.com/unknownbrackets/ps2autotests) | ISC | `97469ffbed` (2019-11-16) | C++, C, C/C++ headers | CPU, FPU, MMI, VU, DMA, GS, kernel and IOP test programs with expected output | Frozen since 2019; binaries embed SDK code; per-file licences to confirm before redistribution | Test fixtures (local first; public CI after licence check) |
| [N64Recomp/N64Recomp](https://github.com/N64Recomp/N64Recomp) | MIT | `598ce20800` (2026-11-03) | C++, C/C++ headers, docs | Function-per-symbol C emission, lookup table for indirect calls, overlay and patch model | Relies on symbols from decompilation projects, which retail PS2 executables lack | Read as design reference |
| [hedge-dev/XenonRecomp](https://github.com/hedge-dev/XenonRecomp) | MIT | `ddd128bcca` (2025-08-04) | C, C++, C/C++ headers | Jump-table detection, perfect-hash dispatch table, output splitting | Last push 2025-08; per-game configuration required | Read as design reference |
| [Cor3Duo/kirikae](https://github.com/Cor3Duo/kirikae) | Apache-2.0 (API) / MIT OR Apache-2.0 (README) | `304a109311` (2026-11-07) | Rust, Python, docs | Rust static recompiler on Cranelift with interpreter fallback and profile-guided re-translation | Early preview for another console; licence statement differs between sources | Read as design reference for spike S2 |
| [yuias/PS2e](https://github.com/yuias/PS2e) | MIT | `74ed046d42` (2026-11-03) | Rust, docs, Python | Rust PS2 emulator: interpreters and JITs, debugger stub | Single author, needs a BIOS dump, accuracy unverified | Read; evaluate later as secondary oracle; not a dependency |
| [ps2dev/ps2sdk](https://github.com/ps2dev/ps2sdk) | AFL-2.0 | `37a871c4b1` (2026-11-26) | C, C/C++ headers, asm | Kernel and SIF/RPC headers, IOP module interfaces, syscall numbers | AFL-2.0 is reported as GPL-incompatible; code is not copied into project crates | Read for interface facts; build test fixtures as separate artefacts |
| [google/skills](https://github.com/google/skills) | Apache-2.0 | `10c799ee69` (2026-11-27) | docs, Python | skills/developers/migrate-to-rust (methodology only) | Written for source migration; conflicts with project gates are recorded in research/testing.md | Adapt ideas; nothing executed |
| [ran-j/PS2Recomp](https://github.com/ran-j/PS2Recomp) | GPL-3.0 | `ccc1655f4f` (2026-11-24) | C/C++ headers, C++, docs | Analyzer, R5900 decoder, runtime, IOP layer, per-game TOML model | GPL-3.0: no code reuse; read only for test, oracle and audit work | Restricted reading; possible external process if the first tool is abandoned |
| [Arntzen-Software/parallel-gs](https://github.com/Arntzen-Software/parallel-gs) | LGPL-3.0 | `cc6184af7e` (2026-10-06) | C++, C/C++ headers, docs | Vulkan compute GS renderer with GIF-level API and GS dump replay | LGPL-3.0, C++ and Vulkan; linking it needs a new ADR | Candidate for later evaluation; not a dependency today |
| [Ketbome/gh3-decomp](https://github.com/Ketbome/gh3-decomp) | AGPL-3.0 | `5f24db7eb6` (2026-10-25) | C++, docs, Python | Matching decompilation of Guitar Hero III (PS2): function names and structure | AGPL-3.0 and derived from proprietary code: restricted reading; legal review before using even symbol names | Restricted reading; no reuse |
| [noahbaxter/GHClassic](https://github.com/noahbaxter/GHClassic) | GPL-3.0 | `4432149291` (2026-11-25) | C++, C/C++ headers, Python | Guitar Hero II recompilation with custom-song loading | GPL-3.0; different game engine from Guitar Hero III | Restricted reading; no reuse |
| [PCSX2/pcsx2](https://github.com/PCSX2/pcsx2) | GPL-3.0-or-later | `c8e5f56927` (2026-11-28) | C++, C/C++ headers, docs | PINE IPC, savestate layout, GS dump runner, GameIndex data (sparse checkout only) | GPL-3.0+: never linked or ported; needs a user-supplied BIOS dump; read only for test, oracle and audit work | Separate process as oracle (official binary release); restricted reading of the sparse source |

## Acquired on 2026-11-28 for the universal platform direction

Shallow clones kept outside the repository, never built or executed. Licence, commit, technique and the reason for each are in [`research/03-catalogo-de-referencias.md`](research/03-catalogo-de-referencias.md) (Portuguese), sections 2 to 7. The integration decisions that matter for planned work:

| Reference | Licence | Integration decision |
| --- | --- | --- |
| [sp00nznet/psprecomp](https://github.com/sp00nznet/psprecomp), [jessicanataliagta/PSPRecomp](https://github.com/jessicanataliagta/PSPRecomp) | MIT | Read as design references for the second console (ADR-0016); a ported unit keeps its notice and gets a provenance record |
| [pspdev/pspsdk](https://github.com/pspdev/pspsdk), [uofw/uofw](https://github.com/uofw/uofw), [overdrivenpotato/rust-psp](https://github.com/overdrivenpotato/rust-psp) | BSD-3-Clause, MIT, MIT | Interface and behaviour facts; build the project's own test programs |
| [Decompollaborate/rabbitizer](https://github.com/Decompollaborate/rabbitizer) | MIT | Candidate development-only oracle for instruction decoding (needs dependency approval) |
| [hrydgard/ppsspp](https://github.com/hrydgard/ppsspp) | GPL-2.0-or-later | Separate process as oracle; restricted reading, except inside an approved ADR-0013 pilot |
| [hrydgard/pspautotests](https://github.com/hrydgard/pspautotests) | none (placeholder licence file) | Run locally as tests only; never copied or redistributed |
| GPL recompilers and emulators of any console listed in the catalogue | GPL family, MPL-2.0 | Restricted reading only; no integration planned |
| [gfx-rs/wgpu-native](https://github.com/gfx-rs/wgpu-native), [rt64/rt64](https://github.com/rt64/rt64), [icicle-emu/icicle-emu](https://github.com/icicle-emu/icicle-emu) | MIT or Apache-2.0 | Read as design references |

Three sources can never be a source of code under any project licence: one console emulator under a no-derivatives licence, one recompiler under a non-commercial licence, and one archived toolkit under a modified licence with commercial restrictions. They are named in the catalogue, section 2.3 and 3.

## Considered and not acquired

| Reference | Licence | Reason |
| --- | --- | --- |
| PSI-Rockin/ps2tek | none stated | Hardware documentation without a licence file: consulted online, not copied |
| luisbraganca/ps2n | GPL-3.0 | Discarded: PCSX2-core approach rejected in research (no speed-up, GPL, needs BIOS) |
| plaught-armor/ps-recomp | GPL-3.0 | Deferred: early single-author project in Odin |
| nicolas-fer/AnyPS2 | none | Discarded: no licence, homebrew only |
| PSI-Rockin/DobieStation | GPL-3.0 | Discarded: stale since 2021 |
| z3xox/BT3-Recomp | GPL-3.0 | Deferred: game-specific fork, stale |
| gfx-rs/wgpu, bytecodealliance/wasmtime (Cranelift), gimli-rs/object | see research | Future direct dependencies through crates.io; no source acquisition needed |
| NationalSecurityAgency/ghidra, chaoticgd/ghidra-emotionengine-reloaded | Apache-2.0 | Development tools installed locally; not part of the product |
| Guitar Hero chart tooling (GH-Toolkit-NET, Honeycomb-GUI, FastGH3) | GPL/AGPL | Deferred to the optional extension phase |

## Not verified

- Licences of individual files inside each reference were not read one by one.
- No reference was built or executed, so none of the behaviour described by their authors was reproduced.
