# Technical debt register

## Summary

- This register lists known shortcuts, gaps and deferred work that are already true, with an owner, an impact and a payment condition.
- An entry is added when debt is created or discovered, never removed: a resolved entry is marked `resolved` with the commit.
- Nothing here is a bug: defects go to the bug record (`BUG-NNN`). Debt is a conscious deferral with a known cost.
- Severity uses the review scale of the [agent protocol](agent-protocol.md): MEDIUM and lower findings that are not fixed land here.
- Status of the project: specification stage, workspace skeleton only; most entries are about tooling and unmeasured claims.

## Format

Each entry has these fields.

| Field | Content |
| --- | --- |
| ID | `TD-NNN`, three digits, never reused |
| Title | One line |
| Area | Tooling, docs, architecture, engine, tests, performance, legal, security |
| Severity | HIGH, MEDIUM or LOW |
| Created | Date (RFC 3339) |
| Description | What is missing or imperfect, and what is true today |
| Impact | What it costs if left |
| Payment condition | The event or date that makes it due |
| Owner | Role (not a person's name) |
| Status | `open`, `scheduled` (with epic) or `resolved` (with commit) |

## Entries

### TD-001: Lint and Markdown tooling not enforced locally

- Area: tooling. Severity: MEDIUM. Created: 2026-11-28.
- Description: format, lint and Markdown lint configuration are specified as requirements, but local enforcement (hooks, one command that runs them all) does not exist yet. Documents are checked by hand against the writing rules.
- Impact: style and structure errors reach review; Markdown rules are applied inconsistently.
- Payment condition: the repository foundation stage; before the first epic merges.
- Owner: Senior E. Status: scheduled (EPIC-001).

### TD-002: Engine fork attribution gaps

- Area: legal, engine. Severity: MEDIUM. Created: 2026-11-28.
- Description: the project's fork of the MIT engine has not been created yet. Its attribution (upstream licence text, notices for components the engine credits, history of fork changes) still has to be put in place and checked against the engine's own credits.
- Impact: an incomplete notice would breach the upstream licence terms and weaken the fork's standing.
- Payment condition: before the fork is first published or used for a build that others can run.
- Owner: Senior B with the Release specialist. Status: scheduled (EPIC-016).

### TD-003: `GameId` lives in `reforgeon-disc`

- Area: architecture. Severity: LOW. Created: 2026-11-28.
- Description: the `GameId` type is defined in `reforgeon-disc` (it validates the serial parsed from the disc) and is re-exported by `reforgeon-core`. The layering rule keeps this acceptable, but the type is a shared identifier used by other crates.
- Impact: other crates must depend on the disc crate for an identifier, or rely on the re-export; moving the type later is a breaking change for any crate that imports it directly.
- Payment condition: when a second crate needs `GameId` without needing disc reading, or at the first MINOR version after 1.0.
- Owner: Senior A. Status: open.

### TD-004: No GUI crate until the design gate

- Area: architecture. Severity: LOW. Created: 2026-11-28.
- Description: `reforgeon-app` is deliberately not created. The GUI design gate has not passed, so the requirements for GUI states, accessibility and the import and build flow are specified but not testable.
- Impact: GUI requirements cannot be verified; the CLI carries the first phase alone.
- Payment condition: approval of a design direction at the gate.
- Owner: Senior D with the UI specialist. Status: scheduled (EPIC-008).

### TD-005: Performance comparison with the reference emulator not measured

- Area: performance. Severity: MEDIUM. Created: 2026-11-28.
- Description: spike S1 measured build time and headless speed only. The [benchmark protocol](../testing/benchmark-protocol.md) has not been run: no comparison against the reference emulator, no frame-time percentiles, no run-time compilation pauses, no memory figures.
- Impact: no performance claim can be published; the full-speed requirement is unverified.
- Payment condition: before any statement about speed is made, and at the end of the first phase.
- Owner: Performance specialist. Status: open.

### TD-006: Compatibility levels beyond C4 for the control title unconfirmed

- Area: tests. Severity: MEDIUM. Created: 2026-11-28.
- Description: the control title is recorded at C4 with C6 likely but not confirmed, because a person with a controller has not checked picture, sound and control.
- Impact: the exit criterion of the first phase (a title at C6 through the project's CLI) cannot be claimed.
- Payment condition: when the CLI can build and run the title.
- Owner: QA specialist. Status: open.

### TD-007: Guitar Hero III start-up stall not diagnosed

- Area: engine. Severity: HIGH. Created: 2026-11-28.
- Description: the title builds but stalls during start-up after its audio-streaming IOP module loads. The cause is a hypothesis (an asynchronous request is never completed by the runtime).
- Impact: the title cannot reach C4; the planned extension for it depends on this.
- Payment condition: the compatibility expansion phase.
- Owner: Senior C with the Runtime specialist. Status: scheduled (EPIC-015).

### TD-008: Run-time compilation path unexercised

- Area: engine, security. Severity: MEDIUM. Created: 2026-11-28.
- Description: the fallback path for code first seen at run time was not exercised in spike S1. Its library cache, load rules and pauses are therefore unreviewed; the threat model lists proposed controls only.
- Impact: unknown pauses and an unreviewed library-loading surface.
- Payment condition: before the first build that may execute that path on a user's machine.
- Owner: Security specialist and Compiler specialist. Status: open.

### TD-009: Proposed resource limits unvalidated

- Area: security. Severity: MEDIUM. Created: 2026-11-28.
- Description: the memory, time and disk limits in the [threat model](../security/threat-model.md) are proposed numbers, not measured and not yet approved.
- Impact: limits that are too tight break valid builds; too loose give no protection.
- Payment condition: when the engine adapter's first implementation lands.
- Owner: Senior B with the Security specialist. Status: open.

### TD-010: Differential-test oracle not built

- Area: tests. Severity: MEDIUM. Created: 2026-11-28.
- Description: the oracle crate (`reforgeon-oracle`) is planned, not created. The reference emulator's interfaces give memory reads, savestates and graphics dumps only; no register view. Whether its main program has a real headless mode is unverified.
- Impact: no automated comparison with a reference; compatibility levels rely on statistics and a person.
- Payment condition: the oracle and differential harness epic.
- Owner: Senior B. Status: scheduled (EPIC-014).

### TD-011: Test tool maturity checks pending

- Area: tests, tooling. Severity: LOW. Created: 2026-11-28.
- Description: fuzzing, coverage, mutation, Miri, test-runner and benchmarking tools are named in the strategy but not adopted; each needs a maturity check and maintainer approval.
- Impact: parser fuzzing and licence and advisory checks in CI wait on this.
- Payment condition: the repository foundation stage for licence and advisory checks; the first parser epic for fuzzing.
- Owner: Senior E. Status: scheduled (EPIC-001).

### TD-012: Own-engine `unsafe` policy not written

- Area: architecture. Severity: LOW. Created: 2026-11-28.
- Description: all current crates forbid `unsafe`. A future own engine may need isolated, justified `unsafe`; the policy ADR is not written.
- Impact: none now; it blocks the own-engine gate if left.
- Payment condition: before the gate review of the own-engine phase.
- Owner: Compiler specialist. Status: open.

### TD-013: Technical identifiers still use the old name

- Area: docs, legal. Severity: LOW. Created: 2026-11-28.
- Description: the maintainer chose REFORGEON as the official name on 2026-11-28 and ADR-0019 decided to rename every technical identifier: crates, programs, data directory, release assets, installer, update manifest, user agents and environment variables. Published versions, their assets, the changelog history and the engine fork keep the names they had.
- Impact: renaming after a public release is expensive and breaks data folders, update checks and published file names, which is why it was done before the next release.
- Payment condition: before the public platform phase.
- Owner: Orchestrator with the maintainers. Status: resolved for the technical identifiers by EPIC-028 (`TASK-550` to `TASK-566`; the commit hashes are in the hand-off and the integration commit). The migration of an existing data directory is confirmed on a real machine by `TASK-567`. Residual: the trademark and legal review of the name has not happened and stays with the maintainers.

### TD-014: Crate-wide dead-code expectation in the CLI binary

- Area: architecture. Severity: MEDIUM. Created: 2026-11-28.
- Description: `crates/reforgeon-cli/src/main.rs` carries a crate-wide `#![expect(dead_code)]` while commands are served by the not-wired backend; it hides whether a module is genuinely unused in the shipped binary (EPIC-005 delivery 1 review).
- Impact: unused code can survive delivery 2 unnoticed.
- Payment condition: EPIC-005 delivery 2 (`TASK-082`), together with the removal of `RF-CLI-001`.
- Owner: Senior E. Status: resolved for the crate-wide expectation (`7e50d91`): one item-level `missing_errors_doc` expectation with a reason remains on the `Backend` trait.

### TD-015: Standard-input guard test is forward-looking and slow to fail

- Area: tests. Severity: LOW. Created: 2026-11-28.
- Description: `tests/streams.rs::no_command_waits_for_standard_input` cannot fail while no command is wired, and detects a regression only through a 20 s kill timeout per case.
- Impact: a regression in delivery 2 would stall CI before failing.
- Payment condition: EPIC-005 delivery 2, when commands read real input; shorten the timeout then.
- Owner: Senior E. Status: scheduled (EPIC-005 delivery 2).

### TD-016: Heavy `unsafe` and unused encoders in the `chd` dependency tree

- Area: security. Severity: LOW. Created: 2026-11-28.
- Description: `chd 0.4.0` has no `unsafe`, but its transitive crates do (`zlib-rs`, `zerocopy`, `fearless_simd`, `flate2`, `lzma-rust2`, `claxon`), and write-side crates (`zrip-encode`) are compiled although only decoding is used. Licences pass `cargo deny`; maintenance status was not checked (EPIC-002 security review).
- Impact: a larger audited surface than the crate itself suggests.
- Payment condition: the dependency review before the first public release; trim features if the crate allows it.
- Owner: Specialist, security. Status: open.

### TD-017: Disc parsing residual limits and untested formats

- Area: security, tests. Severity: LOW. Created: 2026-11-28.
- Description: compressed CHD codecs and multi-track CD CHDs are not verified (only the uncompressed path and track 1); `chd 0.4.0` allocates up to 16 MiB per metadata entry from its length field, bounded by its entry cap; `DiscLimits` fields are public, so a caller that sets `max_logical_bytes` near `u64::MAX` reopens an overflow inside the `chd` crate; Windows reserved device names (`CON`, `NUL`) are returned as directory entry names; the Windows "modified during copy" test accepts either outcome because the deny-writer share mode blocks the concurrent writer.
- Impact: hostile or unusual images may reach untested code; consumers must never use entry names as host paths.
- Payment condition: before CHD support is claimed beyond the uncompressed path; clamp limits in the pre-parse when the core sets them.
- Owner: Senior A. Status: partly resolved: byte-size limits are clamped to hard ceilings in `DiscImage::open` (`b50b8a4`); Windows reserved device names are skipped as unsafe names on every platform (`dba98cd`), which also makes a file with such a name unreadable through `read_file` (accepted; no commercial disc relies on it; homebrew or an IRX with such a stem would be hidden); the modified-during-copy test is deterministic per platform (`11cec98`). Open: compressed CHD codecs and multi-track CD CHDs (need real images), the `chd` crate's own 16 MiB metadata allocation per entry (the device-name rule is now shared with the engine through a parity test).

### TD-018: Core job and event loose ends after delivery 1

- Area: architecture. Severity: MEDIUM. Created: 2026-11-28.
- Description: heavy-job exclusivity is enforced per process only; across processes it relies on the `engine` lock that the build job takes in `TASK-113`. A cancel marker written for a job of a crashed process is never consumed (orphan recovery is `TASK-114`). The job event log is best effort and silently stops after the first write error, which also disables cross-process cancel for that job. `job.progress` rate limiting drops updates instead of keeping the latest, so a final progress value can be lost (EPIC-007 delivery 1 review).
- Impact: two processes could run heavy jobs at once until `TASK-113`; stale markers and lost logs degrade cancellation silently.
- Payment condition: EPIC-007 delivery 2 (`TASK-113`, `TASK-114`); the log and progress items before the GUI uses them.
- Owner: Senior D. Status: partly resolved: heavy-job exclusivity across processes and stale cancel markers paid in EPIC-007 delivery 2 (`bdc6920`, `a708484`, rebased); the best-effort log and progress items stay open.

### TD-019: Engine supervision gaps after EPIC-004

- Area: engine, tests. Severity: MEDIUM. Created: 2026-11-28.
- Description: descendants of a leader that exited on its own are not terminated (no job objects, blocker B-6; documented in SDD-030 section 8); the Unix supervision code has not run on Unix yet (only CI on Linux exercises it); the "kill utility cannot be located" and "no trusted tool location" paths have no test because setting the environment in a test needs `unsafe`; the build-output link refusal test skips itself on Windows without symlink privilege; `bash` is looked up only in the Git for Windows locations until the toolchain manifest provides it (B-1); Windows device names with superscript digits (`COM¹`) and a stem with a trailing space (`CON .txt`) pass the archive member check; the tar scratch directory sits inside the extraction destination; two tests still build the launcher with a relative `bash` (not executed).
- Impact: orphaned engine descendants can keep running until they exit; Unix behaviour is unproven until CI runs it.
- Payment condition: the B-6 decision for job objects; the first Linux CI run for the Unix path; the rest before the real engine pin (EPIC-016).
- Owner: Senior C. Status: partly resolved (TD-019 engine batch, reviewed by specialist-security): the archive member check refuses superscript-digit and space-padded device names; the tar scratch directory is a sibling of the extraction destination and is removed on every path; the launcher tests use an absolute `bash`; link tests print why they skip and fail under `CI`. Still open: descendants of a leader that exited on its own (B-6); the first Linux CI run of the Unix path; the untested kill-utility and trusted-location paths (need `unsafe` to set the environment); `bash` lookup (B-1). Follow-up (reviewed by specialist-security): the path scrubber handles paths glued to punctuation, bracketed components and URL queries per line within a byte cap; the tar scratch is created exclusively next to the destination (no system-temp fallback); the device-name list matches `reforgeon-disc` (TD-029 lists the residuals).

### TD-020: Executable analysis residual items after EPIC-003

- Area: compiler, tests. Severity: LOW. Created: 2026-11-28.
- Description: COP2 and MMI classification is wider than the ISA for some reserved function codes, and reserved fields are not checked (no independent decoder oracle, B-7); warning `RF-ELF-W02` compares raw virtual addresses and fires on RAM mirrors; syscall stubs accept `addiu` and `ori` but not `addi`, in a three-word window; VU microcode inside the text segment of section-less executables is not detected; the `e_ident` version byte is not validated (D-8); a section name with no NUL is accepted truncated at 64 bytes when the table tail is longer; hostile tests assert a fixed two-second wall clock; executable segments that share file bytes are rejected, which reviewers judge absent from legitimate PS2 executables (not verified on real files); the `.iopmod` layout is unverified against real modules; up to 4096 rejected embedded IOP candidates can each re-parse a shared table of 4096 section headers (about 3 s, bounded by constant caps, cancellable between candidates; a cumulative header budget per host would remove it).
- Impact: small skews in statistics and warnings; a rare legitimate layout would be refused with `RF-ELF-004`.
- Payment condition: when real executables are measured locally (aggregates only) or the decoder oracle (B-7) is decided.
- Owner: Senior B. Status: partly resolved: a section-name table whose last byte is not NUL is `RF-ELF-004` (`e141e05`); `addi` from `$zero` is accepted as a syscall number load (`e6c53dd`); the hostile tests compare against a measured tiny-payload baseline instead of a fixed 2 s (`04b98e0`). Then (reviewed by specialist-compiler): the long-name test cuts the table inside the referenced name; the terminator check runs once and reports the name table's index; `daddi` and `daddiu` from `$zero` load a syscall number; the hostile bound is 5x the baseline plus 1 s (`815c584`..`432ec31`). Then (reviewed by specialist-compiler): the hostile IOP test is renamed and states that it guards the size check before the name and an accepted module consuming its extent; a unit test pins the cut of an unterminated module name; a test records the current name-table behaviour (`2fac3fd`..`29475c0`). Then (reviewed by specialist-compiler): a `SHT_NOBITS` section-name table is treated as empty, like every other `SHT_NOBITS` section; a test isolates the output cap of `sanitise_name`; its doc comment is on the right function (`516418d`, `1ca5416`). Residual: an empty or `SHT_NOBITS` name table blanks every section name and accepts any name offset without a warning, since SDD-020 registers none (a warning would need a new code first). Still open: COP2/MMI reserved codes (B-7), W02 on RAM mirrors, VU in section-less executables, the shared-file-bytes rule, `.iopmod` layout, IOP candidate re-parse cost, the `e_ident` version byte.

### TD-021: Core orchestration residual items after EPIC-007 delivery 2

- Area: architecture, security, tests. Severity: MEDIUM. Created: 2026-11-28.
- Description: survivors of a crashed run are terminated only on Linux (Windows and macOS have no start token; blocker B-6); a game left `analysis-pending` by a process that died while its analysis was still queued, with no log or pid record, is not repaired (needs a start-up sweep with cross-process queue visibility); the stale-temporary sweep can delete a staging copy that another core instance is still hashing (integrity holds through the open handle); `presence.lock` is held while recovery waits for the library and game locks (availability only); the swap-and-restore test is conditional and the cancelled-CHD test may cancel before staging; a heavy build waits for the engine lock only up to `lock_timeout` (10 s by default); `engine_dir` uses the full commit while the engine's fake root uses 12 characters.
- Impact: orphaned game processes on Windows and macOS; rare stuck games after a hard kill; disk pressure from a hostile file.
- Payment condition: before the GUI uses the job API; the sweep before the first public release; the engine directory naming with the real pin (EPIC-016).
- Resolved: the CHD staging copy is bounded to the size seen at open, refuses a file that grows or shrinks (`RF-LIB-007`) or a non-regular file, and is cancellable between chunks (fdd4e80). Residual: opening a FIFO on Unix can still block in `open` before the checks run (the open cannot be cancelled without a non-blocking open flag, which needs a dependency or `unsafe`); `ensure_dirs` checks for a link before and after creating each fixed directory, so a link planted in between is refused only after the directory was created in its target (BUG-004; a no-follow creation needs `unsafe` or a dependency); the BUG-003 wiring of `build`, `run` and `engine_verify` has no test of its own (only `engine_prepare` is tested).
- Owner: Senior D. Status: open. Update (core TD batch, reviewed by specialist-qa): `CoreError` is `#[non_exhaustive]`. Then (reviewed by specialist-qa): `Core::assemble` gives the job library store `CoreDeps.lock_timeout` (`8668e63`); `stage_chd` has a `test-support` hook (`ChdStage::Opened` and `Copied`, `CoreDeps::with_chd_hook`) and the swap and cancelled-CHD tests are deterministic (`2803bcc`). Residual: on Windows the restore half of the swap test cannot run, because the job holds the original open during staging, so only Linux CI proves the restore; `Core::open_with` now gives its start-up library store (index recovery and `recover_jobs`) `CoreDeps.lock_timeout` (`855ef5b`, reviewed by specialist-qa; the `recover_jobs` path is covered by code, not by a test).

### TD-022: CLI wiring residual items after EPIC-005 delivery 2 first part

- Area: tests. Severity: LOW. Created: 2026-11-28.
- Description: the CLI tests have no synthetic MIPS ELF, so `analyze` through the CLI is proven only up to admission and an `RF-ELF-001` failure; the "nothing is written" test does not cover an invalid `GameId` or a wrong arity with `--data-dir` (both rejected by the parser); the human rendering of `library list` and `show` is the generic value text until `TASK-082`; `REFORGEON_LOG` is not used by the backend yet.
- Impact: a regression in a successful CLI analysis would be caught only by the core tests.
- Payment condition: `TASK-082` and `TASK-083`.
- Owner: Senior C. Status: partly resolved in `4bd79aa` (synthetic MIPS ELF fixture for the CLI tests, `analyze` proven end to end through the CLI); the human rendering of `library list` and `show` and the backend use of `REFORGEON_LOG` remain open.

### TD-023: Compatibility report residual items after EPIC-006

- Area: architecture, tests. Severity: LOW. Created: 2026-11-28.
- Description: SDD-000 section 3.2 has no `experimental` to `playable` transition, so a C6 or higher report for an experimental game keeps its state with a warning (pinned by a test; question raised with the maintainers); an invalid evidence record is `RF-CFG-002` for lack of a better registry code; `compat-report.json` carries the extra optional key `first_failing`; the report files are written under the game lock and the state update follows after its release (a crash in between is corrected by the next report run); the bounded evidence read keeps only a 10 s guard against a hang, the bound itself is proven by record counts.
- Impact: an experimental game never becomes playable through a report until the table changes.
- Payment condition: the maintainers' decision on the state table; before the GUI shows report states.
- Owner: Senior A. Status: open.

### TD-024: CLI test residual items after EPIC-005 delivery 2

- Goldens were produced on Windows; their portability to Linux and macOS is proven only by CI.
- The in-process matrix cases do not exercise `main`'s own exit path; the binary is covered by a smaller set of process tests.
- `Run::json_code` falls back to a generic code when an error carries none.
- The mismatch error no longer carries the `engine prepare` hint.
- Resolved: the privacy scan now strips only the exact `RF-DISC-003` message (`bf4e8ee`).
- The SDD-000 description of `RF-ENGINE-002` speaks of a downloaded archive; it now also covers a prepared-engine verification mismatch and should be widened.
- Payment condition: before the GUI consumes CLI output, or at the next CLI epic.
- Owner: Senior A. Status: open.

### TD-025: Phase-1 QA campaign residual items (R1)

- Area: CLI conformance, recovery, errors. Severity: LOW. Created: 2026-11-28.
- Description: found by the R1 QA campaign and not fixed in R2. The human layouts of SDD-050 sections 6.1 to 6.3 are done for `identify`, `analyze`, `library list` and `library add`; `library show` omits the engine reference, build duration and status and the report row (the result does not carry them) and prints no `unchanged` image status, `library remove` renders only the entry scope (`--everything` is not implemented), the refused-image tests check standard output in JSON mode only for a leaked path, the `analyze` `Written` row is derived from the game id rather than reported by the core, the `library add` totals assume one path, `human::sanitize` escapes control characters, bidi controls, zero-width and other invisible format characters and the line and paragraph separators, and table headers and keys are escaped before widths are counted (`c312d28`, reviewed by specialist-security); then (reviewed by specialist-security in two rounds) every escaped character has the single form `\u{hex}` (a line feed is `\u{a}`), a run of backslashes before `u{` or before an escaped character is doubled so the output decodes back to the input, and U+0890, U+0891, U+13430 to U+1343F, the Hangul fillers, U+17B4, U+17B5 and the unassigned default-ignorable code points are escaped (`af46cf4`, `5db05fc`); residuals: variation selectors, the Mongolian selectors and the combining grapheme joiner are kept on purpose; escaping ZWJ and ZWNJ breaks emoji sequences and Persian and Indic spelling; column widths count characters, not display width. `library add <directory>` scanning and the Proposed flags (`--state`, `--recursive`, `--attest`, `--note`, `--bundle`, `--jobs`, `--no-explore`, `--everything`) are not implemented. There is no `logs/reforgeon-<date>.log`, and per-job logs are never pruned. Commands other than `doctor` cannot run read-only on a readable data directory that is not writable. An index rebuilt without a usable `.bak` loses `image_path` (the `compat_level` is again C2 when an `analysis.json` for the same game and image hash has satisfied evidence, `60aa9d2`; C3 and above are not derived), and the next `analyze` or `build` reported `RF-DISC-001`; since `94e45d1` (D-036, reviewed by specialist-qa) they fail with the new `RF-LIB-008` (exit 10) and ask to add the image again. Residuals: a recorded path whose file is missing is still reported by the disc layer (`RF-DISC-001`); the error-registry drift test compares codes only, not meanings or exit codes; the SDD-040 section 11 table still carries meanings that differ from SDD-000 (SDD-000 wins); two over-cap rebuild tests would pass without the cap, because zero-filled content is skipped as unparseable anyway. The rebuild reads `identity.json` and `analysis.json` only as regular files of at most 8 MiB and never writes a migration back (`c1e0629`, reviewed by specialist-security). Then (reviewed by specialist-security): the bounded read refuses any reparse point before the open, opens without following one on Windows and checks the opened handle; `library.json`, its `.bak`, the pid record and the report inputs use the same helper, and an over-limit report input is refused instead of truncated; a broken `identity.json` link is counted as skipped (`c7d3fd5`, `5e166e3`). A linked, directory or over-limit `library.json` is now moved aside as corrupt and the index restored or rebuilt (the link target is left untouched). Residuals: on Unix a FIFO swapped in between the check and the open can still block the open (no `O_NONBLOCK` without a new dependency); a data directory in a OneDrive, deduplicated or compressed folder has reparse-point files that are now refused, so the index is rebuilt at every open; `write_versioned` has no matching 8 MiB limit, so an index written above it would be read back as corrupt; the FIFO tests are `cfg(unix)` and run only in Linux CI; no test covers a linked `library.json`; `settings.rs` reads `config.toml` and `settings.toml` with an unbounded read that follows links; a broken link at `library.json` opens as an empty library. A directory at `library.json` or at a game directory gives misleading I/O messages. `config.toml` has no `.bak` fallback, and its parse error names no file. Negative numbers cannot be passed to `config set`. An `<image|GameId>` argument that is neither an existing file nor a `GameId` is read as an image path (exit 10) instead of the usage error of SDD-050 section 4.3. Engine commands without a pin all report `RF-ENGINE-008`; recheck them against SDD-050 section 6.4 once a pin exists.
- Impact: the human CLI is usable but terse, and some error messages mislead.
- Payment condition: the next CLI epic (human layouts, Proposed flags); with EPIC-016 (engine commands); recovery and error items at the next core fix round.
- Owner: Senior A (CLI), Senior D (core). Status: partly resolved: `--json --help` prints one JSON document, and an empty or directory image argument is `RF-DISC-001` (exit 10) with a clear message (`2e74613`, `9118635`, reviewed by specialist-qa; the new tests check only the last output line). Still open: the rest of the description.

### TD-026: Test and message hygiene residual items after the R2 fixes

- Area: tests, privacy. Severity: LOW. Created: 2026-11-28.
- Description: the Windows junction helpers in the core and engine tests run `cmd /C mklink /J` found through the search path, and `cmd` reinterprets `&`, `|`, `^` and `%` in a temporary path; use the absolute `cmd.exe` of the system directory and skip such paths. The link tests return silently when a link cannot be created; they should say so and fail under CI. `curl_failure_detail` removes host paths only when curl's stderr matches them byte for byte, so a profile path written in a non-UTF-8 code page could survive; remove any remaining absolute path token as a safety net. The curl detail joins all of stderr, up to the 1 MiB log budget, into one `job.failed` message; cap it. Engine output forwarded as `job.log` lines (`source: engine`) can contain host paths from build tools; SDD-000 section 7 does not say whether those lines are exempt or must be redacted. A `VER` value padded with NUL bytes is dropped rather than trimmed.
- Impact: test fragility on unusual temporary paths; a theoretical path leak in a curl failure message; unclear privacy rule for build-tool output.
- Payment condition: before the real engine pin (EPIC-016) for the curl and `job.log` items; at the next test-hygiene pass for the rest.
- Owner: Senior B (engine), Senior D (core). Status: partly resolved (engine part, TD-019 batch): the engine junction helper runs the absolute system `cmd.exe` and refuses paths with `cmd` metacharacters; link tests fail under `CI` when they cannot create a link; `curl_failure_detail` removes remaining absolute path tokens and caps the detail. The core junction helper also runs the absolute `cmd.exe` and fails link skips under `CI`, and a test proves that `analyze` takes the game lock before its write (core TD batch). Still open: the privacy rule for engine `job.log` lines; the NUL-padded `VER` value; (the `analyze` lock test cannot distinguish a lock around the check only from one around check and write; they share one block today).

### TD-027: Oracle harness residual items after EPIC-014

- Area: tests, tooling. Severity: LOW. Created: 2026-11-28.
- Description: snapshot files (`RFSNAP1`) record ranges but not the checkpoint name, so a snapshot cannot be checked against the checkpoint it claims to belong to; the privacy guard tests scan a fixed list of source files rather than the whole crate; the bounded-time hostile-reply tests use a fixed 4 s limit (about four times the exchange deadline), which a heavily loaded CI machine could approach; until `d33e9e3` the feature-gated tests did not run under the workspace commands or CI.
- Impact: weaker self-checks of the developer tooling; no effect on shipped crates.
- Payment condition: before the harness is used by the compatibility lab or the runtime work.
- Owner: Senior E. Status: resolved: snapshot files record and check the checkpoint name (`RFSNAP2`, `ff55432`), the privacy guards scan every source file (`e938e4e`), the hostile-reply limit is derived from the deadlines (`d90eb6e`), reviewed by specialist-compiler. Review residuals closed (reviewed by specialist-compiler): the source walk fails on read errors and on any symlink under `src/`, the scanned files are compared with the modules of `lib.rs`, and the bad-snapshot fixture fails for the intended reason. Walk residuals closed (reviewed by specialist-qa): the walk takes a test-only file-system trait; entry, metadata and read errors, the depth, file-count and file-size bounds (at and over the limit) and symlinks are unit-tested, with an injected symlink case on every platform and real-link cases that skip at runtime only on Windows without the symlink privilege (`5805a3b`). Then (reviewed by specialist-qa): on the pinned toolchain a junction already reports `is_symlink`, so the walk refused it; the walk now also refuses any Windows reparse point, and a real `mklink /J` junction test runs on Windows (`6740771`). Residual: the doc comment of that test still says `is_symlink` is false for a junction; no test covers a reparse point that is not a link.

### TD-028: Settings and scan residual items after EPIC-009

- Area: tests, CLI, contracts. Severity: LOW. Created: 2026-11-28.
- Description: file-symlink handling of the scan is exercised on this Windows host only through injected file types (creating file symlinks needs a privilege), so the real path runs in Linux CI only; the `library-scan` golden pins exactly one `job.progress` line, which a hashing progress more than 100 ms later (a stalled CI machine) would break; only `RF-CFG-003` names the settings file, `RF-CFG-002` from a stored value does not; SDD-000 describes `RF-LIB-006` as an invalid state transition while the core and the scan's `rejected` reason use it for "same serial, different image"; a UNC entry in `paths.library_dirs` is accepted by `config set` and refused only at scan time; the network-gate resolver still treats `network.allow_patch_lookup` as on with only the global switch (SDD-000 9.1 asks for a per-game opt-in; no lookup exists yet); image paths typed for `identify`, `library add` and `analyze` accept UNC and NT-namespace forms, so a user can read an image from a share even with `--offline` (their own choice; `--offline` covers the tool's downloads).
- Impact: test fragility on slow CI; small contract drifts.
- Payment condition: the next CLI or core round; the resolver item before EPIC-011's lookup is implemented.
- Owner: Senior D. Status: open.

### TD-029: Engine path scrubber residual items

- Area: privacy. Severity: LOW. Created: 2026-11-28.
- Description: the curl failure scrubber (`crates/reforgeon-engine/src/prepare.rs`) still leaves some forms: the last component of a Unix path with a space (`/home/John Doe: denied` keeps `Doe`), also when the per-line 2 KiB cut splits such a path; paths glued to letters or digits (`xZ:\x`, `1/home/x`); percent-encoded paths (`Z%3A%5C...`); root-relative Windows paths whose first component is one letter (`\D\x`, kept so that text escapes such as `\n` are not matched), has a space or `$` (`\Program Files\x`, `\Data$\x`), or is followed by `/` (`\Users/x`); a path joined to a URL by `%20`, `^`, `$`, typographic quotes or a single backslash (`https://h/a\Users\x`), or by `:` or `@` before the first `/` of the URL; `[` and `{` do not end a URL before a path (unlike `(`), and one depth counter serves every bracket kind (`https://h/a(b]/home/x` is kept); a URL with an unopened `)` followed by a path is cut there (readability only); `scrub_absolute_paths` drops everything past 2048 bytes per line without a marker (its only production caller marks the cut); a failure to remove the curl scratch is ignored silently; the toolchain extraction scratch sits inside `partial/`.
- Impact: a host path could reach a `job.failed` message only if curl printed it in one of these forms; curl prints manifest-pinned URLs and its own output path, which is replaced exactly first.
- Payment condition: before the real engine pin (EPIC-016).
- Owner: Senior C. Status: partly resolved (reviewed by specialist-security): root-relative `\Data\x` paths are scrubbed; a URL ends before a path after `|`, `,`, `;`, `>`, `<`, `(`, `+`, an unopened `)`, and `:` or `@` past the authority, and the scanner leaves URL mode after a query token; the scrubber bounds its own input per line, so it is linear; the curl scratch is created exclusively under a unique name and removed on every path (`0bbd166`..`326e536`). Then (reviewed by specialist-security): a URL also ends before a path after `*`, a backtick, `!` and an unopened `]` or `}`; a UNC path inside a URL is scrubbed; `\Users/alice/x` and `\Data$\alice` are scrubbed; the doc comments list every URL end; a curl scratch creation failure stays an I/O error (`RF-IO-001`, or `RF-IO-003` on a full disk) (`51cd32a`). Still open: the forms listed above.

### TD-030: Flaky hung-process cancel test

- Area: tests. Severity: LOW. Created: 2026-11-28.
- Description: `crates/reforgeon-engine/tests/cancel.rs`, `cancelling_a_hung_process_tree_stops_the_child_process`, fails now and then with "heartbeat vanished" (2 of 5 local Windows runs during the TD-029 review); the file was not changed by that batch. A likely cause is that the test reads the heartbeat marker while the child is writing it.
- Impact: a red run that is not a product failure; it can hide a real regression behind a retry.
- Payment condition: before v0.2.0 is released.
- Owner: Senior C. Status: resolved (reviewed by specialist-runtime): the fake engine's heartbeat used a truncating write, so a read between the truncate and the write saw an empty marker; it now writes a temporary file and renames it over the marker (`5c82a02`); 0 failures in 75 runs after the fix against 1 in 20 before. Then the heartbeat retries its write and rename up to 10 times, 20 ms apart, before exiting 4 (`9782112`, reviewed by specialist-security). Residual: a lock held longer than about 200 ms still ends the helper, and the cancel test cannot tell that exit from a successful kill.

### TD-031: Large test fixtures allocate real disk space on Windows

- Area: tests. Severity: MEDIUM. Created: 2026-11-28.
- Description: tests that call `set_len` to make "sparse" files allocate real space on NTFS. In `reforgeon-core` three over-cap fixtures of 8 GiB each filled the disk during parallel runs and were cut to the cap plus one byte (`2f200bb`). Then (reviewed by specialist-qa) the disc tests use a wrapping sector source that reports the sector count and counts reads, so no 2 GiB, 703 MiB or 64 MiB file is written; the 2 GiB `identify` test asserts fewer than 64 sectors read instead of a timing; the oversized snapshot test keeps one file of about 64 MiB (the limit is a constant) and removes it at once. Residual: no test opens a real 2 GiB file under the default limits.
- Impact: a full disk during a local or CI run makes unrelated tests fail with `StorageFull`.
- Payment condition: before v0.4.0 is released.
- Owner: Senior A (disc), Senior E (oracle). Status: resolved.

### TD-032: Data directory migration residual items after EPIC-028

- Area: security. Severity: MEDIUM. Created: 2026-11-28.
- Description: found by the security review of EPIC-028 (`b5345ab`).
  - **Prepared engine (MEDIUM). Done by `TASK-568` of EPIC-028.** The migration now sets aside the preparation record of every engine, so that it counts as not prepared and `engine prepare` replaces its directory (SDD-040 section 4.1). An engine folder or record that is a link or cannot be read stops the migration, and the old directory keeps being used. Residual (LOW): a link planted, or a record replaced, between the check and the rename of a record is not detected; a new record equals the old one only if the clock is set back to the same second and nothing else in it changed; while a record cannot be changed, its engine still counts as prepared, and the notice says not to build; after a damaged marker, the notice stays until the user prepares the engine again and deletes the marker by hand. If the last start of the migration dies before its notice is seen, the next build or run still refuses the engine. The tool folders were never checked with a real toolchain; the change does not depend on that. A shared parent directory that other users can write to is not supported (maintainer decision); if it ever is, the first residual becomes HIGH.
  - **Lock file (LOW).** A start that is killed during the migration, or a start that keeps the old directory, can leave an empty `.reforgeon-migration.lock` next to the data directory. It is harmless, and a later migration removes it.
  - **Older versions (LOW).** An older version that is open but idle holds no lock and cannot be detected. If it keeps running after the migration, it can create a new directory under the old name. A program started with the old directory given explicitly does not take the migration lock; only its job locks are detected.
  - **Links and a hung start (LOW).** Links are checked by path just before use. The standard library has no rename that works from an open handle, so someone who can write to the parent directory can still swap an entry between the check and the rename, or between the check and opening the lock file. If another start holds the lock for more than 30 seconds, this start uses the old directory without protection.
  - **Equivalent paths (LOW).** The rewrite of stored paths compares whole components, not equivalent spellings: verbatim prefixes, short 8.3 names, non-ASCII case on Windows, or any case difference on macOS. Those paths stay unchanged and must be added again. A path equal to the old directory gains a trailing separator, and a path with `..` keeps it under the new prefix.
  - **Settings text (LOW).** Rewriting a stored path removes TOML comments and reorders keys, as `config set` already does. The `.bak` file keeps the previous content. Restoring an old `.bak` after the marker is gone brings back old paths.
  - **Unreadable file and power loss (LOW).** A stored file that stays unreadable, corrupt, too large or from a newer schema keeps the marker, so the rename notice appears at every start. The marker is not explicitly synced to disk. Recovery after a killed process is tested, but recovery after power loss is not.
  - **Environment values (LOW, older than EPIC-028).** A value that is not Unicode counts as not set, so an unreadable `REFORGEON_DATA_DIR` falls back to the old variable or to the default directory, which can now be migrated. Relative `LOCALAPPDATA` and `HOME` values are accepted.
- Impact: a build after the migration may fail or use an old path. The LOW items need unusual conditions.
- Payment condition: the prepared engine item before v0.7.0 is released, because that version is the first to migrate. The LOW items before the first release announced publicly.
- Owner: Senior A. Status: open.

### TD-033: Release and rename residual items after EPIC-028

- Area: tooling. Severity: LOW. Created: 2026-11-28.
- Description: found by the release review of EPIC-028.
  - The installer keeps its `AppId` and has no `[InstallDelete]` entry for the two programs under their old names, so an upgrade in place would leave both files. No installer has been published.
  - Two old-names entries are broader than needed: the old variable prefix in `crates/*`, and the old directory name in `crates/reforgeon-core/*`. They go away when version 0.8.0 removes the old environment variables. What to do then with a leftover old offline variable is not decided. The security review recommends an error, so that network access never comes back silently.
  - `REFORGEON_SETTINGS_SNAPSHOT` has no fallback, and the engine fork has not confirmed the name (EPIC-021, O-2).
  - The site documents the program name `reforgeon` before a published version contains it. Publish the site only together with that release.
  - Clippy for Linux cannot check `reforgeon-app` from Windows, because its fontconfig dependency does not cross-compile. Only CI checks it.
- Impact: leftover files after an installer upgrade, or a site that names a program the download does not contain.
- Payment condition: the installer item before the first published installer; the site item at the v0.7.0 release; the others by v0.8.0.
- Owner: Senior E. Status: open.

### TD-034: Launcher design version 2 and launcher start residual items

- Area: docs. Severity: MEDIUM. Created: 2026-11-28.
- Description: found by the reviews of EPIC-030 delivery 1 and of the EPIC-040 plan.
  - MEDIUM: `docs/design/launcher-reforgeon.md` says the Toast is assertive only for danger, but the toast component of that launcher always is.
  - LOW, in the design only: F17 says "Build tools ready" while building is not available; L03 has two "Build a game" buttons and its focus table lists one; L04 shows the library count while loading; L02 has no jobs tray although a tile is building; the sample size for the PlayStation Portable game is impossible for that format; F16 fits only just at 1280x720; the `StageRow` specification does not list its `status` and `glyph` fields; the focus of F14 without a start file is not defined.
  - LOW: the reviewers opened most dark and small exports only at half size, or not at all. Nothing was rendered in a launcher.
  - LOW, planned for EPIC-040: a panic at start-up is silent without a terminal; a name is lost when recovery rebuilds the library index; the `.exe` file has no icon, which would need a new crate; CI and the release workflow do not run the subsystem check.
- Impact: an implementation that follows a wrong detail of the design, or a start-up failure the user cannot see.
- Payment condition: the design items in EPIC-030 delivery 2 and EPIC-025 `TASK-484`; the EPIC-040 items at the review of each delivery.
- Owner: Senior D. Status: open.

### TD-035: Smoke script residual items after TASK-573

- Area: testing. Severity: LOW. Created: 2026-11-29.
- Description: found by the QA and release reviews of `TASK-573` (EPIC-029).
  - **Processes on Linux and macOS.** The script ends the descendants that it finds with `ps`. It does not find one that left the tree before the script looked, so a game that a program left behind when it ended by itself keeps running. Between the snapshot and the signal, a process id can in theory be reused by another process. Reading the parent of each process again just before the signal would make this less likely. On Windows, a job object ends the whole tree.
  - **Real program.** The tests use a synthetic program. They do not prove how the real command line and the game end, or what happens to their lock files and process id files after they are ended by force. `TASK-574` observes the real run.
  - **Letter case on macOS.** The check for the real data folder under another letter case relies on `samefile`. It was not tested on a macOS disk before the first CI run.
  - **CI job.** The job does not check how many tests were skipped. Its time on macOS was not measured before the first CI run. The tests take about one minute on a free Windows machine and up to four minutes on a busy one.
  - **Python name.** The Python tasks of the Taskfile call `python`, which some Linux and macOS systems do not have. This is older than `TASK-573` and also affects `old-names` and `release-check`.
- Impact: after a smoke run on Linux or macOS, a game can keep running and must be closed by hand. `task check` can stop on a system that has no `python` command.
- Payment condition: the process items before the smoke script is used on Linux or macOS with a real title. The others when that part of the tooling changes next.
- Owner: Senior C (script), Senior E (CI and Taskfile). Status: open.

### TD-036: Run options residual items after the first part of TASK-572

- Area: engine. Severity: MEDIUM. Created: 2026-11-29.
- Description: found by the runtime review of `TASK-571` and of the first part of `TASK-572` (EPIC-029). The facts about the runner come from reading its pinned source. They were not observed in a run.
  - **Metal on macOS (MEDIUM).** The engine half refuses the `metal` back end, but the runner chooses the graphics API itself on macOS. A future macOS user with `metal` saved could not start a game. The likely change is to pass nothing to the runner for `metal` there. No macOS build of a game exists yet.
  - **Other back ends per system (LOW).** The engine half does not refuse `dx12` outside Windows or `vulkan` on macOS. Today only the settings check of the core does.
  - **Back end on real hardware (LOW).** The choice between Vulkan and DirectX 12 reaches the runner as `PS2_GPU_BACKEND` (tests with a fake runner). That the real runner starts with each back end was not observed, and `config` keeps its "not yet applied" mark until the core part of `TASK-572` lands.
  - **Typed back end (LOW, owner decision).** `ProcessSpec::gpu_backend` is a public field of type `Option<&'static str>`, so any static string can be put in it; `command()` now accepts only `dx12` and `vulkan`. A small public enum would make a wrong value impossible to write, but it adds a public type to the crate.
  - **Public contract (LOW, owner decision).** The new field changes `ProcessSpec` and the length of `ALLOWED_ENV` (14 to 15). Nothing outside the crate builds a `ProcessSpec` today.
  - **Scale (LOW).** The runner limits the scale to 4, but the settings allow up to 8. The source also suggests that a negative value can end up as 4. The core part of `TASK-572` decides which values are accepted.
  - **Real runner (LOW).** The tests use a fake runner, so they do not prove that the real one starts in full screen. `TASK-574` can observe it.
- Impact: a saved `metal` choice would stop a future macOS game from starting, and some choices have no effect or less effect than the setting says.
- Payment condition: the Metal item before the first macOS build of a game. The back end and scale items with the remaining parts of `TASK-572`. The per-system item when Linux or macOS builds of games are added. The real runner item with `TASK-574`.
- Owner: Senior C (engine), Senior A (core). Status: open.

### TD-037: Launcher start-up residual items after EPIC-040 delivery 1

- Area: ui. Severity: LOW. Created: 2026-11-29.
- Description: found by the UI, security and release reviews of `TASK-840` to `TASK-843`. None of these items was observed on a real desktop. Note of 2026-12-22: they describe the launcher before its rebuild in GPUI Kit (ADR-0020) and were not re-checked.
  - **Event loop failure.** After the event loop fails, the error window runs in the same process and may fail too. The main window is not hidden first, so closing the error window may not end the process.
  - **Migration before a failure.** If the data directory is renamed and the core then cannot open, the error window does not mention the rename.
  - **Error window.** It has no gamepad input. It does not use the saved theme, and its button animation ignores the reduced motion option. The error code cannot be selected or copied.
  - **Icon.** Windows scales the 512-pixel icon down, so it may look rough at small sizes. The `.exe` file has no icon of its own. The brand files have no licence statement of their own, and the effect of the icon on the program size was not measured.
  - **Screen readers.** A notice that is already on the screen when the window opens may not be read aloud.
  - **Hidden-window guard.** It reads the source code. It does not see processes started by dependencies or code made by macros, and it does not check which `Command` a `creation_flags` call belongs to. Any new way to open links or files needs its own review, including `TASK-480`.
  - **Error file.** In a temporary directory shared with other users, something that cannot be replaced can block the fixed name, and the message is then not saved. The file has the default permissions, so with a permissive umask another user could change the message. If a start is killed before the rename, a temporary file with the fixed text stays, and a later start with the same process id may then fail to save its message. No link is followed.
  - **Panics.** Other panics at start-up are silent in a release build.
  - **Notices.** Older than EPIC-040: the controller adds the detail of a core error to its notices. A search found no detail that holds a path, but that does not prove that none does.
  - **Output in Windows shells.** PowerShell and `cmd` do not wait for a graphical program. In a PowerShell test with the output redirected to a file, the output and the exit code of `reforgeon-app.exe --version` were lost. A script that needs them must use Bash, Python or `Start-Process -Wait` with redirected output.
  - **Release tools.** `check_version.py` does not check the exit code of `--version`. D-4 of plan 017 still says that the content check reads 16 bytes of each program. It now reads 4 KiB.
- Impact: on some systems a start-up failure can stay invisible. The other items need unusual conditions or affect only appearance, accessibility or tools.
- Payment condition: the graphics item and the event loop item before the first release announced publicly. The process guard item in `TASK-480`. The icon items after `TASK-852`. The others when that code or document changes next.
- Owner: Senior D (launcher), Senior E (release tools). Status: open.

### TD-038: Engine reset of the migration, residual items after TASK-568

- Area: engine. Severity: LOW. Created: 2026-11-29.
- Description: found by the runtime review of `TASK-568` and the reviews of its manual check. The residual risks of the migration code itself are in TD-032.
  - **Run without a record.** The engine crate has tests that a missing preparation record blocks `build` and `verify`, but none for `run`. They use the same check.
  - **A directory in place of the record.** If `.reforge-prepared.json` is a directory, reading the engine status fails, so `engine prepare` cannot repair that engine. Normal use cannot cause this.
  - **Engines that share 12 digits.** The check that two engine commits do not share the first 12 digits reads the record, so it cannot detect this after the record is set aside. Today only one commit is pinned.
  - **Smoke document.** `docs/engine/smoke-without-disc.md` does not say that the engine must be prepared again after the migration. Its manual steps do not check the record.
  - **Launcher.** The launcher has no button to prepare the engine, so after the migration this is done on the command line. If the user misses the notice, they learn about it only when a build or a run is refused, or from the engine status.
  - **Manual check.** Its blocks were tested with fake programs and synthetic folders, not with the real programs or data. These points can stop it without a real problem. Nothing is deleted when this happens:
    - the check for user files in the engine folders also counts folders named `states`, `reports` or `logs` among the tools that the engine's scripts install;
    - after the window is closed and the check is resumed, steps 6 and 9 stop if the engine was already prepared again.
  - **Old runners and going back.** It was not observed on real data that a game built before the migration still starts, or that the steps for going back work.
- Impact: a manual check that stops for a harmless reason, or a user who learns late that the engine has to be prepared again.
- Payment condition: the smoke document and the launcher button with the simple build flow (EPIC-025). The others when the engine preparation or the manual check changes next. The last item with `TASK-567`, if the data allows it.
- Owner: Senior C (engine), Senior A (core), Senior D (launcher). Status: open.

### TD-039: Launcher errors and notice, residual items after BUG-014

- Area: ui. Severity: MEDIUM. Created: 2026-11-29.
- Description: found by the QA and UI reviews of `BUG-014` and of the launcher notice of `TASK-568`. The sizes come from the testing backend, which does not use the real font. Nobody has checked this on a real display, with a gamepad or with a screen reader.
  - **Long notice (MEDIUM).** In the smallest window, a long start-up notice covers most of the content until the user closes it with Escape or Dismiss. A shorter sentence for the engine would help, but that text is in the core.
  - **Silent errors (LOW).** If the settings cannot be read, the launcher starts with default values, and the engine screen shows downloads as off. Neither case shows an error. The calls that read the last build, the identity and the presence of the image return no error, so a file that cannot be read can look like a missing image.
  - **Other notices (LOW).** The error line of a game never shows the detail of a core error. Other notices still can (see TD-037).
  - **Height limit of the notice (LOW).** No test fails without the height limit of the notice box, because with the test fonts the longest text still fits in the window. The limit keeps a margin, and longer text scrolls.
- Impact: an error that the user does not see, or a notice that covers the content until it is closed.
- Payment condition: the long notice with EPIC-030 delivery 2, or earlier if `TASK-852` shows a problem. The silent errors before the first release announced publicly. The others when that code changes next.
- Owner: Senior D (launcher), Senior A (text in the core). Status: open.

### TD-040: Stored files, residual items after BUG-015 and BUG-016

- Area: core. Severity: MEDIUM. Created: 2026-11-29.
- Description: found by the security review of `BUG-015` and `BUG-016`. The review searched the core code for reads and checks whose failure is taken for a missing or corrupt file, and read the results that could lead to a write or a deletion. That does not prove that no other case exists.
  - **Crash during index recovery (MEDIUM).** A crash between moving a corrupt `library.json` aside and writing its replacement leaves no index. The same happens if the write fails and the old file cannot be put back. The next start begins an empty library, although the moved file and the identity files are still on disk. A fix needs a rule for a missing index when game folders exist.
  - **Rebuilt level (LOW).** A rebuilt entry gets C1 instead of C2 when its analysis cannot be read. The analysis can be run again.
  - **Identify cache (LOW).** A cache that cannot be read is written again without its other entries, so those images are hashed again. Removing a hash from such a cache can leave the old hash in it.
  - **Failed checks (LOW).** In `patches/store.rs`, a failed look at the identity file counts as no identity. When the card cannot be looked at, the backup before a run is skipped without a warning. When the migration marker cannot be looked at, that start skips the rest of the migration, but the marker stays.
  - **Broken settings link (LOW).** A settings file that is a broken link now gives an error. If it is there during the migration, the step that updates its paths stays open.
  - **Blocking open on Unix (LOW).** `saves/paths.rs` can still wait on a FIFO that is swapped in between two checks. So can the capped read on Unix targets for which no release is made.
  - **Lost batch count (LOW).** If the writer of the in-game settings panics, its whole batch is counted as one lost change. D-18 still allows a failed batch to be dropped and reported.
  - **First index migration (LOW).** No schema migration of `library.json` exists today. The first one must take the library lock.
- Impact: after a crash at one exact point, the library looks empty, although its data can still be found. The other items repeat work, skip a backup without a warning, or need unusual conditions.
- Payment condition: the crash item before the first release announced publicly. The skipped backup when that code changes next, or earlier if a real case is reported. The index migration item with the first index migration. The others when that code changes next.
- Owner: Senior A. Status: open.

### TD-041: Output folder and space check, residual items after TASK-472 and TASK-473

- Area: core. Severity: LOW. Created: 2026-11-29.
- Description: found by the reviews of `TASK-472` and `TASK-473`. No real share, second drive or disk quota was used in these reviews.
  - **Names on macOS.** The file system of macOS can treat two different spellings as the same name, and the choice of the output name may not see that. `TASK-474` must also look at the exact path before it uses it, with a test on macOS.
  - **OneDrive variable.** The folder that the OneDrive environment variable names is resolved before it is screened. If the variable names a network share, the check could contact that share.
  - **Offline share behind a junction.** This case can give a different error. A person checks it in `TASK-489`.
  - **Older launcher.** An older launcher may not be able to read a settings file that has the new setting for the output folder.
  - **Two drives.** One space check measures one volume. Nothing yet compares the space of the data folder and the output folder when they are on different drives. That check is needed before `TASK-477` and the low-space screens.
- Impact: in unusual setups, a confusing error, a name conflict found late, or contact with a network share. Going back to an older launcher may need a change to the settings file.
- Payment condition: the macOS item with `TASK-474`, the two drives with `TASK-477`, the junction with `TASK-489`. The OneDrive item before the first release announced publicly. The older launcher item when the settings format changes next.
- Owner: Senior A. Status: open.

### TD-042: Launcher components, residual items of EPIC-030 delivery 2

- Area: ui. Severity: LOW. Created: 2026-11-29.
- Description: found by the reviews of the components of delivery 2. The tests use a testing backend. Nobody has looked at the components in a real window. Note of 2026-12-22: these components belonged to the launcher before its rebuild in GPUI Kit (ADR-0020).
  - **Logo.** The logo of `TASK-603` is not in these components. Section 7.2 of the design puts it in that task, and the window that shows it belongs to `TASK-482`. `TASK-603` is not complete.
  - **Parts with no task.** No task covers the header row of the list, the filter tabs with counts, the loading placeholders and the tray.
  - **Icon shapes.** Nobody has checked the shapes of the new icons by eye.
  - **Where the enums are.** The enums of the components are in the component files, not in a shared types file. Two properties, on `Notice` and `Disclosure`, have names that are different from the first proposal.
- Impact: screens that need these parts cannot be finished, and a wrong shape may be seen late.
- Payment condition: the logo before `TASK-603` is complete. Give the parts with no task to a task before the screens that need them. A person checks the icon shapes with the pictures of `TASK-604`. The enums when that code changes next.
- Owner: Senior D. Status: open.

### TD-043: Residual items of the last v0.8.0 integrations

- Area: app, core, engine, docs, tests. Severity: MEDIUM. Created: 2026-11-29.
- Description: found by the reviews of `TASK-485`, `TASK-572`, `BUG-018` and `BUG-021`. No real window, game, second operating system, network share or cloud drive was used in these reviews.
  - **File browser, paths (MEDIUM).** A drive letter can lead to a network or substituted drive. A file can be swapped between the last check of the browser and the moment when the core opens the image again. D-068 does not cover this. A cloud file that shows none of the checked Windows attributes can be listed. No decision accepts these risks.
  - **File browser, messages (LOW).** A folder that has only links or online-only files says that there is nothing to choose, and a folder behind a link says that it cannot be opened. Neither gives the reason. If the worker cannot start, or one read never ends, the browser stays on Loading until the launcher restarts. The texts of the browser are not in section 6 of the launcher design, and `folder.notlocal` suggests that a drive letter is always a drive of this computer.
  - **Logo (release check).** The launcher does not show the logo, but the interface code of that time exports the gallery that uses it, and the build embeds files. The origin and rights of the logo are not recorded. Check the release program before it is published.
  - **Engine folders (MEDIUM).** `BUG-018` stays open. A folder can be swapped between a check and a move or removal. Some other removals and writes in the data folder do not check for links. `verify` and the status check accept a linked `downloads` folder, and the drift marker can be written through a link. No decision accepts the swap.
  - **Network use of set-up scripts (MEDIUM).** The archive checks do not prove that a script makes no request, even in offline mode and with every archive correct. In the terminal, an offline preparation that has every archive still starts the scripts. The Prepare button needs the refusal of its contract before it can ship.
  - **Compatibility levels (LOW).** A build can raise the stored level to C3 without reading the stored analysis. A stored C2 stays until the next report or index rebuild. The report does not check the game identifier or schema version of the analysis, as the rebuild does, and it says that a file that cannot be read is missing. SDD-040 does not say what happens with a word count that cannot be used, and other block names in SDD-000 section 11.4 differ from SDD-020.
  - **Run options (LOW).** On macOS, `metal` can start a run job before the engine refuses it. The error returned by `JobHandle::wait()` still has exit code 21 for a run stopped at a limit, although no real run can reach that error yet. The comment on `RunOptions`, `f1-menu.md`, plans 009, 021 and 025, and the threat model describe older behaviour.
  - **Entry point (LOW).** The analysis accepts an entry point in a segment that has only 1 to 3 file bytes, if another segment has words.
  - **Serials in tests (LOW).** Some new and older tests and goldens use serials of real titles as sample identifiers. New tests must use invented serials. Replace the others in one planned change.
- Impact: a path can contact the network or change after its check, data in another folder can be moved or removed if a program that can write in the engine folder swaps a folder, and some levels or messages can be wrong until the next check.
- Payment condition: the logo check before v0.8.0 is published. The refusal of offline preparation before the Prepare button. The file browser paths, the engine folder swaps and the network use of scripts before the first release announced publicly, with a decision of the maintainer for each risk that stays. The others when that code or document changes next.
- Owner: Senior A (core), Senior C (engine) and Senior D (app). Status: open.

## How to use this register

1. Add an entry when you leave a known gap; a task that creates debt is not done until the entry exists.
2. Review the register at every epic Done check and every release Ready check (see [definition of ready and done](definition-of-ready-done.md)).
3. Mark an entry `resolved` with the commit; do not delete it.
