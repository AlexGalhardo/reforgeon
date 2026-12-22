# ADR-0010: `unsafe_code` lint level for the Slint application crate

## Summary

- ADR-0006 rule 1 puts `#![forbid(unsafe_code)]` on `reforgeon-app`. A spike on 2026-11-28 showed that the code Slint 1.19.1 generates cannot compile under `forbid`, because it carries its own `#[allow(unsafe_code)]`.
- `reforgeon-app` alone uses `unsafe_code = "deny"` with its own `[lints]` tables; every other crate keeps `forbid`.
- The project's own code in `reforgeon-app` contains no `unsafe` and no `allow(unsafe_code)`; this is enforced by the compiler and by a test.
- Only the module that includes the generated UI may carry extra lint allows.

## Status

**Superseded** on 2026-12-22 by [ADR-0020](0020-launcher-ui-in-gpui-kit.md): the application no longer uses Slint and keeps the workspace's `forbid(unsafe_code)`.

Before: **Accepted** on 2026-11-28 by the maintainers (written with the EPIC-008 plan review; decision D-042). `TASK-210` may start.

**Deciders:** the maintainers.

## Context

ADR-0006 rule 1 lists `reforgeon-app` among the crates with `#![forbid(unsafe_code)]`, written before Slint was approved. EPIC-008 adds `slint =1.19.1` and `slint-build =1.19.1` to `reforgeon-app` only (ADR-0001: Slint under its GPLv3 option).

Spike (outside the repository, scratch crate, `slint =1.19.1`, features `std`, `compat-1-2`, `backend-winit`, `renderer-femtovg`, `accessibility`, edition 2024, Cargo 1.99.0, Windows 11). The full table is in section 6.2 of the EPIC-008 plan:

| Setting | Result of `cargo check` |
| --- | --- |
| `forbid`, include at the crate root | Fails: `E0453 allow(unsafe_code) incompatible with previous forbid`, in the generated `app.rs` |
| `forbid`, include inside a module with `#[allow(unsafe_code)]` | Fails with the same error: an outer allow cannot override `forbid` |
| `deny`, include at the crate root, no allow | Passes: the generated code allows itself |
| `deny`, an `unsafe` block in the crate's own code | Fails: `usage of an unsafe block` |

With the workspace clippy tables the generated code also trips `unwrap_used`, `expect_used` and `panic` (24 errors); an `#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::pedantic)]` on the module that includes it makes `cargo clippy --all-targets -- -D warnings` pass, and an own `unsafe` or `unwrap()` outside the module still fails.

So the `forbid` rule cannot be met by any Slint application. ADR-0006 already allows a narrower level (`deny` with narrow exceptions) for the future engine crates and names the rule on generated code; this decision applies the same idea to the one crate that includes third-party generated code.

## Decision

1. **Lint level.** `reforgeon-app` sets `unsafe_code = "deny"` in its own `[lints.rust]` table. All other crates keep `forbid` (ADR-0006 rule 1 is amended only for `reforgeon-app`).
2. **Own tables.** A crate cannot combine `[lints] workspace = true` with an override, so `reforgeon-app` declares `[lints.rust]` and `[lints.clippy]` itself, with the same clippy table as the workspace. A test compares the clippy table with the workspace table and fails on drift.
3. **No unsafe in project code.** `src/` and `build.rs` of `reforgeon-app` contain no `unsafe` and no `#[allow(unsafe_code)]`. The generated code needs no allow from the project (spike variant E). If a later Slint version needs one, it goes only on the single module that includes the generated UI, with a comment naming the Slint version, and the change goes through this ADR.
4. **Generated module.** The generated UI is included in one module (`ui`). Only that module may carry `#[allow]` for the restriction and pedantic clippy lints that the generated code trips. No hand-written code lives in it.
5. **Enforcement.** `cargo clippy -p reforgeon-app --all-targets -- -D warnings` runs in CI and fails on any own `unsafe`; a test in the crate scans `src/` and `build.rs` for `unsafe` and `allow(unsafe_code)` outside comments and checks the lint tables.
6. **Scope.** The decision covers the Slint-generated code of `reforgeon-app` and nothing else. FFI, executable memory and emulated memory keep the rules of ADR-0006 rule 3.

## Decision drivers

- Slint is the approved GUI toolkit and cannot be used under `forbid`.
- The project's own code stays under a compiler-enforced ban on `unsafe`.
- The exception is limited to one crate and one module, checked by tests.

## Alternatives considered

| Option | Why not chosen |
| --- | --- |
| Keep `forbid` and wrap Slint in another crate | The generated code is produced into the crate that contains the UI; any crate that includes it needs the lower level |
| Put the generated UI in its own crate with `deny` and keep `forbid` in `reforgeon-app` | Possible, but adds a crate, a public API between them and the build script split for no safety gain, since the generated code is the same either way |
| Drop Slint | Contradicts the owner decision of 2026-11-28 and ADR-0001 |
| `allow(unsafe_code)` at the crate root | Hides the project's own `unsafe`; rejected in favour of `deny` plus the layering test |

## Trade-offs

- `deny` can be overridden locally with `#[allow]`; the test and the review rule cover that.
- The clippy table is copied into the crate and can drift; the comparison test covers it.

## Consequences

- ADR-0006 rule 1 and its crate list get a note that `reforgeon-app` uses this ADR; the ADR index lists this ADR.
- The CI check of ADR-0006 "crates contain `forbid(unsafe_code)`" excludes `reforgeon-app` and checks the tables of this ADR instead.
- Slint updates need a clippy and test run; a changed allow need is a stop condition.

## Risks

- A Slint update generates code that needs a wider allow. Mitigation: exact pin, updates as separate reviewed commits, the allow stays on one module.
- Third-party `unsafe` in Slint and its dependencies is outside the lint, as for every dependency (ADR-0006 rule 2). Mitigation: dependency review, `cargo-deny`, `cargo-audit`.

## Validation strategy

- The layering test of `TASK-210` and the clippy command above, on Windows and Linux CI.
- A rerun of the spike variants when Slint is updated.

## Conditions for reconsidering

- Slint offers generated code that compiles under `forbid`.
- The project moves the UI to another toolkit or splits the generated code into its own crate.
