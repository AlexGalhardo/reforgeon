# Contributing

## Summary

Thank you for helping. This document describes the branch model, commit format, verification commands and the provenance rules every contribution must follow. Participation is governed by [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

## Hard rules

Never attach, paste, commit or upload any of the following, in code, issues, pull requests or comments:

- Disc images, BIOS or firmware dumps, keys, or memory card images from real games.
- Game assets, code generated from a game, recompiled game binaries or build output.
- Disassembly or decompilation excerpts of game code.

Compatibility reports contain metadata only (serial, region, versions, levels, short log lines). The `.gitignore` and the pre-commit hook block the usual paths, but they are a safety net, not a substitute for care.

## Provenance

The licence decision is in [ADR-0021](docs/adrs/0021-agpl-licence-and-own-rust-engine.md). In practice:

- The project is `AGPL-3.0-or-later`, and contributions are accepted under it.
- Other PlayStation 2 projects (for example PCSX2), copyleft ones included, may be read as reference. Write your own code: do not copy or translate theirs, and do not link it. Name in the commit what informed the change.
- Hardware specifications and the sources listed in [`docs/references.md`](docs/references.md) remain the first source.
- A new dependency needs a licence accepted by [`deny.toml`](deny.toml), an entry in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) when it is distributed, and maintainer approval.

## Branches

`main` is protected. Work reaches it through a release branch.

| Branch | Purpose |
| --- | --- |
| `release/vX.Y.Z` | Integration branch for one release; one active at a time |
| `epic/NNN-description` | Work on one epic, for example `epic/002-disc-identification` |
| `fix/BUG-NNN-description` | Fix for one tracked bug |

Epic and fix branches are opened against the active release branch. History is kept linear, and force pushes are not allowed.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/). One logical change per commit. Reference the epic and task in a trailer:

```text
feat(disc): parse SYSTEM.CNF boot entries

Refs: EPIC-002 TASK-014
```

Allowed types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`. The `commit-msg` hook and the pull request title check enforce the format.

## Git hooks

Enable the repository hooks once per clone:

```bash
git config core.hooksPath .githooks
```

The `pre-commit` hook runs `cargo fmt --all --check` and rejects staged files from `games/`, `bios/`, `development/` and `references/`, and disc image or BIOS-like files. The `commit-msg` hook validates the Conventional Commits subject.

## Verification

Run before opening a pull request:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

`task check` runs the first three, then the unit tests of the smoke script and the old-names check; those two need Python 3 as `python`. Documentation changes are checked with markdownlint using [`.markdownlint.jsonc`](.markdownlint.jsonc).

Code rules in short: `unsafe` is forbidden unless an ADR allows it; no `unwrap`, `expect` or `panic!` on paths that handle external data; no silent failures, stub implementations or tests that cannot fail. Every bug fix and every non-trivial logic change comes with a test.

## Pull requests

- Fill in the pull request template: tests, lint, docs, changelog, provenance, AI disclosure, epic and task.
- Update [`CHANGELOG.md`](CHANGELOG.md) under `[Unreleased]` for user-visible changes.
- Keep the pull request focused. Reviews follow [`REVIEW.md`](REVIEW.md).

## AI-assisted contributions

AI-assisted contributions are accepted. Disclose the use of AI tools in the pull request. A human must have read, understood and verified every line before requesting review. The author is responsible for provenance: AI output must not reproduce copyleft code or game material, and game data must not be given to AI tools.

## Reporting problems

Use the issue templates. For vulnerabilities, follow [`SECURITY.md`](SECURITY.md) instead of opening a public issue.
