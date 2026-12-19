# Rust

- **Mandatory skills (BeautifulRust):** Load `.agents/skills/rust-best-practices/SKILL.md` and `.agents/skills/rust-review/SKILL.md` at the start of every session and apply them continuously during Rust development and before every hand-off (see `.agents/workflows/rust-session.md`). Where this file is stricter, this file wins.
- Stable toolchain pinned in `rust-toolchain.toml`; `Cargo.lock` is committed. Upgrade the toolchain only in a dedicated commit.
- Formatting is `rustfmt` with hard tabs (see `.editorconfig`); never hand-format around it.
- `#![forbid(unsafe_code)]` in every current crate. Future `unsafe` needs an ADR, an isolated module, a `// SAFETY:` invariant comment and a test that exercises it.
- No `unwrap`, `expect`, indexing that can panic, or unchecked arithmetic on paths that process external data (discs, ELF, config, saves, engine output). Use typed errors and checked operations. Reason: malformed input must never crash or corrupt.
- Typed errors per library crate with `thiserror`; stable error codes `RF-<AREA>-NNN`. Binaries convert errors to exit codes at the edge only.
- No panics on malformed input. Every parser has a test with truncated, oversized and hostile input.
- No silent failure: every `Result` is handled or propagated; no `let _ =` on fallible calls without a comment explaining why.
- No stub that returns plausible data. Unfinished code returns an explicit `NotImplemented`-style error and is tracked as a task.
- `clippy` runs with `-D warnings`; a lint exception needs an `#[expect(...)]` with a reason.
- Public items have explicit types and doc comments; comments explain why, not what.
- Prefer simple owned data and explicit lifetimes over clever abstractions. No premature generics or traits with one implementor, except `Engine`.
