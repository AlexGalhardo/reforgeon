# Glossary

## Summary

- Terms used across the REFORGEON documents: PlayStation 2 hardware, recompilation and emulation vocabulary, and project-specific terms. Terms of a second console are added by the epic that first needs them.
- Definitions are short and written for readers who know programming but not the PS2.
- Project identifiers, states, commands and error codes are defined in [`sdds/000-shared-definitions.md`](sdds/000-shared-definitions.md); this glossary explains the words, that document fixes the contracts.
- Hardware descriptions are simplified; the research documents in [`research/`](research/index.md) hold the detail and the evidence class of each claim.

## PS2 hardware

| Term | Meaning |
| --- | --- |
| EE (Emotion Engine) | Main CPU of the PS2, a 64-bit MIPS-derived core (R5900) with 128-bit multimedia instructions, an FPU and a vector coprocessor. Game code runs here |
| R5900 | The MIPS-derived CPU core inside the EE. "R5900 code" means the game's main program |
| MMI | Multimedia instructions of the R5900, operating on 128-bit registers |
| IOP (I/O Processor) | Second CPU (a MIPS R3000-class core, originally the PS1 CPU) that runs the I/O drivers, disc, controller, memory card and sound streaming, loaded as modules |
| IRX | An IOP module file (a relocatable ELF) loaded onto the IOP at run time. Games ship their own on the disc, besides modules from the console's firmware |
| VU0, VU1 | The two vector units. VU0 is tightly coupled to the EE (macro mode) and VU1 runs microprograms, mostly geometry transformation before the GS |
| VU microcode / microprogram | Code that runs on a vector unit. It is uploaded at run time, so a translator must find it by observation (see exploration run) |
| VIF (Vector Interface) | Unit that unpacks data and feeds VU0 and VU1 from DMA packets |
| GIF (GS Interface) | Unit that sends drawing commands (packets) to the GS, from the EE, VIF1 or directly |
| GS (Graphics Synthesizer) | The PS2's graphics chip. A renderer for it is a major part of any runtime |
| DMA | Direct memory access; the PS2 moves most data between units by DMA channels |
| SPR (scratchpad) | 16 KiB fast memory inside the EE |
| SIF | The interface between the EE and the IOP. Carries RPC calls between them |
| RPC (SIF RPC) | Remote procedure call over SIF; the EE calls services implemented by IOP modules |
| SPU2 | The sound chip, controlled through the IOP |
| IOP middleware | Libraries on the IOP provided by third parties, for example audio streaming drivers. Some contain licensed code and are a known source of compatibility problems |
| BIOS | The console's firmware image. The project's first engine does not need it, and the project never distributes it |
| ELF | The executable file format used by PS2 programs and IOP modules |
| `SYSTEM.CNF` | Text file at the root of a PS2 disc naming the boot executable (`BOOT2`), the disc version (`VER`) and the video mode (`VMODE`) |
| Serial | The product code of a disc, for example `SLUS-21672` form; derived from the boot executable name |
| ISO 9660 | The file system of the disc image |
| CHD | A compressed disc image container format read through the `chd` crate |
| Delay slot | MIPS feature: the instruction after a branch executes before the branch takes effect. A translator must reproduce it |
| Syscall | A call from game code into the kernel services of the BIOS or engine runtime |
| `FlushCache` | A kernel call games use when they write code to memory; its call sites hint at code generated at run time |
| Overlay | Code loaded into the same memory region at different times; a translator must handle each overlay and the switching |

## Emulation and recompilation

| Term | Meaning |
| --- | --- |
| Emulator | A program that runs the original machine code by interpreting or translating it at run time |
| Static recompilation | Translating a program's machine code to host code before it runs. The project's goal, with the practical limits below |
| AOT (ahead-of-time) | Translating before execution. Contrast with JIT |
| JIT (just-in-time) | Translating during execution |
| Run-time fallback | Mechanism used when the program executes code that ahead-of-time translation did not find: translate it then, or interpret it |
| Interpreter | Executes the original instructions one by one, without generating host code. Also usable as a reference for tests |
| HLE (high-level emulation) | Replacing a hardware or firmware component by code that provides the same behaviour at the function level |
| LLE (low-level emulation) | Reproducing the component at the hardware or instruction level |
| Indirect jump | A jump whose destination is computed at run time (a function pointer, a jump table). The main reason pure static translation is incomplete |
| Entry point | An address where translated code may begin executing: the program entry, a function start, or a jump target found by analysis or exploration |
| Exploration run | A run of the program under the engine in which executed code is observed, so that entry points not found statically are added and translation repeated. Round count and new entry points are recorded in the build manifest |
| Function discovery | Finding function boundaries in a binary |
| IR (intermediate representation) | A machine-independent form between decoding and code generation. The own Rust engine may or may not use one; this is undecided |
| Back-end | The part of a translator that emits host code (for example by generating C++ for a compiler, or by using a code-generation library) |
| Oracle | A trusted reference implementation, here a mature emulator run as a separate process, used by tests to compare CPU, memory and frame results |
| Differential testing | Running the same input through two implementations and comparing their state or output |
| PINE | Inter-process interface of the reference emulator used to read its state; planned for the oracle crate |
| Fixture | A small, redistributable test input, such as a homebrew program or a synthetic image |
| Golden test | A test comparing output against a stored expected result |

## Project terms

| Term | Meaning |
| --- | --- |
| REFORGEON | Official name of the project, chosen by the maintainer on 2026-11-28. The project was called PS2-REFORGE before. Crate, binary and data-folder names use `reforgeon` since EPIC-028 (ADR-0019); the trademark and legal review is open |
| Platform | The project's own Rust code: library, jobs, settings, reports, CLI and GUI |
| Guest | The console a game comes from, for example PlayStation 2. Decided by ADR-0015 |
| Host | The machine and operating system on which REFORGEON itself runs |
| Target | The operating system and CPU a game is built for. It equals the host for a normal build; it differs for an export, for example an Android package built on a desktop host |
| Export | A build whose target is not the host. Its result is an artefact to move to another device; the launcher cannot run it |
| Console registry | The planned set of console-specific implementations (identify a disc, analyse an executable, describe saves and input) behind one interface (EPIC-031) |
| Recompilation kit | The planned Rust crates shared by consoles of one instruction-set family: decoders, function discovery, code emitter and fallback interpreter (ADR-0015) |
| Console runtime | The code that stands in for one console at run time: its system services, graphics, audio and input. One per console; not shared |
| Key file | A file the user provides with the decryption keys a console's executables need. The project never stores or ships one (ADR-0016) |
| Supported | Said of a guest and target pair only after a recorded real test on that target passes. Anything less is "experimental" |
| Engine | The component that translates a game and provides the runtime that runs it. For PlayStation 2 it is `reforgeon-ps2`, written in Rust |
| Engine fork | The project-maintained fork of the first, C++ engine, pinned to a commit. Not the PlayStation 2 runtime since 2026-12-22 |
| GPUI Kit | The Rust user interface toolkit of the launcher (ADR-0020) |
| Engine contract | The interface the platform defines between itself and any engine (prepare, build, run, events), versioned by `engine_contract_version` |
| `EngineRef` | The triple `{ kind, commit, toolchain_manifest_sha256 }` that identifies an engine and its toolchain exactly |
| Adapter | The Rust implementation of the engine contract for one engine; `NativeRecompEngine` is the first |
| Toolchain | The pinned C++ compiler and build tools the first engine needs; downloaded on first use and verified by SHA-256 |
| Pinned | Fixed to an exact version or commit, with a checksum |
| Offline-first | After initial preparation nothing needs the network |
| Own Rust engine | The translator and runtime the project writes in Rust; for PlayStation 2, `reforgeon-ps2` |
| Gate | A set of measured criteria that must hold before a phase starts (see the architecture overview) |
| Library | The set of games the user has added, stored in `library.json` |
| `GameId` | A game's disc serial in canonical form |
| Build | One run of the engine on one disc, producing generated code and an executable under `builds/`; identified by `BuildId` |
| Job | One unit of work (identify, analyze, engine-prepare, build, run, report) with a `JobId` and a state |
| Event | A JSON object emitted by a job (progress, stage, log, finish) |
| Compatibility level | C0 to C9, from "not tested" to "full compatibility", each with required evidence and an engine reference |
| Fallback fraction | The share of executed code that came from a run-time fallback; recorded with each level |
| Compatibility report | The `.json` and `.md` files recording levels, evidence, environment and known issues for a game and build |
| Compatibility lab | The planned infrastructure that tracks the test titles, records levels and runs differential tests |
| Test set | The titles chosen to measure progress; the first phase ends when any of them reaches gameplay (C6) through the project's own CLI |
| Control title | A title expected to work, used to separate tool faults from title-specific problems |
| Spike | A time-boxed investigation that answers one question with measurements (S1 is done; S2 is planned) |
| Local result | A measurement made by the project on its own machine, as opposed to a claim from a third party |
| Evidence class | The label on a research statement: verified fact, developer claim, inference, hypothesis or local result |
| Metadata only | The rule that documents, reports and tools used by automated contributors carry addresses, sizes, counts, names and short strings, never game code, assets or images |
| Data directory | The per-user directory where the project stores everything it writes |
| Bring your own disc | The distribution model: the user supplies a legitimately owned disc image; the project distributes none of its content |
| Milestone M1 to M5 | The five internal MVP milestones: vertical slice, library and settings, saves, cheats and patches, mods |
| Phase 0 to 9 | The project phases from foundation to a public platform |
| ADR | Architecture decision record, in `docs/adrs/` |
| SDD | Software design document, in `docs/sdds/` |
| PRD | Product requirements document, in `docs/prds/` |
| Epic | A group of tasks delivering one capability, `EPIC-NNN` |
| GUI design gate | The point before any GUI implementation at which three visual directions are presented and the maintainers choose |
| Slint | The Rust GUI toolkit of the launcher up to `v0.7`; replaced by GPUI Kit |
