# Releases

- SemVer. `CHANGELOG.md` uses Keep a Changelog with an `[Unreleased]` section and Added/Changed/Fixed/Removed groups.
- There are no patch releases. A planned version (for example `0.8.0`) stays fixed until it is released; do not move unreleased work to a patch number. Moving a tag that already exists on the remote needs the maintainer's confirmation at that moment (maintainer, 2026-12-22).
- A release is prepared on `release/vX.Y.Z` and enters `main` through one PR, after the QA campaign of the phase is complete or its open issues are recorded.
- The release PR is titled `vX.Y.Z`, like the release, and its description is the version's `CHANGELOG.md` section verbatim: one linked bullet per commit, nothing else. Follow `.agents/workflows/release-pr.md`.
- Release notes are generated from the changelog; never describe a feature that is not implemented and verified.
- Preflight before tagging: all CI checks green, `cargo fmt`, `clippy`, tests, `cargo deny`/audit clean, versions consistent, `THIRD_PARTY_NOTICES.md` current, no local-only content in the tree.
- Tags are annotated and created by the orchestrator only; verify the tag and CI on the remote afterwards.
- Release artefacts carry SHA-256 checksums; SBOM and attestations where pertinent. Do not sign or notarise without real evidence and credentials; never place credentials in the repository or logs.
- "Supported platform" in release notes means a real test on that platform is recorded.
- Never ship game data, BIOS, generated game code or recompiled binaries.
- The maintainer chose REFORGEON as the official name on 2026-11-28 (the project was called PS2-REFORGE before). The LICENSE file, distribution channels and the trademark and legal review of the name still need maintainer approval before the first public release.
