# Status

Last updated: 2026-12-21. Session ended by the maintainer before the work was finished.

## Where things stand

- Branch `release/v0.8.0-polish` (PR #19). The session's commits are **local only, not pushed**.
- The maintainer asked for an independent review by an Opus agent (high effort) that fixes what it finds, **before** these commits are pushed. That review has **not** run.
- No title is playable yet. Several reach the GS; none shows verified gameplay or a verified image.

## Done in this session

- Guest time in EE cycles (`events.rs`): vertical blank, timers, alarms, DMA completion, GS events, `GS_CSR`.
- Priority scheduler with blocking and idle (`sched.rs`); corrected syscall numbers and `CreateSema` layout.
- `VU0` macro mode, `VIF0`, `VU1`/`VIF1` decoding fixes, remaining `MMI` instructions, `MTSAB`/`MTSAH`.
- Scratchpad accesses no longer hit the timer registers.
- IOP: correct RPC reply layout and queueing, library version answer, `FILEIO` 3.x asynchronous results, on-demand file reads.
- Generated executables run a guest field per frame (`Ps2Machine::run_frame`); the collection harness reports `DRAWS` or `NO IMAGE` instead of `PASS`.

## Verified

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| `cargo test --workspace` | 2057 passed, 0 failed |
| `check_old_names.py`, `check_content.py . --kind tree` | ok |
| Generated executable (SLUS-20624 only), 8 s smoke run | exit 0, 58 guest frames, 1 GS primitive |

## Title state (metadata traces, not gameplay)

Measured with the last commit, 150 million dispatches:

| Title | Serial | State |
| --- | --- | --- |
| The Simpsons | SLUS-20624 | Running and reading the disc; 1 primitive |
| Crash of the Titans | SLUS-21583 | Running, thousands of disc reads; 1 primitive |
| Fantastic Four | SLUS-21544 | Calls a null function pointer (from `0x002F8BB8`), then idles |
| FIFA Street 2 | SLUS-21369 | Loops; no GS output |
| Ghost Rider | SLUS-21306 | Loops on RPC calls; 1 primitive |
| God of War | SCUS-97399 | Running; GIF data, no primitive |
| God of War II | SCUS-97481 | Running; no GS output |
| Gran Turismo 4 | SCUS-97328 | All threads blocked after 8 RPC calls |
| Guitar Hero III | SLUS-21672 | Running, `VU0` active; no GS output |

Measured one commit earlier (before the `FILEIO` 3.x fix), so likely out of date:

| Title | Serial | State |
| --- | --- | --- |
| Dragon Ball Z: Budokai Tenkaichi 3 | SLUS-21678 | Running; 2 primitives |
| Hot Wheels: Stunt Track Challenge | SLUS-20954 | Main thread sleeps right after creating threads; no IOP traffic |
| Justice League Heroes | SLUS-21304 | Running, `VU1` microprograms execute |
| Marvel: Ultimate Alliance | SLUS-21374 | Blocked on the first file open |
| Marvel: Ultimate Alliance 2 | SLUS-21879 | Blocked on the first file open |
| Naruto Shippuden: Ultimate Ninja 5 | SLES-55605 | Blocked on the first file open |
| Need for Speed: Most Wanted | SLUS-21267 | Blocked on the first file open |
| Need for Speed: Underground 2 | SLUS-21065 | Blocked on the first file open |
| Sonic Riders: Zero Gravity | SLUS-21642 | Blocked on the first file open |
| TMNT | SLUS-21595 | All threads blocked; 2 primitives |
| The Punisher | SLUS-20864 | Running; GIF data, no primitive |

## Open problems, in suggested order

1. **Review and push:** run the requested Opus review on `ea7c3bc..HEAD`, then push.
2. **Re-measure** all titles with the current commit; only 9 of 21 were.
3. **Speed:** the Simpsons executable reached about 7 guest frames per second (58 in 8 s). The interpreter is the limit. Candidates: pre-decoded instruction cache, cheaper event checks. Whether the lifted-function lookup table helps or hurts is unmeasured: one comparison ran under load and was inconclusive.
4. **Blocked titles:** Gran Turismo 4 (next wait after file I/O), Hot Wheels (thread start), TMNT, Fantastic Four (null call).
5. **Looping titles:** FIFA Street 2, Ghost Rider, God of War I and II.
6. **GS output:** check the produced frames visually; rasterizer accuracy and VRAM swizzling are unverified.
7. Then audio output, `CDVD` callbacks, memory card.

## Not verified

- Kernel behaviour taken from documentation: main thread initial priority, `ee_thread_status_t` fields, timer edge behaviour.
- `VU0`/`VU1` results against real hardware; flag pipeline latency is not modelled.
- `FILEIO` asynchronous results for functions other than open, close, read and seek.

## How to reproduce

```bash
cargo build --release -p reforgeon-ps2 --example trace_boot
REFORGEON_TRACE_STEPS=150000000 ./target/release/examples/trace_boot <disc>
```

- `REFORGEON_TRACE_CALLS=1`: last calls, syscalls, polled addresses and SIF command handlers.
- `REFORGEON_TRACE_PEEK=addr,addr`: short strings at addresses.
- `REFORGEON_TRACE_FINDWORD=addr`: dump the table holding a function pointer.
- `REFORGEON_TRACE_TARGET=addr`: record the arguments of calls to one function.

Full collection (build and smoke run):

```bash
cargo run --release -p reforgeon-ps2 --example build_and_test_collection -- <folder>
```

## Constraints to keep

- PCSX2 may be read only to observe behaviour; never copy or translate it (ADR-0001). A shallow clone is in the ignored folder `references/copyleft/pcsx2` (commit `a0bee91d7894c2b18c9bd5dee5577edb0d2c2fbf`). Porting code would first require the GPL-3.0 switch (ADR-0013).
- `morluto/rea` was evaluated and not installed: it needs Ghidra or IDA (neither present), and game disassembly may not enter prompts.
