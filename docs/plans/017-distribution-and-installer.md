# EPIC-017: Distribution and installer

## Summary

- Detailed plan, written on 2026-11-28 against `release/v0.4.0`, the EPIC-008 plan as finalised and ADR-0005. Nothing in this file is implemented.
- Goal: a release is built, checked, checksummed and described by repeatable scripts and workflows instead of by hand. It produces a portable Windows archive (CLI and GUI) with licence texts, third-party notices, a software bill of materials and a `SHA256SUMS` file and a build provenance attestation (Q-4, approved); it fails when an artefact holds anything outside a content allow-list (no game, BIOS, generated code or recompiled binary); it states the signing status of every artefact and never claims what it cannot show.
- No Rust crate is touched and no dependency is added. The release tooling is standard-library Python 3 under `tools/release/` (the same approach as `crates/reforgeon-app/tools/gen_tokens.py` of EPIC-008) plus GitHub Actions workflows pinned by commit SHA with least privilege. Anything that would need a new tool beyond the ones the owner approved (Inno Setup after `TASK-310`, `actions/attest-build-provenance`) is an owner question, not a task that starts.
- Division of labour. EPIC-016 provides the engine pin and the attribution text; EPIC-008 provides the binaries (`reforgeon`, `reforgeon-app`) and the About screen; this epic packages and verifies them. The download, the SHA-256 check and the cache of the engine toolchain (`FR-DIST-001` to `FR-DIST-004`) are EPIC-004 and EPIC-008 and are not repeated.
- Twenty identifiers `TASK-310` to `TASK-329`: nineteen used (`TASK-310` to `TASK-328`), `TASK-329` reserved. `TASK-310` to `TASK-322` and `TASK-328` are startable now (the scripts and workflows package the CLI alone until EPIC-008 delivery 1 provides `reforgeon-app`); `TASK-324` starts after `TASK-310` re-verifies the installer tool (Q-1); `TASK-323` waits for EPIC-016 (B-1); `TASK-326` follows `TASK-324`; `TASK-327` is deferred (Q-2: no offline installer for now); `TASK-325` is a manual session on Windows 11. The owner closed Q-1 to Q-8 on 2026-11-28 as recommended (section 20); no task waits on an open owner question. Q-6 is a recorded follow-up that does not block delivery.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-017` |
| Name | Distribution and installer |
| Phase | 9 Public Platform (the packaging and checking parts start earlier) |
| Milestone | M2 and phase 9 |
| Priority | P3 |
| Size | L |
| Owner role | Senior, platform and infrastructure |
| Status | `TODO` (detailed plan; owner questions closed 2026-11-28; startable in part, see section 8) |
| Depends on | `EPIC-008` delivery 1 (a GUI binary), `EPIC-016` (engine pin and attribution text); the redistribution review gate of EPIC-016 `TASK-305` if the offline installer is ever reopened (Q-2 closed as "not now") |
| Crates touched | None. `tools/release/` (new), `.github/workflows/` (two new files), `docs/adrs/`, `docs/release/` (new), `THIRD_PARTY_NOTICES.md`, `README.md`, `LICENSE-GPL-3.0` (new), `Taskfile.yml`; exact paths in section 5.3 |
| Branch | `epic/017-distribution` from `release/v0.4.0` (or the release branch current when it starts) |
| Target release | `v0.5.0` for the checks, the portable archive and the attestation (planned); installer at phase 9; signing and update flow later |
| Wave | After the `v0.4.0` train |
| Task identifier block | `TASK-310` to `TASK-329` (nineteen used, `TASK-329` reserved) |

## 2. Objective

After this epic, pushing a tag `vX.Y.Z` makes a workflow build `reforgeon` and `reforgeon-app` in release mode with `--locked` on Windows, assemble `reforgeon-X.Y.Z-windows-x64-portable.zip`, run the version, content, notice and checksum checks over it, write `SHA256SUMS` and a CycloneDX SBOM, generate release notes from `CHANGELOG.md` (with the engine reference, the signing status and the test records) and create a **draft** GitHub Release with those files. A pull request touching the packaging runs the same steps as a dry run that publishes nothing. Injecting a disc image, a BIOS name, an ELF file or any path outside the allow-list into the staging tree makes the check fail (`FR-DIST-005`). The offline installer, the per-user installer, signing and the update flow are decided in ADR-0011 (owner decisions of section 20) and built in the order of section 8.

## 3. Value

The project is bring-your-own-disc: the single most damaging mistake is shipping something that must not ship. This epic turns the rule "no games, no BIOS, no generated code" into a failing check on every release candidate, makes the supply chain of the release itself verifiable (pinned actions, checksums, bill of materials) and records, before the public phase, the decisions (installer tool, signing, updates) that otherwise get made by accident.

## 4. Requirements covered

### 4.1 Closed or partly closed by this epic

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-DIST-005` | The allow-list and the check run on every release candidate; an injected forbidden fixture fails it (`TASK-312`, `TASK-320`) | `ADR-0001`, `ADR-0004` | none |
| `FR-DIST-006` | Portable archive built by script, run from an extracted folder without administrator rights; the clean-profile test is manual (`TASK-316`, `TASK-325`) | `ADR-0005` | `SDD-000` section 11 |
| `FR-DIST-007` | Licence texts and a notices file in every artefact, the check that dependency licences and the notices table agree, the source statement (`TASK-313`, `TASK-314`). The engine MIT notice text comes from EPIC-016 | `ADR-0001`, `ADR-0003` | none |
| `FR-DIST-008` | Part: the per-user installer definition and its tests. Inno Setup approved by Q-1 once `TASK-310` re-verifies its licence and version (`TASK-324`, `TASK-326`) | `ADR-0005` | none |
| `FR-DIST-009` | Not built now: Q-2 closed as "no offline installer for now"; the toolchain stays downloaded at prepare time. `TASK-327` is deferred and the requirement stays open | `ADR-0005` | none |
| `FR-DIST-010` | The release notes state the signing status of each artefact and link a test record per platform; unsigned artefacts are labelled unsigned (`TASK-319`, `TASK-325`) | none | none |
| `FR-DIST-011` | `SHA256SUMS` verified by `sha256sum --check`; an SBOM from `cargo metadata`; a provenance attestation (`TASK-317`, `TASK-318`, `TASK-322`) | none | none |
| `FR-DIST-012` | Part: the notes carry the engine kind, commit and manifest hash read from `reforgeon engine status --json`. Real values `BLOCKED` on B-1 (`TASK-319`, `TASK-323`) | `ADR-0003` | `SDD-030` |
| `FR-UPD-001` to `FR-UPD-004` | Design only: the update contract, the request content, verification and rollback rules and the data-safety test plan are recorded in ADR-0011 and `docs/release/update-design.md` (`TASK-328`). No update code exists; every requirement stays open and is not claimed | `ADR-0005` | none |
| `FR-VISION-002` | Same check as `FR-DIST-005`; the tree check of `AC-10` also scans the repository | `ADR-0001`, `ADR-0004` | none |
| `FR-VISION-005` | Release notes list the requirements of the milestone and link the acceptance results of the tag (`TASK-319`) | none | none |
| `FR-COMM-012` | Tag, workspace version, changelog section and tag ancestry on `main` must agree; the pull-request title check already exists (`TASK-311`) | none | none |
| `FR-COMM-013` | The non-affiliation statement is in the README and checked in the archive documents; the About screen text is EPIC-008 `TASK-224` and is verified here (`TASK-315`) | none | none |
| `FR-CHEAT-009` | The release-content check refuses patch files and game data in an artefact (`TASK-312`); EPIC-011 checks the tree | `ADR-0001` | none |
| `NFR-PRIV-001` | Part: the release workflow makes no network call from the shipped binaries, and the update design contains no background request. No telemetry code is added. The capture-based check is a manual item of `TASK-325` | `ADR-0005` | none |
| `NFR-DIST-001` | `docs/release/platforms.md` lists each platform with a link to a passing test record or marks it untested (`TASK-325`) | none | none |

The full matrix is in `docs/prds/traceability.md`; the rows that name `EPIC-017` are the complete list.

### 4.2 Left to other epics or blocked

| Requirement or item | Why | Where |
| --- | --- | --- |
| `FR-DIST-001` to `FR-DIST-004` | Toolchain download, consent and cache | `EPIC-004`, `EPIC-008` (`TASK-229`) |
| Real engine pin in the notes | The fork and its hashes do not exist (roadmap B-1) | `EPIC-016`, then `TASK-323` |
| Offline installer carrying the toolchain | Q-2: not now. Gate is `docs/engine/redistribution-review.md` of EPIC-016 `TASK-305` | Later epic, if reopened |
| Linux and macOS packages | A real test on each platform is needed before any claim (`NFR-DIST-001`); notarisation needs credentials | `TASK-329` (reserved) |
| Auto-update | Q-5: manual check only with a signed manifest; no code until the signature primitive of Q-6 is approved | Later epic |

## 5. Scope and out of scope

### 5.1 In scope

- ADR-0011 and the candidate review for installer, signing, SBOM and update choices (`TASK-310`).
- Version, content and notice checks as scripts with synthetic tests (`TASK-311` to `TASK-313`).
- Licence texts, notices and the non-affiliation statement (`TASK-314`, `TASK-315`).
- The portable Windows archive, checksums, the SBOM and the release notes (`TASK-316` to `TASK-319`).
- The dry-run workflow and the tag-triggered release workflow, draft only (`TASK-320`, `TASK-321`).
- The build provenance attestation (`TASK-322`), the per-user installer once its tool is re-verified (`TASK-324`, `TASK-326`), manual test records (`TASK-325`) and the update design record (`TASK-328`).
- The statement that the engine snapshot and the nine toolchain archives are downloaded on the user's machine and not distributed, consumed from the EPIC-016 notice text (D-19).

### 5.2 Out of scope

These items are `BLOCKED`, not silently approximated.

| Id | Item | Why it is blocked | What unblocks it |
| --- | --- | --- | --- |
| B-1 | Real engine reference in notes; notices text for the engine fork | The fork and its pin do not exist (roadmap B-1; EPIC-016) | EPIC-016 integrated |
| B-2 | Installer builder (`TASK-324`, `TASK-326`) | Resolved: Inno Setup 7.1.1 is approved (Q-1) and its licence and download SHA-256 are recorded in ADR-0011 | The installer script pins that exact download and verifies its SHA-256 before use (`TASK-324`) |
| B-3 | Signing and notarisation (Windows, macOS) | Q-3: ship unsigned and labelled. No certificate, no signing account, no SignPath approval; `.agents/rules/releases.md` forbids claiming it without evidence | SignPath Foundation application before the public phase (owner), then a verified signature; credentials as repository secrets only, never in files |
| B-4 | Update check, update application and rollback code | Q-5 decided the policy (manual check, signed manifest); code needs an HTTP client and a signature primitive, both outside the allow-list (Q-6 follow-up) | Owner decision of Q-6 |
| B-5 | Offline installer carrying the toolchain archives | Q-2: not now. Redistribution licence of each archive is unreviewed (ADR-0005); the GPL-2.0 components (MinGit, BusyBox) would add a source offer (EPIC-016 `TASK-305`) | The EPIC-016 review rows moved to `allowed` after counsel review, and a new owner decision |
| B-6 | Linux and macOS packages | No platform test is possible from the Windows workstation; macOS needs Apple credentials | A test machine and, for macOS, credentials (`TASK-329`) |

Never in scope: bundling a game, BIOS, firmware, key, generated code or recompiled binary; installing anything system-wide or with elevated rights; sending any data to a server; claiming a platform as supported without a recorded test (`.agents/rules/releases.md`).

### 5.3 File scope

| Path | Use |
| --- | --- |
| `tools/release/*.py`, `tools/release/tests/` | Release scripts and their unit tests (new, standard library only) |
| `tools/release/allowlist.toml` | The content allow-list and the forbidden patterns |
| `.github/workflows/release-check.yml`, `.github/workflows/release.yml` | New workflows; `ci.yml`, `deny.yml`, `pages.yml`, `site.yml`, `pr-title.yml` are not edited |
| `docs/adrs/0011-distribution-and-updates.md`, `docs/adrs/README.md` | ADR and its index row |
| `docs/release/` | `platforms.md`, `update-design.md`, `test-records/` (new); `offline-installer-review.md` only if Q-2 is reopened |
| `THIRD_PARTY_NOTICES.md`, `LICENSE-GPL-3.0`, `README.md` | Notices, the GPL text the application distribution needs, the non-affiliation statement |
| `Taskfile.yml` | Task entries `release-check` and `release-package` |
| `.gitignore` | `/dist/` only |
| `docs/plans/017-distribution-and-installer.md`, `docs/plans/00-roadmap.md` | Status updates by the orchestrator |

Not touched: every `crates/` file, `Cargo.toml`, `Cargo.lock`, `deny.toml` (any need there is reported to EPIC-008), `site/`, and `games/`, `bios/`, `references/`, `development/` are never read.

## 6. Design

### 6.1 Decisions

| Id | Question | Decision |
| --- | --- | --- |
| D-1 | Language of the release tooling | Python 3 standard library only, run as `python -I tools/release/<script>.py`, tests with `python -I -m unittest discover -s tools/release/tests`. Precedent: EPIC-008 `gen_tokens.py` and the site scripts. Runners and the maintainer's machine have Python; no package is installed. A script never reads `games/`, `bios/` or any path outside the repository and the staging directory it is given |
| D-2 | What a release contains (first release train) | One portable Windows x64 archive: `reforgeon.exe`, `reforgeon-app.exe`, `LICENSE.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `LICENSE-GPL-3.0`, `THIRD_PARTY_NOTICES.md`, `THIRD_PARTY_LICENSES.txt` (D-20), `README-PORTABLE.txt`, `SBOM.cdx.json`, `MANIFEST.json` (every file with size and SHA-256). Next to the archive: `SHA256SUMS`, the SBOM and the release notes. Nothing else. The toolchain archives and the engine snapshot are never in it (ADR-0005: downloaded at prepare time and verified) |
| D-3 | Content allow-list | `tools/release/allowlist.toml` lists permitted file names and permitted extensions per artefact kind, a size ceiling per file and in total, and a deny list: extensions `iso`, `chd`, `bin`, `cue`, `img`, `elf`, `pnach`, `rom`, `sav`, `mcd`, `ps2` names matching `bios`, `scph`, `rom0`, `rom1`, `erom`, nested archives (`zip`, `7z`, `rar`, `tar`, `gz`, `xz`, `zst`), the toolchain and engine pieces that must never ship (names containing `llvm-mingw`, `mingit`, `busybox`, `cmake`, `ninja`, `python`, `reforge-base`), and any file whose first four bytes are the ELF magic or the CHD tag `MComprHD` other than the two listed executables. The check is allow-list first: a file not on the list fails even if it matches no deny rule. The two executables are PE files; their names are on the list. Unknown means fail. Matching is case-insensitive on the final path component and the extension |
| D-4 | How the check reads an artefact | It opens the zip (standard `zipfile`), lists every entry (names, sizes), rejects absolute paths, `..`, drive letters, backslashes, NTFS alternate-stream colons, trailing dots or spaces, Windows reserved device names, encrypted entries, duplicate names (case-insensitive and after Unicode normalisation) and symbolic-link entries, caps the entry count, the uncompressed size and the compression ratio, and reads only the first 16 bytes of each entry. It never extracts. Same function for a staging directory and for the final zip, so the zip is checked after it is written. The `tree` mode used by AC-10 works on `git ls-files` names only and opens no file |
| D-5 | Version agreement | `check_version.py <tag>` requires: the tag matches `^v[0-9]+\.[0-9]+\.[0-9]+$` (no pre-release part in a public tag unless the owner decides otherwise), `[workspace.package].version` in `Cargo.toml` equals it, `CHANGELOG.md` has a `## [X.Y.Z] - YYYY-MM-DD` section that lists at least one linked commit, an `[Unreleased]` section exists, and the built `reforgeon --version` prints it. `reforgeon-app --version` is checked when EPIC-008 provides it. In the release workflow `check_version.py` also requires that the tag is annotated (`git cat-file -t` prints `tag`) and that the tagged commit is an ancestor of `origin/main` (main advances only by fast-forward of the release branch, so a tag on an unmerged commit fails); both need a checkout with `fetch-depth: 0` |
| D-6 | Notice agreement | `check_notices.py` reads `cargo metadata --format-version 1 --locked` and the normal-dependency graph of the release binaries, then requires every crate in that graph (name and version) to appear in the table of `THIRD_PARTY_NOTICES.md` or in the grouped "see `Cargo.lock`" row with a licence expression equal to the one in the metadata. A missing or different row fails and names the crate. A licence outside the `deny.toml` list plus its per-crate exceptions fails. This replaces "update the table by hand and hope" |
| D-7 | GPL text and source statement | `reforgeon-app` was GPL-3.0-only through the toolkit of that time (ADR-0001; since 2026-12-22 the licence is `AGPL-3.0-or-later`, ADR-0021). A distribution of it needs the licence text and a pointer to the corresponding source. `TASK-314` adds `LICENSE-GPL-3.0` (verbatim text from the Free Software Foundation, compared by SHA-256 with the published text at the time) and a "Source" paragraph in the notices stating the tag and repository URL the archive was built from, with the commit hash, written into `README-PORTABLE.txt` by the script. The source is offered at the same place as the binary (the GitHub release of the tag exposes the source archive of the tag), so the tag of a published release is never moved or deleted (section 18). `THIRD_PARTY_NOTICES.md` also records the toolkit licence choice and the SIL OFL 1.1 text and copyright lines of each bundled font (Inter, Liberation Mono; EPIC-008 `TASK-213`), because the fonts are embedded in the binary and have no separate file in the archive |
| D-8 | Checksums | `SHA256SUMS` in the `sha256sum` text format (`<hex>  <name>`, LF, names sorted, no paths). `verify_checksums.py` is the same check written in Python for machines without `sha256sum`; both are exercised. The file lists the archive, the SBOM and the notes |
| D-9 | SBOM | Own generator from `cargo metadata --locked` producing CycloneDX 1.5 JSON (components with name, version, purl `pkg:cargo/<name>@<version>`, licence expression, source, and the SHA-256 of the crate from `Cargo.lock` when present). Default so that no tool is added; `cargo-cyclonedx` is rejected by Q-7. The timestamp comes from `SOURCE_DATE_EPOCH` and the serial number is derived from the commit hash, so the SBOM is stable between runs. The output is validated by a structural test (required fields, unique refs), not by a claim of conformance to the schema. Q-7 closed: this generator is the choice |
| D-10 | Release notes | Generated, never typed, and minimal like the changelog (owner rule: linked commits, no prose): `notes.py` copies the `CHANGELOG.md` section of the version verbatim (commit links only) and appends fixed data tables with no sentences about features: engine reference (kind, commit, manifest hash) from `reforgeon engine status --json` or the words "engine not pinned in this release" when that status reports no pin, or "engine reference not recorded in these notes" when no status is given (until `TASK-323`), the artefact table with size, SHA-256 and signing status (`unsigned` unless a signature was verified), the provenance row (`gh attestation verify` result or `none`), the platform table with links to `docs/release/test-records/` or `untested`, and one line with the content check result and the allow-list hash. A feature that is not in the changelog is not mentioned |
| D-11 | Workflows | Two files. `release-check.yml` triggers on `pull_request` for paths `tools/release/**`, `.github/workflows/release*.yml`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `THIRD_PARTY_NOTICES.md`, `LICENSE*`, and `workflow_dispatch`; permissions `contents: read`; builds, packages and checks; uploads the staging output as a workflow artefact with 7 days retention; publishes nothing; the runner label is a fixed image (the one `ci.yml` uses for Windows, not `windows-latest`), every job has `timeout-minutes`, and a `concurrency` group stops two runs of one tag racing. `release.yml` triggers on `push` of tags `v*.*.*`; job `build` has `contents: read`; job `attest` (Q-4, `TASK-322`) has `contents: read`, `id-token: write` and `attestations: write` and nothing else; job `publish` has `contents: write` and nothing else, downloads the artefact of `build`, re-runs the version, content and checksum checks, then creates the release as a draft with the `gh` CLI that ships on the runner (`gh release create --draft --verify-tag`; it fails if a release for the tag already exists and never edits or overwrites one). The step order is `gen_sbom`, `package_windows` (embeds the SBOM, runs `check_content` on the zip), `check_notices`, `notes`, `write_checksums`, `verify_checksums`, so `SHA256SUMS` is computed last over the final files. The tag name reaches steps only through an environment variable, after `check_version.py` validated it. The owner publishes the draft. No `pull_request_target`, no secret except `GITHUB_TOKEN`, `persist-credentials: false`, every action pinned by full commit SHA with the tag in a comment, as `ci.yml` does |
| D-12 | Actions used | `actions/checkout` and `Swatinem/rust-cache` at the SHAs already used in `ci.yml`; `actions/upload-artifact`, `actions/download-artifact` and `actions/attest-build-provenance` (approved by Q-4; the repository is public) at SHAs of the latest stable tag, resolved by the task through `gh api repos/<owner>/<repo>/git/ref/tags/<tag>` (dereferencing annotated tags) and recorded in the commit message with the date. A new third-party action (not published by GitHub) is a new dependency and is not used here |
| D-13 | Draft only | The workflow never publishes a release and never marks one latest. Tagging stays with the orchestrator (`.agents/rules/releases.md`); the owner reads the draft and publishes. The workflow has no `gh release edit` and no `--latest`. A failed check leaves no draft |
| D-14 | Portable data location | The portable archive keeps the default data directory (`%LOCALAPPDATA%\reforgeon`, SDD-000 section 11) and documents `--data-dir` and `REFORGEON_DATA_DIR`. A "data folder next to the executable" mode would be a core change and is Q-8, not a task here. Deleting the extracted folder removes the program and leaves the data, which `README-PORTABLE.txt` says. Q-8 closed: this is the decision |
| D-15 | Installer shape (when decided) | Per user, no administrator rights, install directory under `%LOCALAPPDATA%\Programs\reforgeon`, a Start menu shortcut, an uninstall entry in the per-user hive, uninstall removes only files the installer wrote and keeps the data directory unless the user ticks a box (`FR-DIST-008`). It contains exactly the files of the portable archive; the content check runs on its payload before it is built. No toolchain, no engine, no network at install time. The tool is Inno Setup (Q-1), subject to the re-verification of `TASK-310` |
| D-16 | Signing status words | Each artefact gets one of `unsigned`, `signed (<scheme>)` or `checksummed only`, set by a script from the verification step, not typed. Today everything is `unsigned` (Q-3). The provenance attestation has its own row and is never called a signature. The Windows SmartScreen warning that follows is documented in `README-PORTABLE.txt` and the notes |
| D-18 | Reproducibility and personal data in binaries | CI builds with `--locked`, the pinned `rust-toolchain.toml`, `SOURCE_DATE_EPOCH` and `RUSTFLAGS=--remap-path-prefix=<checkout>=.` so no runner path is embedded. `package_windows.py` records the toolchain version and flags in `MANIFEST.json` (which does not list itself). The hand-off reports whether two CI builds of one commit gave identical executables; identical binaries are a goal, not a claim |
| D-19 | What the archive says about the engine toolchain | `README-PORTABLE.txt` and `THIRD_PARTY_NOTICES.md` state, copied from the EPIC-016 notice text, that the engine snapshot and its nine toolchain archives (llvm-mingw, CMake, Ninja, Python, MinGit, BusyBox and the three setup downloads) are downloaded and SHA-256 verified on the user's machine and are not distributed. Because nothing GPL-2.0 (MinGit, BusyBox) is distributed, no source offer for it is made; the content check enforces this by name (D-3). If Q-2 is reopened, EPIC-016 `TASK-305` rows must be `allowed` first and a GPL-2.0 written offer with exact source locations is added |
| D-20 | Third-party licence texts | MIT, BSD and Apache-2.0 require the licence text and the copyright notice to accompany binaries. `gen_licenses.py` (standard library, offline from the local cargo registry) collects the licence, copyright and notice files each crate of the release graph ships in its package, groups byte-identical texts and writes `THIRD_PARTY_LICENSES.txt`, which is on the content allow-list. A crate whose package has no such file fails the run unless `tools/release/licence_gaps.toml` names that exact crate and version; the file lists the owner-accepted gaps (on 2026-11-28: `chd`, `crc-catalog`, `r-efi`, `zrip-core`, `zrip-decode`, `zrip-encode`), whose copyright lines are not available offline), and the output lists them with their licence expression. A new gap therefore stops the release until the owner decides |
| D-17 | Update policy (design) | Manual only until decided: a "check for updates" action sends one HTTPS GET for a small manifest, carrying only the application version and the platform and no other identifier; the manifest carries version, artefact URLs and SHA-256 and a detached signature; verification happens before download is used; a failed check keeps the current installation; the previous version is kept for rollback; user data is never touched except by the backed-up migration of `NFR-LIB-002`. No timer, no background check by default (`FR-UPD-001`, `NFR-PRIV-001`). Q-5 closed on these terms; recorded in ADR-0011 as Proposed; nothing is coded. The signature primitive is the Q-6 follow-up |

### 6.2 Candidate review (re-verified by `TASK-310` before anything is approved)

Nothing below is a dependency of the repository. The owner decisions of 2026-11-28 are in the last column. Licences and versions are from `docs/research/release-engineering.md` (consulted 2026-11-28) or marked background knowledge, to be confirmed against the primary source by `TASK-310`; no version here is a pin.

| Candidate | Role | Licence | Notes | Recommendation |
| --- | --- | --- | --- | --- |
| Inno Setup | Per-user Windows installer builder (`PrivilegesRequired=lowest`) | Its own permissive licence (background knowledge, verify) | Script file is plain text and reviewable; builds one `.exe`; the compiler is a Windows program run on the Windows job; its download must be pinned and SHA-256 verified | **Approved (Q-1)**; `TASK-310` re-verifies licence, latest stable version and download SHA-256 |
| WiX Toolset | MSI builder | Licence and terms of the current major version to be verified (maintenance fee terms changed for recent majors, background knowledge) | MSI is the enterprise format, heavier to author | Not recommended for a per-user hobby-scale installer |
| MSIX (Windows SDK `MakeAppx`) | Packaged app | Proprietary SDK licence | Needs a signature trusted by the machine to install at all | Not recommended before signing exists |
| NSIS | Installer builder | zlib-style (background knowledge, verify) | Capable, script style is older | Alternative to Inno Setup |
| cargo-dist | Build and release orchestration | Apache-2.0 per the research note, 0.34.0 observed 2026-11-28 | Would replace parts of D-11 and generate installers; large behaviour surface and its own generated workflow | Not recommended: scripts here are smaller and auditable |
| SignPath Foundation | Free signing for open-source projects | Service terms (page marked draft in the research) | Needs an approval by the foundation, author, reviewer and approver roles, MFA, a code-signing policy page; an application under an OSI-approved licence likely fits | Q-3: apply before the public phase; nothing claimed until a signature is verified |
| Azure Artifact Signing | Windows signing | Paid service | Country and individual-versus-organisation limits (research note); may exclude the maintainers | Only if eligible |
| Apple Developer ID and `notarytool` | macOS signing | Paid programme | Needed only for a macOS package (`TASK-329`) | Deferred |
| `cargo-cyclonedx` | SBOM tool | Not recorded in the research note | An installed developer tool, not a dependency, but a new tool | Rejected (Q-7); the D-9 generator is used |
| `actions/attest-build-provenance` | Provenance attestation | Published by GitHub; licence to verify | Needs `id-token: write` and `attestations: write` in one job | **Approved (Q-4)**; the repository is public; pin by full SHA |

### 6.3 Repository changes made before `TASK-316`

Orchestrator work, listed so no task starts without them:

1. `LICENSE-GPL-3.0` is added and linked from `LICENSE.md` by `TASK-314`, before `TASK-316` packages it.
2. EPIC-008 provides `reforgeon-app --version` and the About text (`TASK-224`); until then `TASK-311` checks the CLI only and says so.
3. EPIC-008's `deny.toml` handling of the toolkit exception is integrated, so `cargo deny check` passes with the GUI crate in the graph.

### 6.4 Layout of an artefact

```text
reforgeon-X.Y.Z-windows-x64-portable.zip
  reforgeon-X.Y.Z/
    reforgeon.exe
    reforgeon-app.exe
    README-PORTABLE.txt
    LICENSE.md
    LICENSE-MIT
    LICENSE-APACHE
    LICENSE-GPL-3.0
    THIRD_PARTY_NOTICES.md
    THIRD_PARTY_LICENSES.txt
    SBOM.cdx.json
    MANIFEST.json
```

The zip is written with entries sorted by name, fixed timestamps taken from the commit time (`SOURCE_DATE_EPOCH`), fixed permissions, a fixed compression level and no extra attributes, so two builds of the same commit on the same toolchain give the same zip when the binaries are identical. Reproducibility of the binaries themselves is not claimed.

## 7. Public contracts

Command-line interfaces of the scripts (all exit 0 on pass, 1 on a failed check with one line per finding on stderr, 2 on a usage error):

```text
check_version.py   --tag vX.Y.Z [--bin <path-to-reforgeon>] [--app <path-to-reforgeon-app>] [--git-checks]
check_content.py   <zip-or-directory> [--allowlist tools/release/allowlist.toml] [--kind portable|tree]
check_notices.py   [--notices THIRD_PARTY_NOTICES.md]
package_windows.py --version X.Y.Z --target-dir target/release --out dist/ [--sbom FILE] [--licenses FILE]
write_checksums.py <file>... --out dist/SHA256SUMS
verify_checksums.py dist/SHA256SUMS
gen_sbom.py        --out dist/SBOM.cdx.json
gen_licenses.py    --out dist/THIRD_PARTY_LICENSES.txt
notes.py           --version X.Y.Z --dist dist/ [--engine-status <json>] --out dist/RELEASE_NOTES.md
```

Files: `MANIFEST.json` (`{"schema_version":1,"version":"X.Y.Z","commit":"<hash>","files":[{"path","size","sha256"}]}`), `SHA256SUMS`, `SBOM.cdx.json`, `RELEASE_NOTES.md`. Workflow names `release-check` and `release`. No Rust API is added or changed. A later epic or the website may rely only on the file names above and on the release asset naming `reforgeon-<version>-<os>-<arch>-<kind>.zip`; exact CLI flags are fixed by the tests of `TASK-312`, `TASK-316` and `TASK-319`.

## 8. Tasks

Task rules: one objective, one independent commit, tests with or before the code, an exact verification command and expected result. Commit trailer `Refs: EPIC-017 TASK-NNN`. Commands from the repository root. `PY` below means `python -I`.

### 8.1 Tasks

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-310` | ADR-0011 as Proposed recording the owner decisions Q-1 to Q-8: portable zip first, installer per D-15, signing, SBOM, update policy of D-17, and the re-verification of every candidate of 6.2 against its primary source (latest stable version, licence, date observed, download SHA-256 where one exists; Inno Setup first) | `docs/adrs/0011-distribution-and-updates.md`, `docs/adrs/README.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/adrs/0011-distribution-and-updates.md docs/adrs/README.md` | 0 errors; every candidate has a source, a date and a licence or the word "not verified"; the index row exists; no tool is added |
| `TASK-311` | Version agreement check of D-5, with a test table: good tag, bad shape, pre-release, version mismatch, missing changelog section, missing `[Unreleased]` | `tools/release/check_version.py`, `tools/release/tests/test_check_version.py` | `PY -m unittest discover -s tools/release/tests -p "test_check_version.py"` then `PY tools/release/check_version.py --tag v<workspace version>` (currently `v0.3.0`; the tag-ancestry and annotated-tag checks are off outside the workflow and tested with a temporary git repository) | Tests pass, including a lightweight tag and a tag not on `main`'s line failing; on the current tree the workspace version passes and the next patch fails naming the mismatch (`FR-COMM-012`) |
| `TASK-312` | Content allow-list file and `check_content.py` of D-3 and D-4, with fixtures built in test code (zip written in memory or in a temp directory) for: valid artefact, `.iso`, `.chd`, a file named like a BIOS, an ELF header in a renamed file, a CHD tag, a nested zip, a name containing `mingit` or `busybox`, path traversal, absolute path, backslash, colon stream, reserved device name, case-only duplicate, symlink entry, encrypted entry, entry-count, size and ratio caps, a file not on the list, and the `tree` mode over a temporary git repository | `tools/release/allowlist.toml`, `tools/release/check_content.py`, `tools/release/tests/test_check_content.py` | `PY -m unittest discover -s tools/release/tests -p "test_check_content.py"` | Every forbidden fixture fails with a message naming the entry; the valid artefact passes; the script never extracts (test uses a read-only directory); no fixture is committed as a file (`FR-DIST-005`, `FR-VISION-002`, `FR-CHEAT-009`) |
| `TASK-313` | `check_notices.py` of D-6 over `cargo metadata` JSON read from a file or from the command, tested with synthetic metadata: all rows present, missing crate, differing licence, disallowed licence, grouped row | `tools/release/check_notices.py`, `tools/release/tests/test_check_notices.py` | `PY -m unittest discover -s tools/release/tests -p "test_check_notices.py"` then `PY tools/release/check_notices.py` | Tests pass; on the current tree the script passes or lists the exact crates missing from `THIRD_PARTY_NOTICES.md` (they are then added in `TASK-314`) (`FR-DIST-007`) |
| `TASK-314` | Notices and licence texts: add `LICENSE-GPL-3.0` and verify it against the published text, rows for the toolkit crates, bundled fonts (OFL texts, EPIC-008 `TASK-213`) and the crates `TASK-313` reported, the toolkit licence choice and the font OFL texts (D-7), the "downloaded, not distributed" section for the engine snapshot and nine toolchain archives copied from the EPIC-016 notice text (D-19; the line "pending EPIC-016" is allowed by the check only until EPIC-016 is integrated), the source statement of D-7, and a link from `LICENSE.md` | `THIRD_PARTY_NOTICES.md`, `LICENSE-GPL-3.0`, `LICENSE.md` | `PY tools/release/check_notices.py` and `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc THIRD_PARTY_NOTICES.md LICENSE.md` | Both exit 0; the GPL file hash equals the published hash recorded in the commit message with its source URL and date; licence texts are verbatim, not paraphrased |
| `TASK-315` | Non-affiliation statement in `README.md` (no console, game or emulator owner affiliation, no marks used as own) and a check that the README, the portable readme and (once it exists) the About text contain it | `README.md`, `tools/release/check_statements.py`, `tools/release/tests/test_check_statements.py` | `PY -m unittest discover -s tools/release/tests -p "test_check_statements.py"` | Passes; removing the sentence from a fixture fails; the About check is skipped with a visible message until EPIC-008 `TASK-224` exists (`FR-COMM-013`) |
| `TASK-316` | `package_windows.py`: build with `cargo build --release --locked -p reforgeon-cli` (and `-p reforgeon-app` when present), stage the layout of 6.4, write `README-PORTABLE.txt` (what it is, no administrator rights, data directory and how to change it, unsigned status and SmartScreen, the source statement with the commit, the first-run download note of ADR-0005), `MANIFEST.json`, then the deterministic zip, then run `check_content.py` on the zip | `tools/release/package_windows.py`, `tools/release/tests/test_package_windows.py` (runs `gen_sbom.py` and `check_content.py`; `TASK-318` first) | `PY -m unittest discover -s tools/release/tests -p "test_package_windows.py"` then `PY tools/release/package_windows.py --version <workspace version> --target-dir target/release --out dist/` on Windows (`cargo build --release --locked` first, with `SOURCE_DATE_EPOCH` set to the commit time) | Unit tests use fake executables; the real run produces the zip and its check passes; building twice with the same inputs gives the same zip hash; `dist/` is not tracked (`FR-DIST-006`) |
| `TASK-317` | `write_checksums.py` and `verify_checksums.py` of D-8 | `tools/release/write_checksums.py`, `tools/release/verify_checksums.py`, `tools/release/tests/test_checksums.py` | `PY -m unittest discover -s tools/release/tests -p "test_checksums.py"` and, on `dist/`, `sha256sum --check SHA256SUMS` | Tests pass (sorted, LF, two spaces, altered byte fails, missing file fails, name with a path is refused); the real `sha256sum --check` reports OK for each file; the file lists the zip, the SBOM and the notes (`FR-DIST-011`) |
| `TASK-318` | `gen_sbom.py` of D-9 | `tools/release/gen_sbom.py`, `tools/release/tests/test_sbom.py` | `PY -m unittest discover -s tools/release/tests -p "test_sbom.py"` then `PY tools/release/gen_sbom.py --out dist/SBOM.cdx.json` | Required fields present, refs unique, every crate of the release graph present, output stable between runs; the hand-off states that conformance to the CycloneDX schema was not validated with an external validator (`FR-DIST-011`) |
| `TASK-319` | `notes.py` of D-10, with tests for: changelog extraction, a missing section, the engine block with and without a status file, signing words, platform table with a record and `untested`, the "no game data" statement, nothing invented | `tools/release/notes.py`, `tools/release/tests/test_notes.py` | `PY -m unittest discover -s tools/release/tests -p "test_notes.py"` | Passes; for the current `[0.3.0]` section the output contains exactly its commit links and the fixed tables, no other prose; every artefact reads `unsigned` (`FR-DIST-010`, `FR-DIST-012` shape, `FR-VISION-005`) |
| `TASK-320` | `release-check.yml` (D-11, D-12) running, in the order of D-11, `check_version`, `gen_sbom`, `package_windows`, `check_content`, `check_notices`, `notes`, `write_checksums`, `verify_checksums` on the fixed Windows runner image of `ci.yml`, plus `Taskfile.yml` entries `release-check` and `release-package`; resolve and record the SHAs of the two artefact actions | `.github/workflows/release-check.yml`, `Taskfile.yml`, `.gitignore`, `tools/release/check_workflows.py`, `tools/release/tests/test_check_workflows.py` | `PY -m unittest discover -s tools/release/tests -p "test_check_workflows.py"` and `PY tools/release/check_workflows.py .github/workflows/release-check.yml` (checks top-level and job `permissions`, 40-hex SHA pins, no `pull_request_target`, no `secrets.` other than `GITHUB_TOKEN`, `persist-credentials: false`, `timeout-minutes`, no `${{ github.* }}` or `${{ inputs.* }}` inside a `run:` block; the script and its tests are created here and `TASK-321` extends them), and one run of the workflow on the branch (the maintainers run it; recorded) | The lint passes on the file and fails on fixtures with a tag-pinned action and with an interpolated expression in `run:`; the run is green; nothing is published; artefact retention 7 days |
| `TASK-321` | `release.yml` of D-11 and D-13: `build` with `contents: read`, `publish` with `contents: write`, draft creation, a final `gh release view` check that the release is a draft and lists the files | `.github/workflows/release.yml`, `tools/release/check_workflows.py`, `tools/release/tests/test_check_workflows.py` | `PY -m unittest discover -s tools/release/tests -p "test_check_workflows.py"` and `PY tools/release/check_workflows.py .github/workflows/release.yml` | Both pass; the lint proves `contents: write` appears only in `publish`, that `publish` has `needs` on the build, that `gh release create` has `--draft` and `--verify-tag` and that `gh release edit` and `--latest` are absent. The first real run is on a throwaway tag in a fork or deleted afterwards, created by the orchestrator and recorded; the senior creates no tag and starts no run |
| `TASK-322` | Provenance attestation (Q-4 approved) and signing status wiring: `attest` job with `id-token: write` and `attestations: write` using `actions/attest-build-provenance` at a resolved SHA, `gh attestation verify` result in the notes, signing words driven by a verified result (everything `unsigned`, Q-3) | `.github/workflows/release.yml`, `tools/release/notes.py`, `tools/release/check_workflows.py`, tests | `PY -m unittest discover -s tools/release/tests` and `PY tools/release/check_workflows.py .github/workflows/release.yml` | Tests and lint pass; the lint proves the two extra permissions appear in the `attest` job only; on the orchestrator's first real tag run `gh attestation verify <zip> --repo <repo>` succeeds, otherwise the notes row reads `none` and the task is reported as not verified. After `TASK-321` |
| `TASK-323` | Real engine reference in the notes: feed `notes.py` the output of `reforgeon engine status --json` of the packaged `reforgeon.exe` and compare kind, commit and manifest hash with the pin record of EPIC-016 | `tools/release/notes.py`, `tools/release/tests/test_notes_engine.py` | `PY -m unittest discover -s tools/release/tests -p "test_notes_engine.py"` | Waiting for B-1 (EPIC-016 integrated). When started: the notes match `reforgeon engine status` exactly and a mismatch fails the release (`FR-DIST-012`) |
| `TASK-324` | Per-user installer definition and build step for the tool the owner approves (D-15), payload checked by `check_content.py` first, silent install flags for the test | the installer script under `tools/release/installer/`, `tools/release/build_installer.py`, tests | `PY -m unittest discover -s tools/release/tests -p "test_installer_payload.py"` and, on Windows, the build command of `tools/release/build_installer.py` | Starts after `TASK-310` has recorded the installer's version, licence and download SHA-256 (Q-1 approved; the download is verified against that hash before use, never from a floating URL) and ADR-0011 is accepted by the orchestrator. The payload equals the portable layout and passes `check_content.py`; install directory, shortcut and uninstall entry are per user (`PrivilegesRequired=lowest`); no elevation prompt (`FR-DIST-008`). The installer is labelled `unsigned` |
| `TASK-325` | Manual, Windows 11 standard user on a clean profile (a new local account or a clean virtual machine): extract the portable zip, run `reforgeon --help`, `reforgeon doctor`, start `reforgeon-app`, check no administrator prompt, no write outside the extracted folder and `%LOCALAPPDATA%\reforgeon`, check `sha256sum --check` and the zip content listing; with the network disabled, confirm nothing contacts a server during import-free idle use; write `docs/release/test-records/<version>-windows-x64-portable.md` and `docs/release/platforms.md` | `docs/release/test-records/`, `docs/release/platforms.md` | checklist of section 9 | Aggregates only: pass or fail per item, the tool used for the capture, what was not run; no personal path, no game; Linux and macOS rows say `untested` (`FR-DIST-006`, `FR-DIST-010`, `NFR-DIST-001`, `NFR-PRIV-001` part) |
| `TASK-326` | Manual: install and uninstall with the built installer on a clean Windows 11 profile; compare the data directory and the registry hive before and after | `docs/release/test-records/` | checklist of section 9 | After `TASK-324`. Data directory untouched by default and no system-wide change left (`FR-DIST-008`) |
| `TASK-327` | Deferred (Q-2: no offline installer for now). If ever reopened: offline installer review table built on EPIC-016's `docs/engine/redistribution-review.md`; for each of the nine toolchain archives and the engine snapshot record name, version, source, licence, redistribution status, the GPL-2.0 source offer needed for MinGit and BusyBox, size, and the effect on installer size | `docs/release/offline-installer-review.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/release/offline-installer-review.md` | Not started. If reopened, after EPIC-016 `TASK-305` rows are `allowed` (counsel reviewed): every archive has a licence read from its own distribution or the word "not verified"; ADR-0005 is updated only by an owner decision (`FR-DIST-009` stays open) |
| `TASK-328` | Update and rollback design record: request content, manifest and signature format, verification order, rollback layout (`versions/<X.Y.Z>/` per user, a pointer file), data safety test plan against a fixture data directory, and the explicit list of what still needs approval (HTTP client, signature primitive: the Q-6 follow-up) | `docs/release/update-design.md`, `docs/adrs/0011-distribution-and-updates.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/release/update-design.md docs/adrs/0011-distribution-and-updates.md` | 0 errors; each of `FR-UPD-001` to `FR-UPD-004` has a verification sketch and is marked "design only, not implemented" |

`TASK-329` is reserved: Linux and macOS packages (AppImage or archive, notarisation) with their real test records, when a test machine and credentials exist. `TASK-329` is taken over entirely by [EPIC-024](024-macos-support.md) (decided 2026-11-28): packages for Windows ARM64, Linux x64 and ARM64 and macOS Apple Silicon and Intel, built and tested on fixed native runners, all "experimental, untested on real hardware"; macOS archives are ad-hoc signed and not notarised, and notarisation stays an owner decision (EPIC-024 Q-1).

Startable: `TASK-310` to `TASK-322` and `TASK-328` (the two workflows need a built `reforgeon-app` only for the GUI half of the layout; until then they package the CLI and say so). `TASK-324` is startable (Q-1 fully resolved, `TASK-310` done); `TASK-326` after `TASK-324`. Waiting: `TASK-323` (B-1, EPIC-016). Deferred: `TASK-327` (Q-2). Manual: `TASK-325` after `TASK-316` and a GUI binary.

## 9. Test strategy

- **Script unit tests** (standard `unittest`, no installed package): every check has a table of good and bad inputs built in test code. Forbidden-content fixtures are generated into a temporary directory and never committed.
- **Workflow lint**: `check_workflows.py` reads workflow files as text and checks the properties that matter (top-level `permissions`, SHA pins with 40 hex characters, no `pull_request_target`, no `secrets.` except `GITHUB_TOKEN`, write permissions limited to named jobs). It is not a YAML validator and says so.
- **Real runs**: the dry-run workflow on the branch by the maintainers; the tag workflow on a throwaway tag by the orchestrator. Results recorded as aggregates.
- **Manual checklist (`TASK-325`)**: clean standard-user profile on Windows 11 x64; the steps of the task row; recorded as pass or fail. The checklist of `TASK-326` mirrors it for the installer.
- Not covered: Linux and macOS, ARM64, reproducibility of the binaries, SmartScreen behaviour for signed binaries, any update flow, the installer until `TASK-324` has run.
- Data: synthetic only; no game, no BIOS, no screenshot of a game.

## 10. Security

- The release workflow is the most privileged code of the project. Rules: pinned actions by full SHA, workflow-level `permissions: contents: read`, a single job with `contents: write`, `persist-credentials: false`, no `pull_request_target`, no secret other than `GITHUB_TOKEN`, no value from the pull request or tag name interpolated into a shell command without being passed through an environment variable and validated by `check_version.py` first. The `publish` job runs only repository scripts at the tagged commit and checks out with `persist-credentials: false`; it receives `GITHUB_TOKEN` only in the step that calls `gh`.
- Tag names and file names reach scripts as arguments, never through a shell string. The scripts open archives without extracting them and cap entry counts and sizes (zip bombs, path traversal, duplicate entries, symlinks).
- Nothing is signed or notarised without real evidence and credentials; no credential, certificate or key is placed in the repository, logs or a prompt. Signing keys, when they exist, live in the signing service or repository secrets of the owner's account.
- Every download used by the release tooling (the Inno Setup installer, after `TASK-310`) is pinned to an exact version and SHA-256 verified before use (`.agents/rules/security.md`).
- The release never contains game data, BIOS, firmware, keys, generated code or recompiled binaries (`ADR-0001`, `ADR-0004`); the content check is allow-list first.
- No telemetry and no network call in the shipped binaries from this epic; the update design sends nothing by default.
- Tests: `TASK-312`, `TASK-317`, `TASK-321`.

## 11. Performance

- The checks read file lists and first bytes only; they finish in seconds on a few-hundred-megabyte archive. No wall-clock budget is claimed.
- The release build is a normal `cargo build --release --locked`; its time is the runner's. The dry-run workflow runs only on the paths listed in D-11 so ordinary pull requests are not slowed.
- Measured and reported by `TASK-316`: the size of the zip and of each executable, so growth between releases is visible in the notes.

## 12. Cross-platform

- Evidence platform: Windows 11 x86-64 (the runner and the manual session). The scripts are platform-neutral Python and their unit tests run on Linux and Windows runners; the packaging itself is Windows-only in this epic.
- Linux and macOS: not packaged, not claimed (`TASK-329`). The CI build and tests on Linux already exist (`NFR-DIST-002`).
- Zip entries use forward slashes; names are case-checked for duplicates because Windows file systems are case-insensitive.
- The data directory and its spaces and non-ASCII path handling (`NFR-DIST-003`) are tested by other epics; `TASK-325` runs the extracted archive from a folder with spaces.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | Whole workspace passes | `cargo test --workspace` | Exit code 0, nothing ignored added |
| AC-4 | Script tests | `python -I -m unittest discover -s tools/release/tests` | All pass, none skipped except the stated About check |
| AC-5 | Content check refuses forbidden files | `python -I -m unittest discover -s tools/release/tests -p "test_check_content.py"` | Every forbidden fixture fails (`FR-DIST-005`) |
| AC-6 | Notices agree with the dependency graph | `python -I tools/release/check_notices.py` | Exit code 0 (`FR-DIST-007`) |
| AC-7 | Version agreement | `python -I tools/release/check_version.py --tag v<workspace version>` | Exit code 0; a wrong tag exits 1 (`FR-COMM-012`) |
| AC-8 | Portable archive builds and passes its checks | `python -I tools/release/package_windows.py --version <v> --target-dir target/release --out dist/` then `python -I tools/release/check_content.py dist/<zip>` | Exit code 0 both; the zip layout equals 6.4 (`FR-DIST-006`) |
| AC-9 | Checksums verify | `sha256sum --check dist/SHA256SUMS` from `dist/` | `OK` for every file (`FR-DIST-011`) |
| AC-10 | The tree has no game data | `python -I tools/release/check_content.py . --kind tree` (names from `git ls-files` against the deny list; no file is opened) | Exit code 0 (`FR-VISION-002`) |
| AC-11 | Workflows are least privilege and pinned | `python -I tools/release/check_workflows.py .github/workflows/release-check.yml .github/workflows/release.yml` | Exit code 0 |
| AC-12 | Dry run on the branch | `release-check` workflow run, recorded by the maintainers | Green; nothing published |
| AC-13 | Docs lint | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc "docs/**/*.md" README.md THIRD_PARTY_NOTICES.md LICENSE.md` | 0 errors |
| AC-14 | No dependency or crate change | `git diff --exit-code <branch point> HEAD -- Cargo.toml Cargo.lock crates/ deny.toml` | Exit code 0 |
| AC-15 | Manual record (after a GUI build) | checklist of `TASK-325` | Recorded as aggregates; stated as not run when no session happened; platforms without a record say `untested` |

## 14. Required evidence

Command outputs with test counts; the list of files in the produced zip with sizes and the SHA-256 of the zip and executables (metadata only); the output of `sha256sum --check`; the output of the content check on the valid zip and on each forbidden fixture; the list of crates `TASK-313` reported and the rows `TASK-314` added; the SHAs and tags of the actions used with the date resolved; the workflow lint output; the run link and result of the dry run; the version and licence of each candidate as re-verified by `TASK-310`; for `TASK-325` the aggregates of the Windows session. No path from a personal machine and no game data in any evidence.

## 15. Definition of done

- Every startable task committed separately, in order, each green on its own; the waiting tasks stated with the reason.
- AC-1 to AC-14 run again at the final commit and passing; AC-15 stated as not run when no manual session happened.
- No file outside the file scope changed; `Cargo.toml`, `Cargo.lock` and `crates/` unchanged.
- No tool installed, no network download outside the pinned and verified ones, nothing signed, nothing published, no tag created.
- Hand-off written, with the CHANGELOG proposal and the updates to the roadmap rows; no background process left running.

## 16. Risks

| Id | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R-1 | A forbidden file reaches an artefact | Low | Legal and reputational | Allow-list first, content check on the final zip and on an installer payload, injected-fixture tests, draft-only release |
| R-2 | Unsigned binaries trigger SmartScreen and security software, as ADR-0005 anticipates for the toolchain | High | Users distrust the download | Say so in the notes and the portable readme; checksums; Q-3: unsigned and labelled until a signature is verified |
| R-3 | Release workflow compromise (a poisoned action or a token with too much power) | Low | Severe | SHA pins, one write job, no secrets, draft only, owner publishes |
| R-4 | The notices table drifts from the dependency graph | Medium | Licence non-compliance | `check_notices.py` fails the release and runs in the dry run |
| R-5 | The GPL text or the corresponding-source statement is incomplete for a binary of the GUI | Medium | Licence non-compliance | `TASK-314`, D-7, owner review of the wording; not legal advice |
| R-6 | Python is missing or differs on the runner or the maintainer's machine | Low | Release steps fail | Standard library only; the version used is printed; the dry run catches it |
| R-7 | The installer tool re-verification (`TASK-310`) finds a licence or version problem late | Medium | Schedule | `TASK-310` runs first and the portable archive stands alone; the owner is asked again before any other tool is used |
| R-8 | Attestation or provenance claimed where it does not apply (private repository, not verified) | Low | Over-claim | Status words come from a verification step; `gh attestation verify` is in the acceptance of `TASK-322` |
| R-9 | A feature appears in the notes that is not implemented | Low | Over-claim | Notes are generated from the changelog only (`.agents/rules/releases.md`) |
| R-10 | Two epics edit `THIRD_PARTY_NOTICES.md` or `README.md` at once | Medium | Merge conflict | Orchestrator integrates the notice-adding epics one at a time; `check_notices.py` finds omissions |

## 17. Stop conditions

The senior stops and reports (reason, what was tried, options, recommendation) when:

- A premise is false: the binaries do not build with `--locked`, `reforgeon --version` does not print the workspace version, or the workflow lint cannot express a needed rule.
- A change outside the file scope, a dependency or tool outside `.agents/rules/dependencies.md` (an installer builder, an SBOM tool, a signing client, a third-party action), or an elevated or system-wide step would be needed.
- A credential, certificate, key or secret would be needed.
- A platform cannot be tested from the available machine.
- A task still fails after three reasoned attempts at its cause.
- A test would have to be disabled, skipped or weakened.
- A tag, a push, a published release or a signed artefact would be needed to finish.

## 18. Rollback

The branch is discarded before integration, or the commits are reverted in reverse order. After a release: the draft is deleted and the tag stays with the orchestrator's decision; the tag of a published release is never moved or deleted (the GPL source offer points at it); a published release is not edited silently (a corrected release gets a new patch version and a changelog entry). Nothing here changes user data or the data format, so no user migration exists to undo.

## 19. Parallelisation

- `TASK-310`, `TASK-311` to `TASK-313`, `TASK-317`, `TASK-318` are independent and can go first. `TASK-314` follows `TASK-313`; `TASK-316` follows `TASK-312`, `TASK-314` and `TASK-318`; `TASK-319` follows `TASK-317` and `TASK-318`; `TASK-320` follows all scripts; `TASK-321` follows `TASK-320`; `TASK-322` follows `TASK-321`; `TASK-324` follows `TASK-310` and `TASK-316`.
- Files are separate from the crates: this epic can run beside any Rust epic. It conflicts only on `THIRD_PARTY_NOTICES.md` and `README.md` (R-10) and on `Taskfile.yml` with other infrastructure work; one senior-e worktree edits them at a time.
- The orchestrator integrates first: the EPIC-008 `deny.toml` exception and, when it exists, the EPIC-016 notice text.

## 20. Hand-off for review

The reviewer receives this epic, its acceptance criteria, the contracts of section 7, the diff against the branch point and the final commit. The hand-off lists the commits with the verification result of each, each acceptance criterion as pass or fail, the artefact listing and hashes, the actions pinned with dates, deviations with reasons, and what was not verified (Linux, macOS, ARM64, installer, signing, attestation, updates, SmartScreen, reproducibility of binaries, any real tag run).

Owner questions, all closed by the owner on 2026-11-28 as recommended:

| Id | Question | Decision (closed 2026-11-28, as recommended) | Effect |
| --- | --- | --- | --- |
| Q-1 | Which tool builds the per-user Windows installer? | **Inno Setup 7.1.1.** Fully resolved 2026-11-28: `TASK-310` re-verified the licence (permissive; the vendor asks commercial users to buy a licence, a request and not a term) and recorded the download SHA-256 in ADR-0011 | `TASK-324` startable, `TASK-326` after it |
| Q-2 | Fully offline installer with the toolchain archives? | **No offline installer for now.** The toolchain is downloaded at prepare time (ADR-0005). Reopening needs EPIC-016 `TASK-305` rows `allowed` after counsel review | `TASK-327` deferred |
| Q-3 | Signing | **Ship unsigned and labelled.** Apply to SignPath Foundation before the public phase; claim nothing until a signature is verified; Apple Developer ID only if a macOS package is wanted | Every artefact reads `unsigned` |
| Q-4 | Provenance attestation | **`actions/attest-build-provenance` approved**, SHA-pinned; the repository is public | `TASK-322` unblocked |
| Q-5 | Update policy | **Manual update check only, with a signed manifest.** Manifest hosted on GitHub Releases or the project site; no update code until Q-6 | `TASK-328` design only |
| Q-6 | Signature primitive for update verification | **Decided together with Q-5 later**; recorded as a follow-up, not blocking delivery | None in this epic |
| Q-7 | SBOM tool | **Own generator**; no `cargo-cyclonedx` | `TASK-318` as written |
| Q-8 | Portable data location | **Keep the `%LOCALAPPDATA%` default** and document `--data-dir` | `TASK-316` as written |

Superseded on 2026-11-28 by EPIC-023 (launcher auto-update): Q-5 (manual check only) is replaced by an opt-in automatic update that is off by default plus a manual check, and Q-6 is decided as minisign (Ed25519) verified with `minisign-verify`, with the system `curl` as the HTTP client (no new crate). `TASK-328` is replaced by EPIC-023 `TASK-430`; `release.yml` gains a `sign` job through EPIC-023 `TASK-448`, which amends the rule of D-11 and section 10 "no secret except `GITHUB_TOKEN`" for that one job only (the signing secret, behind the `release-signing` environment; `publish` keeps `contents: write` as the only writing job and attaches the signed files). The other rows stay as closed.

The two owner questions of EPIC-016 were also closed as its plan recommends (Python signature: record the outcome; counsel review before `TASK-305` rows move to `allowed`); this epic consumes them only through D-19 and Q-2.

Review severities: BLOCKER, CRITICAL, HIGH, MEDIUM, LOW, NIT, PRE-EXISTING. Approval applies to one commit.
