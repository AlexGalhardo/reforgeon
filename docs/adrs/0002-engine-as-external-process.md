# ADR-0002: The recompilation engine runs as an external process

## Summary

- The engine that turns a disc into a native program runs as a separate child process behind a contract owned by this project (`engine_contract_version`).
- No FFI with C++ is used in the first phases. The adapter drives the engine's command-line scripts only.
- The engine is replaceable: a different engine, including a future own Rust engine, implements the same `Engine` trait and contract.
- The first engine is the project's fork of an MIT-licensed C++ recompiler, pinned to a commit (see ADR-0003).

## Status

Accepted on 2026-11-28. The maintainers approved this decision.

**Note of 2026-12-22:** the PlayStation 2 runtime is now the project's own Rust engine ([ADR-0015, amendment](0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)), and the launcher builds with it. The adapter described here is still in the code; its future is not decided.

**Deciders:** the maintainers.

## Context

Research ([`../research/compiler-architecture.md`](../research/compiler-architecture.md)) concluded that purely static recompilation of generic PS2 software is not viable and that the working pattern is ahead-of-time translation plus a fallback. It recommended driving an existing MIT-licensed recompiler as an external tool for the first vertical slice, with a mandatory boundary: separate process, no code copied into the workspace, input and output contract defined by the project.

Spike S1 ([`../research/spike-s1.md`](../research/spike-s1.md)) ran that tool through its command-line path only, in a confined setup. Disc to executable took 59 to 193 seconds, God of War II ran with heavy 3D activity at about 3x real time headless, and the tool needed no BIOS. The spike did not use the engine's graphical application or its self-update.

The engine needs a C++ toolchain, processes untrusted input (a disc image) and compiles generated code. Isolating it in its own process also isolates those risks (see [`../architecture/overview.md`](../architecture/overview.md), section 6).

## Decision

1. The engine runs as a separate child process. `reforgeon-engine` contains the `Engine` trait and the `NativeRecompEngine` adapter; the adapter prepares the toolchain, builds and runs through child processes and parses engine output into the events defined in [`../sdds/000-shared-definitions.md`](../sdds/000-shared-definitions.md).
2. The contract is owned by this project and versioned (`engine_contract_version`, starting at 1). It is recorded in every `build-manifest.json`.
3. There is no FFI with C++ in the first phases. No engine code is linked into a project crate.
4. The adapter never uses the engine's graphical application or self-update. It sets `PS2APP_NO_UPDATE_CHECK=1` for child processes and drives the command-line scripts only.
5. The engine is replaceable. Swapping it shall not change the CLI, the GUI or the stored formats.
6. The first engine is pinned to a commit of the project's fork (`EngineRef` with `kind = "native-recomp"`). The pin changes only by an explicit change of `engine.commit`, and results obtained with different `EngineRef` values are never merged.
7. Child processes run in a dedicated working directory under the data directory, under a job object (Windows) or process group, with limits on time, memory and disk. The user's disc image is opened read-only and the engine receives a private staged copy, never a hard link to the original.

## Decision drivers

- Keep the first phase short: the research and the spike show that driving an existing engine is the fastest path to a title reaching gameplay.
- Isolate a component that parses untrusted discs and runs a compiler.
- Keep the Rust workspace free of C++ and of foreign build systems.
- Make a later engine swap possible without touching the product.
- Keep licences separable: the contract is the project's own, the engine stays MIT.

## Alternatives considered

| Option | Why not chosen |
| --- | --- |
| Link the engine as a library through FFI | Couples the workspace to C++ and its build, removes process isolation, forces `unsafe` into project crates (see ADR-0006) and makes a swap expensive |
| Embed the engine's graphical application | Brings its self-update, its UI and its patch lookup; the contract could not be project-owned |
| Write the own Rust engine first | Largest cost and risk; the research found the first phase close to demonstrated with an existing engine |
| Copy engine code into the workspace | Breaks the boundary the research made mandatory and the provenance rule of ADR-0001 |
| Reuse a GPL recompiler as an external tool | No fallback and manual per-game work in the candidate found; kept only as a test or audit reference |

## Trade-offs

- A process boundary costs start-up time and forces a text or file based exchange, in return for isolation and replaceability.
- The adapter depends on the engine's command-line output format (`== [n/6]` stage lines). A format change in the fork is a contract change and shall bump `engine_contract_version`.
- The first engine needs a C++ toolchain on the user's machine (see ADR-0005).

## Consequences

- `reforgeon-engine` and the contract are in scope of EPIC-004; engine fork maintenance is EPIC-016.
- A conformance suite for the contract is needed before an own engine can be considered (gate criterion G1 in the architecture overview).
- Cancellation, limits and staging are the adapter's responsibility, not the engine's.
- Platform support for the engine is as strong as the engine's own; nothing is claimed as supported until proven by a real test.

## Risks

- The engine is a single-author project one month old at research time; it may stop. Mitigation: the project holds a fork pinned to a commit (ADR-0003).
- Parsing human-readable output is fragile. Mitigation: parse only the documented stage lines, fail with `RF-ENGINE-005` on anything unknown, and test against a recorded output.
- A child process that deadlocks or exhausts resources. Mitigation: limits and job objects, `RF-ENGINE-007`.

## Validation strategy

- Contract tests with a fake engine (a script that prints the stage lines) in public CI.
- Local runs of the adapter against the pinned engine on the test titles, recorded as build manifests.
- A test that asserts no hard link to the original disc image is created, and that the engine child never receives the update-check variable unset.
- Process-tree termination test on cancellation.

## Conditions for reconsidering

- Measurement shows the process boundary is a bottleneck (for example run-time compilation pauses that need in-process code generation).
- The own-engine gate (architecture overview, section 9) is passed and the new engine needs a tighter integration. That would need a new ADR and a documented contract version.
- The engine's command-line scripts are removed or changed incompatibly upstream and the fork cannot keep them.

## References

- [`../research/compiler-architecture.md`](../research/compiler-architecture.md)
- [`../research/spike-s1.md`](../research/spike-s1.md)
- [`../architecture/overview.md`](../architecture/overview.md)
- [`../sdds/000-shared-definitions.md`](../sdds/000-shared-definitions.md), sections 12 and 13.3
- [`0001-project-license.md`](0001-project-license.md), [`0003-engine-fork-in-cpp.md`](0003-engine-fork-in-cpp.md), [`0005-toolchain-distribution.md`](0005-toolchain-distribution.md)
