# Architecture

- Layering is fixed: `reforgeon-app` and `reforgeon-cli` depend only on `reforgeon-core`; `reforgeon-core` depends on `reforgeon-disc`, `reforgeon-analysis`, `reforgeon-input`, `reforgeon-ps2`. Nothing depends upward. Reason: the CLI and GUI must stay thin over one API.
- YAGNI: create a crate only when a task needs it. Planned crates (`reforgeon-oracle`, `reforgeon-mcp`, `reforgeon-ir`, `reforgeon-translate`, `reforgeon-runtime`) do not exist until their epic starts.
- The PlayStation 2 engine is the crate `reforgeon-ps2`, linked into `reforgeon-player`. A built game is a copy of that program and runs as a separate process (ADR-0022). There is no external engine.
- The platform is universal by architecture (ADR-0015). Use the three terms exactly: **guest** (the console a game comes from), **host** (the machine REFORGEON runs on), **target** (the system a game is built for). Never write code that assumes guest, host or target from one of the others.
- Console-specific code lives behind the console registry and in that console's own crates, once EPIC-031 creates the registry. Until then, new code must not add PlayStation 2 assumptions to console-neutral modules (scheduler, storage, settings mechanics, events).
- No intermediate representation shared by every instruction set, and no crate for a console or instruction set that no task needs yet.
- Rust for all new code. C and C++ only where ADR-0017 lists them.
- Universal code contains no per-game logic. Per-game data lives in data files under the game's directory.
- Canonical names (entities, IDs, states, commands, events, error codes, config keys, paths) come from `docs/sdds/000-shared-definitions.md`. If a name is missing, add it there first; never invent a local one.
- Every persisted JSON/TOML file carries `schema_version`.
- A significant decision needs an ADR. Status stays "Proposed" until the maintainers approve it.
- Principles: KISS, YAGNI, DRY, explicit contracts, composition over inheritance, correctness before optimisation, measure before optimising, secure defaults, least privilege.
