<!-- Release PRs (release/vX.Y.Z into main) do not use this template: the title is vX.Y.Z and the
description is the CHANGELOG.md section of the version. See .agents/workflows/release-pr.md. -->

## Summary

<!-- What changes and why, in a few lines. -->

## Epic and task

<!-- Example: EPIC-002 TASK-014. Use BUG-NNN for fixes. -->

## Checklist

- [ ] Tests added or updated; `cargo test --workspace` passes
- [ ] `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] Documentation updated where behaviour or contracts changed
- [ ] `CHANGELOG.md` updated under `[Unreleased]` when the change is user-visible
- [ ] Provenance: no code copied or derived from GPL, LGPL or AGPL sources (see ADR-0001); new dependencies are listed with their licence
- [ ] No disc images, BIOS, game assets, generated game code or disassembly are included
- [ ] Commits follow Conventional Commits and carry `Refs: EPIC-NNN TASK-NNN`

## AI assistance

- [ ] No AI tools were used
- [ ] AI tools were used (name them and describe the use below), and a human has reviewed and verified every line

<!-- Tools and how they were used: -->
