# ADR-0014: Native engine architecture and migration route

## Summary

- The engine, today a separate fork, becomes first-party code in this repository. Selected PCSX2 code may follow later under [ADR-0013](0013-gpl-licence-and-native-engine.md).
- Proposed route: a **staged mix**. First import the C++ engine unchanged. Then ship it from this repository. Rust modules and PCSX2 ports come later, one at a time, and only with a measured reason and a recorded go or no-go.
- The engine **stays a separate child process**, for security and so that it can be replaced.
- Delivery 1 brings in the MIT engine and its credited permissive material, such as BSD and zlib-style code. It adds no GPL code, does not change the project licence and does not wait for ADR-0013.
- Today's adapter and pin keep working throughout, so EPIC-025 is never blocked.
- The work plan is [EPIC-026](../plans/026-native-engine.md).

## Status

**Accepted** on 2026-11-28 (maintainer, planning interview), with one change to section 7: the engine is imported as **one import commit** that credits every author and links to the fork's history (option C of decision 2 in `docs/plans/026-decisions.md`). No history is rewritten, so no exception to linear history is needed and decision 3 does not apply.

**Superseded for the PlayStation 2 runtime** on 2026-12-22: the runtime is the project's own Rust engine, not an import of the C++ engine ([ADR-0015, amendment](0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)).

**Still Proposed:** publishing engine snapshots from this repository (decision 4), prebuilt engine libraries (decision 9) and freezing or archiving the fork (decision 10). Each is decided before its own step.

**Deciders:** the maintainers.

When accepted, this ADR supersedes only these parts:

| ADR | Superseded part | What stays |
| --- | --- | --- |
| [ADR-0002](0002-engine-as-external-process.md) | "Fork" in decision 6, and the rejection of engine source code in the workspace. Linking engine code into a launcher crate stays forbidden | The child process, the project-owned contract, no engine user interface or self-update, replaceability, and the limits of decision 7, including those not built yet |
| [ADR-0003](0003-engine-fork-in-cpp.md) | Decision 1 (separate repository) from the import, decision 5 (synchronisation) once the fork is frozen, and the consequence that keeps fork code out of the project's source tree | The C++ exception, **attribution before any distribution**, upstream contributions only with approval (decision 6), the audit of each pin, and no per-game logic in universal code. Decision 3 (MIT) applies until the switch in ADR-0013 |
| [ADR-0005](0005-toolchain-distribution.md) | Nothing. The pinned snapshot may come from a release of this repository | All of it, including the open decision on an offline installer |
| [ADR-0006](0006-unsafe-policy.md) | Nothing. Its Proposed part must be accepted before any Rust crate in the runtime contains `unsafe` | All of it, including `forbid(unsafe_code)` in the crates it names. The app exception recorded at that time ended with [ADR-0020](0020-launcher-ui-in-gpui-kit.md) |
| [ADR-0008](0008-runtime-reference-architecture.md) | Nothing. It keeps describing the runtime | The evidence classes, including what is unmeasured |

Gate G1 to G8 in `docs/architecture/overview.md` still applies to a new engine. Importing the existing engine does not pass it. Replacing a single module uses the parity rule in section 8.

## Context

These facts were checked with git on the fork's `reforgeon/base` at `955a125`:

- It has 319 commits, 33 of them merges, under 10 author names. Some names may belong to the same person. 22 commits are signed.
- It has 316 tracked files. The `.cpp` and `.hpp` files total 76,216 lines: 44,290 in `runtime/src`, 4,117 in `runtime/include`, 6,988 in `recomp`, 7,536 in `host` and 13,285 in `tests`. Another 2,678 lines are WGSL shaders.
- CMake has 66 `EXCLUDE_FROM_ALL` executables, a mix of tests and tools. None is registered with CTest. The fork's CI builds on Linux x86-64 and macOS arm64 and runs some of the disc-free tests. It has no Windows job.
- Five C++ files contain x86 intrinsics, and at least some of that code is behind compiler checks. The fork also builds on arm64 in CI. That does not show that a game runs there.
- The runtime can start a compiler for code it first meets during play, then load the resulting library (`runtime/src/live_build.cpp`). ADR-0008 records that this path has not been measured. A prebuilt runtime library therefore does not remove the need for a compiler.
- Two branches are not merged: `reforge/attribution` (`e3d07ac`, two commits) and `reforgeon/fix-vuregtest` (`28dd251`, one commit).
- The fork's history contains `docs/urban-reign/AE4BEBD3.pnach`, a patch file for one game that was later deleted. Checking only the current files does not find it.

The current adapter limits run time and log size, cleans the child's environment and can end the whole process tree. It has **no Windows job object and no memory limit**, as `crates/reforgeon-engine/src/lib.rs` says (roadmap blocker B-6). If the launcher crashes, child processes can keep running.

## Decision

### 1. Route

1. **Import.** Add the engine source under `engine/` with its notices. At the import commit, its tree equals that of the approved source commit. The launcher keeps using today's pin.
2. **Ship from this repository.** Publish a snapshot of `engine/` and add it as a second pin of the existing kind. Keep the old pin.
3. **Harden and measure.** Add sanitizers and fuzzing, and measure the build. Try a Rust module only if a supported way to deliver it exists.
4. **PCSX2 pilots.** After the licence switch and legal review, port one selected unit at a time. Each pilot sets its metric before work starts and may end as a no-go.

Every step keeps a working build, has a way back and may stop without undoing the steps before it.

### 2. Routes compared

No effort estimate is given, because no pilot has been measured.

| Route | Benefit | Cost and risk | Outcome |
| --- | --- | --- | --- |
| Import and maintain in C++ | Keeps today's behaviour and gives one place for fixes | Parsers stay in a memory-unsafe language; needs C++ reviewers | First step |
| Port everything to Rust | Could reduce memory-safety defects | A large behaviour surface to prove again. Generated games still need a C++ compiler unless the code generator also changes. `unsafe` stays necessary in places | Not proposed |
| Staged mix | Each change can be measured and reversed | Two languages and an FFI boundary if a Rust module is adopted | Proposed |
| Build on PCSX2's core | Mature hardware behaviour | It is an emulator with its own execution, memory and BIOS model. Adopting it would replace this architecture, not extend it | Not proposed |

### 3. Process boundary and security

- The launcher never links or loads engine code. Building and playing stay in child processes.
- Every step keeps the current protections: a private disc copy, a clean environment, no shell, limits on run time and logs, and process-tree termination.
- Before the project ships its first engine change from this repository, the missing limits of ADR-0002 are either built and tested or kept as an explicit open risk. A job object may need `unsafe` or a new dependency. That needs its own approval and must not weaken `forbid(unsafe_code)`.
- A process boundary is not a sandbox. The child runs with the user's permissions. No claim of stronger isolation is made without a test.
- Disc images, executables, saves and game streams are untrusted. So is generated code, because its input is untrusted. Tests cover generated text, paths, the compiler command line and loading compiled libraries during play.
- The optional exploration runs during a build also read the private disc copy. Moving file extraction to Rust would not remove the disc from the engine.

### 4. Rust, `unsafe` and FFI

- The C++ follows `.agents/rules/cpp.md`, which moves from fork rules to rules for `engine/`.
- Existing crates keep their lint level. The workspace sets `unsafe_code = "forbid"`, which a crate cannot override. An approved FFI crate therefore needs its own lint table with `deny`, not `lints.workspace = true`.
- An FFI crate needs the ADR-0006 rules: narrow exceptions, `// SAFETY:` comments, a small safe API, property tests, Miri where it applies and specialist review. Miri cannot check the C++ side.
- The C interface is versioned. It defines pointer and length rules, alignment, ownership, threads and errors. No panic or C++ exception may cross it.
- The toolchain on the user's computer has **no Rust compiler**. A Rust module needs either a pinned prebuilt library with the same ABI as the pinned toolchain, or a separately approved toolchain change. Without one of these, it is a no-go.

### 5. Toolchain, build size and build time

- The nine pinned archives stay. Publishing a snapshot does not approve redistributing them.
- Delivery 1 does not change user builds or downloads. It does make the repository and its CI larger. Measure and record the size of the clone, source archive and snapshot, and the CI time. Set budgets from those results.
- The recorded local baseline is one synthetic build on one computer: 1 second to translate, 6 to configure and 30 to build. The last figure does not separate the runtime from the generated code.
- Use a prebuilt runtime only after measuring the two parts separately, checking that its ABI and compiler flags match, and reviewing its notices and source obligations. Otherwise, keep compiling the runtime locally.

### 6. Platforms

- EPIC-024 covers the launcher's platform builds. Its branch now assesses Windows, Linux and macOS on x64 and arm64, but it does not add engine support. Only Windows x86-64 has a toolchain in the built-in pin.
- A fork CI build does not make a platform supported. Each engine target needs its own pinned toolchain, tests and a recorded real run.
- Vector code ported from elsewhere must match a scalar reference on every target it supports.

### 7. History, pin and fork

- **Source commit.** Before the import, a new reviewed commit in the fork combines `e3d07ac`, `28dd251` and the notice corrections required by EPIC-026. It gets a new tag. `reforgeon/base` is never rewritten and existing tags never move.
- **Content.** The check covers every file version the import would bring in, not only the current files. Game patches, unlicensed files and other disallowed content stay out.
- **Method.** EPIC-026 section 6.5 compares the methods. The maintainer chose **one import commit** (2026-11-28): it adds the files and notices under `engine/`, lists every author of the fork's history and links to the source commit. Line-by-line history stays in the unchanged fork and its backup bundle. The import commit is never described as the original authorship of the code.
- **Landing.** The import commit goes through the normal release branch with linear history. The history-preserving methods (`git filter-branch`, `git filter-repo`) and their one-time merge commit are not used.
- **Pin.** The current format already has a commit, archive URL, size, hash and toolchain. No new source kind or contract version is needed. The new pin names a commit of this repository.
- **Snapshot.** Archive only the `engine/` tree, with a fixed time (`git archive --mtime=<fixed time>`). Without `--mtime`, git uses the current time when it archives a tree, so the bytes change. The published file and its hash are the reference, because gzip versions can differ.
- **Release channel.** The launcher updater reads `releases/latest`. Publish engine snapshots as pre-releases with `--latest=false`, use an `engine-*` tag, and then check that `latest` still points to the launcher release. An engine tag must not match `v*.*.*`.
- **Published versions.** The pin in `v0.5.0` downloads its snapshot from the fork's release `reforge-base-955a125`. A later version cannot change that URL. Keep that repository's name and owner, and keep it public. Keep the tag, release and file too, and have a tested recovery copy.
- **Freeze or archive.** Either one needs separate approval from the maintainers. GitHub makes releases and tags read-only when a repository is archived. Before archiving, check an anonymous download. After archiving, check it again. If it fails, unarchive the repository.

### 8. Parity rule

- Before a replacement starts, record the old result, the fixture, the exact comparison and the permitted difference. Use exact equality unless a numerical tolerance is justified in advance.
- Integer, memory, register, flag, event-order and state results are compared exactly. Audio and image tests define the sample or pixel metric and the limit for each case.
- Fixtures are synthetic or have a recorded licence that permits redistribution. Discs, BIOS files and game-derived saves, traces or graphics dumps are never fixtures.
- A negative test must prove that the comparison can fail. Keep the old path until the new one passes. Remove it in a separate commit, so it can be restored.
- The result also reports fallback use, unsupported cases and skipped tests. Passing a unit test does not show that a game works.

## Decision drivers

- Keep today's build flow working and make each step reversible.
- Preserve authorship, notices and the records of existing pins.
- Keep untrusted input out of the launcher process.
- Put engine fixes and project reviews in one place.
- Base further changes on measurements, not expected compatibility.

## Alternatives considered

Section 2 compares the main routes. A submodule keeps engine review in a separate repository. An import commit without earlier history is simpler, but it loses line-by-line history here. It remains the fallback if the history import or its merge commit is refused.

## Trade-offs and consequences

- The repository becomes larger and has both Cargo and CMake builds.
- Upstream changes can no longer be merged directly. Each selected change needs review and a provenance record.
- `engine/` does not depend on workspace crates. Crates use it only through the adapter contract. An approved Rust runtime module would need a reviewed change to this rule.
- EPIC-015 and EPIC-021 can use `engine/` once the import is complete. EPIC-016 keeps its audit, pin and notice duties. EPIC-025 continues on the current adapter.

## Risks

| Risk | Mitigation |
| --- | --- |
| The import loses authors or files, or brings in unwanted old content | Compare authors, dates, commit graph and final tree. Scan all imported history |
| The special merge breaks the release process | Use a separate approved pull request. Wait until no release branch depends on the old `main` |
| An engine release breaks launcher updates | Use a pre-release with `--latest=false`, then check `latest` |
| Parity tests miss a regression | Use negative tests and independent checks. Keep the old pin |
| A process boundary is mistaken for a sandbox | List the missing limits in the security notes |
| Scope grows into a full rewrite | Give each module its own decision, metric and stop rule |

## Validation strategy

- Use the import checks in EPIC-026 and compare the import tree exactly with the approved source tree.
- Run the workspace checks, engine tests, parity tests and content checks at each gate.
- On Windows x86-64, the owner runs `prepare`, `verify`, an offline repeat, and a synthetic build and run. Only aggregate results are recorded.
- Test the old pin after every change to snapshot publishing or the fork's status.

## Conditions for reconsidering

- The import cannot meet its history, content or notice checks.
- A module misses its declared result. Keep the old code and record the no-go.
- Security tests show that the current process boundary is not enough.
- A compiler-free build design is proposed. That needs its own ADR.

## References

- [ADR-0013](0013-gpl-licence-and-native-engine.md) and [EPIC-026](../plans/026-native-engine.md)
- ADR-0002, 0003, 0005, 0006, 0008 and 0012
- `docs/engine/pin-record.md`, `docs/engine/upstream-sync.md` and `docs/engine/redistribution-review.md`
- [Archiving repositories](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories)
- [`gh release create`](https://cli.github.com/manual/gh_release_create)
- [`git filter-branch`](https://git-scm.com/docs/git-filter-branch) and [`git filter-repo`](https://github.com/newren/git-filter-repo/blob/main/Documentation/git-filter-repo.txt)
