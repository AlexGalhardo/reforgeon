# PRD 080: Distribution and updates

## Summary

- During development the toolchain is downloaded on first use at pinned versions with SHA-256 verification, and cached.
- "Offline-first" means that after initial preparation nothing needs the network.
- The installer, signing, checksums and application updates belong to the public phase (Phase 9); a fully offline installer is decided then.
- Nothing proprietary is distributed; every release is checked against a content allow-list.
- This PRD holds 17 requirements (`FR-DIST-001` to `012`, `FR-UPD-001` to `005`).
- Since 2026-12-22 the PlayStation 2 engine is part of the repository (`reforgeon-ps2`); what `FR-DIST-012` says about pinning an engine fork applies only while the external adapter is in use.

## Scope

| Item | Phase |
| --- | --- |
| Pinned toolchain download, cache, verification | M1 |
| Release content allow-list, portable Windows archive | M2 |
| Installer, notices, signing status, checksums, updates, rollback | Phase 9 |
| Linux and macOS packages | Phase 9, after a real test on each platform |

## Rules

- Network use is limited to what the user starts or enables (`NFR-PRIV-001`).
- A platform is called supported only after a real test run on it (`NFR-DIST-001`).
- Code signing and notarisation are claimed only with real certificates and evidence.

## Requirements

Each requirement is one testable statement. Milestones M1 to M5 and phases are defined in PRD 000; priorities are must, should or could. Epic identifiers are provisional and are fixed in the roadmap stage. Traceability to decisions, design documents and verification is in `traceability.md`.

| ID | Requirement | Milestone | Priority | Epics | Acceptance criterion |
| --- | --- | --- | --- | --- | --- |
| `FR-DIST-001` | The platform shall download the toolchain on first use at pinned versions, with a SHA-256 for each archive recorded in a manifest whose hash is part of the engine reference. | M1 | must | EPIC-004, EPIC-017 | The manifest lists every archive with version and SHA-256; `reforgeon engine status --json` shows the manifest hash, and altering one archive fails the verification. |
| `FR-DIST-002` | The platform shall show, before the first download, what will be downloaded, from where and how large, and shall not download until the user agrees. | M1 | must | EPIC-004, EPIC-008 | In the GUI, the dialog lists archives, origins and sizes and no connection exists before consent; in the CLI, the download starts only with `engine prepare`. |
| `FR-DIST-003` | The platform shall cache downloaded archives, verify them again on use and `engine verify`, and download again only a missing or corrupt archive. | M1 | should | EPIC-004 | Preparing twice makes no second download; corrupting a cached archive makes `engine verify` fail and the next `prepare` fetch only that archive. |
| `FR-DIST-004` | The platform shall verify the SHA-256 of a completed download only after it is complete and shall resume an interrupted download when the source allows. | M1 | could | EPIC-004 | A test server that cuts the transfer leads to a resumed transfer and a successful verification. |
| `FR-DIST-005` | The project shall check each release artefact against a content allow-list and shall fail the release when a disc image, BIOS, asset, generated code or recompiled binary is present. | M2 | must | EPIC-017, EPIC-001 | The check runs on every release candidate; an injected fixture file of a forbidden type makes it fail. |
| `FR-DIST-006` | The project shall provide a portable Windows archive that runs from an extracted folder without administrator rights. | M2 | should | EPIC-017 | A standard user extracts the archive on a clean Windows 11 profile and runs `reforgeon --help` and the GUI. |
| `FR-DIST-007` | Every distribution shall include the licence texts and third-party notices, including the MIT notice and attribution of the upstream engine, and a statement of where the corresponding source is available. | Phase 9 | must | EPIC-017, EPIC-016 | The artefact contains the notice files; a check compares the list of dependency licences with the notice file and fails on a missing entry. |
| `FR-DIST-008` | The platform shall provide a Windows installer that installs per user without administrator rights and removes only its own files on uninstall, leaving user data unless the user asks otherwise. | Phase 9 | should | EPIC-017 | Install and uninstall on a clean profile leave the data directory untouched by default and no system-wide change behind. |
| `FR-DIST-009` | The project shall decide, before the public phase, whether to ship a fully offline installer that bundles the pinned toolchain, and shall record the decision. | Phase 9 | should | EPIC-017 | The toolchain distribution decision record states the offline-installer decision and its date before the first public release. |
| `FR-DIST-010` | The project shall publish a platform only after a real installation and smoke test on that platform, and shall state the signing status of each artefact in the release notes. | Phase 9 | must | EPIC-017 | Each platform listed in the release notes links to a test record from that platform; unsigned artefacts are labelled unsigned. |
| `FR-DIST-011` | The project shall publish SHA-256 checksums for every release artefact and a software bill of materials when the toolchain supports it. | Phase 9 | should | EPIC-017 | `sha256sum --check` against the published file succeeds for each artefact. |
| `FR-DIST-012` | The project shall pin the engine fork to a commit and record in the release notes the engine reference shipped with each release. | M1 | must | EPIC-016, EPIC-017 | The release notes name the engine kind, commit and manifest hash, and they match `reforgeon engine status`. |
| `FR-UPD-001` | The application shall contact an update server only when the user checks for updates or enables automatic checks, and shall send no identifying data in the request. | Phase 9 | must | EPIC-017 | With defaults, a network capture over a day of idle use shows no update request; a manual check sends only the version and platform. |
| `FR-UPD-002` | The application shall verify the signature or the signed checksum of an update before applying it, and shall keep the current installation intact when verification fails. | Phase 9 | must | EPIC-017 | A tampered update package is refused and the installed version still starts. |
| `FR-UPD-003` | The application shall keep the previous version for rollback after an update. | Phase 9 | should | EPIC-017 | After an update, a rollback action restores the previous version and its start succeeds. |
| `FR-UPD-004` | An update shall never delete or rewrite user data except through the backed-up migration of NFR-LIB-002. | Phase 9 | must | EPIC-017, EPIC-007 | A before-and-after comparison of a fixture data directory shows differences only in migrated files, each with a backup. |
| `FR-UPD-005` | A change of the pinned engine shall mark affected games `update-available` and shall never start a rebuild without a request from the user. | M2 | should | EPIC-004, EPIC-007, EPIC-016 | Installing a test release with another pinned engine marks the games and creates no job. |

## Open points

- Whether the engine snapshot ships inside the application or is fetched at preparation time is undecided.
- The update channel and the signing scheme are not decided; `FR-UPD-002` requires verification without naming a scheme.

## References

References: `docs/research/index.md`, `docs/research/spike-s1.md`, `docs/adrs/0001-project-license.md`; shared names are defined in `docs/sdds/000-shared-definitions.md`.
