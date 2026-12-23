---
description: Mandatory Rust session-start and continuous development/review workflow using BeautifulRust (rust-best-practices + rust-review)
---

# Rust Session Workflow (Mandatory)

This workflow applies to **every** coding session that touches Rust code, `Cargo.toml`, or Rust reviews in REFORGEON.

## 1. Session Start (Before Any Code Edit)

1. Read `AGENTS.md` and `.agents/rules/rust.md`.
2. Load `.agents/skills/rust-best-practices/SKILL.md` (source: `https://github.com/morganlinton/BeautifulRust`, MIT).
3. Load `.agents/skills/rust-review/SKILL.md` (source: `https://github.com/morganlinton/BeautifulRust`, MIT).
4. Check `development/runtime-issues/LATEST_ISSUES.md` (per `.agents/workflows/runtime-triage.md`) for open runtime crashes, panics, or performance drops to triage before starting new feature work, and re-check it during the session after running any compiled game binary.
5. Keep `.agents/skills/rust-best-practices/references/` available for deeper API, ownership, error-design, and style questions:
   - `rust-api-guidelines.md`
   - `effective-rust.md`
   - `rust-design-patterns.md`
   - `microsoft-rust-guidelines.md`
   - `google-rust-style-guide.md`

> Precedence: Whenever a project rule in `.agents/rules/rust.md` or `AGENTS.md` is stricter than `rust-best-practices` (for example `#![forbid(unsafe_code)]`, hard tabs via `rustfmt.toml`, typed `RF-<AREA>-NNN` errors, zero `unwrap`/`expect` on external data, dependency allow-list, and ADR-0001/ADR-0013 licensing rules), the project rule wins.

## 2. During Development (Apply `rust-best-practices`)

- Model invariants with types: enums over `bool` parameters in public/shared signatures, newtypes for units/IDs, `Option` instead of sentinels.
- Accept borrowed parameters (`&str`, `&[T]`, `&Path`, `impl AsRef<_>`) rather than `&String` or `&Vec<T>`; take ownership by value when storing.
- Never `.clone()` merely to satisfy the borrow checker; prefer disjoint borrows, `mem::take`/`mem::replace`, or restructuring.
- Keep `Rc`/`Arc`/`RefCell` out of public library APIs; derive standard traits (`Debug`, `Clone`, `PartialEq`, `Eq`, `Hash`, `Default`) eagerly where valid.
- Return typed library errors implementing `std::error::Error + Display + Send + Sync + 'static` (`thiserror`); never panic on external or malformed input.
- Document every public item with a concise one-line summary and `# Errors` / `# Panics` sections where applicable.
- Write tests that exercise normal paths, boundaries, and hostile/truncated inputs.

## 3. Before Every Hand-Off or Commit (Apply `rust-review`)

1. Run the mandatory workspace gates:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

2. Run a self-review pass over the diff using `.agents/skills/rust-review/SKILL.md` in priority order:
   - Correctness and soundness
   - Error handling
   - API design (strict for library crates; simple/direct for `reforgeon-app` and `reforgeon-cli`)
   - Idiom and clarity
   - Documentation and tests
3. Fix all **Must fix** and **Should fix** findings before presenting or committing the work.
4. Use `#[expect(clippy::..., reason = "...")]` only when a lint is genuinely wrong for a specific item; never add `#![deny(warnings)]` in source.
