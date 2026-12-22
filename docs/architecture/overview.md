# Architecture overview

## Summary

- REFORGEON is a Rust desktop platform (a GPUI Kit launcher and a CLI) that turns a console disc image the user owns into a native program on the user's own machine, and manages those programs. PlayStation 2 is the first console; PlayStation Portable is planned next ([ADR-0015](../adrs/0015-universal-platform-direction.md)).
- The PlayStation 2 recompiler and runtime are the project's own Rust crate, `reforgeon-ps2` ([SDD-060](../sdds/060-ps2-native-engine.md)); the launcher builds games with it.
- An adapter for an external engine process (`reforgeon-engine`) is still in the code; whether it stays is not decided.
- The sequence and data flow sections after section 3 were written for that external engine and have not been redrawn.
- The project never distributes disc images, BIOS, game assets, generated game code or recompiled binaries.
- This is a design document, not a claim about supported platforms. On 2026-12-22 no title is playable.
- Names, states, commands, events and file formats are defined in [`../sdds/000-shared-definitions.md`](../sdds/000-shared-definitions.md). Research is in [`../research/index.md`](../research/index.md).

## 1. Context

Who and what the system talks to. The user supplies a disc image; the system downloads a pinned toolchain only on first preparation; no telemetry leaves the machine.

```mermaid
flowchart LR
    user([User])
    subgraph host[User's machine]
        platform[REFORGEON<br/>CLI and GUI]
        engine[Rust recompiler<br/>reforgeon-ps2]
        game[Built game<br/>native program]
        data[(Data directory)]
        disc[(Disc image<br/>read-only)]
    end
    pins[Pinned toolchain archives<br/>checked by SHA-256]
    oracle[Reference emulator<br/>test oracle, planned]
    patches[Third-party patch server<br/>opt-in per game]

    user --> platform
    platform -->|reads| disc
    platform -->|stores metadata| data
    platform -->|calls| engine
    engine -->|generates| game
    platform -->|spawns| game
    platform -.->|first preparation only| pins
    platform -.->|only if user opts in| patches
    oracle -.->|differential tests, not shipped| platform
```

The solid arrows are the normal flow. Dashed arrows are optional or test-only: the toolchain download happens once and can be disabled (`--offline`), the patch lookup is off by default, and the oracle is used by the project's tests only.

## 2. Components

Crates at foundation, with the layering that governs them.

```mermaid
flowchart TB
    app[reforgeon-app<br/>GPUI Kit launcher]
    cli[reforgeon-cli<br/>binary reforgeon]
    core[reforgeon-core<br/>library, jobs, settings, reports, storage]
    disc[reforgeon-disc<br/>ISO, CHD, identify, SHA-256]
    analysis[reforgeon-analysis<br/>ELF metadata, C2 evidence]
    input[reforgeon-input<br/>controllers]
    ps2[reforgeon-ps2<br/>PS2 recompiler and runtime]
    eng[reforgeon-engine<br/>external engine adapter]
    ext[[Engine process<br/>external, C++]]

    app --> core
    cli --> core
    core --> disc
    core --> analysis
    core --> input
    core --> ps2
    core --> eng
    ps2 --> disc
    ps2 --> input
    eng -. child process .-> ext
```

| Component | Responsibility |
| --- | --- |
| `reforgeon-disc` | Open ISO and CHD images, read ISO 9660, parse `SYSTEM.CNF`, identify the game, hash the image by streaming |
| `reforgeon-analysis` | Metadata of the boot executable: ELF headers, sections, segments, instruction-class counts, IOP module list; evidence for level C2 |
| `reforgeon-engine` | The `Engine` trait and the external-engine adapter: prepares the toolchain, builds and runs through child processes, parses engine output into events |
| `reforgeon-ps2` | The PlayStation 2 recompiler and runtime in Rust: boot executable to native program |
| `reforgeon-input` | Controller input mapped to the console's pads |
| `reforgeon-core` | The only application logic: library, jobs and state machines, settings, saves, patches, mods, compatibility reports, storage layout |
| `reforgeon-cli` | Command-line interface over `reforgeon-core` with JSON output |
| `reforgeon-app` | GUI over `reforgeon-core`; created only after the GUI design gate |

`reforgeon-app` and `reforgeon-oracle` exist since `v0.5.0` and `v0.2.0`. Planned and not created: `reforgeon-mcp`, and the crates of the layers below. Crate names change to `reforgeon-*` with EPIC-028 (ADR-0019). Public interfaces are in section 13 of the shared definitions.

### Universal platform layers

Decided by ADR-0015. Of the layers drawn below, only the platform and the PlayStation 2 runtime have code.

```mermaid
flowchart TB
    subgraph platform[Platform, Rust, exists]
        ui[Launcher and CLI]
        corel[Core: library, jobs, settings, saves, reports]
    end
    subgraph contracts[Console-independent contracts, Rust, EPIC-031]
        registry[Console registry:<br/>identify, analyse, save and input model]
        contract[Engine contract version 2:<br/>structured events, capabilities,<br/>guest, host and target]
    end
    subgraph kit[Recompilation kit for the MIPS family, Rust, EPIC-036]
        dec[Decoders]
        disco[Function discovery]
        emit[C emitter]
        interp[Fallback interpreter]
    end
    subgraph hostl[Host layer, Rust plus the C libraries of ADR-0017]
        gfx[Graphics: wgpu]
        io[Window, input, audio: SDL3]
        codecs[Codecs: FFmpeg]
        pack[Toolchains and packaging per target]
    end
    subgraph runtimes[One runtime per console]
        ps2[PlayStation 2:<br/>own Rust runtime, ADR-0015]
        psp[PlayStation Portable:<br/>new Rust runtime, ADR-0016]
    end
    ui --> corel --> registry
    corel --> contract
    contract --> ps2
    contract --> psp
    psp --> kit
    psp --> hostl
```

| Term | Meaning |
| --- | --- |
| Guest | The console a game comes from |
| Host | The machine REFORGEON runs on |
| Target | The system a game is built for. When it differs from the host, the build is an export and the launcher cannot run it. Android is only ever a target (ADR-0018) |

Rules that come with the layers:

1. A console's code lives behind the console registry and in that console's own crates. Scheduler, storage, settings mechanics and events stay console-neutral.
2. Sharing happens inside one instruction-set family. There is no intermediate representation for every instruction set.
3. Runtimes are not shared between consoles.
4. On desktop targets an engine and a built game are child processes (section 6). On Android the runtime is a library inside the exported package.
5. New code is Rust. The register of exceptions is ADR-0017.

### Layering rule

1. `reforgeon-app` and `reforgeon-cli` depend only on `reforgeon-core`.
2. `reforgeon-core` depends on `reforgeon-disc`, `reforgeon-analysis`, `reforgeon-engine`, `reforgeon-input` and `reforgeon-ps2`. `reforgeon-ps2` depends on `reforgeon-disc` and `reforgeon-input`.
3. `reforgeon-disc`, `reforgeon-analysis` and `reforgeon-engine` do not depend on each other or on `reforgeon-core`.
4. Nothing depends upward. A new dependency edge needs an ADR.
5. The GUI and the CLI contain no business logic; anything both need goes to `reforgeon-core`, so a future MCP server is a thin wrapper over the same API.

## 3. Deployment

Where each part lives on a user's machine. Windows 11 x86-64 is the first target; Linux x86-64 and macOS ARM64 follow, and "supported" will mean proven by a real test on that platform. Android ARM64 is a build target only: the package is built on one of these desktop hosts and moved to the device (ADR-0018).

```mermaid
flowchart TB
    subgraph install[Application install, GPL-3.0 distribution]
        cliexe[reforgeon]
        appexe[reforgeon-app]
    end
    subgraph datadir[Data directory, per user]
        cfg[config.toml, library.json]
        games[games/GameId/<br/>identity, analysis, settings,<br/>saves, patches, mods, reports]
        eng[engine/commit/<br/>fork snapshot and pinned toolchain]
        builds[builds/GameId/BuildId/<br/>generated code and executable<br/>never shared]
        misc[cache, logs, diagnostics]
    end
    discfile[(Disc image<br/>stays where the user keeps it)]

    cliexe --> cfg
    appexe --> cfg
    cliexe --> eng
    cliexe --> builds
    cliexe -. read only .-> discfile
```

Rules:

- Everything the project writes lives inside the data directory; nothing is installed system-wide and no administrator rights are needed.
- `builds/` holds translations of the game's own code. It is never uploaded and is excluded from diagnostic bundles.
- The disc image is never copied into the library; the engine receives a private staged copy inside the build's working directory, never a hard link to the original.
- The toolchain is downloaded on first use at pinned versions and verified by SHA-256; afterwards nothing needs the network ("offline-first"). A fully offline installer is decided at the public phase.
- Release packaging, signing and distribution channels belong to a later stage and are not specified here.

## 4. Sequence: import, identify, analyse, build, run, report

The end-to-end flow of the first milestone (M1), as the CLI would drive it. The GUI issues the same operations through `reforgeon-core`.

```mermaid
sequenceDiagram
    autonumber
    actor U as User
    participant C as CLI or GUI
    participant K as reforgeon-core
    participant D as reforgeon-disc
    participant A as reforgeon-analysis
    participant E as reforgeon-engine
    participant P as Engine process
    participant G as Built game

    U->>C: library add image
    C->>K: add(image)
    K->>D: open and identify (read-only)
    D-->>K: Identity, image hash (level C1)
    K-->>C: game state imported, identity.json written
    U->>C: analyze GameId
    K->>D: read boot executable bytes
    K->>A: analyze(bytes)
    A-->>K: Analysis (level C2)
    K-->>C: analysis.json written
    U->>C: engine prepare
    K->>E: prepare
    E->>P: download, verify SHA-256, unpack (first time)
    E-->>K: engine.verify.result events
    U->>C: build GameId
    K->>E: build(request)
    E->>P: port script, native-only, staged disc copy
    P-->>E: stage lines 1 to 6
    E-->>K: build.stage events, build-manifest data (level C3)
    U->>C: run GameId
    K->>E: run(request)
    E->>G: start with disc path and memory card
    G-->>E: exit status
    E-->>K: run.started, run.exited
    U->>C: report GameId
    K->>K: assemble evidence into compat-report (levels C4 and above need run evidence)
    K-->>C: .json and .md report, game state updated
```

Notes:

- Analysis is evidence for C2 and is not a prerequisite of a build.
- Every step is a job with a `JobId`; progress, logs and failures are events (shared definitions, section 7). Cancellation terminates the child process tree and ends the job as `cancelled`.
- Levels C4 and above require evidence from a run, such as frame statistics and the exit status, and a person confirms C5 and C6 unless a scripted input sequence is available.

## 5. Data flow

What data moves where, and what is deliberately excluded from sharing.

```mermaid
flowchart LR
    img[(Disc image)] -->|read-only| disc[reforgeon-disc]
    disc -->|identity| idj[identity.json]
    disc -->|boot executable bytes| ana[reforgeon-analysis]
    ana -->|counts and names only| anj[analysis.json]
    img -->|staged private copy| eng[reforgeon-engine]
    eng --> proc[Engine process]
    proc -->|generated code and executable| bld[builds/ never shared]
    proc -->|log, stage timings| man[build-manifest.json]
    bld --> run[Built game run]
    run -->|exit status, frame statistics| rep[compat-report.json and .md]
    man --> rep
    anj --> rep
    idj --> lib[library.json]
    rep --> lib
    rep --> share{{Safe to share:<br/>metadata only}}
    idj --> share
    anj --> share
    bld -. excluded .-> diag[diagnostic bundle]
```

| Data | Kind | Shareable |
| --- | --- | --- |
| `identity.json`, `analysis.json`, `build-manifest.json` (without engine log), `compat-report.json` | Metadata: serial, sizes, counts, names, durations, statistics | Yes |
| Engine log | May echo names from the game; short lines only | Review before sharing |
| `builds/` contents | Translation of the game's own code | No, never |
| Disc image, BIOS, saves, mods | The user's own data | Not by the project |

Game data and automated contributors: tools and agents working on the project see metadata only (addresses, sizes, counts, names, short strings). The one narrow exception is short disassembly excerpts of IOP middleware modules (for example audio streaming drivers) during a time-boxed, logged investigation. Game code itself stays out.

## 6. Process isolation

| Process | Trust | Isolation |
| --- | --- | --- |
| `reforgeon` / `reforgeon-app` | Trusted project code | Runs as the standard user; forbids `unsafe` at foundation |
| Engine (build) | Processes untrusted input (a disc) and runs a compiler on generated code | Separate child process in a dedicated working directory under the data directory; job object (Windows) or process group for cancellation; limits on time, memory and disk; no system-wide install, no administrator rights; engine self-update disabled |
| Built game | Executes a translation of untrusted code | Separate child process; same cancellation and limits; saves limited to the per-game directory |
| Reference emulator (oracle) | Third-party, copyleft | Separate process, used by tests only; never linked |

Disc images, ELF files, CHD files, mods and patch files are all untrusted input: parsers bound their reads, reject malformed structures with stable error codes, and every path is checked to stay inside its root. The threat model is a separate document under `docs/security/`.

## 7. Universal versus per game

| Universal (project code) | Per game (data) |
| --- | --- |
| Disc, ISO 9660 and CHD reading, identification | The serial and metadata under `games/<GameId>/` |
| ELF analysis and statistics | `analysis.json` of that game |
| Engine adapter, job runner, state machines | Build manifests of that game |
| Settings mechanism and defaults | `settings.toml` of that game |
| Save, patch and mod management | `saves/`, `patches/`, `mods/` of that game |
| Compatibility reporting logic | Reports and the per-game criteria for C9 |

Rule: universal code never contains per-game logic. A special case for one title is expressed as a data file in that game's directory (or in a compatibility page), never as an `if` on a serial in code. A defect that needs game-specific handling in the engine is fixed in the engine fork or recorded as a compatibility issue, not worked around in `reforgeon-core`.

## 8. Project code versus the engine fork

Historical since 2026-12-22: the fork is no longer the PlayStation 2 runtime. The table and the provenance rules still apply while the adapter is in the code.

| | Project's own crates | Engine fork |
| --- | --- | --- |
| Language | Rust | C++ (upstream) |
| Licence | `MIT OR Apache-2.0`; the desktop app is distributed under GPL-3.0 (ADR-0001) | MIT, as upstream |
| Role | Platform: library, jobs, contract, reports, GUI | Recompiler and runtime for the first phases |
| Boundary | Defines the engine contract and its version | Driven only through the command-line scripts as a child process |
| Changes | Normal development | Fixes land in the fork; contributions to upstream case by case with maintainer approval |
| Provenance | No copyleft code copied or linked | Pinned to a commit; the provenance of each pinned commit is audited before use |
| AI-assisted work | Allowed with disclosure in the pull request and human review | Same |

The fork is a separate repository, not a directory inside the workspace. Its attribution and maintenance are tracked as EPIC-016. Swapping the engine must not change the CLI, the GUI or the stored formats, which is why the contract (`engine_contract_version`) is owned by this project.

## 9. Gate for an own Rust engine

**No longer in force since 2026-12-22.** The maintainer chose the own Rust engine as the PlayStation 2 runtime without passing this gate ([ADR-0015, amendment](../adrs/0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)). The text is kept as the record of what had been proposed.

Scope since ADR-0015: this gate applies to **replacing the PlayStation 2 engine or one of its modules** with Rust, together with the parity rule of ADR-0014. It does not apply to the PlayStation Portable runtime, which is new code under ADR-0016 and replaces nothing. "Phase 4" below refers to the previous roadmap; the current order is in `docs/plans/00-roadmap.md`.

The own engine (`reforgeon-ir`, `reforgeon-translate`, `reforgeon-runtime`, Phase 4) is not started on enthusiasm. Research shows the first phase is close to demonstrated with an existing engine, that the bottleneck is likely the renderer rather than the CPU translation, and that generic recompilation needs a run-time fallback in any case ([`../research/compiler-architecture.md`](../research/compiler-architecture.md)).

Status: **Proposed**. The criteria below are the project's proposal for the gate; the gate is fixed by an ADR that the maintainers must approve.

| # | Criterion | How it is measured |
| --- | --- | --- |
| G1 | The engine contract is stable and has a conformance suite that the first engine passes | Conformance suite result, contract version unchanged for a full milestone |
| G2 | The compatibility lab exists: test set tracked, levels recorded with engine references, oracle-based differential tests running locally and on redistributable fixtures | Report coverage of the test titles; differential suite on fixtures |
| G3 | A concrete problem is shown that the fork cannot solve at acceptable cost, for example a run-time compilation pause that needs no external compiler, or a defect class that fork fixes do not reach | Written evidence with measurements, attached to the ADR |
| G4 | The back-end hypothesis is proven by the spike on an R5900 translator subset (decoder, translation of a defined instruction subset, reference interpreter, differential fuzzing) | Spike S2 results against the abandonment criteria in the research |
| G5 | The share of executed code that came from a run-time fallback is measured on the test titles and reported | `fallback_fraction` in reports; if above about 20% of executed code in gameplay, the product is described as an emulator with an ahead-of-time cache |
| G6 | A parity target is defined: the own engine must reach at least the same compatibility levels as the first engine on the same titles, with build time and frame time no worse | Side-by-side reports with the same evidence rules |
| G7 | The `unsafe` policy for the new crates is decided by an ADR (justified, isolated, documented; generated code has its own policy) | Accepted ADR |
| G8 | Maintainer approval, recorded | ADR status Accepted |

Components of the first engine are replaced only after parity and a measured gain; replacing is never a goal in itself. If G3 fails, the platform continues with the engine fork and the work concentrates on compatibility, modding and extensions.

## 10. What this overview does not cover

- Engine internals and the translation approach beyond the contract (see the research).
- The GUI structure and visual design (after the GUI design gate, in `docs/design/`).
- The threat model, test strategy and release process (in `docs/security/`, `docs/testing/` and `docs/development/`).
- Per-game status (in `docs/compatibility/`).
