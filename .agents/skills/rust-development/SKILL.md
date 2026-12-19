---
name: rust-development
description: Procedure for writing or changing Rust code in the workspace under the project's safety, error and testing rules. Use for any task that edits crates.
---

# Rust development

## When to use

Any change under `crates/`. Read `.agents/skills/rust-best-practices/SKILL.md`, `.agents/skills/rust-review/SKILL.md`, `.agents/workflows/rust-session.md`, `.agents/rules/rust.md`, `architecture.md`, `testing.md` and `dependencies.md` first.

## Steps

1. Load `rust-best-practices` (and relevant digests under `.agents/skills/rust-best-practices/references/`) and `rust-review` before editing.
2. Confirm the crate, its layer and the allowed dependencies; do not add a crate outside the allow-list.
3. Define the typed error and the public types first; use canonical names from `docs/sdds/000-shared-definitions.md` and follow `rust-best-practices` API rules (no `bool` params, borrowed inputs `&str`/`&[T]`, standard trait derives, `# Errors`/`# Panics` docs).
4. Write tests first: normal cases, boundaries, and truncated, oversized and hostile input for parsers; `proptest` where an invariant exists.
5. Implement without `unwrap`/`expect` or panicking indexing on external-data paths; keep `#![forbid(unsafe_code)]`.
6. Run `cargo fmt --all` (hard tabs), then clippy with `-D warnings`, then the affected tests, then `cargo test --workspace`.
7. Run a self-review pass with `rust-review` against the diff and resolve all `Must fix` and `Should fix` items.
8. Document public items; comment only the why.
9. Update `CHANGELOG.md` `[Unreleased]` and any affected SDD or CLI doc.

## Verification

- The three workspace commands pass; the new test fails without the change.
- `rg "unwrap\(|expect\(" crates/<crate>/src` shows none on external-data paths.

## Stop conditions

- Needs `unsafe`, a new dependency, or a contract change: stop and ask the orchestrator.
- Layering would be violated: stop and propose an alternative.
- Three reasoned attempts failed: record a blocker.
