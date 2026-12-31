# ADR-0021: AGPL-3.0 licence and an engine of our own, with C++ projects as reference only

## Summary

- From this decision on, the project's own code, including the launcher, is licensed **AGPL-3.0-or-later**.
- There is no external engine. The adapter and the C++ engine fork are removed; PlayStation 2 is served by the Rust crate `reforgeon-ps2`.
- Other C++ PlayStation 2 projects, copyleft ones included, may be read as reference. Their code is not copied, translated or linked.
- Versions already published keep the licences they had.
- This is an engineering record, not legal advice.

## Status

**Accepted** on 2026-12-22 (maintainer).

**Deciders:** the maintainers.

This ADR supersedes the licence decisions of [ADR-0001](0001-project-license.md) (rules 1, 2, 3 and 5) and of [ADR-0013](0013-gpl-licence-and-native-engine.md), and the external engine of [ADR-0002](0002-engine-as-external-process.md), [ADR-0003](0003-engine-fork-in-cpp.md) and [ADR-0014](0014-native-engine-architecture.md).

## Context

The maintainer asked that people can use this code, but that nobody takes it private or uses it for commercial interests. No standard licence does both fully: open source licences cannot forbid commercial use, and licences that forbid it do not require changes to be published. The maintainer was given AGPL-3.0, PolyForm Noncommercial and GPL-3.0, and chose AGPL-3.0.

## Decision

1. **Licence.** The project's crates, launcher, tools and extensions are `AGPL-3.0-or-later`. Third-party material keeps its own terms. Contributions are accepted under the same licence.
2. **No external engine.** `reforgeon-engine` and the machinery that prepares, builds with and runs an external engine are removed.
3. **Reference use.** Other PlayStation 2 projects may be read to learn hardware behaviour and design. The code written here is our own: no copying, no line-by-line translation, no linking. A commit names the reference that informed it. Copying code needs a new decision.
4. **Unchanged.** Generated game code stays local, and nothing proprietary is distributed (ADR-0001, rules 4 and 6).

## Consequences

- Anyone who distributes the software, or offers a modified version over a network, has to offer its source. Commercial use is allowed on those terms.
- Code published before this decision stays available under `MIT OR Apache-2.0` (crates) and GPL-3.0 (launcher).
- A built game contains the runtime, so the licence applies to it too if it were distributed. The project never distributes built games.
