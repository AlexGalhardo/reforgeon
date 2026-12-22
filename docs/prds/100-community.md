# PRD 100: Community

## Summary

- Covers licence, contribution rules (including AI-assisted contributions with disclosure), governance outline and security disclosure.
- Own crates are `MIT OR Apache-2.0`; the desktop application is distributed under GPL-3.0 (ADR-0001). The reason recorded there, Slint, no longer applies and the licence decision is open (ADR-0020).
- AI-assisted contributions are allowed in this repository and the engine fork, with disclosure and human review (ADR-0007); third-party repositories follow their own rules.
- Decisions that await maintainer approval stay `Proposed`.
- This PRD holds 14 requirements (`FR-COMM-001` to `014`).

## Scope

Repository licensing, provenance rules, contribution and review process, governance, moderation, security reporting, the engine fork's attribution, and the guidelines for mod and plugin authors.

## Provenance rule

Sources under copyleft licences are read only for test, oracle and audit work. Implementation follows specifications and permissively licensed sources. No third-party copyleft code is linked or copied.

## Requirements

Each requirement is one testable statement. Milestones M1 to M5 and phases are defined in PRD 000; priorities are must, should or could. Epic identifiers are provisional and are fixed in the roadmap stage. Traceability to decisions, design documents and verification is in `traceability.md`.

| ID | Requirement | Milestone | Priority | Epics | Acceptance criterion |
| --- | --- | --- | --- | --- | --- |
| `FR-COMM-001` | The project shall license its own crates under `MIT OR Apache-2.0` and the desktop application under GPL-3.0, as decided in ADR-0001, and shall declare the licence in every manifest. | M1 | must | EPIC-001 | `cargo metadata` shows the declared licence for each workspace crate, and the licence files exist at the repository root. |
| `FR-COMM-002` | The project shall link or copy no third-party copyleft code other than the toolkit used under its GPLv3 option, and shall read copyleft sources only for test, oracle and audit work. | M1 | must | EPIC-001, EPIC-016 | The dependency licence check passes, and the pull-request template contains the provenance statement. |
| `FR-COMM-003` | The project shall publish a contribution guide with the build, test, lint and commit-message rules. | M1 | must | EPIC-001 | The guide exists, and a new contributor can run the documented build and test commands successfully on a clean checkout. |
| `FR-COMM-004` | The project shall accept AI-assisted contributions to this repository and to the engine fork when the pull request discloses the assistance and a human reviewed the change. | M1 | must | EPIC-001, EPIC-016 | The pull-request template contains a disclosure field and a human-review field, and the contribution guide states the rule. |
| `FR-COMM-005` | The project shall send no contribution to a third-party repository against that repository's own policy, including its policy on AI-assisted changes, and shall send upstream changes of the engine only case by case with maintainer approval. | M1 | should | EPIC-016 | The fork maintenance guide lists the upstream policy check and the approval step; each upstream submission links to the approval. |
| `FR-COMM-006` | The engine fork shall keep its MIT licence and the upstream copyright notice, and its documentation shall name the upstream project and the commit it diverges from. | M1 | must | EPIC-016 | The fork contains the licence file with the upstream notice and a document naming the upstream and the base commit. |
| `FR-COMM-007` | The project shall publish a security policy with a private reporting channel and a description of how reports are handled and disclosed. | M1 | must | EPIC-001 | `SECURITY.md` exists with the channel and the process, and the private channel is enabled on the repository. |
| `FR-COMM-008` | The project shall publish a code of conduct and the moderation rules for issues and discussions. | M2 | should | EPIC-001 | The document exists and is linked from the contribution guide. |
| `FR-COMM-009` | The project shall publish a governance outline that defines roles, how decisions are made and recorded, how a decision record moves from Proposed to Accepted, and who authorises releases. | M2 | should | EPIC-001 | The outline exists and covers the four items; no decision record is marked Accepted without a maintainer approval reference. |
| `FR-COMM-010` | The project shall provide issue and pull-request templates that include a compatibility-report template and a reminder never to attach disc images, BIOS files, game assets or generated code. | M2 | should | EPIC-001, EPIC-006 | The templates exist and contain the reminder; a sample report produced by the platform fits the compatibility template. |
| `FR-COMM-011` | The project shall remove from its issue tracker and discussions any link to or request for disc images, BIOS files or game dumps. | M2 | should | EPIC-001 | The moderation rules state the removal rule and the issue template repeats it. |
| `FR-COMM-012` | The project shall use SemVer for versions and tags, Conventional Commits for messages and a Keep a Changelog file for release notes. | M1 | should | EPIC-001, EPIC-017 | A pull-request title check enforces the commit format, and the changelog has an `Unreleased` section. |
| `FR-COMM-013` | The project shall state in its public documents that it is not affiliated with or endorsed by the owners of the console, the games or the emulator it refers to, and shall not use their marks as its own. | Phase 9 | should | EPIC-017 | The README and the about screen contain the statement. |
| `FR-COMM-014` | The project shall publish guidelines for mod and plugin authors covering licensing, the ban on distributing game content, and security expectations. | Phase 6 | could | EPIC-012 | The guidelines exist and are referenced from the modding guide. |

## Open points

- The maintainer chose REFORGEON as the official name on 2026-11-28; the project was called PS2-REFORGE before. The trademark and legal review of the name has not happened. The technical identifiers (crate, binary and data-folder names) were renamed to `reforgeon` by EPIC-028 (ADR-0019).
- Whether a contributor licence agreement or a sign-off rule is required is not decided; contributors keep their copyright by default.

## References

References: `docs/research/index.md`, `docs/research/spike-s1.md`, `docs/adrs/0001-project-license.md`; shared names are defined in `docs/sdds/000-shared-definitions.md`.
