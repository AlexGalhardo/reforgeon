# ADR-0013: GPL-3.0 licence and provenance rules for the native engine

## Summary

- The maintainers chose GPL-3.0 for the project so that the MIT engine can become native code and parts of PCSX2 can be ported. A Rust rewrite of PCSX2 code is treated as a derivative work.
- They did not choose between "version 3 only" and "version 3 or later". This ADR proposes **GPL-3.0-or-later** for project code and keeps `reforgeon-app` **GPL-3.0-only** because of the GPL option of the launcher toolkit of that time.
- No notice or author credit is removed. Versions already published keep their licences.
- The first delivery of EPIC-026 imports the engine without PCSX2 code or a licence switch. It does not depend on this ADR.
- This ADR switches nothing by itself. ADR-0001, including rule 5, applies until the maintainers accept this ADR and complete the switch.
- The project never distributes game builds. Nothing here says that anyone may share one.

This is an engineering record, not legal advice. Questions for a lawyer are listed at the end.

## Status

**Note of 2026-12-22:** [ADR-0021](0021-agpl-licence-and-own-rust-engine.md) replaces the licence decisions of this record: the project is `AGPL-3.0-or-later` and the GPL switch below is not carried out. The application also uses another toolkit ([ADR-0020](0020-launcher-ui-in-gpui-kit.md)), and no port of the C++ engine or of PCSX2 is planned for the PlayStation 2 runtime ([ADR-0015, amendment](0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)). The parts of this ADR that rest on either need to be reviewed before any licence switch.

**Accepted in part** on 2026-11-28 (maintainer, planning interview).

- **Accepted:** the move to the GPL; the variant of section 1 (`GPL-3.0-or-later` for project code, `GPL-3.0-only` for `reforgeon-app`); every project crate and `extensions/gh3` move together; the provenance rules of section 4.
- **Accepted with one added limit:** reimplementation from specifications and permissively licensed sources stays the default. Code under the GPL is ported only as an approved pilot: one named unit per task, at a fixed commit, with its provenance record. This limit also applies after the switch.
- **Still Proposed:** the date of the switch and whether legal advice comes first (decision 7 of `docs/plans/026-decisions.md`), and the start of the first pilot (decision 8).

The licence of the code has **not** changed. Until the switch conditions below are met, ADR-0001 applies in full, including rule 5.

**Deciders:** the maintainers.

From the date of the switch, this ADR supersedes only these parts:

| ADR | Superseded part | What stays |
| --- | --- | --- |
| [ADR-0001](0001-project-license.md) | Decision 1 (`MIT OR Apache-2.0` crates), decision 3 where it forbids approved ports, the licence statement in decision 4, decision 5, and the consequences that rely on them | Decision 2 (the app is distributed under GPL-3.0). Generated game code stays local and is never distributed by the project (decision 4). Nothing proprietary is distributed (decision 6) |
| [ADR-0003](0003-engine-fork-in-cpp.md) | Decision 3 for later project versions, where it says that the engine stays MIT | The original notices, attribution before distribution, and the audit of each pin. [ADR-0014](0014-native-engine-architecture.md) covers the engine's location and synchronisation |
| [ADR-0006](0006-unsafe-policy.md) | The statement that generated code comes only from permissively licensed templates | The rest of the `unsafe` and generated-code policy |

## Context

- On `release/v0.6.0`, the workspace and `extensions/gh3` use `MIT OR Apache-2.0`, while `reforgeon-app` uses `GPL-3.0-only`. Its git history has one author name. That does not prove who owns every contribution.
- The fork's `LICENSE` is MIT, "Copyright (c) 2026 Samir Nuri" and "Copyright (c) 2026 exoteric33". Its README says that it builds on the MIT project `snuri00/ps2-web-recomp`. Its history has 10 author names.
- The fork also credits third-party material. The unmerged branch `reforge/attribution` (`e3d07ac`) records it.
- A game executable includes the engine runtime and a translation of the user's game. The licence of the runtime therefore matters to every game build.

## Evidence

### Verified facts

Upstream sources were read through public pages or APIs on 2026-11-28. PCSX2 was read only for licences, file headers, documentation and directory names, at commit [`e486160b77b33df3871b6da4c7f1d0cc339dd140`](https://github.com/PCSX2/pcsx2/tree/e486160b77b33df3871b6da4c7f1d0cc339dd140). No PCSX2 code was copied.

| Fact | Source |
| --- | --- |
| GitHub reports GPL-3.0 for PCSX2, and its root contains `COPYING.GPLv3`. `pcsx2/Docs/License.txt` says "either version 3 of the License, or (at your option) any later version" | [Repository](https://github.com/PCSX2/pcsx2), [licence notice](https://github.com/PCSX2/pcsx2/blob/e486160b77b33df3871b6da4c7f1d0cc339dd140/pcsx2/Docs/License.txt) |
| `SPU2/ADSR.cpp`, `GS/GSLocalMemory.cpp` and `IopBios.cpp` have the lines `SPDX-FileCopyrightText: 2002-2026 PCSX2 Dev Team` and `SPDX-License-Identifier: GPL-3.0+` | Headers at the commit above |
| PCSX2's terms differ between files: `pcsx2/Mdec.cpp` and `pcsx2/IPU/mpeg2_vlc.h` say `GPL-2.0+`, and `pcsx2/USB/usb-pad/lg/lg_ff.cpp` says `GPL-3.0-only` | Headers at the commit above |
| SPDX lists `GPL-3.0+` as a deprecated identifier named "GNU General Public License v3.0 or later" | [SPDX licence data](https://github.com/spdx/license-list-data/blob/main/json/licenses.json) |
| PCSX2 requires a BIOS dump | [README](https://github.com/PCSX2/pcsx2/blob/e486160b77b33df3871b6da4c7f1d0cc339dd140/README.md) |
| The FSF lists the Expat (MIT) and ISC licences as GPL-compatible. It lists Apache-2.0 as compatible with GPLv3 but not GPLv2. It lists all AFL versions through 3.0 as **incompatible** with the GPL | [FSF licence list](https://www.gnu.org/licenses/license-list.html) |
| GPL-3.0 section 2 lets people make and run covered works that they do not convey "without conditions so long as your license otherwise remains in force". Section 5(a) requires modified source that is conveyed to carry "prominent notices stating that you modified it, and giving a relevant date" | `LICENSE-GPL-3.0` in this repository |
| libchdr's licence says "Copyright Romain Tisserand". The fork's `containers.py` says that its CHD layout and dictionary alignment follow MAME and libchdr, but its notice names only Aaron Giles and MAMEdev. `THIRD_PARTY_NOTICES.md` on `reforge/attribution` has the same gap | [libchdr licence](https://github.com/rtissera/libchdr/blob/master/LICENSE.txt) and the fork's files on `reforge/attribution` |
| The fork's card ECC code cites mymc and ps2sdk's `mcman`. The cited mymc file, `ps2mc_ecc.py`, has the header "By Ross Ridge" and "Public Domain". The mymc repository has no licence file | [mymc file](https://github.com/ps2dev/mymc/blob/master/ps2mc_ecc.py) and the fork's `sio2.cpp` and `mcformat.py` |
| On Windows, the runner can load Microsoft's `dxcompiler.dll` and `dxil.dll`. A comment in the fork says that the Windows FXC compiler is used when they are absent. The project's review records Microsoft terms for the package and has not cleared it for redistribution | The fork's `gpu.cpp` and `fetch_dxc.sh`, and `docs/engine/redistribution-review.md` |

### Reported but not checked again

- The first draft reported 24 sampled PCSX2 headers. This review checked the six files named above. Neither sample covers the whole repository.
- The first draft reported MIT and BSD files under `pcsx2/USB/qemu-usb`, and mixed terms under `3rdparty`, including LGPL-2.1 for SoundTouch. Check every candidate file and everything it depends on at the pinned commit.
- Nobody has checked the terms of PCSX2 resources, fonts, shaders and game data, the separate patches repository, or any contributor agreement.

### Engineering inferences

- GPL-3.0-or-later code can be used under version 3. Combined with a toolkit under GPL-3.0-only, the app would be distributed under version 3, while the files of our own that say "or later" keep that permission.
- Apache-2.0 code can be combined with GPL-3.0 code, but not under GPL-2.0-only terms. A `GPL-2.0-or-later` PCSX2 file would be used under version 3 in this project.
- A runtime that contains PCSX2-derived code must follow the GPL when it is distributed. A game build also contains material owned by the game's rights holders.

## Decision

### 1. Project licence

1. From the switch, project crates, the engine, tools and `extensions/gh3` use `GPL-3.0-or-later`. `reforgeon-app` stays `GPL-3.0-only`. Third-party material keeps its own terms.
2. "Or later" lets recipients also use our code under a later GPL version. "Only" keeps our code on version 3. Both can be used with the GPL-3.0 option of the toolkit of that time. The proposal uses "or later" because it fits most checked PCSX2 headers and keeps more choices open. The maintainers must choose.
3. A component that contains GPL-3.0-only material can be distributed only under version 3, whatever our own files say. Such material needs separate approval.
4. The dependency policy does not become a general permission for GPL crates. `deny.toml` keeps its permissive list and uses exact per-crate exceptions. Workspace crates and the separate `extensions/gh3` workspace are checked separately.
5. Project documentation keeps its current terms unless it is listed for the switch. The plan must state the terms of documentation, site assets, fonts, icons and data instead of assuming that one licence covers them all.

### 2. Existing rights, notices and contributors

- Contributors keep their copyright. Nobody's copyright is transferred, and old permissions stay valid. New inbound terms apply only to later contributions.
- Versions already published keep their licences. Their tags, releases and files do not change.
- The MIT and Apache-2.0 texts stay for material received under them, not only as history. Keep any Apache `NOTICE` text that applies. Do not replace an upstream header with a project header.
- Keep the engine's copyright lines and full MIT text unchanged.
- **Before any engine code is imported or distributed from this repository**, a reviewed source commit must include `e3d07ac` and correct the libchdr notices in both `containers.py` and `THIRD_PARTY_NOTICES.md`. The correction adds Romain Tisserand and the full libchdr terms, and leaves the MAME notice in place. This records the stated source. It does not claim that code was copied.
- The same review records the mymc file and commit, its public-domain statement, and how the ECC code relates to `mcman`. If the source cannot be cleared, replace the code before the import, using a permitted source and an independent author. If the import keeps history, the old code must also stay out of that history. Otherwise, use the import method without history.
- AFL-2.0 is a separate risk because the FSF considers it incompatible with the GPL. The notices say that ps2sdk behaviour was reimplemented and no code was copied. Check this for each listed file. Any copied AFL code blocks the switch until it is removed or cleared. Keep ps2sdk-built fixtures separate with their notices.
- `CREDITS.md` explains who wrote each project and how it was used. `THIRD_PARTY_NOTICES.md` and the licence files carry the required notices. One does not replace the other.

### 3. Game builds made by users

This section explains project policy. It does not tell users what the law allows them to do.

- A game build combines engine code with material from a game. A licence for the engine gives no rights to the game, its assets, its BIOS or any third-party DLL.
- GPL-3.0 section 2 says that covered works may be made and run without conditions when they are not conveyed, while the licence remains in force. This covers only permission from the GPL copyright holders. It does not decide whether someone may copy or translate a game. The answer may depend on local law.
- **Do not share, upload or redistribute game builds, or generated game code.** The project does not provide, host or approve them, and no project document says that sharing one is acceptable.
- Building locally does not remove duties when the project distributes engine source, a prebuilt runtime or an application. Each distributed item needs the correct notices and, where the GPL requires it, the corresponding source.
- After GPL code enters the runtime, documents must stop saying that generated output contains only permissively licensed project text. Templates and headers keep their own notices. Their effect on generated files is a legal question.
- Microsoft's DLLs are not GPL material. User builds continue to get them through the existing verified setup. No package may include them with a GPL runtime until their terms and their effect on the combination are reviewed. FXC is a possible fallback, but it is untested here.
- Anyone who distributes a fork or a modified version of GPL code must follow the GPL for that work. The terms of a mod depend on what it contains and how it works with that code. Calling it "data" or a "plugin" does not settle this. Mods that contain native code remain forbidden by project policy.

### 4. Provenance rules for imported and ported code

Until this ADR is accepted and the switch is complete, ADR-0001 rule 5 applies to PCSX2. Rules 1 to 4 and 6 to 8 also apply to other copied code.

1. **Approval.** A task names the source file, its full 40-character commit and the approving ADR and task. For PCSX2, use only the official repository. No agent may port from memory or from an unrecorded mirror or fork.
2. **Per-file review.** Read the file's own header and check its source history and dependencies. A repository-wide licence is not enough. Stop if the terms or origin are missing, conflicting or unknown.
3. **Keep the notices.** Copy every applicable copyright, SPDX, licence, warranty and attribution line unchanged, including deprecated identifiers such as `GPL-3.0+`. The provenance record may add the current identifier, `GPL-3.0-or-later`.
4. **Mark changes.** Every ported file says prominently that REFORGEON modified it and gives the relevant date (GPL-3.0 section 5(a)). This is also the project rule for other licences. The notice names the source path and commit. A suitable project notice is:

   ```text
   Modified by REFORGEON contributors on YYYY-MM-DD.
   Derived from OWNER/REPOSITORY, PATH, commit FULL_40_HEX_COMMIT.
   Changes: SHORT DESCRIPTION.
   ```

5. **Provenance record.** Before a port is merged, `engine/PROVENANCE.toml` records all of the following:
   - the source repository, path and full commit, and the date it was read;
   - every original copyright line, the original licence identifier, its current SPDX form where one exists, and the hash of the unchanged notice block;
   - each path in this repository and its licence here;
   - the functions, tables or structures ported, what changed and the date of each change;
   - the approving ADR and task, the author, the AI disclosure required by ADR-0007, and the reviews.
6. **Allowed terms.** Permissive code must be compatible with GPL-3.0. `GPL-2.0-or-later` and `GPL-3.0-or-later` code may be used if the conditions of the ADR are met. `GPL-3.0-only` code needs the approval described in section 1. GPL-2.0-only, AFL, AGPL, non-commercial, unlicensed and unclear material is refused. LGPL material needs a separate ADR. Refusing a licence is project policy and does not always mean that it is incompatible.
7. **Splits, merges and generated files.** Notices and records follow the material into each new file. Generated tables also record their generator and source.
8. **Checks and review.** A tool checks records, required fields, notice hashes and allowed terms. It cannot find unmarked copying, so each port also needs separate provenance and technical reviews.
9. **Scope of reading.** Before the switch, PCSX2 source is read only for tests, oracle work and audits, as ADR-0001 says. After it, reading code in order to port it is allowed only in an approved EPIC-026 task, at its pinned commit. Use an equivalent permissive source when there is one.
10. **Data and contact.** Do not import PCSX2 game data without clearing its separate licence and source. Never import game-derived data. Contact with upstream projects needs the maintainers' approval. Follow ADR-0007 and each project's rules on AI.
11. **Same change, same records.** When the first port is merged, the same change updates `CREDITS.md`, `THIRD_PARTY_NOTICES.md` and any statement that no GPL code is present. Keep the PCSX2 credits limited to its use so far until then.

## Switch conditions

The switch happens in one reviewed set of changes after all of these conditions are met:

1. The maintainers accept this ADR, choose the GPL variant and set the date.
2. The inventory covers every imported file. Each item is cleared, removed or recorded as a separate tool or fixture that is not part of the combined work.
3. A lawyer has answered every B question that applies, or the maintainers have recorded their decision to proceed and which risks remain. Unlicensed material, or material known to be incompatible, is never accepted this way.
4. The provenance checks, notice checks and licence texts are ready.
5. The documents, package metadata and release contents agree.

Before the first PCSX2 port, every P question that applies also needs an answer or a recorded decision under condition 3. The same limits apply.

## Decision drivers

- Allow approved ports without hiding where their code came from.
- Preserve authors' rights and notices.
- Keep the import separate from the licence switch.
- Keep the cost of reversing the decision visible.
- Keep game material out of project distributions.

## Alternatives considered

| Option | Result |
| --- | --- |
| Keep the current licences and use independently written code | Remains the fallback, but it does not allow the requested PCSX2 ports |
| Use GPL-3.0-only for all project code | Works with the GPL option of the toolkit of that time, but removes the choice of a later GPL version for our code |
| Use GPL-3.0-or-later for project code and keep the app GPL-3.0-only | Proposed. Recipients can use our own code under later versions, and the app's version-3 limit stays clear |
| Keep some crates permissive | Possible for crates without GPL code. It keeps them easier to reuse, but needs stricter dependency and provenance boundaries |
| Add a linking exception | Not proposed. The project cannot grant one for other authors' PCSX2 code |

## Trade-offs and consequences

- Closed-source distribution of the GPL version is no longer possible under the project's public licence. Older versions remain available under their old terms.
- Undoing the decision means removing the ported code and its derivatives, not just changing licence labels. Any replacement must be independent. Provenance records help find that code, but cannot prove that nothing else is derived from it.
- Published GPL versions keep their GPL permissions after such a reversal.
- Every port adds notice, review and maintenance work. Legal review may delay the switch, but not Delivery 1.

## Risks

| Risk | Mitigation |
| --- | --- |
| Copied code is missing a notice | File review, notice hashes, separate reviewers and a stop rule |
| Material described as reimplemented was copied from AFL code | Check the listed files. Remove or clear any copied code before the switch |
| Text is taken as permission to share games | Use the clear rule in section 3 in every relevant user document |
| GPL and Microsoft components are distributed together without review | Keep the DLLs out of packages until the review is complete |
| AI produces code from an unknown source | Pinned sources, disclosure, human review, and stopping when the origin is unclear |

## Validation strategy

- Use synthetic examples to test every required record field and checker failure.
- Check the root workspace and `extensions/gh3` separately with `cargo metadata` and `cargo deny`.
- Check the source archive, the packages, notices, licence texts and source information in each distribution.
- Search documents for old licence claims and review each match. Leave historical records unchanged.
- Record legal conclusions only when they can be public. Keep private advice out of the repository.

## Conditions for reconsidering

- A required component cannot be combined or distributed under these terms.
- The chosen GPL variant no longer fits the app or a required source.
- The maintainers decide that the benefit of the ports does not justify their cost.

## Documents and rules to change

Accepted ADRs remain historical records. Change only their status or "superseded by" notes, and the ADR index. Do not rewrite their decisions. The same applies to completed plans, research, the changelog and published release notes. Add a dated note where an old statement could mislead someone.

| Group | Review and update |
| --- | --- |
| Contributor and agent rules | `AGENTS.md`, `CONTRIBUTING.md`, `REVIEW.md`, `.github/PULL_REQUEST_TEMPLATE.md`, the affected files in `.agents/rules/` (`licensing.md`, `dependencies.md`, `cpp.md`, `compiler.md`, `runtime.md`, the launcher UI rule), `.agents/skills/dependency-review/SKILL.md`, and the senior and specialist definitions in `.claude/agents/` |
| ADR links | Status notes in ADR-0001, 0003 and 0006, a link from ADR-0007 to the new provenance rules, and `docs/adrs/README.md` |
| Package metadata | Root and crate `Cargo.toml` files, `extensions/gh3/Cargo.toml`, both lock files if Cargo changes them, `deny.toml`, and engine metadata |
| Licences and credits | `LICENSE.md` (including the outdated statement that the app does not exist), licence texts, `THIRD_PARTY_NOTICES.md` (including its launcher toolkit and "No GPL code" statements) and `CREDITS.md` from `docs/credits` once merged. Keep inherited notices unchanged |
| User documents | `README.md`; the site pages `legal.md`, `faq.md`, `install.md` and `introduction.md` in `site/content/docs/`; `docs/README.md`; the portable README text; installer text and release documents |
| Policies and design | `docs/development/policies.md`, `docs/references.md` (including "never linked or ported" for PCSX2), `docs/architecture/overview.md`, `docs/security/threat-model.md`, and SDDs 000, 030 and 040 where affected |
| Requirements and plans | PRDs 060 and 100, the traceability matrix, the roadmap, and active plans such as 015, 016, 017, 019, 020, 021, 024 and 025 where their statements change. Review each mention of PCSX2 in context. Oracle and patch-format mentions may still be correct |
| Engine and research records | `docs/engine/upstream-sync.md`, `pin-record.md`, `redistribution-review.md`, and dated notes in relevant research such as `licensing.md` |
| Release checks | `gen_licenses.py`, `licence_gaps.toml`, `check_notices.py`, `gen_sbom.py`, `package_windows.py`, `notes.py`, `allowlist.toml`, their tests, the installer files, and the CI and release workflows, including the packaging added by EPIC-024 |

The licence switch updates current licence statements. The first port updates its credits, notices and any remaining "no GPL code" statements in the same change. Do not claim that PCSX2 code is included before that port is merged.

## Points that need legal review

**B** questions must be handled before the switch. **P** questions must be handled before the first PCSX2 port, or earlier if the related item is distributed. Project distribution of any item must wait for the related answers. Source conditions in section 2 still apply before Delivery 1.

| Id | Question |
| --- | --- |
| B1 | Do the existing licences and contribution records give the project the rights it needs for the switch, with all notices kept? Does any contribution need more permission? |
| B2 | Are the "or later", "only" and app labels correct when the app links its toolkit under GPL-3.0-only? |
| B3 | Does any AFL-2.0 material, including the `mcman` logic, structures or fixtures, prevent the combination, and what would fix it? |
| B4 | Is the mymc public-domain statement enough for the intended places and uses? |
| B5 | Is the wording about users' game builds accurate and neutral in the places where the project is offered? |
| B6 | Are the notices and source information correct for the launcher, installer, source archive and engine snapshot? |
| B7 | How do Microsoft's DXC and DXIL terms affect a GPL runtime, local builds and any package that contains them? |
| P1 | Can each selected PCSX2 file and everything it depends on be used as planned, including GPL-2.0-or-later files with older origins? |
| P2 | Which notices are needed when a header names only "PCSX2 Dev Team"? Do other contributor terms apply? |
| P3 | What permissions and notices apply to PCSX2 tables, shaders, resources and game data, including material described as constants? |
| P4 | Do patents affect any selected algorithm in the places where the project is offered? |
| P5 | Are the AI disclosure, source records and human review enough for AI-assisted ports? |
| P6 | How may project names and trademarks appear in notices and credits? |
| P7 | If a prebuilt GPL runtime is distributed, what corresponding source, toolchain information and notices must come with it, and for how long? |

## References

- [ADR-0001](0001-project-license.md), [ADR-0003](0003-engine-fork-in-cpp.md), [ADR-0004](0004-game-data-and-ai-agents.md), [ADR-0006](0006-unsafe-policy.md), [ADR-0007](0007-ai-assisted-contributions.md) and [ADR-0011](0011-distribution-and-updates.md)
- [ADR-0014](0014-native-engine-architecture.md) and [EPIC-026](../plans/026-native-engine.md)
- [GNU GPL version 3](https://www.gnu.org/licenses/gpl-3.0.html) and the [FSF licence list](https://www.gnu.org/licenses/license-list.html)
