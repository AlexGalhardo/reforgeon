# Stage 1 research: index

Consulted on 2026-11-28. These documents record what was found, how it was checked and how confident the conclusions are. They are inputs to later decisions (ADRs), not decisions.

They have not been updated since. In particular, the launcher no longer uses Slint ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)) and the PlayStation 2 runtime is the own Rust engine ([ADR-0015, amendment](../adrs/0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)), so the first vertical slice and the long-term plan below are no longer the direction.

## Summary

1. **Feasibility.** Generic PS2 recompilation is feasible today only as **ahead-of-time translation plus a runtime fallback**, with the GS, the vector units, the IOP and the SPU2 handled by a runtime. No project that runs commercial games without per-title configuration is purely static. Confidence: high.
2. **First vertical slice.** Drive an existing MIT-licensed recompiler (`exoteric33/ps2-native-recomp`) as an external process, with God of War II as the first title. Confidence: medium-high after spike S1, in which that title built in about three minutes and ran with heavy 3D activity (see `spike-s1.md`).
3. **Long term.** An own Rust translator and runtime, with in-process Cranelift as the first back-end candidate and "emit C, compile with a bundled clang" as the fallback plan. This is a hypothesis until two spikes are done.
4. **The bottleneck is the renderer, not the CPU.** The most mature recompiler reports being slower than PCSX2 in every scene its author measured, and a project that put ahead-of-time code inside PCSX2 reports no speed-up. Confidence: medium (developer claims).
5. **Licensing.** The research recommendation is permissive crates (`MIT OR Apache-2.0`) with the application distributed under GPL-3.0 (Slint under its GPLv3 option) and no third-party GPL code linked in. Status: proposed, not decided.
6. **Initial test titles.** God of War II (as the control), Justice League Heroes and Guitar Hero III; the last two are the maintainers' first test targets and have no reported support in any existing recompiler. God of War, Dragon Ball Z: Budokai Tenkaichi 3 and Marvel: Ultimate Alliance complete the set.
7. **Tooling.** Ghidra 12.2 with the `ghidra-emotionengine-reloaded` extension works headless on retail executables. REA has no R5900 support. FigCraft exists and has a real CLI and MCP server, but is a few weeks old.

## Documents

| Document | Main conclusion |
| --- | --- |
| [`spike-s1.md`](spike-s1.md) | Local run of an existing recompiler on three test titles: one runs, one reaches menus, one stalls at start-up |
| [`compiler-architecture.md`](compiler-architecture.md) | Comparison of seven back-end options, verdict, abandonment criteria and two proposed spikes |
| [`recompilers.md`](recompilers.md) | State of existing PS2 static recompilers and lessons from other consoles |
| [`emulators.md`](emulators.md) | PS2 emulators and SDKs as references, test oracles and fixture sources |
| [`ps2-hardware.md`](ps2-hardware.md) | Strategy per hardware subsystem; the three hardest problems |
| [`game-compatibility.md`](game-compatibility.md) | Public evidence per initial title, selection rationale, compatibility levels |
| [`reverse-engineering.md`](reverse-engineering.md) | Reverse-engineering tooling, local setup, and the policy question on game-derived data |
| [`licensing.md`](licensing.md) | Verified licences, options for the project licence, provenance observations |
| [`testing.md`](testing.md) | Differential testing against an oracle, redistributable fixtures, adaptation of a migration methodology |
| [`rust-ecosystem.md`](rust-ecosystem.md) | Crates by function, with version, licence and fitness |
| [`cpp-interop.md`](cpp-interop.md) | Rust and C++ interop options |
| [`cross-platform.md`](cross-platform.md) | Windows, Linux and macOS tooling matrix; what the end user must install |
| [`slint.md`](slint.md) | Slint licence options and capabilities for a game launcher |
| [`figcraft.md`](figcraft.md) | What FigCraft is and whether it fits the GUI design gate |
| [`security.md`](security.md) | Threats from untrusted discs, mods and plugins; sandboxing options |
| [`release-engineering.md`](release-engineering.md) | Code signing, packaging, release tooling |
| [`guitar-hero.md`](guitar-hero.md) | The Guitar Hero III ecosystem, for the title itself and for a later optional custom-song extension |

## Planning notes of 2026-11-28 (in Portuguese)

Written for the change of direction from a PlayStation 2 tool to a universal platform. They are inputs to ADR-0015 to ADR-0019. They are in Portuguese at the maintainer's request.

| Document | Main conclusion |
| --- | --- |
| [`00-estado-atual.md`](00-estado-atual.md) | What the repository does today, where it assumes PlayStation 2, what blocks each operating system, and a claim-by-claim check of an earlier outside brainstorm |
| [`01-viabilidade-por-plataforma.md`](01-viabilidade-por-plataforma.md) | Console by target matrix: only PlayStation 2 and PlayStation Portable fit the product today; Android changes the build model |
| [`02-tradeoffs.md`](02-tradeoffs.md) | Rust or C++ per component, the layered architecture, the order of consoles, what the licence choice unlocks, and what is infeasible or not recommended |
| [`03-catalogo-de-referencias.md`](03-catalogo-de-referencias.md) | About 120 recompilers, emulators and infrastructure projects with licence, activity, technique and how each may be used |

## Findings that challenge the initial assumptions

| Assumption | What the evidence shows | Consequence |
| --- | --- | --- |
| "Not another PS2 emulator" | In every generic recompiler, everything except the EE code is emulated: IOP modules are interpreted, vector-unit programs need a fallback, the GS is software or compute. It is an emulator with an ahead-of-time CPU core | Position the product on what is actually different: a native build per game, function-level modding, extensions |
| Recompilation makes games faster | Slower than PCSX2 in the best current case; ahead-of-time code inside PCSX2 ran at 0.93–1.00x of stock (developer claims) | Do not promise performance. Benchmark against PCSX2 from the first phase |
| Rust-first reuse | Every reusable reference is C++; no mature Rust PS2 emulator or recompiler was found | The first phase uses third-party C++ as an external process; the Rust infrastructure is a rewrite from specifications, not a port |
| Gamepad-first launcher | Slint has no built-in gamepad navigation (issue open upstream) | Gamepad focus handling is project work and weighs on the visual direction |
| The first test targets are Guitar Hero III and Justice League Heroes | Neither is reported by any existing recompiler; Guitar Hero III does not reach gameplay in one permissively licensed emulator and needs an exact VU1 rounding mode in PCSX2 | Run God of War II first as a control; do not tie the first phase's exit criterion to those two titles |
| "Import and play" | Local recompilation takes minutes, and code first seen at run time causes pauses | Requirements must state an acceptable build time and first-run experience |

## Pending decisions

All of these are open and belong to the project maintainers.

| Decision | Research recommendation |
| --- | --- |
| Authorise a spike that builds and runs an existing recompiler at a pinned commit | Yes, after a provenance audit of that commit |
| Project licence | Permissive crates, GPL-3.0 application |
| Who may read GPL-licensed emulator source | Only test and oracle work; implementation follows specifications and permissively licensed sources |
| What game-derived data may enter an AI agent's context | Metadata only |
| Product promise | Modding and extensions as the value; performance as a measured goal, not a promise |
| Exit criterion of the first phase | Any title of the test set reaching gameplay, with Guitar Hero III and Justice League Heroes as priority investigation targets |

## Not covered

- Apart from spike S1, no recompiler or emulator was built or executed.
- Internals of RPCS3, Xenia, Dolphin and PPSSPP; classic static binary translation literature.
- Official EE, VU and GS manuals (the copies found are proprietary).
- Apple documentation on JIT and code signing; redistribution terms of the Microsoft CRT and SDK.

## How to audit

Each relevant statement carries an evidence class (verified fact, developer claim, inference, hypothesis or local result) and, for important claims, a source with commit or version and the consultation date.
