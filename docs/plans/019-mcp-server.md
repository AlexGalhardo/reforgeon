# EPIC-019: MCP server

## Summary

- A new crate `reforgeon-mcp` (library and the binary `reforgeon-mcp`) that serves the Model Context Protocol over standard input and output only, as a thin wrapper over the same `reforgeon_core::Core` that the command line uses. It adds no capability the CLI lacks (`ADR-0009`, `FR-MCP-001`).
- Read-only tools are listed by default (library list and show, engine status, config get and list, doctor, identify, analyze, report). Mutating tools (library add, build, run, config set and unset) appear only when the user starts the server with `--allow-mutating`. The one destructive tool, `library_remove`, needs a second, separate flag `--allow-destructive`, which `--allow-mutating` does not cover, and an explicit confirmation argument (owner decision of 2026-11-28, former Q-2).
- Every response passes one output filter that removes path keys, replaces every path-like substring and the user and host names, strips control and invisible characters and caps string lengths, so the server returns metadata only (`FR-MCP-004`, `ADR-0004`).
- The protocol is implemented with the `rmcp` crate, approved by the owner (decision D-038, to be used after the GUI). Version `3.12.0`, published 2026-11-26, checked on crates.io on 2026-11-28, licence Apache-2.0. It needs an asynchronous runtime, so `tokio` `1.54.1` is a second direct dependency, approved by the owner on 2026-11-28 with `default-features = false` and minimal features (former Q-1). Section 6.2 is the dependency review. The root `Cargo.toml` is not edited (the workspace members are `crates/*`).
- Sixteen tasks (`TASK-350` to `TASK-365`), one commit each. All test data is synthetic and built in test code; no network is used by the server or the tests.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-019` |
| Name | MCP server |
| Phase | 6 Modding and Extensions |
| Milestone | Phase 6 |
| Priority | P3 |
| Size | L (up to 1 week; larger than the former estimate M because of the dependency review, the output filter and the contract suites) |
| Owner role | Senior, Rust systems (protocol, hostile-input handling) |
| Status | `TODO` (detailed plan; not scheduled before the GUI, D-038) |
| Depends on | `EPIC-005`, `EPIC-007` (integrated); `EPIC-006` (report job, integrated); `rmcp` and `tokio` approved by the owner (D-038; `tokio` on 2026-11-28, section 6.2); for the tool `library_add` only, `EPIC-011` (the shared function `reforgeon_core::screen_user_path`, see D-8) |
| Crates touched | `crates/reforgeon-mcp/` (new), plus the narrow edits to `reforgeon-core` and `reforgeon-cli` listed in section 5.3 |
| Branch | `epic/019-mcp-server` from the active release branch |
| Target release | Not assigned (after the GUI gate) |
| Wave | Phase 6 |
| Task identifier block | `TASK-350` to `TASK-369` (sixteen used: `TASK-350` to `TASK-365`) |

## 2. Objective

After this epic a user can add `reforgeon-mcp --data-dir <dir>` to an MCP client (an agent or an editor) and the client can list the library, show a game, read settings and the engine status, run the doctor, identify and analyze a library game and read its compatibility report, each through a tool whose result has the same JSON shape and error codes as the matching `reforgeon ... --json` command. With `--allow-mutating` the client can also add a game, build, run and change the settings of an explicit allow-list, with `--allow-destructive` as well it can remove a game, and it can always cancel its own jobs, with progress notifications and with cancellation of a call ending the job. The server speaks only over standard input and output, opens no socket, makes no outgoing connection and never returns a host path, a user name, game content, disassembly, generated code or a secret.

## 3. Value

Agents and scripting tools get a safe, typed interface to the platform without parsing command-line output, and the privacy rule of `ADR-0004` stays enforced in one place. It closes `FR-MCP-001` to `FR-MCP-008` and `NFR-SEC-008`, and it is the "MCP server is a thin wrapper over the same core API" exit criterion of phase 6.

## 4. Requirements covered

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-MCP-001` | One tool table; each tool names its core operation; a contract test fails on a tool with no counterpart and on a counterpart with no tool where the CLI has one (`TASK-352`, `TASK-363`) | `ADR-0009` | SDD-050, SDD-040 |
| `FR-MCP-002` | Standard input and output only. The optional network transport is not offered (the requirement says "if"); a test proves the binary has no listen option and the crate no socket type (`TASK-361`) | `ADR-0009` | SDD-050 |
| `FR-MCP-003` | Default tool list is read-only; mutating tools only with `--allow-mutating`; the destructive `library_remove` only with `--allow-destructive` as well (`TASK-352`, `TASK-359`, `TASK-360`) | `ADR-0009` | SDD-050 |
| `FR-MCP-004` | One output filter and a contract test over every tool (`TASK-353`, `TASK-362`) | `ADR-0004`, `ADR-0009` | SDD-050, SDD-040 |
| `FR-MCP-005` | No network crate, no socket type, no outgoing connection; offline mode forwarded to the core (`TASK-350`, `TASK-361`). The "network capture" of the acceptance text is replaced by a dependency-tree and source check plus a session test, because a capture needs an environment the repository does not have (D-11) | `ADR-0009` | SDD-050 |
| `FR-MCP-006` | Request size cap, rate cap, cancellation of a call ends the job as `cancelled` (`TASK-354`, `TASK-358`, `TASK-364`) | `ADR-0009` | SDD-050, SDD-040 |
| `FR-MCP-007` | Same shapes, codes and event names; a shared schema suite validates CLI and MCP outputs against one set of schemas (`TASK-351`, `TASK-363`) | `ADR-0009` | SDD-050, SDD-000 |
| `FR-MCP-008` | Job events are a resource `reforgeon://jobs/<job_id>/events` (`TASK-358`) | `ADR-0009` | SDD-050 |
| `NFR-SEC-008` | Dependency review, no `unsafe` in the crate, supply-chain checks (`TASK-350`) | `ADR-0001`, `ADR-0006` | SDD-050 |

## 5. Scope and out of scope

### 5.1 In scope

- The crate skeleton, the dependency review and the exact pins (`TASK-350`).
- Moving the JSON documents that both interfaces return into `reforgeon-core` so the CLI and the server share one builder (`TASK-351`).
- The tool table, the output filter, the transport limits, the handler, the read-only tools, the job tools and the resource (`TASK-352` to `TASK-358`).
- The mutating gate and the mutating tools (`TASK-359`, `TASK-360`).
- The network-free proof, the privacy contract, the CLI and MCP schema suite, the limits and cancellation tests, the stdio end-to-end test and the hostile-request corpus (`TASK-361` to `TASK-365`).

### 5.2 Out of scope

| Id | Item | Why | What unblocks it |
| --- | --- | --- | --- |
| B-1 | A network transport (streamable HTTP) | `FR-MCP-002` makes it optional, it needs authentication, a loopback bind and many more dependencies, and the owner approved the standard-input transport | A maintainer decision and a new epic |
| B-2 | Tools that the CLI lacks | `ADR-0009`; the server adds no capability | A CLI command first |
| B-3 | The save, patch, mod and cheat tools | Those commands are `EPIC-010`, `EPIC-011` and `EPIC-012` and are not integrated; each adds its tools in its own later task (the tool table is built to accept rows) | The integration of each epic |
| B-4 | Tools that accept an arbitrary host path other than `library_add` | An agent must not be able to point the server at any file of the machine; see D-5 | Not planned |
| B-5 | Prompts, sampling, elicitation and roots of the MCP specification | Not needed by any `FR-MCP` requirement; each is a larger attack surface | Not scheduled |
| B-6 | Authentication and per-client identity | There is exactly one client, the process that started the server over a pipe | Only with B-1 |
| B-7 | Distribution of the binary in the installer | `EPIC-017` | `EPIC-017` |

### 5.3 File scope

The senior may edit exactly:

- `crates/reforgeon-mcp/` (new: `Cargo.toml`, `src/`, `tests/`)
- `crates/reforgeon-core/src/documents.rs` (new), `crates/reforgeon-core/src/lib.rs` (module declaration and re-exports only), and `crates/reforgeon-core/tests/documents.rs` (new), only for `TASK-351`
- `crates/reforgeon-cli/src/core_backend.rs` (call sites of the moved builders only) and `crates/reforgeon-cli/tests/` (a schema test, `TASK-363`), only for `TASK-351` and `TASK-363`
- `crates/reforgeon-mcp/Cargo.toml` is the only manifest edited; `Cargo.lock` is changed by `cargo` when `rmcp` and `tokio` are added and the hand-off lists the packages added.

Shared files: the root `Cargo.toml` is never edited. `deny.toml`, `THIRD_PARTY_NOTICES.md`, `docs/` and the SDDs are read-only; the orchestrator applies the proposals of the hand-off (section 6.1). A change outside this scope is a stop condition.

## 6. Design

### 6.1 Additions to the shared definitions (proposals, applied by the orchestrator)

- SDD-050 gains a section "MCP server" (no SDD describes it today; SDD-000 section on the crate map names `reforgeon-mcp` only). It records the tool catalogue (6.4), the rules of 6.5 and the two error codes below.
- New area `MCP` and two rows for SDD-000 section 8.1 (and `ERROR_TABLE`, in the same commit as `TASK-352`, because the test `error_table_matches_sdd_registry` compares the two and asserts the row count; the expected count is the count at the branch point plus 2):

| Code | Meaning | Exit |
| --- | --- | --- |
| `RF-MCP-001` | A tool or an argument is not enabled in this session (a mutating tool without `--allow-mutating`, `library_remove` without `--allow-destructive`, a configuration key outside the allow-list of D-13, a job tool for a job this session did not start) | 2 |
| `RF-MCP-002` | The request was refused by a transport limit (size, nesting, rate or concurrent jobs) | 2 |

The exit column is required by the registry; the server is a long-running process and a tool failure never ends it, so the value is used only by tests and by the CLI's `help codes`. Confirmation failures reuse `RF-CFG-004` (invalid arguments); everything else reuses the existing codes unchanged (`FR-MCP-007`).

- A setting is not added. The user turns mutating tools on per server process with the flag `--allow-mutating`, and the destructive tool with the separate flag `--allow-destructive`, in the client's server configuration (D-4, D-14); a persistent key could be flipped by the very agent it guards.

### 6.2 Dependency review

The dependency rules (`.agents/rules/dependencies.md`) allow neither crate; the owner approved `rmcp` (D-038). The review below is the record that rule asks for, and `TASK-350` verifies each line against the lock file.

| Item | Finding (checked on crates.io on 2026-11-28) |
| --- | --- |
| Crate | `rmcp` `3.12.0`, published 2026-11-26, the latest stable release (no pre-release is used); repository `modelcontextprotocol/rust-sdk` (the official MCP Rust SDK) |
| Licence | Apache-2.0, in the `deny.toml` allow-list and compatible with the project licence (`AGPL-3.0-or-later`, ADR-0021); no copyleft |
| Minimum Rust | 1.88; the workspace uses 1.100.1 |
| Maintenance | Frequent releases (8 in the last 8 weeks), very high download count |
| Features used | `default-features = false`, `features = ["server", "transport-io"]`. The default set also enables `macros`, `chrono` and `base64`; the tool table is written by hand (D-2), so the macros are not needed. `server` pulls `schemars`, which only describes tool inputs |
| Features never enabled | `auth`, `reqwest`, `client`, `transport-streamable-http-*`, `server-side-http`, `transport-child-process`, `skills-fs`, `elicitation`, `request-state`. Each of these brings an HTTP client or server, a TLS stack or file-system access that this epic must not have |
| Direct runtime dependencies of the chosen features | `tokio` (see the next row), `tokio-util` (`codec`), `futures`, `serde`, `serde_json`, `schemars`, `thiserror`, `sha2`, `indexmap`, `percent-encoding`, `pin-project-lite`, `tracing`, `unicode-general-category`, `jiff`, `libc`, `uuid`, `pastey`. Every one is checked by `cargo deny` for licence and registry; the hand-off lists the packages added to `Cargo.lock` |
| Second direct dependency | `tokio` `1.54.1` (MIT), needed to build the runtime that `rmcp` requires; approved by the owner on 2026-11-28. Declared with `default-features = false` and only `rt`, `io-std`, `io-util`, `sync`, `time`. `rt-multi-thread` is not enabled: a current-thread runtime plus `spawn_blocking` is enough because the core is synchronous. Recorded fact: `rmcp` itself enables the `tokio` features `macros` and `net` (besides `sync`, `rt`, `time`, `io-std`, `io-util`), and Cargo unifies features, so both are active whatever this crate declares; `net` is what brings `mio` and `socket2` (D-11) |
| Measured graph | Probe of 2026-11-28 in a scratch crate outside the repository with exactly the two declarations above (`cargo tree -e normal --prefix none`): 65 third-party packages, 32 of them new against the workspace `Cargo.lock` of `release/v0.4.0` (`const-oid`, `dyn-clone`, `futures`, `futures-channel`, `futures-executor`, `futures-io`, `futures-macro`, `futures-sink`, `jiff`, `jiff-core`, `mio`, `pastey`, `percent-encoding`, `ref-cast`, `ref-cast-impl`, `rmcp`, `schemars`, `schemars_derive`, `serde_derive_internals`, `socket2`, `thiserror`, `thiserror-impl`, `tinyvec`, `tokio`, `tokio-macros`, `tokio-util`, `tracing`, `tracing-attributes`, `tracing-core`, `unicode-general-category`, `unicode-normalization`, `uuid`). Every licence expression is satisfiable from the `deny.toml` allow-list. None of the HTTP or TLS packages of D-11 is present; `mio` and `socket2` are. `TASK-350` re-measures at the branch point and the hand-off states any difference |
| `unsafe` | `unsafe_code = "forbid"` applies to this workspace's crates, not to dependencies. `tokio`, `libc` and others contain `unsafe`; the review records it as accepted for a protocol runtime and the hand-off says so. No `unsafe` is added to `reforgeon-mcp` (`ADR-0006`) |
| Build scripts and network | Some transitive crates have build scripts (for example `libc`). None reaches the network; a task check lists them |
| Alternative considered | An own minimal JSON-RPC implementation (about 600 lines, no runtime). Rejected by the owner's approval of the SDK; it stays the documented fallback if the review in `TASK-350` finds a licence or `deny` failure that cannot be resolved (stop condition) |

### 6.3 Modules

`crates/reforgeon-mcp/src/`:

- `lib.rs` (public entry `serve`, options) and `main.rs` (argument parsing for `--data-dir`, `--offline`, `--allow-mutating`, `--allow-destructive`, `--help`, `--version`; nothing else).
- `tools.rs`: the tool table (name, description, input schema as `serde_json::Value`, `ToolGroup`, `CoreOp` identifier of the operation it calls) and the settable-key allow-list `MCP_SETTABLE_KEYS` (D-13).
- `redact.rs`: the output filter (6.5, D-6).
- `limits.rs`: the bounded line reader, the nesting-depth check, the rate limiter and the concurrent-job cap.
- `handler.rs`: the protocol handler (initialize, tools list and call, resources list and read, cancellation notice), which only maps a call to a `Session` method.
- `session.rs`: `Session` owns the `Core`, the allow-mutating flag, the list of jobs this session started and the event ring buffer; every tool is one method returning `serde_json::Value`.
- `jobs.rs`: the job runner (start, forward progress, wait, cancel) and the bounded event buffer behind the resource.
- `errors.rs`: `CoreError` to the CLI-shaped error object `{ code, message, hint }`.

### 6.4 Tool catalogue

Names are lower-case with underscores. The "CLI equivalent" column is the contract of `FR-MCP-001`.

| Tool | Group | CLI equivalent | Arguments | Result |
| --- | --- | --- | --- | --- |
| `library_list` | read | `library list` | none | The CLI document (`games`) |
| `library_show` | read | `library show` | `game` (GameId) | The CLI document, filtered (D-6) |
| `engine_status` | read | `engine status` | none | The CLI document |
| `config_get` | read | `config get` | `key`, optional `game` | The resolved value with its source |
| `config_list` | read | `config list` | optional `game` | The entries |
| `doctor` | read | `doctor` | none | The checks, failures and warnings of the CLI document |
| `identify` | read | `identify` | `game` (GameId of a library game) | The `result` of the terminal event, plus `job_id` and the first events |
| `analyze` | read | `analyze` | `game` (GameId) | As `identify` |
| `report` | read | `report` | `game` (GameId) | As `identify` |
| `job_cancel` | read | none (Ctrl-C of a job) | `job_id` | `{ job_id, cancel_requested }`; only for a job this session started, else `RF-MCP-001` |
| `library_add` | mutating | `library add` | `image` (host path, screened) | As `identify` (the job result) |
| `library_remove` | destructive | `library remove` | `game`, `confirm` (must equal `game`) | `{ removed }` |
| `build` | mutating | `build` | `game`, optional `jobs`, `rounds`, `frames`, `explore` | As `identify` |
| `run` | mutating | `run` | `game`, optional `build` | As `identify` |
| `config_set` | mutating | `config set` | `key`, `value`, optional `game` | The resolved value; a key outside `MCP_SETTABLE_KEYS` (D-13) is refused with `RF-MCP-001` before `value` is parsed |
| `config_unset` | mutating | `config unset` | `key`, optional `game`; same key rule | The resolved value |

Groups: `read` tools are always listed; `mutating` tools only with `--allow-mutating`; the `destructive` tool only with both `--allow-mutating` and `--allow-destructive` (D-14).

The resource `reforgeon://jobs/<job_id>/events` (D-9) returns the retained events of a job of this session as JSON Lines text. The `job_id` is validated against the `JobId` shape before any lookup.

`identify`, `analyze` and `report` accept a library game only, unlike the CLI that also accepts an image path: an agent must not be able to make the server read an arbitrary file of the machine (D-5). The tools are "read-only" in the sense of `FR-MCP-003`: they change no library entry, setting or user data; `analyze` may write the derived `analysis.json` cache exactly as the CLI does.

### 6.5 Rules

- Output filter (D-6), applied to every result, event, progress notification, error message, hint, detail and resource body, to keys as well as to string values. The rules, applied to every string in the order 7, 2, 3, 4, 5:
  - (1) A fixed allow-list of keys per tool is not kept (the shapes come from the core and would drift); instead the filter walks the JSON value and applies the deny rules below.
  - (2) The keys `image_path`, `path`, `dir`, `home`, `user`, `username` and `host` are removed wherever they appear.
  - (3) Path-like substrings, not only whole values. First every occurrence of the data directory text (either separator, case-insensitive on Windows) is replaced by the relative form. Then the string is scanned for a token that starts at the start of the string or after a space, a quote (`"`, `'`, `` ` ``), `(`, `=` or `:`, and begins with a drive form (`X:\` or `X:/` for an ASCII letter `X`), a UNC or device form (`\\`, `//`, `//?/`, `\??\`), a home form (`~/` or `~\`), or a rooted form with at least two segments (`/seg/seg` or `\seg\seg`). Each such token, up to the next quote, `<`, `>`, `|`, line break or the end of the string (spaces included, so `C:\Program Files\x` is replaced whole), is replaced by `<path>`. Over-redaction of ordinary text is accepted.
  - (4) The current user name and the host name, read once at startup, are replaced by `<user>` and `<host>` wherever they occur as a whole word, case-insensitively.
  - (5) Length caps after redaction: the engine-sourced fields `detail` and `hint` (of an error object and of a `job.failed` event) are cut to 256 characters; any other string to 4 096 characters. A cut falls on a character boundary and appends `...`.
  - (6) A value that cannot be filtered (not JSON) is never returned.
  - (7) Control and invisible characters, applied first: every character of general category `Cc` is replaced by one space; every character of category `Cf`, the tag block U+E0000 to U+E007F, the bidirectional controls (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), the zero-width characters (U+200B to U+200D, U+2060, U+FEFF), the variation selectors U+FE00 to U+FE0F and U+E0100 to U+E01EF, and every other character of the CLI's invisible set is removed. The set reuses the approach and table of the CLI's `human::sanitize` (commit `c312d28` and later), re-implemented in `redact.rs` because the crate does not depend on `reforgeon-cli`, and extended with the variation selectors, which the terminal output keeps: the reader here is a language model, for which these characters can carry hidden instructions. They are removed rather than escaped as `\u{...}`, and before the path scan, so an inserted invisible character cannot split a path token and hide it from rule 3.
  - The filter runs after the tool builds its result and before it is serialised, and is the only code that serialises a response (a function that takes a `serde_json::Value`, so a tool cannot bypass it). The one exception is the JSON-RPC request `id`, which the protocol echoes unchanged; it is the client's own value and is bounded by the request size cap.
- Confirmation semantics: the destructive tool (`library_remove`) is listed and callable only with `--allow-destructive` in addition to `--allow-mutating` (D-14), takes `confirm` equal to the target name and refuses with `RF-CFG-004` otherwise; the tool description says what will be deleted. `build` and `run` need no confirmation beyond `--allow-mutating` because they only write inside the data directory and can be cancelled. `config_set` and `config_unset` accept only the keys of the explicit allow-list `MCP_SETTABLE_KEYS` (D-13), so an agent can never flip the privacy switches, the offline default, the engine pin or a path setting; the user changes those with the CLI.
- Limits (D-7): a request line of more than 1 048 576 bytes, a JSON nesting depth above 32, more than 30 incoming messages in 10 seconds and more than 4 concurrent jobs are refused with `RF-MCP-002` and never reach a tool. The rate limit counts every incoming message, requests and notifications alike, including `initialize`; a notification over the limit is dropped unprocessed (it has no response), except `notifications/cancelled`, which is still honoured because it only lowers load. A second `initialize` in a session is a JSON-RPC error and changes nothing. A tool result is cut to 262 144 bytes: the `events` array keeps the last 200 events, the rest is read through the resource. Each event is stored filtered and, when its serialised form exceeds 8 192 bytes, as its name plus `truncated: true`, so the retained buffer of D-9 is bounded (16 jobs times 1 000 events times 8 KiB at most).
- Offline: `--offline` and the variable `REFORGEON_OFFLINE` are passed to `CoreOptions`, so engine download and any future lookup stay refused with `RF-NET-001`. The server itself never opens a connection.
- Logging: the server writes nothing to standard output except protocol messages. Diagnostics go to standard error through the filter above, one short line per event, never a request body and never a path. `rmcp` emits `tracing` events, which may contain request content; the server installs no `tracing` subscriber, so they are discarded, and `tracing-subscriber` is not a dependency (checked by `TASK-350`). Adding a subscriber later is a plan change, and it shall write only through the output filter.
- Job cancellation: the protocol notice `notifications/cancelled` for a running call calls `JobHandle::cancel` for that call's job and the call returns the `cancelled` terminal state. Closing standard input cancels every running job of the session, waits up to 10 seconds for them and exits 0.

### 6.6 Decisions and divergences

| Id | Topic | Decision |
| --- | --- | --- |
| D-1 | Where the documents live | The CLI builds `library list`, `library show` and `engine status` documents inside `core_backend.rs`. They move to `reforgeon_core::documents` (pure functions over `Core`), the CLI calls them, and the CLI goldens stay byte-identical. The MCP crate never depends on `reforgeon-cli` (the CLI is a leaf; `cargo tree -p reforgeon-cli --depth 1` must still show `reforgeon-core` alone) |
| D-2 | Handwritten tool table | Not the `macros` feature. The table is data, so the contract test of `FR-MCP-001` can iterate it, and a macro does not add a core operation to the list by accident |
| D-3 | Result and error shape | A success is a tool result whose single text content is the filtered JSON document (the CLI document). A core error is a tool result with `isError: true` whose content is `{ "error": { "code", "message", "hint" } }`, the object of SDD-050 section 5.1 without `exit_code` (the exit code is meaningless over a pipe). Malformed protocol use (unknown tool, arguments of the wrong type) is a JSON-RPC error whose data carries `RF-CFG-004` |
| D-4 | Enabling mutating tools | A command-line flag of the server process, not a setting; see 6.1 |
| D-5 | Host paths from the client | Only `library_add` takes a host path, and only after the shared screening `reforgeon_core::screen_user_path` (D-8) and the existing `admit` checks of the CLI backend. All other tools take a `GameId`. The server resolves the stored image path internally and never echoes it |
| D-6 | `library show` today returns the entry with `image_path` | The CLI keeps its shape (the user's own terminal); the MCP result passes through the filter, which removes `image_path` and any other absolute path. The filter is therefore a contract of this crate, not a change of the CLI document (`FR-MCP-007` compares shapes after the documented removal) |
| D-7 | Limits | The values of 6.5 are proposals for SDD-050; they are constants in `limits.rs` and tested at the boundary |
| D-8 | `library_add` path screening | Calls the single core function `reforgeon_core::screen_user_path` (the public entry point of precondition P-1, defined in section 6.7 of the EPIC-020 plan and delivered once as a small core change before `TASK-360`; it wraps the `pub(crate)` `user_path` check of EPIC-011 without changing it), which `EPIC-011` implements once for itself and `EPIC-010` (raw NT check first, `absolute`, `Disk` or `VerbatimDisk` prefix, no `?` or `*`, plus the reinforcements of EPIC-010 D-23: the shape rule, `:` refused in any component, and the reserved device names refused in the last component through the one `pub(crate)` device-name table of core). The MCP crate maps its refusal to the code that `admit` uses for an unacceptable path. If `EPIC-011` is not integrated when `TASK-360` starts, `library_add` is left out of the table, recorded as `BLOCKED` in the hand-off, and the other tools are delivered; no second implementation of the screening is written |
| D-9 | Job events as a resource | The session keeps the events of at most 16 jobs, 1 000 events each, in memory only (nothing is written to disk), oldest dropped. A client reads them while the job runs or after it ends |
| D-10 | Runtime | One current-thread `tokio` runtime; tool calls run on `spawn_blocking` because `Core` is synchronous and blocks on locks and on `JobHandle::wait`. No `Core` method is changed to be asynchronous |
| D-11 | Proof of "no outgoing connection" | A network capture is not available to the tests. The socket layer itself is present: `rmcp` enables the `net` feature of `tokio`, which brings `mio` and `socket2` (6.2), so "no socket crate" cannot be claimed. The proof is three checks: the dependency tree has none of `reqwest`, `hyper`, `axum`, `http`, `tonic`, `native-tls`, `rustls`, `openssl`, and its package list equals the measured set of 6.2 plus the differences the hand-off states; the crate source has none of `tokio::net`, `std::net`, `TcpStream`, `TcpListener`, `UdpSocket`, `UnixListener`, `UnixStream`; and a session test with every tool and `--offline` ends with the stand-in engine having received no download request. The remaining risk (a dependency opening a socket at runtime through the present `net` layer) is recorded in section 16 |
| D-12 | SDD-050 and SDD-040 | Neither names the MCP tools. This plan is the design record until the orchestrator adds the SDD-050 section of 6.1 (former Q-3, taken as recommended: a section of SDD-050, no new SDD); where they differ later the SDD wins and the plan is amended |
| D-13 | Settable keys | `config_set` and `config_unset` use an explicit allow-list, `MCP_SETTABLE_KEYS` in `tools.rs`, today exactly `run.backend`, `run.scale`, `run.fullscreen`, `ui.language` and `ui.theme`. Only keys of the `run.` and `ui.` families may ever be listed, and never a key of kind path or path list. Every other key, including any key a later epic adds to the settings table, is refused with `RF-MCP-001` until it is added to the list on purpose in a reviewed change. A test iterates the settings table and asserts that every key outside the list gives `RF-MCP-001` for both tools, and that the list holds no other family and no path kind |
| D-14 | Destructive tools | A second flag `--allow-destructive`, separate from `--allow-mutating` (owner decision of 2026-11-28, former Q-2). `library_remove` is listed and callable only when both flags are given; `--allow-destructive` without `--allow-mutating` is a usage error (exit 2). Any later destructive tool joins this group |

## 7. Public contracts

The crate is mainly a binary. Its public library surface, all in `reforgeon-mcp`:

| Item | Shape | Notes |
| --- | --- | --- |
| `ServerOptions` | `{ data_dir: PathBuf, offline: bool, allow_mutating: bool, allow_destructive: bool }` | Built by `main.rs`; `allow_destructive` without `allow_mutating` is refused (D-14) |
| `serve` | `fn serve<R: AsyncRead + Unpin + Send + 'static, W: AsyncWrite + Unpin + Send + 'static>(options: ServerOptions, input: R, output: W) -> Result<(), ServeError>` | Used by `main` with standard input and output and by tests with in-memory pipes; returns when the input closes |
| `serve_with_core` | `fn serve_with_core<R, W>(core: Core, options: ServerOptions, input: R, output: W) -> Result<(), ServeError>` | For tests that inject a fake engine through `Core::open_with` |
| `ToolSpec` | `{ name: &'static str, description: &'static str, group: ToolGroup, op: CoreOp, input_schema: fn() -> Value }` | |
| `ToolGroup` | `enum ToolGroup { Read, Mutating, Destructive }` | Listing rule of 6.4 and D-14 |
| `MCP_SETTABLE_KEYS` | `pub const MCP_SETTABLE_KEYS: &[&str]` | The allow-list of D-13 |
| `TOOLS` | `pub static TOOLS: &[ToolSpec]` | The table of 6.4; the contract test iterates it |
| `CoreOp` | enum of the core operations a tool may call, one variant per row of 6.4 | Closed set, so a tool without a counterpart does not compile |
| `redact_value` | `fn redact_value(value: Value, ctx: &RedactContext) -> Value` | The only function that prepares a response |
| `RedactContext` | `{ data_dir: PathBuf, user: Option<String>, host: Option<String> }` | |
| `Limits` | `pub const MAX_REQUEST_BYTES: usize = 1_048_576; MAX_NESTING: usize = 32; RATE_REQUESTS: usize = 30; RATE_WINDOW_SECS: u64 = 10; MAX_CONCURRENT_JOBS: usize = 4; MAX_RESULT_BYTES: usize = 262_144; MAX_RESULT_EVENTS: usize = 200; MAX_STRING_CHARS: usize = 4096; MAX_ENGINE_TEXT_CHARS: usize = 256; MAX_EVENT_BYTES: usize = 8192; RETAINED_JOBS: usize = 16; RETAINED_EVENTS: usize = 1000` | `RATE_REQUESTS` counts every incoming message (6.5) |
| `ServeError` | `thiserror` enum: `Core(CoreError)`, `Transport` | No path in `Display` |
| In `reforgeon-core` | `documents::library_list(&Core) -> Result<Value, CoreError>`, `documents::library_show(&Core, &GameId) -> Result<Value, CoreError>`, `documents::engine_status(&Core) -> Result<Value, CoreError>` | Pure moves of the CLI builders (D-1) |
| Error codes | `ErrorCode::MCP_NOT_ENABLED`, `ErrorCode::MCP_LIMIT` | Registered per 6.1 |

The exact `rmcp` types used by `handler.rs` are not part of the contract; `TASK-350` records the API surface of the pinned version that the handler uses, and the plan is amended if a name differs.

## 8. Tasks

Task rules: one objective, one independent commit, tests with or before the code, an exact verification command and an expected result. Commit message: Conventional Commits with the trailer `Refs: EPIC-019 TASK-NNN`. Test-first: the failing test is written and seen failing before the code in the same commit.

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-350` | Create the crate `reforgeon-mcp` (library plus binary, workspace lints, `unsafe_code` forbidden) with `rmcp =3.12.0` (`default-features = false`, `features = ["server", "transport-io"]`) and `tokio =1.54.1` (`default-features = false`, features of 6.2) as exact pins; a `serve` stub that completes the initialize handshake; record the `rmcp` API names the handler needs (initialize, tools list and call, resources, cancellation, transport from a reader and writer) in the module comment; the dependency review checks of 6.2 as a test | `crates/reforgeon-mcp/Cargo.toml`, `crates/reforgeon-mcp/src/lib.rs`, `crates/reforgeon-mcp/src/main.rs`, `crates/reforgeon-mcp/tests/deps.rs` | `cargo test -p reforgeon-mcp --test deps` and `cargo deny check licenses sources bans` and `cargo tree -p reforgeon-mcp -e normal --prefix none` | The test passes: the lock file lists `rmcp 3.12.0` and `tokio 1.54.1`, no package of the forbidden network list (D-11), no `tracing-subscriber`, the normal-graph package set equal to the measured set of 6.2 (a difference is listed in the hand-off and reviewed), no feature outside 6.2 (`cargo tree -p reforgeon-mcp -e features` has no `reqwest`, `auth`, `client` or `server-side-http`); `cargo deny` exit 0; the hand-off lists the packages added to `Cargo.lock`. A deny failure or a forbidden package is a stop condition |
| `TASK-351` | Move the `library list`, `library show` and `engine status` document builders into `reforgeon_core::documents`; the CLI calls them; add the core test that the documents equal the previous output on a fixture library | `crates/reforgeon-core/src/documents.rs`, `crates/reforgeon-core/src/lib.rs`, `crates/reforgeon-core/tests/documents.rs`, `crates/reforgeon-cli/src/core_backend.rs` | `cargo test -p reforgeon-core --test documents` and `cargo test -p reforgeon-cli` | Pass; the existing CLI goldens are unchanged (`git diff --stat` shows no golden file touched); `cargo tree -p reforgeon-cli --depth 1` still shows `reforgeon-core` as the only workspace dependency |
| `TASK-352` | Register `RF-MCP-001` and `RF-MCP-002` (constants, registry rows, the two SDD-000 rows and the `MCP` area, expected count plus 2) and add the tool table `TOOLS`, `CoreOp` and the default-list rule | `crates/reforgeon-core/src/error.rs`, `crates/reforgeon-core/src/table.rs`, `docs/sdds/000-shared-definitions.md` (those lines only; the orchestrator grants this exception for this commit), `crates/reforgeon-mcp/src/tools.rs` | `cargo test -p reforgeon-core error_table_matches_sdd_registry` and `cargo test -p reforgeon-mcp tools` | Both pass; every `ToolSpec` has a `CoreOp`; `TOOLS` has the sixteen rows of 6.4; the `Read` group has ten tools, `Mutating` five and `Destructive` one (`library_remove`); no row lacks a CLI equivalent other than `job_cancel` (the one documented exception); `MCP_SETTABLE_KEYS` is exactly the five keys of D-13, each a key of the settings table, none of kind path or path list, none outside the `run.` and `ui.` families |
| `TASK-353` | Implement `redact_value` and `RedactContext` (6.5 rules 1 to 7, applied in the order 7, 2, 3, 4, 5): character removal, key removal, the path-like substring scan for every form of rule 3, data-directory text anywhere in a string, user and host replacement as whole words, the 256 and 4 096 caps, never-return-unfiltered rule | `crates/reforgeon-mcp/src/redact.rs`, `crates/reforgeon-mcp/tests/redact.rs` | `cargo test -p reforgeon-mcp --test redact` | Pass; corpus: `image_path` removed; `C:\x`, `C:/x`, verbatim, UNC, `//?/UNC/h/s`, `\??\C:\x`, `~/x`, `/home/x/y` and `\Users\x` replaced by `<path>`, as whole values and embedded mid-message (`failed to open C:\Users\someone\g.iso: denied`, `at "/home/someone/g.iso"`, `path=D:/a b/c`) with the text around each path kept; a path with spaces is replaced whole; a path split by an inserted U+200B or U+2060 is still replaced; a path inside the data directory becomes relative; the user name inside a longer word is kept (`userland` stays) while `User` as a word is replaced; a title carrying Unicode tag characters (U+E0041 to U+E007A), bidi controls (U+202E, U+2066), zero-width characters, a variation selector of each range, NUL, ESC and line feed comes out with all of them removed (controls as spaces) and the visible letters kept; an engine `detail` of 1 000 characters is cut to 256 after redaction and a path straddling the cut leaves no fragment; a 10 000-character string is cut to 4 096; nested arrays and objects are walked to depth 64 and deeper values are replaced by `null`; a property test over generated JSON, including generated paths embedded in generated text, finds no output string containing a form of rule 3 or a character of rule 7 |
| `TASK-354` | Implement the transport limits: the bounded line reader (1 MiB, refused with `RF-MCP-002` without allocating the excess), the nesting-depth check (32), the rate limiter (30 in 10 seconds) and the concurrent-job counter, each as pure types with an injected clock | `crates/reforgeon-mcp/src/limits.rs`, `crates/reforgeon-mcp/tests/limits.rs` | `cargo test -p reforgeon-mcp --test limits` | Pass; boundary tests: exactly 1 048 576 bytes accepted, one more refused; depth 32 accepted and 33 refused; the 31st message in a window is refused whether it is a request, a notification or an `initialize`, and the window slides; the reader uses constant memory for a 100 MiB line (asserted with a counting reader); the 5th concurrent job is refused |
| `TASK-355` | Implement the handler and `Session` skeleton: initialize with server information and the `instructions` text (metadata only, no game content), tools list (default read-only, all with `--allow-mutating`), tool call dispatch to `Session` methods, error mapping (D-3), the single response function that applies the filter, standard input and output wiring through the bounded reader, a second `initialize` refused | `crates/reforgeon-mcp/src/handler.rs`, `crates/reforgeon-mcp/src/session.rs`, `crates/reforgeon-mcp/src/errors.rs`, `crates/reforgeon-mcp/src/lib.rs`, `crates/reforgeon-mcp/tests/session_basic.rs` | `cargo test -p reforgeon-mcp --test session_basic` | Pass, through in-memory pipes: initialize, a second `initialize` is a JSON-RPC error, tools list (ten tools without flags, fifteen with `--allow-mutating`, sixteen with both flags), an unknown tool is a JSON-RPC error carrying `RF-CFG-004`, a mutating tool without the flag is a tool error `RF-MCP-001`, arguments of the wrong type are `RF-CFG-004`, and a `CoreError` becomes `{ error: { code, message, hint } }` with no `exit_code` |
| `TASK-356` | Implement the read-only document tools: `library_list`, `library_show`, `engine_status`, `config_get`, `config_list`, `doctor` over `reforgeon_core::documents` and the core services; `GameId` arguments parsed before any use | `crates/reforgeon-mcp/src/session.rs`, `crates/reforgeon-mcp/tests/tools_read.rs` | `cargo test -p reforgeon-mcp --test tools_read` | Pass on a fixture data directory: each tool returns the CLI document shape; `library_show` has no `image_path` and no absolute path; a malformed or unknown `GameId` is `RF-CFG-004` or `RF-LIB-001`; `config_get` of a path-valued key returns the path relative to the data directory or `<path>`; `doctor` returns checks without a host path |
| `TASK-357` | Implement the job runner and the read-only job tools `identify`, `analyze`, `report` (library game only, D-5) and `job_cancel`: subscribe before the job starts (as the CLI does), forward `job.progress` as protocol progress notifications when the client sent a progress token, wait on `spawn_blocking`, return the terminal event's `result` with the last 200 events and the `job_id` | `crates/reforgeon-mcp/src/jobs.rs`, `crates/reforgeon-mcp/src/session.rs`, `crates/reforgeon-mcp/tests/tools_jobs.rs` | `cargo test -p reforgeon-mcp --test tools_jobs` | Pass with the stand-in engine of the test support: identify, analyze and report of a fixture game return the same `result` object as the CLI JSON; progress notifications arrive in order and carry no path; a failed job returns the `job.failed` code; `job_cancel` of a job that this session did not start is `RF-MCP-001`; a result over 262 144 bytes is cut and says so |
| `TASK-358` | Implement the event ring buffer and the resource `reforgeon://jobs/<job_id>/events` (D-9), and the handling of the cancellation notice (6.5): cancel the job of the cancelled call, return `cancelled` | `crates/reforgeon-mcp/src/jobs.rs`, `crates/reforgeon-mcp/src/handler.rs`, `crates/reforgeon-mcp/tests/resource.rs` | `cargo test -p reforgeon-mcp --test resource` | Pass: during a stand-in build a client reads the resource and sees the `build.stage` events in order; reading an unknown or malformed id is `RF-LIB-005` or `RF-CFG-004`; the 17th job evicts the oldest; the 1 001st event evicts the first; an event over 8 192 bytes is stored as its name plus `truncated: true`; stored events are already filtered; cancelling a build call ends the job in state `cancelled` (the `job.finished` event) and a second cancel is harmless |
| `TASK-359` | Implement the mutating and destructive gates and the job tools `build` and `run`: flag handling in `main.rs` (`--allow-destructive` without `--allow-mutating` is a usage error, exit 2), the tool list switch by `ToolGroup`, `RF-MCP-001` for a call to a hidden tool even if the client guesses its name, the same options and defaults as `reforgeon build` and `reforgeon run` | `crates/reforgeon-mcp/src/main.rs`, `crates/reforgeon-mcp/src/session.rs`, `crates/reforgeon-mcp/tests/tools_mutating.rs` | `cargo test -p reforgeon-mcp --test tools_mutating` | Pass: without the flag a `tools/call` of `build` is `RF-MCP-001` and the stand-in engine saw no call; with `--allow-mutating` alone a `tools/call` of `library_remove` is `RF-MCP-001` and the library is unchanged; `--allow-destructive` alone exits 2; with the flag the build produces the six stage pairs and a `built` state; `run` of a build runs the stand-in; options out of range are `RF-CFG-002` |
| `TASK-360` | Implement `library_add` (`reforgeon_core::screen_user_path` of D-8, then the CLI `admit` checks), `library_remove` (destructive group, `confirm` equal to `game`, `RemoveScope::Entry` only, never `Everything`), `config_set` and `config_unset` (the allow-list of D-13) | `crates/reforgeon-mcp/src/session.rs`, `crates/reforgeon-mcp/tests/tools_mutating.rs` | `cargo test -p reforgeon-mcp --test tools_mutating -- library config` | Pass: removal without or with a wrong `confirm` is `RF-CFG-004` and changes nothing; a removal keeps saves, patches and mods; for every key of the settings table outside `MCP_SETTABLE_KEYS` (including `paths.library_dirs`, every `network.` and every `engine.` key) both `config_set` and `config_unset` are `RF-MCP-001` and the setting file is unchanged; each of the five allowed keys can be set and unset; `library_add` of a path with the Windows corpus forms of EPIC-010 D-23 (`#[cfg(windows)]`) is refused by `screen_user_path` before any open; a directory, a missing file and a file without a PS2 disc are the CLI's codes. If `EPIC-011` is not integrated this commit omits `library_add` (D-8) and the hand-off says `BLOCKED` |
| `TASK-361` | Prove the server is network-free and offline-correct: the crate-source scan for socket types (D-11), the option check that the binary accepts no listen or port option, `--offline` and `REFORGEON_OFFLINE` forwarded to the core, and a full-session test with the stand-in engine that records download requests | `crates/reforgeon-mcp/tests/network_free.rs` | `cargo test -p reforgeon-mcp --test network_free` | Pass: the source scan finds none of `tokio::net`, `std::net`, `TcpStream`, `TcpListener`, `UdpSocket`, `UnixListener`, `UnixStream`; `reforgeon-mcp --listen 127.0.0.1:1` and `--port 1` are usage errors (exit 2) naming the accepted options; with `--offline` an engine `prepare` through any tool is refused with `RF-NET-001`; the stand-in saw zero downloads in a session that called every tool |
| `TASK-362` | Add the privacy contract test (`FR-MCP-004`): a fixture data directory whose game title, image path, identity and analysis carry a sentinel string, a secret-looking string, the test user name and an absolute path, plus a title with Unicode tag characters and bidi controls and a stand-in engine failure whose `detail` embeds an absolute path in the middle of a sentence; call every tool with every outcome (success, each error code reachable) and scan the full serialised responses, progress notifications, the resource body and the standard error text | `crates/reforgeon-mcp/tests/privacy.rs` | `cargo test -p reforgeon-mcp --test privacy` | Pass: no response contains the sentinel from game content, the secret, the user name, the host name, the temporary directory path, any absolute path outside the data directory (searched as a substring, not only as a whole value), any character of rule 7, or an engine `detail` longer than 256 characters; a deliberately broken filter (the test replaces `redact_value` with identity under a `cfg(test)` switch) makes the same scan fail, so the test is shown to detect leaks |
| `TASK-363` | Add the shared schema suite (`FR-MCP-007`): one set of JSON schema checks (hand-written validators over `serde_json::Value`, no new dependency) for the documents `library list`, `library show`, `engine status`, `doctor`, the error object and the event names, run against the CLI `--json` output and against the MCP result of the same fixture; the `FR-MCP-001` mapping test over `TOOLS` against the CLI command table | `crates/reforgeon-cli/tests/mcp_schema.rs`, `crates/reforgeon-mcp/tests/schema_suite.rs`, `crates/reforgeon-mcp/tests/support/` | `cargo test -p reforgeon-mcp --test schema_suite` and `cargo test -p reforgeon-cli --test mcp_schema` | Pass: both interfaces satisfy the same validators; the only differences are the documented ones (the filtered paths of D-6, no `exit_code`); a tool whose `CoreOp` has no CLI command (other than `job_cancel`) fails the mapping test, shown by a deliberately added row in a test-only copy of the table |
| `TASK-364` | Add the limits and cancellation tests over the real handler: oversized line, deep nesting, rate burst, concurrent job cap, the cancellation notice, closing standard input with a running job (jobs cancelled, exit 0 within 10 seconds) | `crates/reforgeon-mcp/tests/limits_session.rs` | `cargo test -p reforgeon-mcp --test limits_session` | Pass: a 1 MiB plus one request gets `RF-MCP-002` and the session continues; a 33-deep request is refused; 31 requests in a window: the 31st refused; a fifth job refused; the cancellation notice ends a stand-in build as `cancelled`; closing input ends the session and leaves no lock or temp file in the data directory |
| `TASK-365` | Add the stdio end-to-end test and the hostile-request corpus: spawn the real binary (`env!("CARGO_BIN_EXE_reforgeon-mcp")`) on a temporary data directory and speak protocol lines from test code (no client feature of `rmcp`); the corpus: invalid JSON, a request without `method`, a huge id, a NUL in a string, a `GameId` with traversal (`../x`), arguments of the wrong type, unknown fields, a duplicate `jsonrpc` key, truncated input, binary garbage | `crates/reforgeon-mcp/tests/e2e_stdio.rs`, `crates/reforgeon-mcp/tests/hostile.rs` | `cargo test -p reforgeon-mcp --test e2e_stdio --test hostile` | Pass: initialize, list, `library_list`, `doctor` and a stand-in-free read sequence work on the real binary; standard output contains only protocol messages; standard error contains no request body; every corpus item gets a protocol error or a tool error, never a panic, a hang, an exit other than clean on end of input, or a response containing the input text with a path outside the echoed request `id` (6.5) |

## 9. Test strategy

- Layers: pure unit tests (filter, limits, tool table), property tests (the filter over generated JSON), contract tests (privacy, schema suite, tool mapping), integration tests over in-memory pipes with a fake engine, and an end-to-end test on the real binary.
- Fixtures: a data directory built in test code with games added from synthetic images (the helpers of `reforgeon-core` tests are re-created in `crates/reforgeon-mcp/tests/support/`, because test support code of another crate is not importable). The stand-in engine implements the `reforgeon-engine` `Engine` trait and is injected with `Core::open_with`; `reforgeon-engine` is a dev-dependency by path (a workspace crate, not a new third-party package).
- Test-first: each task's failing test is seen failing before the code.
- Not covered: a real MCP client from a third party (the repository has none); the behaviour of every `rmcp` version other than the pin; a network capture (D-11); the Windows and macOS behaviour of the screening beyond what the CI runs.

## 10. Security

Trust boundaries: standard input is untrusted (an agent or a program that may itself be steered by hostile text); the data directory is trusted state; the stand-in and the real engine are subprocesses reached only through the core.

- Hostile input handled: oversized lines, deep nesting, message floods (requests, notifications and repeated `initialize`), wrong argument types, traversal in ids, host paths in arguments (only `library_add`, screened by `reforgeon_core::screen_user_path`), tool names that are not listed, configuration keys outside the allow-list. Proven by `TASK-354`, `TASK-360`, `TASK-364`, `TASK-365`.
- What must never leave the process: host paths, user and host names, game content, disassembly, generated code, secrets, environment variables. One function prepares every response (`redact_value`), proven by `TASK-353` and `TASK-362` including a test that the privacy test detects a broken filter.
- Prompt-injection resilience: tool results carry data written by the user's own files (game titles, file names). The server never executes, evaluates or interprets that text; the `instructions` text tells the client that results are data, not instructions; rule 7 removes the invisible characters (tags, bidi, zero-width, variation selectors) that can hide instructions from the user while a model reads them. The mutating tools are off by default and can set only the five keys of D-13, so a hostile title cannot make an agent change a privacy, engine or path setting through this server. Residual: an agent with mutating tools on can still build and run; removal needs `--allow-destructive` too and the exact game id. Visible hostile text in a title still reaches the model; that is inherent to returning the title.
- No code execution: the server starts no process of its own; engine processes are started by the core under its existing limits.
- Supply chain: exact pins, `cargo deny` on every build (licences, registry), the feature list of 6.2, a recorded list of added packages. `rmcp` is a young, fast-moving crate: a version bump is a separate commit with a reviewed changelog (`.agents/rules/dependencies.md`).
- Logging: standard error lines are filtered like responses and carry no request body; no `tracing` subscriber is installed, so the events of `rmcp` are discarded (6.5).
- No `unsafe` is added (`ADR-0006`); the dependencies' own `unsafe` is recorded in the review.

## 11. Performance

No budget at this stage. The server is idle between requests; the bounded reader and the 262 144-byte result cap keep memory flat, asserted by the counting-reader test of `TASK-354`.

## 12. Cross-platform

Standard input and output are used on all three platforms; there is no platform-specific code except the path detection of the filter (Windows drive, UNC and verbatim forms, Unix absolute paths), which has tests for both families that run on every host because they work on strings, not on the host file system. The Windows steps of the `library_add` screening live in `reforgeon_core::screen_user_path` under `#[cfg(windows)]`, as `EPIC-011` builds it. Line endings: protocol messages are one JSON document per line ended by a line feed on every platform; a carriage return before it is accepted on input. The acceptance evidence comes from the platform the senior runs; no platform is claimed as supported without a real run (the end-to-end test runs in CI on all three).

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | Whole workspace passes | `cargo test --workspace` | Exit code 0, no failed or ignored test added by this epic |
| AC-4 | Dependency review holds | `cargo test -p reforgeon-mcp --test deps` and `cargo deny check licenses sources bans` | Pass; exactly `rmcp 3.12.0` and `tokio 1.54.1` as direct third-party dependencies; no forbidden network package |
| AC-5 | The CLI still depends on the core only | `cargo tree -p reforgeon-cli --depth 1` | `reforgeon-core` is the only workspace dependency |
| AC-6 | Every tool maps to a core operation (`FR-MCP-001`) | `cargo test -p reforgeon-mcp --test schema_suite -- mapping` | Pass |
| AC-7 | Default list is read-only, mutating tools need `--allow-mutating`, `library_remove` needs `--allow-destructive` as well (`FR-MCP-003`) | `cargo test -p reforgeon-mcp --test session_basic --test tools_mutating` | Pass |
| AC-8 | No leak in any response (`FR-MCP-004`) | `cargo test -p reforgeon-mcp --test privacy` | Pass, including the broken-filter detection |
| AC-9 | No network (`FR-MCP-002`, `FR-MCP-005`) | `cargo test -p reforgeon-mcp --test network_free` | Pass |
| AC-10 | Limits and cancellation (`FR-MCP-006`) | `cargo test -p reforgeon-mcp --test limits --test limits_session` | Pass |
| AC-11 | Same shapes and codes as the CLI (`FR-MCP-007`) | `cargo test -p reforgeon-mcp --test schema_suite` and `cargo test -p reforgeon-cli --test mcp_schema` | Pass |
| AC-12 | Job events as a resource (`FR-MCP-008`) | `cargo test -p reforgeon-mcp --test resource` | Pass |
| AC-13 | Real binary session and hostile corpus | `cargo test -p reforgeon-mcp --test e2e_stdio --test hostile` | Pass |
| AC-14 | CLI goldens unchanged by the document move | `cargo test -p reforgeon-cli --test golden` and `git diff --stat <branch point> -- crates/reforgeon-cli/tests/golden` | Pass; the diff is empty |
| AC-15 | No `unsafe` in the new crate | `rg -n "unsafe" crates/reforgeon-mcp/src` | No match |
| AC-16 | Files outside the scope untouched | `git diff --stat <branch point>` | Only the paths of section 5.3 |

## 14. Required evidence

Summaries of the commands above, test counts for `reforgeon-mcp` and the change in `reforgeon-core` and `reforgeon-cli`, the packages added to `Cargo.lock` (name and version, from `cargo tree -p reforgeon-mcp -e normal --prefix none`), the output of `cargo deny check`, the `rmcp` API names recorded in `TASK-350`, and the list of crates with build scripts and with `unsafe` among the additions. Evidence is metadata only.

## 15. Definition of done

- Every task committed separately, in order, each green on its own.
- Every acceptance criterion run again at the final commit and passing.
- No file outside the file scope changed.
- Public contracts of section 7 exist with exactly the listed names.
- Hand-off written; no background process left running (the end-to-end test kills its child on every path).
- Documentation and CHANGELOG entry proposed in the hand-off: the SDD-050 section of 6.1, the `THIRD_PARTY_NOTICES.md` rows for `rmcp`, `tokio` and the added transitive crates, the user documentation for the server configuration and the privacy rules.

## 16. Risks

| Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| `rmcp` changes its API quickly (eight releases in eight weeks) and a bump breaks the handler | High | Medium | Exact pin; the handler touches `rmcp` in one module; a bump is a separate commit |
| The transitive set is large (a runtime, `schemars`, `tracing`, `jiff`) and a licence or advisory problem appears | Medium | Medium | `cargo deny` in `TASK-350` and in CI; fallback to an own minimal implementation (6.2) as a stop-condition option |
| The filter misses a path form and leaks | Medium | High | Deny rules by shape and by the data-directory text, the property test, the privacy test that is shown to detect a broken filter, and a rule that only `redact_value` prepares a response |
| A dependency opens a socket at runtime | Low | High | Features of 6.2, the dependency-tree and source checks, the session test with the stand-in; residual risk recorded |
| An agent steered by hostile titles uses the mutating tools | Medium | Medium | Off by default; only the allow-listed keys of D-13 are settable; removal needs a second flag and a confirmation; invisible characters removed (rule 7); the user decides per process |
| `rmcp` logs request content through `tracing` | Low | Medium | No subscriber is installed (6.5); `tracing-subscriber` absent, checked by `TASK-350` |
| `rmcp` does not give control of message framing, so the size cap is bypassed | Medium | Medium | The bounded reader sits in front of the transport (`TASK-354`); if the SDK cannot take a custom reader, stop and report (the fallback of 6.2) |
| Moving the documents changes a CLI golden | Low | Medium | `TASK-351` and AC-14: pure move, goldens must not change |
| `EPIC-011` is not integrated, so `library_add` cannot reuse the screening | Medium | Low | D-8: the tool is omitted and recorded as blocked |

## 17. Stop conditions

The senior stops and reports (reason, what was tried, options, recommendation) instead of improvising when:

- A premise of this epic is false (a cited file, function or contract does not match the repository, or the `rmcp` API of the pin lacks a hook this plan relies on, such as a custom reader and writer transport or a cancellation notice).
- `cargo deny` fails for `rmcp` or a transitive crate, or the package set measured in `TASK-350` contains a package of the forbidden network list of D-11.
- A change outside the file scope, or another dependency, would be needed.
- A task still fails after three reasoned attempts at its cause.
- A test would have to be disabled, skipped or weakened to pass.
- The CLI goldens would have to change.
- Real game data, a network access or the third-party engine would be needed.

## 18. Rollback

The branch is discarded before integration, or the orchestrator reverts the integrated commits in reverse order. Reverting `TASK-351` is safe (a pure move). The new crate and its lock entries disappear with the revert; no stored file schema is added, so nothing on disk depends on the epic. The error-code rows added by `TASK-352` are reverted together with the registry test count.

## 19. Parallelisation

Runs after the GUI gate (D-038). It touches `reforgeon-core` and `reforgeon-cli` only in the narrow places of section 5.3 (a new module and call sites), so it can run beside `EPIC-010`, `EPIC-011` and `EPIC-012` if their commits to `error.rs` and `table.rs` are integrated in order: the expected registry count is read at the branch point and re-verified after every rebase. `library_add` waits for `EPIC-011`. Later epics (saves, patches, mods tools) add rows to the tool table; they wait for this epic.

## 20. Hand-off for review

The reviewer receives only: this epic, its acceptance criteria, the public contracts, the diff against the branch point and the final commit identifier. The senior's hand-off lists:

- The commits, one per task, with the verification result of each.
- Each acceptance criterion as pass or fail with the command output summary.
- The dependency changes (crate, exact version, reason), the packages added to `Cargo.lock`, the `cargo deny` result and the review notes of 6.2.
- Deviations from the epic with the reason, the `rmcp` API names recorded, and open questions.
- What was not verified (a third-party client, a network capture, platforms other than the one used).

Review severities: BLOCKER, CRITICAL, HIGH, MEDIUM, LOW, NIT, PRE-EXISTING. Approval applies to one commit.

## Open questions

None open. Resolved on 2026-11-28:

| Id | Question | Resolution |
| --- | --- | --- |
| Q-1 | Does the owner confirm `tokio` `1.54.1` as the second direct dependency? | Approved by the owner: `default-features = false`, features `rt`, `io-std`, `io-util`, `sync`, `time`; `rmcp` enables `net` and `macros` itself (6.2) |
| Q-2 | One `--allow-mutating` flag, or a finer split? | Owner decision: a separate `--allow-destructive` flag for `library_remove`, not covered by `--allow-mutating` (D-14) |
| Q-3 | Which SDD owns the MCP contract? | As recommended: a section of SDD-050 (D-12) |
| Q-4 | Is the rate limit (30 messages in 10 seconds) right for agents that poll job status? | As recommended: start with it; the values are constants in one file (D-7) |
