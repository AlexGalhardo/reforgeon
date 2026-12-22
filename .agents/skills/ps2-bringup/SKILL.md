---
name: ps2-bringup
description: Find why a PS2 title stops in the Rust engine (reforgeon-ps2), fix it and prove the fix. Use for any boot, hang, black screen, crash or speed problem of a title.
---

# PS2 title bring-up

## When to use

A title does not reach the picture it should in `crates/reforgeon-ps2`: it hangs, waits, draws nothing, crashes or is too slow.

Read first: [`docs/engine/ps2-bringup-lessons.md`](../../../docs/engine/ps2-bringup-lessons.md). It lists the bugs already found and the approaches already rejected.

## Steps

1. Build the tools: `cargo build --release -p reforgeon-ps2 --example trace_boot --example bench_boot`.
2. Triage the library: `python tools/ps2/triage.py <games-dir> --seconds 30 --jobs 3`. Titles come out as `error`, `crash`, `idle`, `busy` or `draws`.
3. Pick the blocker that stops the most titles, not the most interesting title.
4. Trace one title: `REFORGEON_TRACE_STEPS=300000000 target/release/examples/trace_boot <disc>`. Useful variables:
   - `REFORGEON_TRACE_CALLS=1`: last calls, syscalls, polled loads and SIF command handlers.
   - `REFORGEON_TRACE_FINDWORD=<hex>`: find a word in RAM, for example a `jal` to a syscall stub to locate its callers.
   - `REFORGEON_TRACE_PEEK=<addr,addr>`: short strings in memory.
   - `REFORGEON_TRACE_TARGET=<hex>`: report calls to one address.
5. Ask what the simulated console **answered** just before the title stopped, not only what is missing. Libraries check answers and fail silently.
6. Write the unit test that fails, fix, then run `cargo test -p reforgeon-ps2`, `cargo clippy -p reforgeon-ps2 --all-targets -- -D warnings` and `cargo fmt --check`.
7. Run the triage again. A fix in the engine usually moves several titles; report every title whose line changed, including for the worse.
8. Add what you learned to the lessons document when a later agent could repeat the mistake.

## Verification

- The test fails without the change.
- The triage line of at least one title changes, with the numbers before and after.
- Progress means something new happened: a later call, different disc sectors, more primitives. A rising counter alone can be a retry loop.

## Rules

- Our own code ([ADR-0021](../../../docs/adrs/0021-agpl-licence-and-own-rust-engine.md)): start from hardware knowledge; other PS2 projects (a PCSX2 clone lives in the ignored `references/copyleft/pcsx2`) may be read as reference. Never copy or translate their code, and name in the commit what informed a change.
- [`game-data.md`](../../rules/game-data.md): metadata only. A rendered frame is game content, so never open one; judge the picture by aggregate numbers and let the maintainer look.
- Remove temporary debug output before committing.

## Stop conditions

Three failed attempts on one blocker, a needed dependency or `unsafe`, or a question only game code or game data could answer: record the blocker and move on.
