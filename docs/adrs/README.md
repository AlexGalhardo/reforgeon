# Architecture decision records

## Summary

- This directory holds the architecture decision records (ADRs) of REFORGEON, the official name the maintainer chose on 2026-11-28; the project was called PS2-REFORGE before, and the ADRs below keep that name where they were written under it.
- Each ADR has a status: **Accepted** (approved by the maintainers) or **Proposed** (awaiting approval). Where an ADR has both, the part that is Proposed is named in the table.
- The number 0010 is not used.
- ADRs describe decisions and planned design. They are not a statement of what is implemented or supported; `docs/research/00-estado-atual.md` records the implemented state on 2026-11-28.
- Names, states, commands and formats are defined in [`../sdds/000-shared-definitions.md`](../sdds/000-shared-definitions.md); research is in [`../research/index.md`](../research/index.md).

## Index

| ADR | Title | Status | Decision in one line |
| --- | --- | --- | --- |
| [0001](0001-project-license.md) | Project licence and code provenance | Accepted; licence rules superseded by ADR-0021 | Then: own crates `MIT OR Apache-2.0`, desktop app GPL-3.0, no third-party copyleft code linked or copied |
| [0002](0002-engine-as-external-process.md) | The recompilation engine runs as an external process | Accepted | The engine is a replaceable child process behind a project-owned contract, no C++ FFI, first engine pinned to a commit |
| [0003](0003-engine-fork-in-cpp.md) | The project maintains its own fork of the engine | Accepted | Maintain an MIT C++ fork and land fixes there, fix attribution first, plan upstream synchronisation |
| [0004](0004-game-data-and-ai-agents.md) | Game-derived data in AI agent contexts | Accepted | Agents see metadata only, with a narrow logged exception for IOP middleware excerpts |
| [0005](0005-toolchain-distribution.md) | Toolchain distribution and offline-first | Accepted; offline installer Proposed | Pinned toolchain downloaded on first use with SHA-256 checks and a local cache; a fully offline installer is decided at the public phase |
| [0006](0006-unsafe-policy.md) | Policy on `unsafe` Rust | Accepted for current crates; future own-engine crates Proposed | `forbid(unsafe_code)` in all current crates; isolated, reviewed `unsafe` only in future engine crates |
| [0007](0007-ai-assisted-contributions.md) | AI-assisted contributions | Accepted | Allowed here and in the fork with disclosure and human review; no contact with third-party repositories without approval |
| [0008](0008-runtime-reference-architecture.md) | Runtime reference architecture | Accepted as a description of the first engine; reference for an own engine Proposed | HLE EE kernel without BIOS, real IOP modules on a reimplemented IOP kernel, recorded and translated VU programs, AOT plus run-time fallback |
| [0009](0009-cli-first-mcp-later.md) | CLI first, MCP server later | Accepted | Every GUI capability exists first in the CLI with JSON output; the MCP server is a thin later wrapper |
| [0011](0011-distribution-and-updates.md) | Distribution, signing and updates | Accepted | Portable Windows archive first, per-user Inno Setup installer after re-verification, unsigned and labelled, draft-only release; the update flow is EPIC-023 |
| [0012](0012-launcher-auto-update.md) | Launcher auto-update | Proposed | Opt-in automatic update, off by default; a minisign signature over a small manifest is the one trust root, keys built in, applied at start by a journaled swap with rollback, no telemetry and no new HTTP crate |
| [0013](0013-gpl-licence-and-native-engine.md) | GPL-3.0 licence and provenance rules for the native engine | Accepted in part; licence superseded by ADR-0021 | Then: GPL-3.0-or-later for project code (`reforgeon-app` GPL-3.0-only), provenance rules for any ported code, and GPL code ported only as an approved pilot; the code's licence has not changed and ADR-0001 applies until the switch is done |
| [0014](0014-native-engine-architecture.md) | Native engine architecture and migration route | Accepted; snapshots, prebuilt libraries and the fork's fate Proposed; superseded for the PlayStation 2 runtime by ADR-0015 on 2026-12-22 | Staged mix: import the C++ engine unchanged as one import commit, keep it a separate child process, add Rust modules and ports later one at a time with a recorded go or no-go; plan in EPIC-026 |
| [0015](0015-universal-platform-direction.md) | Universal platform direction, console order and layers | Accepted, amended 2026-12-22; contract details fixed by EPIC-031 | PlayStation 2 on Windows first, then Linux and macOS, then Android as a build target, then PlayStation Portable; layered architecture with guest, host and target as separate terms; PlayStation 2 runs on the own Rust runtime |
| [0016](0016-psp-runtime-and-user-keys.md) | PlayStation Portable support with an own Rust runtime and user-supplied keys | Accepted | New Rust recompiler and runtime from permissive sources, PPSSPP as oracle only, decryption keys supplied by the user and never stored in the repository |
| [0017](0017-c-code-in-the-new-runtime.md) | Exceptions to Rust by default: generated C, SDL3 and FFmpeg | Accepted | Rust for all new code; the register of exceptions is the imported C++ engine, generated C game code, and one FFI crate each for SDL3 and FFmpeg |
| [0018](0018-android-is-a-build-target.md) | Android is a build target, not a launcher platform | Accepted | The desktop launcher cross-builds and exports a package; nothing is compiled or generated on the device; a measured go or no-go comes first |
| [0019](0019-technical-identifiers.md) | Technical identifiers use the name reforgeon | Accepted; bundle identifier Proposed | Crates, programs, data directory, assets and environment variables are renamed in one mechanical epic with a data-directory migration; published versions keep their names |
| [0020](0020-launcher-ui-in-gpui-kit.md) | The launcher interface is built with GPUI Kit | Accepted | GPUI Kit is the launcher toolkit; the approved screens and tokens stay; the licence is set by ADR-0021 |
| [0021](0021-agpl-licence-and-own-rust-engine.md) | AGPL-3.0 licence and an engine of our own | Accepted | The project is `AGPL-3.0-or-later`; no external engine; C++ projects are read as reference and never copied |
| [0022](0022-prebuilt-player-no-compiler.md) | A game is built by packaging a prebuilt player | Accepted; design to be confirmed by the maintainer | The release ships the player; building copies it and writes a manifest, with no compiler and no download |

## Deferred decisions

These decisions are not taken. Each one shall get an ADR before the work that depends on it starts.

| Decision | Why deferred | Needed before |
| --- | --- | --- |
| Trademark and legal review of the name REFORGEON | The name was chosen on 2026-11-28; the review has not happened. The rename of technical identifiers is decided by ADR-0019 | The first release that is announced publicly |
| Long-term renderer of the PlayStation 2 runtime | Frame time is probably dominated by the graphics side, not by CPU translation; needs measurement | The Android go or no-go of EPIC-034, or the first measured performance target |
| Plugin model | Depends on the stable contract and on what the project licence (ADR-0021) asks of plugins | Phase 6 (modding and extensions) |
| Public compatibility database | Needs a data policy and hosting decision; reports are metadata only | The public-platform phase |
| Gate for replacing PlayStation 2 engine modules with Rust | The criteria G1 to G8 are proposed in the architecture overview and the parity rule is in ADR-0014; they need approval as an ADR | The first proposed module replacement |
| Third console | ADR-0015 plans two consoles only | After milestone M-F of ADR-0015 |
| Signing and notarisation of the macOS launcher | Needs the maintainer's enrolment in the vendor's developer programme | The macOS milestone (EPIC-033) |
| Own engine back-end choice | Cranelift, emitted C with an embedded compiler, or LLVM; decided by spike S2 and the gate | After the gate is passed |
