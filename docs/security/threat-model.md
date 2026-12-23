# Threat model

> **Note of 2026-12-22:** the external engine and its toolchain download were removed (ADR-0021, ADR-0022). The threats and limits about preparing and running them no longer apply.


## Summary

- Every disc, imported file, mod, patch, plugin, downloaded archive and generated executable is untrusted. The platform runs on the user's own machine for the user's own discs; the main risks are hostile or corrupt inputs, supply chain, and native code derived from an untrusted disc.
- Parsers (disc, ELF) face malformed input, size abuse and path abuse. Mitigation: bounded reads, typed error codes, fuzzing, path confinement (`RF-IO-004`).
- The engine runs as a separate process in a dedicated directory under a job object or process group, with time, memory and disk limits and cancellation that kills the whole tree.
- The engine toolchain is downloaded only at pinned versions and verified by SHA-256; the engine's graphical app and its self-update are never used.
- No telemetry. Diagnostics are local bundles without game content. Online patch lookup is off by default and opt-in per game because it reveals the title.
- Proposed limits are listed in section 7 and need maintainer approval before they become defaults. Nothing here is implemented.

## 1. Assets

| Asset | Why it matters |
| --- | --- |
| The user's disc images | Owned by the user; must never be modified, moved, renamed or uploaded |
| The user's saves and settings | Loss or corruption is user-visible harm |
| The user's machine and files | A hostile input must not execute code or write outside the data directory |
| Generated code and built executables | Translations of the game's own code; never shared or uploaded |
| Pinned engine and toolchain | Their integrity decides whether the build step can be trusted |
| Game and library identity | The list of titles a user owns is private information |
| Project secrets and release keys | Compromise would allow malicious releases |
| Repository and CI integrity | Public CI must hold no retail data and no secrets beyond least privilege |

## 2. Actors

| Actor | Capability |
| --- | --- |
| Hostile or corrupt disc image author | Crafts ISO, CHD or ELF content, or a file name |
| Mod, patch or plugin author | Supplies files the user installs |
| Network attacker or compromised host | Tampers with downloads or lookups |
| Compromised upstream (engine, toolchain, crates) | Ships a malicious update |
| Other local user or process | Writes to shared directories, plants files |
| Careless contributor or AI-assisted tool | Leaks game data, adds a risky dependency |

Out of scope: an attacker who already has the user's account, and the user attacking themselves.

## 3. Trust boundaries

1. The disc image and anything read from it are untrusted. `reforgeon-disc` and `reforgeon-analysis` are the first boundary: they read bytes and return typed results or error codes.
2. The data directory is trusted only if created with user-only permissions; everything inside `builds/`, `cache/` and `games/*/mods/` is treated as untrusted when it is loaded or executed.
3. The engine process is a separate trust domain: it receives a staged copy of the image and a working directory, and nothing else. Its output is parsed, never executed by the adapter.
4. The built game is native code derived from an untrusted disc: it runs as a child process, not in the platform's process.
5. The network is untrusted. Only the toolchain download, and an optional patch lookup, cross it; both are off under `--offline`.
6. The reference emulator used in tests is a separate local program, never linked.
7. Public CI and the public repository are outside the machine: nothing that came from a retail title crosses this boundary.

## 4. Abuse and failure cases (STRIDE)

S spoofing, T tampering, R repudiation, I information disclosure, D denial of service, E elevation of privilege.

| # | Threat | STRIDE | Mitigation | Specified in |
| --- | --- | --- | --- | --- |
| 1 | Malformed ISO 9660 (bad descriptor, extent out of range, directory loop) | D, T | Bounds-checked reads, extent validation against image size, depth and entry caps, typed errors; fuzzing; no `unsafe` in `reforgeon-disc` | SDD-000 section 8 (`RF-DISC-003`, `RF-DISC-004`, `RF-DISC-007`), section 13.1; [test strategy](../testing/strategy.md) section 5 |
| 2 | Malformed or hostile CHD (corrupt hunk, huge hunk count, missing parent, decompression bomb) | D | Output size and hunk-count caps checked before allocation; errors mapped to codes; decoding through the allowed `chd` crate only | `RF-DISC-002`, `RF-DISC-005`, `RF-DISC-007`; [policies](../development/policies.md) |
| 3 | Malformed ELF (truncated headers, segments outside the file or overlapping, wrong machine) | D, T | Validation before use; analysis returns counts and names only, never code bytes; limits on segment and section counts | `RF-ELF-001` to `RF-ELF-005`; SDD-000 section 13.2 |
| 4 | Integer overflow or panic in bounds arithmetic | D, E | Checked arithmetic in parsers, overflow checks kept in release where affordable, `panic` behaviour decided in an ADR (Proposed); property tests and fuzzing | [test strategy](../testing/strategy.md) sections 3 and 5 |
| 5 | Path traversal through names inside a disc, mod or patch | T, E | Every path from input, disc or mod is resolved and checked to stay inside its allowed root; reject `..`, absolute paths and device names; extraction never writes by disc-supplied name | `RF-IO-004`; SDD-000 section 11.2 |
| 6 | Symlinks or junctions leading out of the data directory | T, E | Resolve before check; refuse to follow links out of the tree; open files without following links where the platform allows | `RF-IO-004` |
| 7 | Archive bombs (mods, patches, toolchain archives) | D | Size, entry-count, compression-ratio and nesting caps while unpacking; unpack inside a quota-limited directory | `RF-IO-003`, `RF-ENGINE-003`, `RF-ENGINE-007`; limits in section 7 |
| 8 | Resource exhaustion by an image, an engine build or a game (memory, time, disk) | D | Size limits at open; child processes under a job object or process group with time, memory and disk limits; the first one hit terminates the job | `RF-DISC-007`, `RF-ENGINE-007`; SDD-000 section 12 |
| 9 | Toolchain or engine download tampered with, or a compromised upstream | T, E | Pinned versions and SHA-256 for every archive and the snapshot; the pinned commit is checked against `engine.commit`; nothing installed system-wide; TLS validation; `engine verify` re-checks files | `RF-ENGINE-002`, `RF-ENGINE-008`, `RF-NET-003`; SDD-000 section 13.3; project decisions |
| 10 | Run-time compiled libraries loaded from a cache directory (planted or replaced library) | T, E | Libraries are only loaded from a directory under `engine/<commit>/` or `builds/<GameId>/<BuildId>/` owned by the current user with user-only permissions; the build manifest records the artefact; a changed or unknown library is rejected; no loading from the current directory or from a world-writable path; this path is unexercised and unmeasured today, so it is gated until reviewed | Proposed; runtime SDD (planned); [benchmark protocol](../testing/benchmark-protocol.md) section 5.3 |
| 11 | The engine's self-update path replaces code | T, E | The adapter never uses the engine's graphical app or self-update, sets `PS2APP_NO_UPDATE_CHECK=1` for the child only and never reads it from the user's environment; scripts are driven directly | SDD-000 sections 9.2 and 12; project decisions |
| 12 | DLL search-order hijacking (Windows) | E | Child processes are started by absolute path with an explicit working directory under the data directory that is not the process search path; load only from the program directory and system directories; no PATH entries from the data directory; the toolchain is unpacked to a directory writable only by the user | Proposed; adapter SDD (planned); planned security rule |
| 13 | Malicious mod, patch or plugin | E, T | Mods and patches are data files only (modding policy); no native code; plugins, when they exist, default to a capability-less sandbox or a separate process, never in-process with full access; path confinement applies | [policies](../development/policies.md) section 7; [security research](../research/security.md) section 3 |
| 14 | Corrupted or hostile save or settings file | T, D | Atomic writes (`RF-IO-005`); schema version check, newer versions rejected without modification (`RF-LIB-003`); previous file kept before migration; memory-card files are passed to the engine as data, never parsed with trust | SDD-000 section 10.2 |
| 15 | Command injection through file names or game titles | E | No shell is used: child processes get an argument vector, never a command string; names are validated and never interpolated into scripts; the engine's scripts receive validated, quoted arguments through the adapter | Adapter SDD (planned); `RF-CFG-004`; planned security rule |
| 16 | Online patch lookup leaks which title the user owns | I | Off by default (`network.allow_patch_lookup` false) and opt-in per game; sends the serial and executable CRC to a third-party server, which the setting's description states; blocked by `--offline` | SDD-000 section 9.1; project decisions |
| 17 | Telemetry or diagnostics leak data | I | No telemetry; diagnostic bundles are local, redact paths, exclude images, executables, generated code and game output | SDD-000 section 11.2; project decisions |
| 18 | AI-assisted tooling exposes game data | I | Agents and tools see metadata only (addresses, sizes, counts, names, short strings); game code stays out; the narrow, logged, time-boxed exception for middleware module excerpts; reverse-engineering tools use stdio or loopback only; no secrets in logs, prompts or public files | Project decisions; planned security rule; [security research](../research/security.md) sections 4 and 5 |
| 19 | Disc image modified or lost by the engine (hard link on Windows) | T | The adapter stages a private copy (or reflink) and never a hard link; source hash is verified before and after | `RF-ENGINE-009`; SDD-000 section 11.2 |
| 20 | Library or settings files tampered with by another local process | T | Data directory created with user-only permissions; stored hashes compared at open (`RF-LIB-007`) | SDD-000 sections 3.2, 11.1 |
| 21 | Malicious or leaky release (supply chain of the platform itself) | T, E | Exact dependency versions and an allow-list; `cargo-deny` and advisories in CI; Actions pinned by SHA with least privilege; nothing signed or notarised until real evidence exists; checksums published | [policies](../development/policies.md); ADR-0001 validation |
| 22 | Spoofed identity: a file named like another title | S | `GameId` is derived from disc content, never from the file name; a changed image hash is detected | SDD-000 section 2.1; `RF-LIB-007` |
| 23 | Missing audit trail of what ran | R | Job events with identifiers, build manifests with the engine reference, local logs without game content | SDD-000 sections 7 and 11.5 |

## 5. Isolation of build and game processes

- The engine and the built game each run as child processes in a dedicated working directory under the data directory (`builds/<GameId>/<BuildId>/work/`).
- On Windows the child is placed in a job object (kill on close, memory and process limits); on Linux and macOS in a process group with resource limits. Cancellation terminates the whole tree.
- The child receives the staged image copy, the memory-card path and options, and a minimal environment. The user's environment is not forwarded wholesale.
- Stronger confinement (restricted tokens or AppContainer on Windows, Landlock or bubblewrap on Linux, App Sandbox on macOS) is a candidate hardening step; its cost has not been measured and it is not claimed today.
- The game process is native code from an untrusted disc. It is assumed able to do anything its user can; the limits above reduce, not remove, that risk.

## 6. Cancellation

- Every job accepts cancellation; the CLI maps an interrupt to it, the GUI to a cancel action.
- A cancelled job terminates the child process tree, leaves partial output in a directory that is marked incomplete, and ends with `job.finished` state `cancelled` and exit code 40.
- A cancelled `build` never produces a build that `run` can select.

## 7. Limits (Proposed)

These values are proposed defaults for review. They shall be set in one place, and any user-visible setting shall first be added to the configuration table in [SDD-000](../sdds/000-shared-definitions.md).

| Resource | Proposed limit | Reached means |
| --- | --- | --- |
| Disc image size | Up to the largest dual-layer image plus headroom (about 10 GiB) | `RF-DISC-007` |
| CHD decompressed size and hunk count | Declared size consistent with the image limit; reject larger | `RF-DISC-007` |
| ISO directory depth and entries | Depth 64; 100,000 entries per volume | `RF-DISC-004` |
| `read_file` from the volume | The boot executable and `SYSTEM.CNF` only, each capped (executable 64 MiB, `SYSTEM.CNF` 64 KiB) | `RF-DISC-007` |
| ELF program headers and sections | Caps well above real programs (for example 4,096 each) | `RF-ELF-004` |
| Analysis time | 60 seconds | Job failed |
| Engine prepare: archive count, unpacked size | Pinned manifest values plus 10% | `RF-ENGINE-003` or `RF-ENGINE-007` |
| Engine build: wall time | 60 minutes (the target is under five) | `RF-ENGINE-007` |
| Engine build: memory | 75% of physical memory | `RF-ENGINE-007` |
| Engine build: disk | 30 GiB for one build directory | `RF-ENGINE-007` |
| Game process: memory | 75% of physical memory | `RF-ENGINE-007` |
| Game process: wall time | No limit while the user plays; automated runs set an explicit limit | `RF-ENGINE-007` |
| Archive unpack (mods, patches) | Entry count 10,000; ratio 100:1; total 4 GiB | `RF-IO-003` |
| Log and diagnostics size | Rotated; bundle at most 100 MiB | Oldest data dropped |

## 8. Temporary and cache directories

- All temporary files live under the data directory (`cache/`, build `work/`), never in a shared location such as the system temporary directory.
- Created with user-only permissions where the platform supports them; names are unpredictable; existing files are not reused without a hash check.
- Files are written atomically (temporary file in the same directory, flush, rename).
- Caches are disposable: deleting `cache/` never loses user data.

## 9. Residual risks and open items

- The recompiled game is arbitrary native code; limits reduce but do not remove the risk.
- The run-time compilation path (items 10 and 12) has not been exercised; its controls are proposals until reviewed.
- Plugin trust model and signed updates are decisions for later phases and are not specified here.
- Limits in section 7 are unvalidated numbers.
- Legal questions outside security are tracked elsewhere (ADR-0001, risks).

See also: [security research](../research/security.md), [ADR-0001](../adrs/0001-project-license.md), [policies](../development/policies.md).
