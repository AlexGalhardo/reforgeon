# ADR-0003: The project maintains its own fork of the engine, in C++

## Summary

- The project maintains its own fork of the MIT-licensed C++ engine and lands runtime fixes there.
- This is a justified exception to the Rust-first rule: the fork is C++ that the project now maintains.
- The research recommendation was to contribute upstream instead. The maintainers chose the fork.
- Anything distributed from the fork carries the provenance uncertainty found in the audit, so the first task in the fork is to fix attribution notices.
- The fork stays MIT with original notices. Upstream contributions remain possible case by case with maintainer approval.

## Status

Accepted on 2026-11-28. The maintainers approved this decision.

**Note of 2026-12-22:** the fork is no longer the PlayStation 2 runtime ([ADR-0015, amendment](0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)). Whether it is kept, frozen or archived is not decided.

**Deciders:** the maintainers.

## Context

The first engine ([ADR-0002](0002-engine-as-external-process.md)) is an MIT-licensed C++ recompiler written by one author. At research time it was one month old. Spike S1 ([`../research/spike-s1.md`](../research/spike-s1.md)) showed that it builds and runs God of War II and Justice League Heroes, and that Guitar Hero III builds but stalls at start-up right after its audio-streaming IOP module loads. The probable cause is a runtime gap (IOP, sound or disc streaming), not a translation failure.

Fixing that class of problem needs changes inside the engine's runtime. The research recommended sending such fixes upstream and keeping the project's own code in Rust. The maintainers decided otherwise: to maintain a fork and land fixes there, because the project cannot make its first phases depend on the response time and priorities of one upstream author, and the pinned commit must be something the project controls.

The provenance audit of the pinned commit, and the licensing research ([`../research/licensing.md`](../research/licensing.md)), found that clean-room status of the engine is not established and that attribution is missing for some constant tables (the research notes that tables from another project are credited in some places). The observations describe what was visible and say nothing about intent; any licence implication is an inference that needs legal review.

## Decision

1. The project maintains a **fork** of the engine in a separate repository (not a directory of the Rust workspace). Fixes found by the compatibility lab land in the fork.
2. The fork is **C++ that the project now maintains**. This is the justified exception to the Rust-first rule; project crates stay Rust.
3. The fork stays **MIT, with the original copyright and licence notices kept**.
4. **The first task in the fork is to fix attribution notices**: identify the constant tables and any other third-party material without a proper notice, add the notices, and record the result. Nothing from the fork is distributed before that task is done and reviewed.
5. The project writes and keeps a **synchronisation plan** with the upstream: a documented cadence for reviewing upstream commits, a rule for what is merged, and a record of the upstream commit each fork release is based on.
6. **Upstream contributions** remain possible case by case, with maintainer approval for each one. Nothing is sent upstream automatically.
7. The provenance of each pinned commit is audited before it is used, and the audit result is recorded with the pin.
8. Per-game logic in the fork follows the rule of the architecture overview: a defect needing game-specific handling is fixed in the fork or recorded as a compatibility issue, never worked around in `reforgeon-core`.

## Decision drivers

- Control of the pinned commit and of the fix cadence for the compatibility lab.
- Guitar Hero III and similar titles need runtime fixes that no one else is scheduled to make.
- The upstream is fast moving and has a single author.
- Provenance problems must be fixed where the code lives.
- The product still needs a replaceable engine ([ADR-0002](0002-engine-as-external-process.md)), which a fork supports.

## Alternatives considered

| Option | Why not chosen |
| --- | --- |
| Contribute fixes upstream only (the research recommendation) | The maintainers chose control of the pin and of the cadence; contributions remain possible case by case |
| Use upstream at a pinned commit with no changes | Cannot fix the runtime gaps found by the spike; leaves attribution gaps untouched |
| Patch files applied over upstream at build time | Fragile against a fast-moving upstream; hides the provenance work; no review history of its own |
| Rewrite the runtime in Rust now | Largest cost; gated behind measured criteria (architecture overview, section 9) |
| Switch to a GPL recompiler | Contradicts [ADR-0001](0001-project-license.md); no fallback and manual per-game work |

## Trade-offs

- The project takes on maintenance of C++ in a language it does not otherwise use, in return for control of fixes and of the pin.
- Merging a fast-moving upstream costs recurring effort; not merging risks divergence and lost upstream fixes.
- A fork under MIT keeps the door open to upstream contributions, at the cost of a second set of notices to maintain.

## Consequences

- EPIC-016 (engine fork maintenance and attribution) is a standing epic, with the attribution task first.
- The synchronisation plan, the audit record and the attribution record are tracked as documents next to the fork.
- Anything the project distributes from the fork (source snapshot, toolchain manifest) carries the provenance uncertainty until the attribution task is closed and reviewed.
- C++ review needs people able to review C++; AI-assisted contributions to the fork follow [ADR-0007](0007-ai-assisted-contributions.md).
- The fork's code is not copied into project crates; the licence rules of [ADR-0001](0001-project-license.md) are unchanged.

## Risks

- **Provenance.** Clean-room status of the fork's base is not established. Mitigation: audit per pinned commit, attribution task first, legal review before the public phase.
- **Divergence.** A fork that falls behind loses upstream fixes. Mitigation: synchronisation plan and a recorded upstream base per release.
- **Abandoned upstream.** If upstream stops, the project owns all maintenance. Mitigation: this is already the premise of the fork.
- **Bus factor.** C++ knowledge may be thin. Mitigation: keep fork changes small and tested; the contract limits what the rest of the project depends on.

## Validation strategy

- The attribution task has a written checklist and a reviewed result before any distribution.
- Each fork release records the upstream base commit and the provenance audit result.
- Regression runs of the test titles with the pinned fork commit, recorded as compatibility reports with the `EngineRef`.
- A periodic upstream review (cadence defined in the synchronisation plan) with a recorded outcome, even when nothing is merged.

## Conditions for reconsidering

- Upstream becomes responsive and accepts the project's fixes at an acceptable cadence; the fork could shrink to a thin patch set.
- The provenance audit finds code that cannot be kept under MIT; the fork would be abandoned or the affected part rewritten (this is also an abandonment criterion in the research).
- The own-engine gate is passed and the fork's remaining role shrinks to a baseline.
- Maintenance cost of the C++ exceeds the cost of the replacement.

## References

- [`../research/compiler-architecture.md`](../research/compiler-architecture.md), sections 5 and 7
- [`../research/spike-s1.md`](../research/spike-s1.md)
- [`../research/licensing.md`](../research/licensing.md), section 5
- [`../architecture/overview.md`](../architecture/overview.md), sections 7 to 9
- [`0001-project-license.md`](0001-project-license.md), [`0002-engine-as-external-process.md`](0002-engine-as-external-process.md), [`0007-ai-assisted-contributions.md`](0007-ai-assisted-contributions.md)
