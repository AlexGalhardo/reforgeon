# ADR-0011: Distribution, signing and updates

## Summary

- The first release train ships one portable Windows x64 archive built by repository scripts, with licence texts, third-party notices, a software bill of materials (SBOM), `SHA256SUMS` and a build provenance attestation.
- A per-user installer built with Inno Setup follows once the tool is re-verified (done below, 2026-11-28). No offline installer for now; the toolchain stays downloaded at prepare time (ADR-0005).
- Every artefact is shipped unsigned and labelled `unsigned`; nothing is claimed signed until a signature is verified.
- Updates are out of scope of this ADR: owner questions Q-5 and Q-6 were superseded on 2026-11-28 by EPIC-023 (launcher auto-update), which records its own decisions in ADR-0012. This epic only provides the release workflow that EPIC-023 extends with a signing job.
- `release.yml` uses only actions published by GitHub; `release-check.yml` (a dry run) also uses `Swatinem/rust-cache`, as `ci.yml` does. All are pinned by full commit SHA, and the release is a draft that the owner publishes.

## Status

**Accepted** on 2026-11-28 by the orchestrator. The owner closed questions Q-1 to Q-8 of the EPIC-017 plan on 2026-11-28 as recommended (Q-5 and Q-6 later superseded by EPIC-023) and accepted Inno Setup 7.1.1 and the third-party licence texts in the archive; this record writes them down.

**Deciders:** the maintainers.

## Context

The project is bring-your-own-disc. Its most damaging possible mistake is shipping something that must not ship (a game, a BIOS, generated code, a recompiled binary, a toolchain archive with an unreviewed redistribution licence). Releases so far were assembled by hand. The release process is also the most privileged code of the project, so it is a supply-chain risk by itself. Plan: [`../plans/017-distribution-and-installer.md`](../plans/017-distribution-and-installer.md).

## Decision

| Id | Topic | Decision |
| --- | --- | --- |
| Q-1 | Installer builder | Inno Setup 7.1.1, per user (`PrivilegesRequired=lowest`). Fully resolved 2026-11-28: licence re-verified and recorded below, vendor purchase request noted neutrally. The download is pinned to an exact version and verified by SHA-256 before use. `TASK-324` is startable |
| Q-2 | Offline installer | Not for now. The engine snapshot and the nine toolchain archives are downloaded and SHA-256 verified on the user's machine and are not distributed (ADR-0005). Reopening needs the redistribution review of EPIC-016 `TASK-305` rows set to `allowed` after counsel review, and a new owner decision |
| Q-3 | Signing | Ship unsigned and labelled `unsigned`. Apply to the SignPath Foundation before the public phase. Apple Developer ID only if a macOS package is wanted. No credential is placed in a file, a log or a prompt |
| Q-4 | Provenance | `actions/attest-build-provenance`, pinned by full SHA, in a job with only `id-token: write` and `attestations: write`. The attestation is never called a signature |
| Q-5 | Update policy | Superseded by EPIC-023 (launcher auto-update, ADR-0012 and `docs/release/update-design.md`, written by EPIC-023 `TASK-430`). Nothing about updates is decided or built here |
| Q-6 | Signature primitive for updates | Superseded by EPIC-023 (a minisign signature verified by an approved crate). Nothing is decided here |
| Q-7 | SBOM | Own generator from `cargo metadata --locked`, CycloneDX 1.5 JSON. No `cargo-cyclonedx` |
| Q-8 | Portable data location | Keep the `%LOCALAPPDATA%\reforgeon` default and document `--data-dir` and `REFORGEON_DATA_DIR`. A mode that keeps data next to the executable would be a core change and is not part of this decision |

Release rules that follow:

1. A tag `vX.Y.Z` starts the release workflow. The release is created as a draft with `gh release create --draft --verify-tag`; the workflow never edits or overwrites a release and never marks one latest. The owner publishes the draft.
2. The tag is annotated and its commit is an ancestor of `origin/main`.
3. The content check is allow-list first and never extracts an archive. Unknown means fail.
4. The release notes are generated from `CHANGELOG.md` (linked commits only) plus fixed data tables. A feature that is not in the changelog is never mentioned.
5. The tag of a published release is never moved or deleted, because the corresponding-source statement of the application points at it (`AGPL-3.0-or-later` since 2026-12-22, [ADR-0021](0021-agpl-licence-and-own-rust-engine.md); GPL-3.0 for versions published before).

## Candidate review

Re-verified on 2026-11-28 against the primary sources named in each row. Nothing here is a dependency of the repository. "Not verified" means the primary source could not be read in this session.

| Candidate | Role | Latest stable observed | Licence (primary source) | Result |
| --- | --- | --- | --- | --- |
| Inno Setup | Per-user installer builder | 7.1.1 (released 2026-10-28; the 7.2.0.0 release of 2026-11-23 is a pre-release and is not used). The 6.x line is at 6.7.4 (same date) | Its own permissive licence: use for any purpose including commercial, redistribution with notices retained (`license.txt` of tag `is-7_1_1` and of the download page, SHA-256 `2e5346868c2a18434489824e11d65c3031620f792fefc415d05f19cd441abf5c`, identical text). The vendor asks commercial users to buy a licence; this is a request on the download page, not a term of the text, and the project is not commercial. The owner may want to read it | Usable. Pin `innosetup-7.1.1-x64.exe` from `https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe`, size 14336568 bytes, SHA-256 `8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0` (the GitHub release digest, matched by a fresh download hashed on 2026-11-28; the file was not run). A detached `.issig` signature exists and its verification is not done. Fallback if the owner prefers the older line: 6.7.4, SHA-256 `a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c` (digest of the release, not re-downloaded) |
| WiX Toolset | MSI builder | v7.0.1 (2026-10-26) | `LICENSE.TXT` of the repository states the Microsoft Reciprocal License (MS-RL). Terms of any maintenance fee for recent majors: not verified | Not recommended: heavier to author for a per-user installer; weak-copyleft licence of the tool itself |
| MSIX (`MakeAppx`) | Packaged app | not applicable | Proprietary SDK licence, not verified | Not recommended before signing exists, a trusted signature is needed to install |
| NSIS | Installer builder | not verified (the project site did not yield a version in this session) | Page titled "NSIS License" exists; its text was not read | Alternative only; not verified, not used |
| cargo-dist | Build and release orchestration | v0.34.0 (2026-11-02) | Apache-2.0 (repository metadata) | Not recommended: large behaviour surface and its own generated workflow; the scripts here are smaller and auditable |
| SignPath Foundation | Free signing for open-source projects | not applicable (service) | Conditions page: OSI-approved licence without commercial dual-licensing for all components; the signing team must be the development team | Apply before the public phase; nothing claimed until a signature is verified. A single OSI-approved licence (`AGPL-3.0-or-later`, ADR-0021) keeps the project eligible in principle; acceptance is at the foundation's discretion |
| Azure Artifact Signing | Windows signing | not verified | Paid service, eligibility not verified | Only if eligible |
| Apple Developer ID and `notarytool` | macOS signing | not verified | Paid programme | Deferred; needed only for a macOS package |
| `cargo-cyclonedx` | SBOM tool | cargo-cyclonedx-0.5.10 (2026-11-10) | Apache-2.0 (repository metadata) | Rejected (Q-7); own generator |
| `actions/attest-build-provenance` | Provenance attestation | v4.2.2 (2026-08-06), commit `4d101475d8b20a2381f78447822ac1eab6504dd8` | MIT (repository metadata); published by GitHub | Approved (Q-4) |
| `actions/upload-artifact` | Workflow artefacts | v7.0.2 (2026-10-07), commit `cf430e030ddbb5b0abf93d22962f4752f3646cd9` | MIT; published by GitHub | Used |
| `actions/download-artifact` | Workflow artefacts | v8.0.2 (2026-10-07), commit `9000827ccba6bdab643e8b6fd33ac0654aef8333` | MIT; published by GitHub | Used |

Sources: the project pages and release metadata read with the GitHub API and plain HTTP on 2026-11-28; research notes in [`../research/release-engineering.md`](../research/release-engineering.md).

No tool is added to the build by this record. In particular Inno Setup is not part of any workflow yet.

## Decision drivers

- A forbidden file in an artefact is the worst failure; checks must fail closed.
- The release path must be small, readable and pinned.
- No claim without evidence: signing, provenance and platform support are stated from verification results.
- No administrator rights and no system-wide change for the user (ADR-0005).

## Alternatives considered

| Option | Why not chosen |
| --- | --- |
| `cargo-dist` or another release orchestrator | Large behaviour surface, generates workflows that would have to be audited anyway |
| A third-party SBOM tool | A new tool for a small, stable output; the own generator is tested structurally |
| MSI or MSIX first | Per-user portable archive and an Inno Setup installer are enough; MSIX needs a trusted signature |
| Offline installer with the toolchain | Redistribution licences unreviewed; GPL-2.0 components would need a source offer (ADR-0005, EPIC-016) |
| Auto-update in the first releases | Moved to EPIC-023, which owns the update flow and its approvals |
| Publishing the release from the workflow | The owner must read the draft; tagging and publishing are human decisions |

## Trade-offs

- Unsigned binaries trigger SmartScreen and security software warnings. The notes and the portable readme say so. Checksums and the attestation reduce but do not remove the risk.
- Own scripts mean own maintenance, in exchange for no new tool and complete review.
- A portable archive keeps the data directory after deletion of the folder; the readme says so.

## Consequences

- `tools/release/` (standard-library Python) holds the checks and generators; two workflows use them.
- `LICENSE-AGPL-3.0` (the GPL-3.0 text until 2026-12-22, ADR-0021) and a notices table that must agree with the dependency graph become release gates.
- Update requirements `FR-UPD-001` to `FR-UPD-004` belong to EPIC-023 and are not claimed here; offline installer `FR-DIST-009` stays open.

## Risks

- A forbidden file reaches an artefact. Mitigation: allow-list first, check on the final zip and on any installer payload, injected-fixture tests, draft-only release.
- A poisoned action or a token with too much power. Mitigation: full SHA pins, one write job, no secret other than `GITHUB_TOKEN`, owner publishes.
- Over-claiming signing or provenance. Mitigation: status words come from a verification step.
- Inno Setup 7 licensing expectations (commercial licence request) change. Mitigation: pinned version, licence recorded here, fallback to 6.7.4.

## Validation strategy

- Unit tests of every script with synthetic fixtures; forbidden fixtures are generated in temporary directories and never committed.
- Workflow lint for pins, permissions and injection patterns.
- A dry-run workflow on pull requests and a draft release on a throwaway tag, recorded by the orchestrator.
- A manual clean-profile session on Windows 11 for the portable archive and later the installer.

## Conditions for reconsidering

- Inno Setup changes its licence terms, or its download hash cannot be verified.
- SignPath rejects the project or a signing path becomes available.
- The owner reopens the offline installer after the redistribution review.

## References

- [`../plans/017-distribution-and-installer.md`](../plans/017-distribution-and-installer.md)
- [`0001-project-license.md`](0001-project-license.md)
- [`0004-game-data-and-ai-agents.md`](0004-game-data-and-ai-agents.md)
- [`0005-toolchain-distribution.md`](0005-toolchain-distribution.md)
- [`../research/release-engineering.md`](../research/release-engineering.md)
