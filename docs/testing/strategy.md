# Test strategy

> **Note of 2026-12-22:** `reforgeon-engine`, its fake engine and its tests were removed with the external engine (ADR-0021). The rows about them are a historical record.


## Summary

- The strategy is a pyramid: unit and property tests per crate on synthetic fixtures at the base, golden tests and fuzzing of the disc and ELF parsers above them, adapter tests against a fake engine process, then differential tests and the compatibility lab.
- Public CI runs only redistributable fixtures. Tests that need retail titles or a BIOS run locally and never upload discs or game data.
- An emulator is used as an oracle only as a separate program, with the few interfaces it exposes (memory reads, savestates, graphics dumps). Its limits are listed in section 7.
- Tolerance policy: integers and memory exact; floating point bit-exact where a reference exists; epsilon only for audio and video.
- Compiler-correctness topics from the requirements are split into those that apply now (parsers, engine adapter) and those that apply only to a future own engine (section 11).
- No code exists yet. Everything below is planned; "shall" marks a requirement on the future implementation. Tool adoption (nextest, deny, audit, fuzz, llvm-cov, mutants, Miri, Criterion) needs maintainer approval after a maturity check.

## 1. Principles

1. A test proves a behaviour that is written down in an SDD, a requirement or the shared definitions. A test without a source is a candidate for deletion.
2. Fixtures are synthetic or redistributable. Retail discs, BIOS images and generated game code are never fixtures.
3. A failing test is fixed at its cause. Tests are never disabled, loosened or skipped to pass; a known failure is recorded as a bug (`BUG-NNN`) with the test kept failing and marked with the bug identifier.
4. Evidence is metadata: counts, statistics, exit codes, durations. Frames are judged by statistics, not by publishing images.
5. Results from different engine references are never merged (see [SDD-000](../sdds/000-shared-definitions.md), section 2.3).
6. Absence of failing tests does not prove absence of bugs.

## 2. The pyramid

| Layer | What it checks | Where it runs | Fixtures |
| --- | --- | --- | --- |
| 1. Unit and property tests | Pure logic inside each crate | Public CI, every change | Synthetic, generated in the test |
| 2. Golden tests | Stable serialised outputs (`identity.json`, `analysis.json`, `build-manifest.json`, `compat-report.json`, events, exit codes) | Public CI | Synthetic inputs, reviewed expected files |
| 3. Fuzzing | Disc and ELF parsers never panic, never allocate without bound, never loop | Short smoke run in public CI; long runs locally or in scheduled jobs | Generated corpus; seeds are synthetic |
| 4. Adapter tests | The `Engine` contract against a fake engine process | Public CI | A small program in the repository that imitates the engine's command-line scripts |
| 5. Differential tests | Behaviour of a built game against an emulator oracle | Local only (needs a BIOS and retail titles) | Retail titles, never uploaded |
| 6. Compatibility lab | End-to-end runs of the six test titles, producing level records | Local only | Retail titles, never uploaded |

Lower layers are fast and shall run on every change; upper layers are slower and run on demand or on a schedule. A defect found at an upper layer shall be reproduced by a test at the lowest layer that can show it.

## 3. Unit and property tests per crate

| Crate | Unit tests | Property tests (`proptest`, dev-only) |
| --- | --- | --- |
| `reforgeon-disc` | `SYSTEM.CNF` parsing (prefix, backslash, `;1` suffix, case, missing `VER`); serial canonicalisation and rejection (`RF-DISC-006`); region table; ISO 9660 descriptor and directory reading; limits (`RF-DISC-007`); CHD error mapping (`RF-DISC-005`) | Canonical serial is idempotent and always matches `^[A-Z]{4}-[0-9]{5}$`; parsing never panics on arbitrary bytes; reads never exceed the configured limits; streaming SHA-256 equals one-shot SHA-256 for any chunking |
| `reforgeon-analysis` | ELF header, program header and section validation (`RF-ELF-001` to `RF-ELF-005`); instruction-class counting on hand-built words; IOP module list | Counts sum to the total; truncation at any offset yields an error code, never a panic; output contains only counts and names (no code bytes) |
| `reforgeon-engine` | Parsing of `== [n/6]` stage lines; manifest and event construction; SHA-256 verification of archives; refusal of a hard link to the user's image (`RF-ENGINE-009`) | Stage parser accepts valid sequences and rejects unknown ones with `RF-ENGINE-005`; cancellation at any point leaves no running child process |
| `reforgeon-core` | State machines of SDD-000 sections 3.2 and 3.3 (every listed transition, and invalid ones rejected with `RF-LIB-006`); atomic writes; schema migration and `.bak.v<N>` copies; settings precedence; offline rule; exit-code mapping | Any sequence of events keeps the library state valid; every path from user input stays inside its root (`RF-IO-004`); JSON round trips preserve all fields |
| `reforgeon-cli` | Argument parsing; `--verbose` with `--quiet` is `RF-CFG-004`; `--json` never mixes human text with events | Output with `--json` is valid JSON Lines for any sequence of events |

Synthetic fixtures are built in code or from small generated files. A minimal ISO image generator and a minimal valid MIPS ELF generator live in a test-support module and are shared by the crates; they carry no game data.

## 4. Golden tests

- Each stored file and each event has an expected file under the test directory, reviewed by a human when it changes.
- A golden file changes only together with a `schema_version` decision (SDD-000, section 10.2) or a documented contract change.
- Golden outputs are normalised (timestamps, durations and host fields replaced by fixed values) so that they are deterministic.
- `--json` output of `identify`, `analyze` and `report` on the synthetic image is a golden test of the CLI contract, including exit codes.

## 5. Fuzzing of the disc and ELF parsers

Targets (planned): ISO 9660 reader, `SYSTEM.CNF` parser, CHD open and read path, ELF header and program header reader, section reader, IOP module list reader, instruction-class counter.

Rules:

1. Each target shall run with the limits of the production configuration, and the oracle is "no panic, no hang, bounded memory, an error code or a valid result".
2. A crash becomes a regression test with the minimised input, committed as a small synthetic file.
3. The corpus contains only synthetic seeds and minimised crashes. No retail data is ever added to a corpus.
4. Public CI runs a bounded smoke run (time-boxed) of each target on the committed corpus. Long runs happen locally or on a schedule.
5. Release builds keep integer overflow checks where affordable, so a wrap-around becomes a test failure instead of silent corruption (see [threat model](../security/threat-model.md)).

## 6. Engine-adapter tests against a fake engine process

The `Engine` contract (SDD-000, section 13.3) is tested without the real engine, which needs a C++ toolchain and a retail disc.

The fake engine is a small program in the repository that imitates the engine's command-line scripts. It shall be configurable to:

- print the six `== [n/6]` stage lines with controlled timing, and exit 0;
- fail at a chosen stage with a chosen exit code;
- print an unknown or missing stage line (`RF-ENGINE-005`);
- produce an executable stub that exits with a chosen status, or never exits (to test limits and cancellation);
- write more output, files or memory than allowed (`RF-ENGINE-007`);
- attempt to write outside its working directory.

Tests shall show that the adapter:

- runs the child in the dedicated working directory under a job object or process group, and terminates the whole tree on cancellation;
- emits `build.stage`, `job.log`, `run.started` and `run.exited` in order;
- sets `PS2APP_NO_UPDATE_CHECK=1` for the child and never reads it from the user's environment;
- verifies every archive hash and refuses a mismatch (`RF-ENGINE-002`);
- stages a private copy of the image and never a hard link (`RF-ENGINE-009`);
- never modifies, renames or moves the source image (checked by hash before and after).

A separate, local-only smoke test drives the real engine on the control title; it is part of the compatibility lab, not of public CI.

## 7. Differential testing with an emulator as oracle

Planned (EPIC-014, crate `reforgeon-oracle`, not created yet). The oracle is the reference emulator run as a separately installed program, pinned to a stable release. Nothing of it is linked or copied (see [ADR-0001](../adrs/0001-project-license.md)).

What its interfaces can observe, from the [emulator research](../research/emulators.md):

| Interface | Can observe or do | Cannot |
| --- | --- | --- |
| Memory-access IPC (PINE) | Read and write main memory at known points; start and load savestates; read title and status | Registers, breakpoints, stepping, "run N cycles", IOP or vector-unit state |
| Savestates | Seed memory from raw memory blobs; compare memory dumps | The register file is in a format not yet read |
| Graphics dump replay and its headless runner | Compare a renderer against the oracle's renderer | Anything but the graphics unit |
| Command-line options | Boot a test program directly | No "run N frames and exit" option was found |
| Input recordings | Deterministic input replay, with an optional start savestate | Cross-version determinism is not verified |
| Trace logging | Coarse per-instruction oracle | Heavy; line format not verified |

Consequences:

1. Differential tests at this stage compare memory at known points and frame statistics, not registers.
2. A BIOS is required by the oracle, so these tests run locally or in private CI, never in public CI.
3. A scriptable alternative with a debugger stub is a candidate oracle, accuracy unproven; it is adopted only after it agrees with the primary oracle and with the hardware-captured expected outputs.
4. A disagreement between the oracle and the built game is investigated against the hardware-derived expected outputs before either is called wrong.
5. The same harness will serve the own engine (section 11).

## 8. The compatibility lab loop

The lab turns the six titles into level records.

1. Choose a title and a pinned `EngineRef`.
2. `identify` (C1), `analyze` (C2), `build` (C3): record the manifest.
3. `run` and record frame statistics and exit status (C4). A person or a scripted input sequence confirms C5 and C6.
4. Where applicable, compare against the oracle (section 7) and record the first difference with its subsystem.
5. Write the report with `reforgeon report`; update the title's page and the [matrix](../compatibility/matrix.md).
6. For a failure, create a `BUG-NNN` with the first failing level and the suspected subsystem, add the smallest synthetic test that captures it, then fix the Rust engine (`reforgeon-ps2`), following the `ps2-bringup` skill.
7. Re-run and keep both records; do not overwrite a level record from a different `EngineRef`.

Frames are judged by statistics (mean, deviation, distinct colours). Images are not stored in reports. Stability claims (C7) require thirty minutes without a crash and recorded frame time.

## 9. What runs where

| Item | Public CI | Local or private |
| --- | --- | --- |
| Unit, property and golden tests | Yes | Yes |
| Parser fuzz smoke runs | Yes (bounded) | Long runs |
| Adapter tests with the fake engine | Yes | Yes |
| Self-built test programs (built with the open PS2 SDK in a pinned Docker image) and the ISC-licensed conformance programs | Yes, where they boot without a BIOS; otherwise private CI | Yes |
| Differential tests with the oracle | No | Yes (needs a BIOS) |
| Real engine builds and runs | No | Yes (needs a toolchain download and retail titles) |
| Retail discs, BIOS, generated game code, frames, audio | Never | Local only, never uploaded |

Rules:

- Public CI never receives a disc image, a BIOS, an executable derived from a title, or a frame or audio capture.
- Local test results that are shared are reports (`compat-report.json`, matrix rows) containing metadata only.
- Test programs built with the open SDK are kept as separate test artefacts with their own licence notice, as ADR-0001 requires.

## 10. Tolerance policy

| Data | Policy |
| --- | --- |
| Integers, memory, flags | Exact |
| Floating point (scalar and vector units) | Bit-exact wherever a reference exists, using a soft-float model where the hardware is not IEEE-conforming; no epsilon |
| Audio | Sample hash if the sound model is deterministic; otherwise a documented dB tolerance on resampled output |
| Video | Exact against a software renderer; against a hardware renderer, a perceptual threshold calibrated per title and recorded with the result |
| Timing | Not compared for correctness; measured separately by the [benchmark protocol](benchmark-protocol.md) |

Floating-point tolerance is never widened to make a test pass. Where no reference exists, the test records the observed value and is marked as a characterisation test, not as proof of correctness.

## 11. Compiler-correctness coverage

The requirements list topics that matter for a translator. The first engine is an external program, so most do not apply to this project's code now. They are tracked here so the own-engine gate (a later phase) inherits a complete plan.

| Topic | Applies now (parsers, adapter) | Applies only to a future own engine | Technique |
| --- | --- | --- | --- |
| Instruction semantics | No (the engine translates) | Yes | Per-instruction differential fuzzing against an oracle interpreter |
| Registers (including 128-bit) | No | Yes | Full-state comparison in differential fuzzing |
| Endianness | Yes (ELF header, ISO and file formats) | Yes (guest memory) | Unit and property tests with both byte orders in headers |
| Overflow and sign extension | Yes (size, offset and bounds arithmetic in parsers) | Yes (instruction semantics) | Property tests; overflow checks; fuzzing |
| Delay slots and branch-likely | No | Yes | Property tests; fuzzing of branch sequences |
| Alignment | Yes (ELF segments, ISO extents) | Yes (guest accesses) | Unit and property tests |
| Floating point | No | Yes | Bit-exact soft-float model; reference conformance programs |
| SIMD (multimedia and vector units) | No | Yes | Differential tests; hardware-derived expected outputs |
| Function discovery | Partly (the analysis crate counts indirect jump sites; it does not discover functions) | Yes | Golden tests of discovery results; completeness checks |
| Indirect jumps | Partly (counting only) | Yes | Run-time fallback tests; replay |
| Overlays | No | Yes | Replay across overlay loads |
| Program loading | Yes (ELF segments and sections) | Yes | Fuzzing of the loader reading path |
| Interrupts, DMA, timing | No | Yes | Deterministic replay; oracle memory comparison; timing not compared |
| Input recording and replay | Planned for the lab | Yes | Recordings plus a start savestate; golden state hashes |

For a future own engine the plan also includes:

- a built-in interpreter kept as a permanent oracle for the translator;
- per-function translation validation from the same start state;
- `unsafe` isolated in one runtime crate, checked with Miri where possible and tracked as a metric (policy in an ADR);
- guest-level coverage (functions and instructions executed), because line coverage of the translator says nothing about guest code.

## 12. Tooling

| Tool | Status |
| --- | --- |
| `cargo test` | Planned from the first crate |
| Property tests with `proptest` | Allowed as a dev-only dependency (see [policies](../development/policies.md)) |
| `cargo-fuzz`, `cargo-nextest`, `cargo-llvm-cov`, `cargo-mutants`, Miri, Criterion | Not adopted; each needs a maturity check and maintainer approval |
| `cargo-deny`, `cargo-audit` | Planned in CI for licence and advisory checks |

Versions and licences of these tools are in the [testing research](../research/testing.md); they are re-checked at adoption time.
