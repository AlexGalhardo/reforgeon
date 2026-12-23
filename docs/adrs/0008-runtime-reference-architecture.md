# ADR-0008: Runtime reference architecture

## Summary

- This ADR records the runtime architecture of the engine the project uses, and the reference for a future own engine.
- The EE side uses a high-level-emulated kernel and needs no BIOS. The game's own IOP modules run for real on a reimplemented IOP kernel.
- Vector-unit programs are recorded and translated, with an interpreter as fallback.
- Code is translated ahead of time, with a fallback for code first seen at run time.
- Each claim below carries an evidence class: a local result from the spike or a developer claim.

## Status

**Note of 2026-12-22:** this describes the runtime of the first, C++ engine. The PlayStation 2 runtime is now the Rust engine of [SDD-060](../sdds/060-ps2-native-engine.md).

Accepted on 2026-11-28 as the description of the first engine's runtime architecture, which the maintainers adopted when they chose the engine ([ADR-0002](0002-engine-as-external-process.md), [ADR-0003](0003-engine-fork-in-cpp.md)). Its use as the **reference for a future own engine is Proposed**: it constrains nothing until the own-engine gate is passed.

**Deciders:** the maintainers.

## Context

Research concluded that purely static recompilation of generic PS2 software is not viable and that the working pattern is ahead-of-time (AOT) translation plus a fallback ([`../research/compiler-architecture.md`](../research/compiler-architecture.md)). Spike S1 ran the first engine on three titles and produced local results ([`../research/spike-s1.md`](../research/spike-s1.md)). The engine's own documentation is the source of the developer claims below; the project did not audit its code in full.

Documents of the project need a common description of what the engine does, so that compatibility records, the gate for an own engine and the Guitar Hero III investigation refer to the same parts.

## Decision

The project adopts the following description. Evidence class in brackets: **local result** (observed in spike S1 on 2026-11-28), **developer claim** (stated by the engine's documentation, not verified by the project), **research** (inference in the research documents).

1. **EE side with a high-level-emulated kernel, no BIOS.** The Emotion Engine side runs translated game code with the kernel services implemented by the runtime. No BIOS is required. [local result: all three builds and runs completed without a BIOS; developer claim: the kernel coverage is general.]
2. **IOP modules of the game run for real.** The game's own IOP modules, loaded from the disc, are executed on a reimplemented IOP kernel. [local result: all IOP modules shipped on the God of War II disc ran, including the audio middleware; developer claim: the IOP kernel is a reimplementation.]
3. **Vector-unit programs recorded and translated, with an interpreter fallback.** VU programs seen during exploration runs are translated by hash; unknown ones are interpreted. [local result: 113, 7 and 1 VU programs translated in the three titles; developer claim: the interpreter handles the rest.]
4. **AOT translation plus a fallback for code first seen at run time.** Static analysis and exploration rounds find entry points; code discovered at run time is translated, compiled and loaded, or interpreted. [local result: zero new entry points in the exploration runs, covering only the first minutes; the run-time compilation path was not exercised and is unmeasured; developer claim: the mechanism exists.]
5. **Dispatch at run time is mandatory.** Static analysis resolved only about 1 to 6 percent of indirect calls on the test titles, so any engine needs an address-to-function dispatch. [local result, [`../research/reverse-engineering.md`](../research/reverse-engineering.md).]
6. **Build cost.** One to three minutes per title on the reference machine. [local result.] Figures of 20 to 60 minutes cited for other projects are developer claims and are not comparable.
7. **Not established.** Picture and sound accuracy, comparison with another emulator, frame-time split by subsystem, the run-time compilation path, and the cause of the Guitar Hero III stall. [local result: not measured.]
8. **Fallback accounting.** The share of executed code that came from a run-time fallback is recorded as `fallback_fraction` with `fallback_kind` in build manifests and reports ([shared definitions](../sdds/000-shared-definitions.md), sections 5 and 11). A fallback to an emulator is not a successful static recompilation.
9. **Reference for a future own engine (Proposed).** An own engine would keep the same layers: AOT of what static analysis finds; code discovered at run time translated by the same translator and cached by content hash; a reference interpreter that also serves as an internal oracle. Back-end choice is open and gated (see the README of this directory and the architecture overview).

## Decision drivers

- One shared, evidence-labelled description of the runtime for all documents.
- Honesty about what is measured and what is claimed.
- A stable reference for the own-engine gate, so that parity can be defined (criterion G6).

## Alternatives considered

| Option | Why not chosen |
| --- | --- |
| No shared description; each document explains the engine | Drift and contradictions between documents |
| Describe the engine only from its documentation | Developer claims would read as facts; the spike results would be lost |
| Fix the own engine's architecture now | No evidence yet: spike S2 and the gate are pending |
| Emulator core with AOT replacing the dynarecs | Rejected as a product direction by the research (GPL, C++, no measured gain) |

## Trade-offs

- Relying on the engine's design means inheriting its limits, in particular the IOP, sound and disc-streaming gaps shown by the Guitar Hero III stall.
- A description that labels evidence is longer to maintain than a plain description.

## Consequences

- Compatibility pages and reports use the terms above (EE, IOP, VU, AOT, fallback).
- The Guitar Hero III investigation (EPIC-015) concentrates on the IOP, sound and streaming parts of the runtime, not on translation.
- The own-engine gate criteria G4, G5 and G6 are measured against this description.
- When the fork changes the runtime, this ADR is updated or superseded.

## Risks

- A developer claim is wrong. Mitigation: it is labelled, and the compatibility lab measures it.
- The engine's architecture changes in the fork. Mitigation: this ADR is part of the fork's change review.
- Readers treat the reference as a requirement on the own engine. Mitigation: that part is Proposed.

## Validation strategy

- Re-run spike S1 style measurements with the pinned fork commit on the test titles and update the evidence classes.
- Record `fallback_fraction` in every report; compare to the 20 percent threshold of the gate.
- Measure the run-time compilation path (pauses, cache) before it is relied on.
- Differential tests against a reference emulator for the parts that can be compared on redistributable fixtures.

## Conditions for reconsidering

- Measurements contradict a claim in this description.
- The own engine is started and its design deviates from the reference; a new ADR records the deviation.
- A different first engine replaces the current one.

## References

- [`../research/compiler-architecture.md`](../research/compiler-architecture.md)
- [`../research/spike-s1.md`](../research/spike-s1.md)
- [`../research/reverse-engineering.md`](../research/reverse-engineering.md), section 3
- [`../architecture/overview.md`](../architecture/overview.md), section 9
- [`../sdds/000-shared-definitions.md`](../sdds/000-shared-definitions.md)
- [`0002-engine-as-external-process.md`](0002-engine-as-external-process.md), [`0003-engine-fork-in-cpp.md`](0003-engine-fork-in-cpp.md)
