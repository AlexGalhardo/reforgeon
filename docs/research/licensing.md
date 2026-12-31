# Licences: facts and options for the licence ADR

Sources: licence files and repository metadata read via `gh api repos/O/R/license` and the repositories' licence files, consulted 2026-11-28. **Nothing here is legal advice.** Compatibility conclusions are inferences and need review by a lawyer before becoming a decision. Status of the project licence decision on that date: **proposed, not decided**. It is decided since: [ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md) sets `AGPL-3.0-or-later`.

Evidence classes: verified fact / developer claim / inference / hypothesis.

## Summary

- The project licence is determined by two choices: the licence option of the launcher toolkit considered then (GPLv3 or royalty-free) and whether any GPL code is linked into the binary (PCSX2, the PS2Recomp runtime, N64ModernRuntime). Confidence: high (texts read at the source).
- With that toolkit under GPLv3 the distributed product is GPL as a whole, but the project's own files may stay MIT/Apache-2.0. Confidence: high.
- The toolkit's royalty-free option does not combine with GPL code in the same binary, and it forbids distributing an application that exposes the toolkit's API (relevant to UI plugins). Confidence: medium (inference from the text).
- The only reusable PS2 recompilers that do not impose GPL are `snuri00/ps2-web-recomp` and `exoteric33/ps2-native-recomp` (MIT). Their provenance cleanliness was checked by grep only. Confidence: medium.
- Several PS2Recomp forks contain files copied from PCSX2; anything derived from them is GPL-3.0+. Confidence: high for the cases cited.
- Research recommendation (an option, not a decision): project crates under `MIT OR Apache-2.0`; distributed application under GPL-3.0 because of that toolkit; no third-party GPL code inside the project's crates; GPL components only as separate processes (oracle, external tool).
- The decision has a deadline: it must be made before reuse is decided and before anyone implements while reading PCSX2 code.

## 1. Verified licences

Items marked with a check mark were re-checked directly.

| Project | Licence | Note |
| --- | --- | --- |
| PCSX2 | GPL-3.0+ (headers `GPL-3.0+`) | `3rdparty/` has its own licences, not read one by one |
| ran-j/PS2Recomp (checked) | GPL-3.0 | Recompiler and runtime in the same repository |
| luisbraganca/ps2n (checked) | GPL-3.0 | Links the PCSX2 core |
| plaught-armor/ps-recomp (checked) | GPL-3.0 | Odin |
| snuri00/ps2-web-recomp (checked) | MIT | |
| exoteric33/ps2-native-recomp (checked) | MIT | Credits VLC tables from Play! (BSD 2-clause) |
| N64Recomp | MIT | |
| N64ModernRuntime, Zelda64Recomp | GPL-3.0 | |
| RT64, XenonRecomp | MIT | |
| jpd002/Play- | BSD-style (third clause not checked) | Best permissive HLE reference |
| Arntzen-Software/parallel-gs (checked) | LGPL-3.0 | README mentions a possible dual licence; `Themaister/parallel-gs` does not exist |
| ps2dev/ps2sdk | AFL-2.0 | The FSF treats AFL as incompatible with GPL (version 2.1 read on a mirror; 2.0 not confirmed) |
| ps2dev/ps2toolchain | BSD-2-Clause | |
| unknownbrackets/ps2autotests | ISC | |
| Cranelift, LLVM | Apache-2.0 WITH LLVM-exception | Cranelift's exception text not re-checked |
| wgpu | Apache-2.0 (MIT half not confirmed) | |
| SDL3 | Zlib | |
| Ghidra, ghidra-emotionengine-reloaded | Apache-2.0 | Tools; not part of the binary |

## 2. Launcher toolkit

This section described the licence options of the toolkit considered then. It was removed on 2026-12-22: the project no longer uses that toolkit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The number stays so that references to the other sections hold.

## 3. Scenarios for the ADR (options for a pending decision)

Status: **proposed, not decided.** "Recommended" below means the research recommendation only.

| Scenario | Project crates | Distributed app | May link third-party GPL? | Effects |
| --- | --- | --- | --- | --- |
| L1: everything GPL | GPL-3.0-or-later | GPL-3.0 | Yes | Maximum reuse (PCSX2, PS2Recomp, N64ModernRuntime). Mods and the extension SDK inherit GPL. Eligible for SignPath (OSI licence, no proprietary part) |
| **L2: permissive core, GPL app (research recommendation)** | `MIT OR Apache-2.0` | GPL-3.0 (via the toolkit's GPLv3 option) | Not inside the crates; only as a separate process | Compiler, runtime and SDK reusable by third parties. Leaves the door open to the toolkit's royalty-free option later. Requires provenance discipline |
| L3: permissive + the toolkit's royalty-free option | `MIT OR Apache-2.0` | Own terms plus the toolkit's attribution | No | More flexible for forks. Restricts the plugin API. SignPath eligibility in doubt |
| L4: MPL-2.0 | MPL-2.0 | GPL-3.0 (secondary-licence clause) or royalty-free | No | Per-file copyleft. Less common in the Rust ecosystem |

Why the research recommends L2: it keeps what is expensive to rewrite (translator, runtime, mod SDK) reusable; it does not close the door on any licence option of the toolkit; and the technical evidence (`compiler-architecture.md`) does not recommend any GPL component as a linked dependency, since PCSX2 enters as an oracle and the first recompiler is MIT.

Cost of L2: code from PCSX2 or PS2Recomp cannot be copied or translated. `ps2-hardware.md` points to the permissive substitutes (Play!, ps2-web-recomp, ps2tek).

## 4. Points that constrain the architecture

1. **Translating GPL C++ to Rust is a derivative work.** The FSF treats translation as modification. Porting PCSX2 code makes the crate GPL-3.0+.
2. **Contamination by reading.** Someone who implements from PCSX2 code is not doing a clean room. Proposed contributor rule: those who write code for permissive crates consult specifications (ps2tek, manuals), Play! and the MIT recompilers; PCSX2 is consulted only by test/oracle work, and what that work produces are *behaviour observations*, not code.
3. **GPL component in a separate process.** The FSF considers pipes, sockets and command-line arguments mechanisms "normally used between two separate programs", with the caveat that intimate exchange of internal structures may make a combined work (caveat cited from memory). Using PCSX2 as an oracle via PINE/savestates falls on the safe side. Bundling PCSX2 in the installer is aggregation and requires offering the source.
4. **Generated output.** The FSF says the output of a program is generally not covered by its licence, unless it copies parts of the program. Generated code that embeds macros or headers of the runtime does copy. Proposed rule: everything the project's translator emits or includes is permissive and the project's own.
5. **Game code.** The recompiled binary contains a translation of the game's proprietary code. The model of all analogous projects is that the project distributes nothing of the game; recompilation happens on the user's machine from the user's own copy. The product needs the same model, which rules out distributing prebuilt game builds, and is why the compilation cost falls on the user (`cross-platform.md`).
6. **ps2sdk (AFL-2.0)** in test fixtures: generated ELFs embed AFL libraries. Under L2 this appears possible; under L1 the mix with GPL is doubtful. Fixtures stay as separate test artefacts with their own licence notice.
7. **paraLLEl-GS (LGPL-3.0)** is linkable in any scenario, with LGPL relinking obligations, simpler as a dynamic library. It is C++ with Vulkan.
8. **BIOS.** No scenario permits redistribution. The recommended architecture does not use one; the oracle uses a BIOS dump supplied by the user.

## 5. Provenance observations

These are observations of what was visible and their limits. They say nothing about intent, and any licence implication is an inference.

| Where | What was observed | Class |
| --- | --- | --- |
| A game-specific fork of PS2Recomp (one branch) | Files carrying a PCSX2 header were present (`ee_ref/R5900OpcodeImpl.cpp`, header "PCSX2 Dev Team / GPL-3.0+") | Verified fact (header read) |
| Game-specific ports labelled MIT | The README says a pre-compiled engine package is downloaded and is "not covered by MIT" | Fact about the README; any licence implication is inference |
| ran-j/PS2Recomp | `ps2_vif1_interpreter.cpp` has the comment "Based on Blackline Interactive implementation"; no licensed source for that implementation was located | Fact about the comment; origin not traced |
| AnyPS2; the default branch of the fork above | No licence file present | Verified fact |
| ps2-web-recomp / ps2-native-recomp | No apparent GPL code; one script states that no GPL code was used | Grep check, not an audit |

Before any reuse: a provenance audit of the exact commit (headers, file names identical to PCSX2/Play!/Dobie, `third_party/`).

## 6. Legal landscape (facts, not an opinion)

- **re3/reVC:** DMCA notice from Take-Two (2021), counter-notice, lawsuit, second takedown. It was decompilation with the game's source code published. Outcome of the lawsuit not found.
- **sm64-port:** DMCA notice from Nintendo (2020). Also decompilation.
- **Static recompilation without distributing game code** (Zelda64Recomp, Unleashed Recompiled): no takedown found. This is absence of evidence, not safety.
- **Sony v. Connectix** and **Sega v. Accolade** are the usual precedents on reverse engineering for interoperability; cited from memory, to be confirmed.
- **DMCA section 1201 and PS2 discs:** it was not possible to verify whether disc data has protection equivalent to CSS. A point for a lawyer.

## 7. Pending decisions (for the maintainers)

| Provisional ID | Decision | Research recommendation | Consequence of postponing |
| --- | --- | --- | --- |
| LIC-1 | Licence scenario (L1-L4) | L2 | Each reference cannot be classified as dependency, external process or "read only" |
| LIC-2 | Provenance rule for contributors (who may read PCSX2) | Adopt the rule in 4.2 | Risk of contaminating permissive crates from the start |
| LIC-3 | Legal consultation (section 1201, distribution, the "PS2" mark in the name) | Do it before Phase 9 (public platform), not now | Low in the short term; high before publicising |

## 8. Not verified

- Exact status of AFL-2.0 on the FSF's current list (gnu.org returned 429).
- Text of the LLVM exception in Cranelift; the MIT half of wgpu; the third clause of Play!; individual licences in PCSX2's `3rdparty/`.
- Licence of `pcsx2_patches` (it has no licence file) and of the llvm-mingw content.
- Quotes of the precedents; outcome of the Take-Two case; status of OpenGOAL.
- A full provenance audit of any recompiler.
