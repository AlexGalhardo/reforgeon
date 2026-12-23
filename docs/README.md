# Documentation map

## Summary

- This folder holds the specification of REFORGEON: what it shall do, why it is designed this way, and how it will be checked.
- REFORGEON is a universal recompilation platform by architecture: PlayStation 2 first, PlayStation Portable planned next ([ADR-0015](adrs/0015-universal-platform-direction.md)). The order of work is in [`plans/00-roadmap.md`](plans/00-roadmap.md).
- Since 2026-12-22 the PlayStation 2 runtime is the project's own Rust engine ([SDD-060](sdds/060-ps2-native-engine.md)) and the launcher is built with GPUI Kit ([ADR-0020](adrs/0020-launcher-ui-in-gpui-kit.md)). No title is playable yet.
- Dated records (research, epic plans, engine fork notes, and design or ADR text that assumes the earlier launcher toolkit or the C++ engine) describe the project as it was on their date.
- Documents describe planned behaviour unless they say otherwise, and never claim a feature, a console or a platform as supported without a recorded real test.
- Start with the architecture overview, then the shared definitions; everything else refers to those two.
- Documents are in English. Requirements use "shall"; decisions that still need maintainer approval are marked "Proposed".
- The project never distributes disc images, BIOS, game assets or generated game code, and documents carry metadata only.

## Contents

| Path | Holds | Status |
| --- | --- | --- |
| [`research/`](research/index.md) | Stage 1 research and spike results: feasibility, compiler architecture, hardware, licensing, testing, tooling. Inputs to decisions, not decisions | Present |
| [`references.md`](references.md) | Index of external projects and sources used, with licences | Present |
| [`adrs/`](adrs/README.md) | Architecture decision records, `ADR-0001` to `ADR-0021` (the number 0010 is not used), with their status | Present |
| [`architecture/overview.md`](architecture/overview.md) | Context, components, deployment, sequence and data flow diagrams; layering rule; process isolation; the Rust runtime; historical flows of the removed external engine | Present |
| [`engine/ps2-bringup-lessons.md`](engine/ps2-bringup-lessons.md) | Bugs already found in the Rust engine and approaches set aside | Present |
| [`sdds/000-shared-definitions.md`](sdds/000-shared-definitions.md) | Single source of truth for entities, identifiers, states, commands, events, error codes, configuration, file formats, versioning and crate interfaces | Present |
| `sdds/010` to `050` | Software design documents for the main modules, building on the shared definitions | Present |
| [`sdds/060-ps2-native-engine.md`](sdds/060-ps2-native-engine.md) | Clean-room native Rust PlayStation 2 engine (`reforgeon-ps2`): module map, EE/MMI/Kernel ABI invariants, SIF/CDVD/PADMAN protocol, `trace_boot` workflow, and roadmap for future contributors and AI agents | Present |
| [`sdds/070-recompilation-kit.md`](sdds/070-recompilation-kit.md) | Planned MIPS recompilation kit design record (EPIC-036) | Proposed |
| `prds/` | Product requirements with stable IDs (`FR-<AREA>-NNN`, `NFR-<AREA>-NNN`), each traceable to an epic and an acceptance criterion | Being written |
| `compatibility/` | Compatibility matrix and one page per test title (levels C0 to C9, evidence, issues, next steps) | Being written |
| `testing/` | Test strategy, differential testing against an oracle, fixtures, benchmark protocol | Being written |
| `security/` | Threat model and security policies | Being written |
| `development/` | Contribution, dependency, licensing and release policies; Definition of Ready and Done; review protocol | Being written |
| [`plans/`](plans/00-roadmap.md) | The roadmap and one file per epic (`NNN-<slug>.md`) | Present |
| [`design/`](design/README.md) | Design systems, launcher models and their tokens | Present |
| `engine/`, `release/` | Records of the C++ engine fork (historical) and Rust engine lessons; release, installer and platform notes | Present |
| [`glossary.md`](glossary.md) | Console, recompilation and project terms | Present |

Some of the folders marked "Being written" may not exist yet while the documents are in preparation. Links to them are not added until they exist.

## Suggested reading order

1. [`research/index.md`](research/index.md): what was learned and what remains uncertain.
2. [`architecture/overview.md`](architecture/overview.md): the shape of the system.
3. [`sdds/000-shared-definitions.md`](sdds/000-shared-definitions.md): the names and contracts every document uses.
4. [`adrs/`](adrs/README.md): why the main choices were made; the licence is in [ADR-0021](adrs/0021-agpl-licence-and-own-rust-engine.md).
5. `prds/`: what the product shall do.
6. `sdds/010` to `050`: how each module is designed.
7. `compatibility/` and `testing/`: how progress is measured.
8. `security/` and `development/`: how the project is kept safe and maintainable.
9. [`glossary.md`](glossary.md): look up console and project terms as needed.

## Conventions

- One H1 per file, a "Summary" of at most 10 lines directly after it, ATX headings, fenced code blocks with a language.
- Cross-reference instead of repeating: research stays in `research/`, references in `references.md`, names and contracts in `sdds/000-shared-definitions.md`, the licence decision in `adrs/0021-agpl-licence-and-own-rust-engine.md`.
- No local paths of maintainers' machines, no disc or executable hashes, no file listings of discs, no disassembly, no assets.
- A change to a name, code, state or schema is made in the shared definitions first.

## Document types deliberately not created yet

| Type | Reason |
| --- | --- |
| `rfcs/` | The project has few contributors and decisions are recorded as ADRs. RFCs are introduced when an outside contribution process exists |
| `api/` | There is no library API to publish. The crate interfaces are specified in the shared definitions; a rendered API reference follows the first implementation |
| `mcp/` | The MCP server is a later, thin wrapper over the same API as the CLI (EPIC-019). Nothing to specify before the CLI and `reforgeon-core` exist |
| `modding/` | Mods arrive with milestone M5. The mod format is not decided; documenting it now would be speculation |
| `deployment/` | Packaging, signing and distribution belong to the distribution epic. The data-directory layout and deployment diagram are already in the overview |
| `troubleshooting/` | Needs real failures to document. The initial error-code registry in the shared definitions is the reference until then |
| `user-guide/` | Written when there is something to use. The CLI command table in the shared definitions is the interim reference |
