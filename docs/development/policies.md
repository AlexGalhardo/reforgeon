# Project policies

## Summary

- Dependencies: an allow-list of eight runtime crates and two dev-only crates at exact stable versions; anything else needs maintainer approval.
- Licence: own crates `MIT OR Apache-2.0`, desktop app GPL-3.0, no third-party copyleft code linked or copied; the decision is in ADR-0001.
- Contributions: Conventional Commits, small reviewed changes, AI-assisted work allowed with disclosure and human review, provenance rule for copyleft references.
- Security: private reporting, metadata-only evidence, no telemetry.
- Release: SemVer, Keep a Changelog, a release branch, and nothing signed or notarised until real evidence exists.
- Modding: mods are data and memory patches only; they never contain game assets, executables or native code.
- Nothing here claims an implemented process; "shall" marks a requirement on the project.

## 1. Dependency policy

### 1.1 Allow-list

| Crate | Use | Scope |
| --- | --- | --- |
| `serde` | Serialisation of stored files and events | runtime |
| `serde_json` | JSON files and JSON Lines | runtime |
| `toml` | `config.toml` and `settings.toml` | runtime |
| `clap` | Command-line parsing in `reforgeon-cli` | runtime |
| `sha2` | SHA-256 for images and downloads | runtime |
| `thiserror` | Typed error enums | runtime |
| `ulid` | `JobId` generation | runtime |
| `chd` | Reading CHD disc images in `reforgeon-disc` | runtime |
| `proptest` | Property tests | dev-only |
| `tempfile` | Temporary directories in tests | dev-only |

### 1.2 Rules

1. Versions are exact and stable: no pre-release, release-candidate, beta, alpha or "latest" tag. Each is pinned to an exact version in the manifest and the lockfile is committed.
2. Before adding or updating a crate, check that the version is the latest stable one and record its licence. The licence shall be compatible with ADR-0001 (permissive, or a copyleft crate only if it is never linked into the project's crates).
3. Any crate not in the allow-list needs prior maintainer approval, with: purpose, alternatives considered (including writing the few lines needed), licence, maintenance state, size of its dependency tree, and whether it needs `unsafe`.
4. A dev-only crate never appears in a normal dependency section.
5. No dependency may be added to a crate that forbids `unsafe` if the dependency's purpose requires the crate to use `unsafe` itself.
6. Dependency changes are recorded in the CHANGELOG and listed in `THIRD_PARTY_NOTICES.md` when they are distributed.
7. CI shall run licence and advisory checks (`cargo-deny` with an allow-list that matches ADR-0001). Adopting that tool, or any other tool, follows the same approval rule.
8. Toolchain and Docker images used in CI or tests use fixed version tags, never `latest`, `edge` or `nightly`. CI actions are pinned by commit SHA.
9. The engine toolchain archives are pinned by SHA-256 in a manifest; the manifest hash is part of the `EngineRef`.

## 2. Licence policy

- Own crates are licensed `MIT OR Apache-2.0`. The desktop application is distributed under GPL-3.0; the reason recorded in ADR-0001, Slint, no longer applies and the decision is open ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The authoritative text is [ADR-0001](../adrs/0001-project-license.md); this section only points to it.
- No third-party GPL, LGPL or AGPL code is linked or copied into the crates. Copyleft programs are used only as separate processes or read under the provenance rule.
- Provenance rule: copyleft sources are read only for test, oracle and audit work. What that work produces is observations of behaviour, not code. Implementation work uses hardware specifications and permissively licensed references.
- Nothing proprietary is distributed: no disc images, BIOS, firmware, keys, game assets, generated game code or recompiled game binaries.
- A licence file is added to the repository at the repository foundation stage; until then the ADR governs.
- Legal review of anti-circumvention law and trademarks precedes the public phase; none of this is legal advice.

## 3. Contribution policy

1. Work is traced: every change refers to an epic and task (`Refs: EPIC-NNN TASK-NNN`) or to a bug (`BUG-NNN`).
2. Commits follow Conventional Commits. History is linear; changes are small with one purpose each.
3. Every change that alters a contract (name, code, schema, state, command, flag, event) updates [SDD-000](../sdds/000-shared-definitions.md) and the CHANGELOG in the same change.
4. Tests come with the change. A failing test is fixed at its cause; tests are never disabled to pass.
5. In Rust: no `unwrap` or `expect` on paths that handle external data without a written justification; no silent failures or stubs that hide incompleteness; `unsafe` only with a justification and a safety comment, and never in crates that forbid it.
6. No per-game logic in universal code; per-game data lives in data files under the game's directory.
7. Review: an independent reviewer approves a specific commit. See the [agent protocol](agent-protocol.md) for severities and the review procedure.
8. AI-assisted contributions are allowed in this repository and in the engine fork, with disclosure in the pull request and human review. Third-party repositories follow their own rules; no upstream contribution is made without maintainer approval, and none from AI-authored code where that project forbids it.
9. Contributors confirm that nothing in the change was derived from a copyleft source and that no game data, hash, listing or path of a private machine is included.
10. Code of conduct and contribution guide are added at the repository foundation stage; this document is the policy they implement.

## 4. Security policy

- Vulnerabilities are reported privately to the maintainers (a security contact is added with the repository foundation files); no public issue for an exploitable bug. The maintainers acknowledge the report and track it as a `BUG-NNN` with the severity scheme of the agent protocol.
- The threat model is in [threat-model](../security/threat-model.md). Security-relevant changes get specialist review.
- No telemetry. Diagnostics are local bundles without game content. Nothing is uploaded without the user's explicit action.
- Evidence and reports hold metadata only: no images, audio, disassembly, executables, hashes of games or user paths.
- Secrets never appear in logs, prompts, public files or tool responses.
- The online patch lookup is off by default and opt-in per game.
- Fixes for confirmed vulnerabilities are released as PATCH versions with a CHANGELOG entry once disclosure is safe.

## 5. Release policy

1. Versioning is SemVer (`MAJOR.MINOR.PATCH`) with one workspace version; tags are annotated `vX.Y.Z`. Before 1.0 a MINOR version may change commands, flags or schemas, always with a CHANGELOG entry (SDD-000, section 10.1).
2. The changelog follows Keep a Changelog with an `[Unreleased]` section and groups Added, Changed, Fixed, Removed. Release notes are generated from it and never invent features.
3. Work enters through a release branch `release/vX.Y.Z` merged by pull request; the main branch is protected; epic and fix branches follow the naming in the agent protocol; no force push.
4. Size limit per release branch: about 90 commits as a configurable ceiling, below the host's limits (250 commits listed in a pull request view, 100 for rebase-and-merge, 300 files per diff).
5. A release is cut only when the release Definition of Done holds (see [definition of ready and done](definition-of-ready-done.md)).
6. Nothing is signed or notarised until real evidence exists that a signed build is needed and eligible; no claim of signing is made before then. Checksums are published with release artefacts.
7. Published images or artefacts, if any, carry exact version tags (`X.Y.Z`, and `X.Y` for container images).
8. A platform is called supported only after a real test on that platform (Windows 11 x86-64 first, then Linux x86-64, then macOS ARM64).
9. No release contains disc images, BIOS, game assets, generated game code or recompiled binaries.

## 6. Documentation policy

- Public documents are in English, with one H1 and a short summary, and follow the repository's Markdown lint rules.
- Everything is described as planned until code exists. Decisions awaiting maintainer approval are "Proposed", never "Accepted".
- Cross-reference instead of repeating: shared names live in the shared definitions.

## 7. Modding policy

A mod is a user-supplied set of data placed under `games/<GameId>/mods/`. Planned mod kinds: data-file replacement and memory patches (function hooks only later, under a separate decision).

A mod may contain:

- replacement data files authored by the mod's author, or by the user from their own disc, for use on the user's machine;
- memory patch descriptions (address, size, bytes or a patch-file format) for a named `GameId` and region;
- a manifest naming the game, the mod's version, its author and licence, and what it changes;
- original assets made by the author, with their licence stated.

A mod may not contain:

- native code, scripts that launch programs, or anything that is loaded as a library;
- disc images, BIOS, firmware, keys, or files extracted from a retail disc that the author has no right to distribute;
- instructions to defeat copy protection or any other access control;
- paths that leave the mod's directory, links, device names, or archives that exceed the extraction limits;
- personal data, secrets, or telemetry.

Rules for the platform:

1. Mods are validated before use: manifest present, game and region match, every path confined (`RF-IO-004`), sizes within limits.
2. Mods are applied to a private working copy; the user's disc image is never modified.
3. The project does not host or distribute mods that contain game-derived content.
4. Plugins are not part of the first release. When they exist, they default to a capability-less sandbox or a separate process (see the threat model).
5. A mod that fails validation is rejected with a clear message; it is never partially applied.
