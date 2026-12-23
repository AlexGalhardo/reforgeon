# EPIC-020: Guitar Hero III extension

## Summary

- Detailed plan, written on 2026-11-28 against `release/v0.4.0`. `EPIC-015` (the start-up stall investigation), `EPIC-012` (mods), `EPIC-008` (GUI), `EPIC-009` (settings) and `EPIC-021` (in-game menu) are detailed plans; `reforgeon-core` has the settings store and the patch store, but not mods, the GUI or the in-game menu. Nothing in this file is implemented. Not scheduled for a release train.
- Goal: an optional, separately installable extension for the rhythm title Guitar Hero III (`SLUS-21672`, named only descriptively; Guitar Hero is a third-party mark, D-15) that lists song packs the user keeps in a folder, validates them as hostile input, reads a documented community chart format into a neutral song model, hands song changes to the game through the mod mechanism of `EPIC-012` (never by editing the disc image), keeps a per-game audio latency offset, shows the rights notice before the first import, and is offered only for a build whose latest report is at level C6 or higher. It lives outside the workspace of the core, so the core builds and tests without it (`FR-GH-001`, `FR-VISION-011`).
- The rules that shape the plan. First, the title is at level C3 today (it builds and stalls at start-up, spike S1) and `EPIC-015` has not found the cause; so the extension can be built and tested on synthetic data and a fake engine, but nothing in it can be shown to work on the real title, and the gate (`FR-GH-003`) keeps it blocked until a report records C6. Second, agents never run the engine on a game or a BIOS and never read a disc, a game file, an audio file or a chart of the game (`.agents/rules/game-data.md`, ADR-0004); every step that needs the real game is a manual checklist for the owner that records aggregates only (section 8.2). Third, no source is verified for the game's own song and chart structures or its audio container, so the part that turns a neutral song into something the game loads is `BLOCKED` and is not approximated (section 6.2, D-6).
- Twenty tasks in the block `TASK-410` to `TASK-429`, all used. Sixteen are startable against synthetic data (`TASK-410` to `TASK-425`; `TASK-416` to `TASK-419` wait for precondition P-1, a small public path-screening entry point of `reforgeon-core` delivered by a separate core change shared with `EPIC-019` (section 6.7); `TASK-421` and `TASK-422` also wait for `EPIC-012` and `EPIC-021` to be integrated, `TASK-424` for an approved scope exception in the CI files); two are manual sessions for the owner (`TASK-427`, `TASK-429`); two are `BLOCKED` reserved implementation tasks (`TASK-426` GUI panel, `TASK-428` the real writer). The plan does not claim that any song loads, that any song is playable, or that audio is in sync.
- Requirements: `FR-GH-001`, `002`, `003`, `005`, `006`, `007`, `008`, `009`, `010`, `011`, `012` and `FR-VISION-011`, each partly or fully closed as section 4 states, with the blocked halves named. `FR-GH-004` belongs to `EPIC-015`.
- Reviewed and finalized by specialist-security on 2026-11-28 against `release/v0.4.0`: the gate reads the report of the library's latest build (not the newest file name; build ids are `bld-<UTC>-<hex>`, not ULIDs), user and stored paths go through a public core screening entry point (P-1, section 6.7) instead of a copy, the code-file deny-list became a positive signature check per allowed kind (`reforgeon_core::mods::reject_code_file` does not exist yet), the text rule uses the public `validate_patch_text`, and the extension lock file gets its own `cargo deny` step.
- Open owner questions: Q-1 to Q-9 in section 20, each with a recommendation. None adds a dependency outside the allow-list or `unsafe`. Q-1 (the extension host) needs an ADR before `TASK-426`.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-020` |
| Name | Guitar Hero III extension |
| Phase | 7 Guitar Hero III Extension |
| Milestone | Phase 7 |
| Priority | P3 |
| Size | L |
| Owner role | Senior, runtime and UI (the extension library and tools); the owner for every manual task |
| Status | `TODO` (detailed plan, not scheduled). `TASK-410` to `TASK-415`, `TASK-420`, `TASK-423`, `TASK-425` startable; `TASK-416` to `TASK-419` startable now that precondition P-1 (section 6.7) is delivered on branch `epic/010-saves`; `TASK-421`, `TASK-422`, `TASK-424` startable after the dependencies named in section 8.1; `TASK-426` and `TASK-428` `BLOCKED`; `TASK-427` and `TASK-429` manual and `BLOCKED` on `EPIC-015` and `EPIC-016` |
| Depends on | Precondition P-1 (a public path-screening entry point of `reforgeon-core`, section 6.7, shared with `EPIC-019`; for `TASK-416` to `TASK-419`), `EPIC-015` (the stall resolved and the title at C6; for the gate and the manual tasks only), `EPIC-012` (mod install and active set, for `TASK-421`), `EPIC-008` delivery 1 (for `TASK-426` only). Linked: `EPIC-009` (per-game settings: present in `reforgeon-core`), `EPIC-021` (registers `audio.latency_ms`, `TASK-422`), `EPIC-018` (catalogue mechanism for the notice, `TASK-413`), `EPIC-017` (release-content check) |
| Crates touched | New, outside the workspace of the core: `extensions/gh3/` (package `reforgeon-gh3`, library and binary, its own `Cargo.toml` and `Cargo.lock`). No file of `crates/` changes. `docs/research/`, `.github/workflows/ci.yml` (one job) and `.github/workflows/deny.yml` (one step), `TASK-424`, scope exception. Precondition P-1 (section 6.7) is a separate core change, not part of this epic |
| Branch | `epic/020-gh3-extension` from the active release branch |
| Target release | Not assigned (phase 7) |
| Wave | To be set by the orchestrator |
| Task identifier block | `TASK-410` to `TASK-429` (all twenty used; the roadmap moved this block here from `TASK-390` to `TASK-409`, which `EPIC-022` uses) |

## 2. Objective

After this epic, and once the owner has run the manual tasks, the repository holds an extension package that, for a game whose `GameId` is `SLUS-21672` and whose latest report records at least C6, lists the song packs of a user-chosen folder, validates each pack (size, shape, links, file kinds, hostile input), reads its chart and metadata into a neutral model, shows the rights notice before the first import, imports with progress, cancellation and registered error messages, stores a per-game song library, produces a mod folder for the mod store of `EPIC-012` and installs it through the public mod API with the disc image unchanged, and persists a per-game audio latency offset. For any other game, or a title below C6, its commands return a registered, explained refusal. A guard test finds no song, chart, audio, cover art or model weight in the extension tree, and a separate CI job proves that the core builds and passes without it.

What it does not do, and the plan says so: it does not convert a song into the game's own chart or audio structures (no verified source, `TASK-428` blocked), it does not make the title run (`EPIC-015`), it does not apply the latency offset in the engine (`EPIC-021` runtime half), and it ships no content.

## 3. Value

Today a custom song for this title means rebuilding the disc image on a PC with several tools and a hard song limit (`docs/research/guitar-hero.md`). A recompiled build could, as a hypothesis not yet verified, load packs from a folder instead. This epic builds everything of that path that can be built and tested without the game, keeps it out of universal code (`.agents/rules/architecture.md`: per-game logic never enters universal code), and leaves the real writer and the real-build proof as explicit, owner-run steps.

## 4. Requirements covered

### 4.1 Closed, partly closed or blocked by this epic

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-GH-001`, `FR-VISION-011` | Separate package outside the workspace, no `crates/` edit, no core dependency on it (`TASK-411`); the CI job that builds and tests the core with the extension absent (`TASK-424`). Closed when both pass | ADR-0008 | none |
| `FR-GH-002` | The supported list (`SLUS-21672`) and the refusal `RF-GH-001` for another `GameId` (`TASK-412`) | ADR-0004, ADR-0008 | SDD-040 |
| `FR-GH-003` | The gate: offered only at level C6 or higher, blocked with the reason below it (`TASK-412`); the real state is read by the manual `TASK-427`. The "extension work stays blocked until the stall is resolved" half is this plan's status and the gate; it is closed only when `TASK-427` records C6 | ADR-0008 | SDD-040 |
| `FR-GH-005` | Packs are read from a user folder and nothing is copied into the repository; the release-content guard (`TASK-423`); fixtures are built in test code. The release artefact check itself is `EPIC-017` | ADR-0001 | none |
| `FR-GH-006` | Mod folder generation and install through `ModsApi`, fake-engine run, image unchanged (`TASK-421`). Partly open: real loading needs the pinned fork (`EPIC-016`) and the real writer (`TASK-428`) | ADR-0002, ADR-0008 | none |
| `FR-GH-007` | The community chart format read into a neutral model with no copied code (`TASK-410`, `TASK-415`). Partly open: the "game's chart structure" half is `BLOCKED` (`TASK-428`, B-20-2). The acceptance sentence of the PRD is not met until then, and the plan says so | ADR-0001 | none |
| `FR-GH-008` | Library list, add, remove, per-song metadata and the import flow with progress and errors in the extension's command line and JSON (`TASK-417` to `TASK-419`). The GUI half (`EPIC-008`) is `BLOCKED` on Q-1 and an ADR (`TASK-426`) | ADR-0004, ADR-0008 | SDD-040 |
| `FR-GH-009` | The per-game offset persisted through the existing per-game settings, sharing the key `audio.latency_ms` that `EPIC-021` registers (`TASK-422`). Partly open: passing it to the engine needs the `EPIC-021` runtime half (blocked on B-1) | ADR-0004, ADR-0008 | SDD-040 |
| `FR-GH-010` | The feasibility record exists as a document with status "not assessed" and a merge rule (`TASK-425`); no limit-removal code is in scope. Closed in the sense of the acceptance criterion only when a later change merges after an assessed record | ADR-0008 | none |
| `FR-GH-011` | Only the guard: the tree contains no model weights (`TASK-423`). The optional generation feature is not implemented here (Q-8) | ADR-0001 | none |
| `FR-GH-012` | The notice text, its placement before the first import, an acknowledgement, and a test that finds it in the extension's catalogue (`TASK-413`, `TASK-418`). The GUI placement is part of `TASK-426` | ADR-0004, ADR-0008 | SDD-040 |

### 4.2 Left to other epics or blocked

| Item | Owner or reason |
| --- | --- |
| The start-up stall, the title reaching C6 | `EPIC-015` (finding) and `EPIC-016` (fork fix) |
| Converting a neutral song into the game's own chart, song-list and audio structures | `TASK-428`, `BLOCKED`: no permitted source is verified (B-20-2) |
| The engine applying overlays, mod sets and the latency offset | `EPIC-016` pin, `EPIC-021` runtime half, `EPIC-012` `TASK-248` |
| MIDI charts, audio decoding or transcoding | Not here (Q-3, B-20-3) |
| Chart generation from audio, model weights | Not here (Q-8, `FR-GH-011` is "could") |
| Function hooks and plugins | `EPIC-012` B-3 (needs an ADR) |
| Archive packs (zip) | `EPIC-012` B-1: no archive crate approved |
| Playability, audio drift of the title | After C6; tools of `EPIC-015`, manual session in a later plan |
| The other five test titles, other editions of the title | Not in scope |

## 5. Scope and out of scope

### 5.1 In scope

- The independent package, its error table, the gate (`TASK-411`, `TASK-412`).
- Rights notice and its catalogue (`TASK-413`).
- Pack metadata and chart readers, the pack validator, the library store, the import flow, the command line (`TASK-414` to `TASK-419`).
- The target-writer contract, the test-only neutral writer, pack to mod folder and install (`TASK-420`, `TASK-421`).
- The per-game latency offset (`TASK-422`).
- The release-content guard, the CI job, the song-limit feasibility record (`TASK-423` to `TASK-425`).
- Two manual checklists for the owner (`TASK-427`, `TASK-429`).

### 5.2 Out of scope

- Running the engine, a disc, a BIOS or the reference emulator by an agent, ever; reading a game file, a game audio file, a chart of the game or any game-derived listing. Fixtures are synthetic and built in test code.
- Any change to `reforgeon-core`, `reforgeon-disc`, `reforgeon-analysis`, `reforgeon-engine`, `reforgeon-cli`, `reforgeon-oracle` or `reforgeon-app` (the GUI panel of `TASK-426` is blocked and would need its own scope approval).
- Any use of the matching decompilation of this title, of the GPL toolkits or of any other emulator or recompiler source (ADR-0001): the chart format is described from public format documentation recorded in `TASK-410`, and no code is read or ported.
- Bundling songs, charts, audio, cover art, logos, model weights or a pack of any kind.
- Removing the song limit (`FR-GH-010` allows it only after a feasibility record).
- A new dependency: none is needed.

### 5.3 File scope

- `extensions/gh3/` (new, whole directory): `Cargo.toml`, `Cargo.lock`, `src/{lib,main,error,gate,notice,ini,chart,pack,library,import,target,modout,latency,cli,events}.rs`, `i18n/en.toml`, `i18n/pt-BR.toml`, `tests/*.rs`, `tests/support/`.
- `docs/research/gh3-chart-formats.md` (new, `TASK-410`), `docs/research/gh3-song-limit-feasibility.md` (new, `TASK-425`).
- `.github/workflows/ci.yml` (one new job) and `.github/workflows/deny.yml` (one new step for the extension's lock file): `TASK-424` only, and only after the orchestrator grants the scope exception (the files belong to `EPIC-017`).
- Shared files: the root `Cargo.toml` and root `Cargo.lock` are never edited. `docs/sdds/000-shared-definitions.md` is edited only by the orchestrator (section 6.6). `crates/` is read-only.

## 6. Design

### 6.1 Decisions

| Id | Question | Decision |
| --- | --- | --- |
| D-1 | Who touches the game | Only the owner. Agent tasks use synthetic packs built in test code and the fake engine. A senior who finds that a task needs the real game, a game file or a real song stops (section 17). Source of the rule: `.agents/rules/game-data.md` and `.agents/rules/testing.md`; "agents never run the engine on a game" is this plan's own stricter rule, set by the owner's briefing |
| D-2 | Where the extension lives | `extensions/gh3/`, a directory with its own `[workspace]` table in its `Cargo.toml` and its own `Cargo.lock`. The root workspace has `members = ["crates/*"]`, so the directory is not a member and the root files are not edited. Package `reforgeon-gh3`, library plus binary `reforgeon-gh3`. It may depend on `reforgeon-core` by path (the dependency points from the extension to the core, never the reverse); no `crates/` manifest names it. Every third-party dependency is on the allow-list (`serde`, `serde_json`, `toml`, `clap`, `sha2`, `thiserror`; dev: `proptest`, `tempfile`) at the versions the core pins. `unsafe_code = "forbid"` and the same lint table as the root (Q-2) |
| D-3 | How the extension reaches the launcher | Not in process. The extension is its own executable; the launcher may start it as a separate process and render its `--json` output (D-13). This keeps per-game logic out of `reforgeon-app`, needs no plugin ABI and fits ADR-0002's separate-process pattern, but it is a decision about the architecture of the launcher, so it is Proposed and needs an ADR before any `reforgeon-app` task (Q-1, B-20-1). Until then the extension is usable from its command line only |
| D-4 | Supported game and gate | A closed list `SUPPORTED_GAMES` with one entry, `SLUS-21672`. `gate(game, level) -> Gate` is a pure function: `Unsupported` for another `GameId` (`RF-GH-001`), `Blocked { level, required: C6 }` below C6 (`RF-GH-002`, the message names the level and the reason), `Offered` at C6 or higher. The level comes from the report of the game's latest build, never from "the newest file in the folder". `latest_level` opens the public `LibraryStore` of the core, takes `LibraryEntry::latest_build_id`, parses it with the public `reforgeon_core::engine::BuildId::parse` (form `bld-<yyyymmddThhmmssZ>-<8 hex>`, not a ULID; two builds in the same second would not sort by time, so file names are never sorted), and reads exactly `DataDirLayout::reports_dir(game)` joined with `<BuildId>.json` (the name `core_report.rs` writes; the `.md` twin and `runs.jsonl` in the same folder are never read). The path goes through `DataDirLayout::confine`, `symlink_metadata` (a link is refused) and a bounded read of at most 1 MiB with `take(cap + 1)`; the JSON (shape of SDD-000 11.6) is parsed into a private struct that ignores unknown keys and `CompatLevel`'s `FromStr` parses `level`. No library entry, no latest build, no report for that build, or a report over the cap or malformed, each means `Blocked` with its own fixed reason, never a panic; a report of an older build never opens the gate. The gate has no override flag. The commands that change the library or the mod set require `Offered`; the commands that only read the library, show the notice or print status do not |
| D-5 | Per-game data | `games/<GameId>/extensions/gh3/` under the user's data directory: `songs.json` (schema 1, the library), `config.toml` (schema 1, notice acknowledgement). Path confinement through `DataDirLayout::confine`; writes through `write_versioned` and `write_atomic` of the core (both public); one writer at a time through an operating-system lock (`std::fs::File::try_lock`, as the core's `LockManager` does) on a fixed lock file in that directory, not a `create_new` marker that a crash would leave stale. The core's `LockName` is a closed enum (`Settings`, `Library`, `Game`, `Engine`) and the extension does not take the core's game lock, so hashing a large pack never blocks a core job. The library records point at the user's folder, they do not copy audio (packs are large and the user owns them); the record stores the folder's absolute path as returned by the core screening of section 6.7, so the file is local data and is never put in a report, a bundle or an event of the core (privacy test). On load every stored path is screened again with the same function (a tampered record naming a UNC, NT-namespace, device or relative path is refused, so the library file cannot make the extension touch the network), and every later use of a pack (`songs show` with revalidation, `mod build`) validates the folder again and refuses a changed fingerprint |
| D-6 | The target of a conversion | A song is read into a neutral model (`SongMeta`, `SongChart`, `AudioRef`) that is the project's own format. Writing it into the game's structures goes through `trait TargetWriter`. No verified, permitted source describes those structures or the audio container (the audio container is an inference in `docs/research/guitar-hero.md`; the public notes on the structures are unlicensed or copyleft, and agents cannot read the game). So the shipping binary has no writer: every convert, enable or install command returns `RF-GH-006` ("no verified target format yet"). A `NeutralWriter` exists only under the cargo feature `test-support` (off by default, never in a release build) to test the contract and the mod path with the fake engine; its output is not a game format and the test says so. `TASK-428` is blocked until a specification exists from permitted sources or from a behaviour description the owner derives under ADR-0004 (metadata and behaviour only, no listing) |
| D-7 | Chart input | One community text format first: the `.chart` section format with the `song.ini` metadata file, both described by public community documentation recorded in `TASK-410` with their licence status. Parsed by a new reader written from that description: both files are UTF-8 with at most one leading UTF-8 byte order mark (stripped once); a UTF-16 or UTF-32 byte order mark, invalid UTF-8 or a NUL byte is refused with a clear reason. Names that the content carries (the audio stream names of the chart's song section, any file named in `song.ini`) are compared, after the source-name rules of D-9, by exact match against the list of entries the validator already accepted; they are never joined to a path, resolved or opened, so no path from content is ever used. The reader keeps only what the neutral model needs (resolution, tempo and time-signature events, section events, per-difficulty note events with lane, length and flags). MIDI charts are a follow-up after a hostile-input review (Q-3). No code from a project whose licence forbids copying is read or ported (ADR-0001) |
| D-8 | Hostile input limits | Constants in `limits.rs`: `song.ini` at most 64 KiB, 512 lines and 1,024 bytes per line; chart file at most 8 MiB, 400,000 lines and 4,096 bytes per line, 100,000 note events per difficulty and part, 20,000 tempo or signature events, section and event names at most 100 characters (the line cap also bounds the total of events of all tracks); resolution 1 to 65,535; ticks and lengths within `u32`; numeric fields of `song.ini` are decimal integers only (no float, no exponent, at most 10 digits), `delay_ms` within -60,000 to 60,000 and `length_ms` within 0 to 86,400,000, anything else refused; a pack folder at most 128 entries, depth 3, any one audio file at most 256 MiB, a pack at most 1 GiB in total (summed with checked arithmetic before any file is hashed); one import folder at most 2,000 song folders and never more than the library has room for; library at most 2,000 songs (Q-9). Text fields use the public core function `reforgeon_core::validate_patch_text` (no control, line-break or bidirectional character, bounded length), the rule the patch and mod validators share; nothing is re-implemented. Every number is checked arithmetic; a duplicate key or section is refused, never "last wins". A violation is `RF-GH-003` naming the file and the first offending item, never its content |
| D-9 | Pack validation | The folder path the user typed is first screened by the public core function of section 6.7 (NT-namespace, UNC, device and other non-disk forms refused before any access, so a typed path can never reach a network share). Then a read-only walk with `symlink_metadata`: links, junctions and other reparse points, special files, names with `:`, `?`, `*`, a separator, a trailing dot or space, a device name (the core's single table, reached through section 6.7, never a second copy), and two names equal under case folding are refused; extensions (compared lower-case) on an allow-list (`.ini`, `.chart`, `.ogg`, `.opus`, `.mp3`, `.wav`, `.png`, `.jpg`). Every file must also carry the positive signature of its own kind: `OggS` for `.ogg` and `.opus`, `ID3` or an MPEG frame sync for `.mp3`, `RIFF....WAVE` for `.wav`, the PNG and JPEG signatures, and valid UTF-8 text without NUL for `.ini` and `.chart`. A native-code file, script, archive (zip, 7z, rar, gzip) or any other kind renamed to an allowed extension fails that check, so no deny-list of code files is needed and `reforgeon_core::mods::reject_code_file` is not used (it does not exist on `release/v0.4.0`; `EPIC-012` is a plan, and its mod validator stays the second gate at install, `TASK-421`). Packs are folders only: an archive is refused, never opened, so there is no decompression and no compression-ratio limit to enforce (`EPIC-012` B-1). Files are opened through a bounded reader with a handle re-check (the file is the same file after open). Audio and images are never decoded: only size, the signature check and a SHA-256 are taken. A pack fingerprint is the SHA-256 over the sorted list of names, sizes and file hashes. A pack is refused as a whole |
| D-10 | Import flow | `import(folder, ctx)` runs the stages `scan`, `validate`, `read`, `register` and emits `ImportEvent`s (JSON lines: `import.started`, `import.progress { stage, done, total }`, `import.finished { songs, rejected }`, `import.failed { code, message }`) to a sink; a cancellation flag is checked between files and between stages, and a cancelled import writes nothing. The library file is written once at the end, atomically; a failure in the last step leaves the previous library unchanged. A folder with several song folders imports each valid one and lists each rejected one with its code; one bad song never blocks the others. The rights notice must be acknowledged before the first import (D-12); `RF-GH-005` otherwise |
| D-11 | Mod hand-off | The extension builds a mod folder (a `mod.toml` of schema 1 as `EPIC-012` section 6.2 defines it, with `files[].role = "replace"`) from the output of a `TargetWriter` and installs it with `Core::mods().install` as a disabled mod, then enable and order stay with `reforgeon mod`. The extension never writes into the mod store directly, never touches the disc image or its private copy, and does not name an engine option: the active set reaches the engine through the mod set file of `EPIC-012` (`--mod-set`, Proposed there). Which virtual disc paths a converted song replaces comes from the writer; none is invented here |
| D-12 | Rights notice | A short text, key `gh3.notice.rights`, in the extension's catalogue (D-14): the user must have the right to use every song and chart they import; the project ships none; the extension is not affiliated with or endorsed by the owners of the game or of any song. Shown by `notice show`, printed before the first `songs add`, and accepted with `notice accept` or the flag `--accept-notice` on that command. The acknowledgement is stored with the notice version in `config.toml` (per game, because the library is per game) and a new notice version asks again. Wording is the owner's (Q-5) |
| D-13 | Output | Every command supports `--json` (one object, or JSON lines for events); human text passes through a sanitiser that strips control and bidirectional characters. Errors carry a registered code `RF-GH-NNN`, a message and a hint; host paths are shown only for the folder the user typed. Exit codes: 0 success; 1 for `RF-GH-001` to `RF-GH-006`; 2 for usage errors and `RF-GH-007` (the same meaning as exit 2 in SDD-000). No new exit code |
| D-14 | Catalogue of the extension | `i18n/en.toml` and `i18n/pt-BR.toml`, tables `key = "text"` with `schema_version = 1`, parsed with `toml`. A test fails when a key used by the code is missing from `en`, or when the two files differ in their key sets. When `EPIC-018` hosts extension panels the keys move to its `.po` mechanism (Q-6); the key names stay |
| D-15 | Names and marks | Guitar Hero is a third-party trademark. The documents and the code name the title only descriptively ("Guitar Hero III: Legends of Rock, `SLUS-21672`"), as the compatibility page already does. The package and binary are `reforgeon-gh3` (`GH3` is the serial-based shorthand the repository already uses, Q-7). The extension displays "Rhythm-title extension for SLUS-21672" as its own name. No logo, icon, font, screenshot, song title list or trade dress of the game is used or bundled; extension content (icons, texts, sample data) is created by the project from scratch. The notice (D-12) carries the non-affiliation statement |
| D-16 | Latency offset | The per-game offset is the existing settings key `audio.latency_ms` that `EPIC-021` D-12 registers (Proposed there) at per-game scope; the extension does not add a second key and does not store it in its own file. `latency set <ms>` and `latency get` go through `SettingsStore` with the game id; the allowed range is the registry's. Applying it needs the engine option that `EPIC-021`'s runtime half defines and is `BLOCKED` on B-1; the command says "stored, not yet applied by the engine" while `Engine` reports no support. If the key is not registered when `TASK-422` starts, the task stops (the SDD-000 addition of `EPIC-021` `TASK-370` is its precondition) |
| D-17 | Song-limit removal | Out of the code path. `docs/research/gh3-song-limit-feasibility.md` states status `not assessed`, what an assessment needs (a behaviour description of how the song list is held, from permitted sources, and a test that saves made before the change still load), and the merge rule: no change that removes or raises the limit merges until the record reads `assessed-safe` with the evidence class and the owner's sign-off |
| D-18 | Chart generation and models | Not implemented. The guard test (`TASK-423`) refuses model-weight file kinds in the tree. If a later epic adds an optional generator it is off by default, local, lists the licence of each model it can use, and ships no weights (`FR-GH-011`) |
| D-19 | Evidence and levels | The extension never writes a compatibility level or an attestation, and no output of this epic is a "supported" or "playable" claim. The gate reads a level; it does not grant one |

### 6.2 What is startable and what is not

| Piece | State | Why |
| --- | --- | --- |
| Package, gate, notice, readers, guard, record | Startable | Synthetic data only; `reforgeon-core` types and stores exist |
| Validator, library, import, command line (`TASK-416` to `TASK-419`) | After precondition P-1 | They screen user-typed and stored paths and check device names, which needs the public core entry point of section 6.7 |
| Pack to mod folder and install (`TASK-421`) | After `EPIC-012` is integrated | Needs `ModsApi` and the manifest rules |
| Latency offset (`TASK-422`) | After the `audio.latency_ms` registration of `EPIC-021` | The key must exist in SDD-000 first |
| CI job (`TASK-424`) | After a scope exception for `ci.yml` | File owned by `EPIC-017` |
| Real writer (`TASK-428`) | `BLOCKED` | No permitted, verified source for the game's structures or audio container (B-20-2) |
| GUI panel (`TASK-426`) | `BLOCKED` | Needs the extension-host ADR (Q-1) and `EPIC-008` delivery 1 |
| Gate in practice (`TASK-427`), real-build session (`TASK-429`) | `BLOCKED`, manual | Need `EPIC-015` solved, a pin (B-1) and the owner's own content |

### 6.3 Neutral model

Planned shapes (exact fields fixed by the tests of `TASK-414`, `TASK-415`, `TASK-420`):

- `SongMeta`: `name`, `artist`, `album`, `genre`, `year`, `charter`, `length_ms`, `delay_ms` (all optional text except `name`, bounded, text-field rule).
- `SongChart`: `resolution`, `tempo: Vec<(tick, micro_bpm)>`, `signatures: Vec<(tick, numerator, denominator_log2)>`, `sections: Vec<(tick, name)>`, `tracks: BTreeMap<(Difficulty, Part), Vec<Note>>` with `Note { tick, lane, length, flags }`. Unknown sections and events are counted in `ignored`, never kept as free text.
- `AudioRef`: `role` (`song`, `guitar`, `rhythm`, `drums`, `vocals`, `crowd`, `preview`, `other`), file name, size, SHA-256, kind from magic bytes.
- `PackReport`: metadata, chart file name and format, audio refs, total bytes, fingerprint, the `ignored` counts, and a list of non-fatal notes.

### 6.4 Command line

| Command | Purpose | Needs `Offered` |
| --- | --- | --- |
| `reforgeon-gh3 status <GameId>` | Supported, gate state with level and reason, notice state, library size, latency offset | no |
| `reforgeon-gh3 notice show` / `notice accept <GameId>` | Print the notice; record the acknowledgement | no |
| `reforgeon-gh3 songs add <GameId> <folder> [--accept-notice]` | Import a folder of song folders | yes |
| `reforgeon-gh3 songs list <GameId>` / `songs show <GameId> <song-id>` | Library with metadata, status, fingerprint | no |
| `reforgeon-gh3 songs remove <GameId> <song-id> --yes` | Remove the library record (never the user's files) | yes |
| `reforgeon-gh3 mod build <GameId> [--song <id>...]` | Convert the selected songs and install them as a disabled mod | yes |
| `reforgeon-gh3 latency get <GameId>` / `latency set <GameId> <ms>` | Per-game offset | no |

A song id is `s-` plus the first 12 hex digits of the pack fingerprint. Registered codes (D-13), proposed for SDD-000 as a separate extension section so that the core's registry test is not affected (section 6.6): `RF-GH-001` unsupported game; `RF-GH-002` extension blocked below C6; `RF-GH-003` pack or song rejected by validation; `RF-GH-004` song not found, or already in the library; `RF-GH-005` rights notice not acknowledged; `RF-GH-006` no verified target format available; `RF-GH-007` invalid value (latency out of range, bad song id).

### 6.5 Modules

`error.rs` (table and mapping), `gate.rs`, `notice.rs`, `ini.rs`, `chart.rs`, `pack.rs`, `library.rs`, `import.rs` with `events.rs`, `target.rs` (trait and test-only neutral writer), `modout.rs` (mod folder and install), `latency.rs`, `cli.rs` and `main.rs`. Each is small and pure where it can be; the file system is touched only by `pack.rs`, `library.rs`, `modout.rs` and `gate.rs` (the report read).

### 6.6 Proposed additions to the shared definitions (before the tasks that need them)

The orchestrator makes these. They are Proposed until then and the tasks that depend on them do not start earlier.

| Where | Addition | Needed by |
| --- | --- | --- |
| SDD-000, a new section 8.4 "Extension error codes", placed after 8.3 (not inside the 8.1 table: `error_table_matches_sdd_registry` takes the table rows that start with an `RF-` code from the `### 8.1` heading to the `### 8.2` heading, expects exactly 49 and compares them with the core's table, and the extension must not add code to the core) | The seven `RF-GH-*` rows of section 6.4 and the statement that extension codes are registered by the extension, with exit 1 or 2 as in D-13; the new area `GH` added to the area list that rule 2 of 8.2 names | `TASK-412` |
| SDD-000 11.2 | `games/<GameId>/extensions/<extension>/` with `songs.json` and `config.toml` for `gh3`, and the schema versions in 10.2 | `TASK-417` |
| SDD-000 9.1 | `audio.latency_ms` registered by `EPIC-021` `TASK-370` (not here); this epic adds no key | `TASK-422` |
| `docs/adrs/` | A Proposed ADR "Extension host" (D-3), status Proposed until the maintainers approve it | `TASK-426` |
| `docs/sdds/040-core.md` section on extensions, if the maintainers want one | Not needed by any startable task | none |

### 6.7 Core precondition P-1: a public path-screening entry point

On `release/v0.4.0` the screening of a user-typed path lives in `reforgeon_core::user_path`, which `lib.rs` declares as a private module; `screen`, `check`, `PathUse` and the device-name test `is_device_name` are `pub(crate)`. The extension cannot call them, and a copy in the extension would be a second device-name table and a second NT-namespace and UNC check, which `EPIC-012` section 6.3 (exactly one copy of the device-name table in the core) and its risk row "stop and report rather than write a second copy" forbid. `EPIC-019` (`library_add`, D-8) needs the same entry point.

Decision: the extension re-implements nothing and depends on one small, public core API delivered as a separate core change, outside this epic's file scope, that the orchestrator schedules once for `EPIC-019` and `EPIC-020` (whichever starts first). Its shape, to be fixed by that change's own review:

- `pub use user_path::{PathUse, PathRefusal}` and a public `screen_user_path(raw: &Path, usage: PathUse) -> Result<PathBuf, PathRefusal>` (the existing `check`, unchanged in behaviour), with `PathRefusal::as_str` public.
- A public `is_reserved_device_name(name: &str) -> bool` over the existing table (the existing `is_device_name`).
- No other item of `user_path` becomes public; the existing tests of `user_path` stay as they are and one test proves the public names call the same code.

Until P-1 is integrated, `TASK-416` to `TASK-419` do not start (section 17); the other startable tasks do not need it. This epic itself still edits no file of `crates/`.

## 7. Public contracts

Planned. Exact signatures are fixed by the tests of the named tasks. The package is a library plus a binary; nothing here is re-exported by a core crate.

```rust
// reforgeon-gh3 (extensions/gh3)
pub const SUPPORTED_GAMES: &[&str] = &["SLUS-21672"];
pub enum Gate { Unsupported, Blocked { level: Option<CompatLevel> }, Offered }
pub fn gate(game: &GameId, level: Option<CompatLevel>) -> Gate;                   // pure
pub fn latest_level(layout: &DataDirLayout, game: &GameId) -> Result<Option<CompatLevel>, GhError>;

pub struct GhError { pub code: GhCode, pub detail: String }                        // codes RF-GH-001..007
pub enum GhCode { UnsupportedGame, Blocked, PackRejected, SongState, NoticeNotAccepted, NoTargetFormat, InvalidValue }

pub fn parse_song_ini(bytes: &[u8]) -> Result<SongMeta, PackRejection>;            // pure
pub fn parse_chart(bytes: &[u8]) -> Result<SongChart, PackRejection>;              // pure
pub fn validate_pack(folder: &Path, cancel: &AtomicBool) -> Result<PackReport, PackRejection>;

pub struct Library; // open(layout, game), add(PackReport) -> SongId, remove, list, show
pub fn import(layout: &DataDirLayout, game: &GameId, folder: &Path, sink: &mut dyn FnMut(ImportEvent), cancel: &AtomicBool) -> Result<ImportSummary, GhError>;

pub trait TargetWriter { fn name(&self) -> &str; fn is_game_format(&self) -> bool; fn write(&self, song: &SongChart, meta: &SongMeta, audio: &[AudioRef], out: &mut dyn OutputDir) -> Result<Vec<OutFile>, GhError>; }
// NeutralWriter exists only with the feature `test-support`; the shipping binary has no TargetWriter and returns RF-GH-006.

pub fn build_mod(layout: &DataDirLayout, game: &GameId, songs: &[SongId], writer: &dyn TargetWriter) -> Result<ModBuild, GhError>;
pub fn notice_text(lang: &str) -> Result<String, GhError>;
```

`reforgeon-core` gains no function in this epic. The extension uses only public items of the core: existing ones (`GameId`, `DataDirLayout` with `confine` and `reports_dir`, `LibraryStore` and `LibraryEntry`, `engine::BuildId`, `CompatLevel`, `SettingsStore`, `validate_patch_text`, `write_versioned`, `write_atomic`), the screening entry point of precondition P-1 (section 6.7, a separate core change), and after `EPIC-012` `Core::mods()`. If one it needs is not public, the task stops (section 17) rather than edit the core or copy core internals.

## 8. Tasks

Task rules: one objective, one independent commit, tests with or before the code, an exact verification command and expected result. Commit trailer `Refs: EPIC-020 TASK-NNN`. Commands from the repository root. Test data is synthetic and built in test code or with `tempfile`; no pack, chart, audio or image is committed. The extension has its own manifest, so every cargo command passes `--manifest-path extensions/gh3/Cargo.toml` (written `X` below for brevity).

### 8.1 Repository tasks

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-410` | Format and licence record: the public descriptions of the chart and metadata formats this epic reads, with source, date accessed, licence status of each (verified, or "none stated, all rights reserved"), the sections implemented and excluded, why no GPL or AGPL code is used, and the statement that the game's own structures and audio container are not described here (no permitted source verified) | `docs/research/gh3-chart-formats.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/research/gh3-chart-formats.md` and `rg -n "TODO\|TBD" docs/research/gh3-chart-formats.md` | Lint 0 errors; no placeholder; every source row has a licence statement and an evidence class; no code excerpt, no game data, no song title list |
| `TASK-411` | Package skeleton and independence: `extensions/gh3/` with its own `[workspace]`, library and binary, allow-list dependencies and `reforgeon-core` by path, `forbid(unsafe_code)`, the lint table of the root, a placeholder `status` that returns the version; the independence test | `extensions/gh3/Cargo.toml`, `extensions/gh3/Cargo.lock`, `extensions/gh3/src/{lib,main}.rs`, `extensions/gh3/tests/independence.rs` | `cargo test X --test independence` and `cargo metadata --no-deps --format-version 1 \| rg -c "reforgeon-gh3"` and `cargo tree -p reforgeon-cli --depth 1` | Test passes; the root metadata count command prints nothing and exits 1 (no extension package in the root workspace); the CLI tree lists only `reforgeon-core` as a workspace dependency; the test also reads every `crates/*/Cargo.toml` and finds no `reforgeon-gh3` or `extensions/`, and reads the extension manifest and finds only allow-list dependencies, each pinned with `=` at the version the core pins, and the core path dependency; it also reads `extensions/gh3/Cargo.lock` and the root `Cargo.lock` and fails when a package of the extension lock is absent from the root lock or has another version or checksum (the extension adds no crate the root `cargo deny` has not checked), `reforgeon-gh3` itself and the workspace path crates excepted |
| `TASK-412` | Error table and gate (D-4, D-13): `GhError`, `GhCode`, the seven codes with exit codes, `SUPPORTED_GAMES`, pure `gate`, `latest_level` reading the report of `LibraryEntry::latest_build_id` (D-4); needs the SDD-000 8.4 rows | `extensions/gh3/src/{error,gate}.rs`, `src/lib.rs`, `tests/gate.rs` | `cargo test X --test gate` and `cargo test -p reforgeon-core error_table` | `SLUS-21672` at C2, C3, C5 is `Blocked`, at C6, C7, C9 `Offered`; `SLUS-20000` is `Unsupported` at any level; a fixture data directory with three reports reads only the one of the library's latest build, and a C6 report of an older build beside a C3 latest one stays `Blocked`; a game absent from the library, no latest build, no report for it, a report that is a link, a report of 1 MiB + 1 byte and a malformed report are each `Blocked` with a fixed reason, never a panic; the codes match the SDD-000 8.4 rows by a test that reads the document; the core's registry test still passes unchanged |
| `TASK-413` | Notice and catalogue (D-12, D-14): `notice_text`, `i18n/en.toml` and `pt-BR.toml`, the missing-key and key-set tests, the acknowledgement record in `config.toml` (schema 1) with the notice version | `extensions/gh3/src/notice.rs`, `i18n/en.toml`, `i18n/pt-BR.toml`, `tests/notice.rs` | `cargo test X --test notice` | The notice is found in both catalogues by key `gh3.notice.rights`; the two files have the same keys; a missing key fails the test; the English text contains the rights sentence and the non-affiliation sentence; a stored acknowledgement of an older version is "not accepted"; the pt-BR text is marked for native review in the hand-off (Q-5) |
| `TASK-414` | `song.ini` reader (D-7, D-8): bounded `parse_song_ini`, section and key rules, text-field rule, unknown keys counted not kept | `extensions/gh3/src/{ini,limits}.rs`, `tests/ini.rs` | `cargo test X --test ini` | A synthetic ini yields the expected `SongMeta`; a 64 KiB + 1 input, 513 lines, a control or bidirectional character, a name over the cap and a duplicate section are refused with `RF-GH-003` and no content in the message; a line over 1,024 bytes, a UTF-16 byte order mark, a NUL, a duplicate key, a float or out-of-range `delay`, and a field naming `../x` (kept as text, never resolved) are each covered; a leading UTF-8 byte order mark is accepted once; a property test over random bytes never panics and never allocates beyond the cap |
| `TASK-415` | `.chart` reader (D-7, D-8, section 6.3): sections, resolution, tempo and signature events, section events, per-difficulty note events, caps, checked arithmetic, UTF-8 and optional byte order mark, anything else refused | `extensions/gh3/src/chart.rs`, `tests/chart.rs` | `cargo test X --test chart` | A synthetic chart text (built in test code) round-trips to the expected model (notes sorted, lengths, tempo map); UTF-16 input is refused with the reason; 100,001 notes, a tick over `u32`, resolution 0, an unterminated section, a line over 4,096 bytes, a NUL, a duplicate section and a 400,001-line input are refused; a stream name such as `../../x.ogg` or `C:\x.ogg` in the song section is never resolved and is reported as an unmatched name; unknown events increase `ignored`; a property test never panics; a scan of every error message finds no input text |
| `TASK-416` | Pack validator (D-9), after precondition P-1: the typed folder screened through the public core entry point, the bounded walk, link and special-file refusal, name rules with the core device-name test, case-fold collisions, extension allow-list, positive signature per kind, bounded reads with handle re-check, SHA-256 and the fingerprint, the size totals, cancellation | `extensions/gh3/src/pack.rs`, `tests/pack.rs`, `tests/support/` | `cargo test X --test pack` | A synthetic pack (tiny files made with `tempfile`; audio files are a few bytes with a valid signature) validates and has a stable fingerprint independent of timestamps and enumeration order; a link inside the folder and as the folder, a FIFO (Unix), `a:b`, `CON.ogg`, `name.`, `Song.ogg` beside `song.OGG`, an ELF, a PE, a shell script and a zip each renamed `song.ogg`, a binary file renamed `notes.chart`, a depth-4 folder, 129 entries, a sparse audio file of 256 MiB + 1 byte, sparse files summing to 1 GiB + 1 byte, a missing chart, two charts and an audio file with the wrong signature are each refused before any hash is taken; on Windows a `\\server\share` and a `\\?\UNC\` folder are refused by the screening before any access; cancellation returns early; nothing is written; the hand-off states that the core screening and device-name test of P-1 are used and that no local table exists (a test greps `src/` for device-name literals) |
| `TASK-417` | Library store (D-5): `songs.json` schema 1 through `write_versioned`, the exclusive lock, add, remove, list, show, song ids, the 2,000-song cap, revalidation of every record on load, an unknown newer schema refused | `extensions/gh3/src/library.rs`, `tests/library.rs` | `cargo test X --test library` | Add then list round-trips and survives a reopen; remove deletes only the record and never a file of the pack (a test lists the user folder before and after); a second add of the same fingerprint is `RF-GH-004`; a tampered file with an unknown field, a bad id, a relative path, or (on Windows) a UNC or NT-namespace path is refused by the re-screening on load without touching that path; a record over 2,000 songs is refused; the library file itself is written only under the confined game directory; two writers serialise through the operating-system lock, and a lock file left by a killed process does not block the next writer; the file contains a host path, so a test confirms no event, report or output other than `songs show` prints it |
| `TASK-418` | Import flow (D-10, D-12): stages, `ImportEvent`s, cancellation, one-write-at-the-end, partial success with rejected list, the notice gate | `extensions/gh3/src/{import,events}.rs`, `tests/import.rs` | `cargo test X --test import` | A folder of three valid songs and one invalid imports three and reports the fourth with its code; a folder with 2,001 song folders, or more than the library has room for, is refused before any pack is hashed; progress events arrive in order with monotone counts; cancellation midway leaves the library byte-identical; a failure injected in the final write leaves the previous library; import without an acknowledged notice is `RF-GH-005` and reads nothing from the pack; the event stream passes the privacy scan (no path, no file content) |
| `TASK-419` | Command line (section 6.4): `clap` commands, `--json`, sanitised human text, exit codes, goldens, the gate applied to the mutating commands, refusal of `mod build` with `RF-GH-006` in the shipping build | `extensions/gh3/src/{cli,main}.rs`, `tests/cli.rs`, `tests/golden/` | `cargo test X --test cli` | Human and JSON goldens for `status`, `songs list`, `notice show`; `songs add` on a game at C3 exits 1 with `RF-GH-002` and a reason; another `GameId` exits 1 with `RF-GH-001`; a bad song id exits 2; every error line contains its `RF-GH-` code; stderr and stdout contain no path other than the typed folder; the help text offers no option that reads or prints a game file |
| `TASK-420` | Target-writer contract (D-6): the trait, `OutputDir` with confinement, the test-only `NeutralWriter` behind the feature `test-support`, a test that the default build has no writer and `convert` returns `RF-GH-006` | `extensions/gh3/src/target.rs`, `Cargo.toml` (feature only), `tests/target.rs` | `cargo test X --test target` and `cargo test X --features test-support --test target` | Default build: no writer, `RF-GH-006`; with the feature: the neutral writer writes a small JSON file for a synthetic song inside the confined output directory, and a path escaping it is refused; `is_game_format()` is `false` and the output names say so; the test states in its output that the neutral target is not a game format |
| `TASK-421` | Pack to mod and install (D-11, `FR-GH-006`): `build_mod` writes a `mod.toml` (schema 1) and the writer's files into a staging folder and installs it as disabled through `Core::mods().install`; end-to-end with the fake engine. Waits for `EPIC-012` `TASK-230` to `TASK-247` | `extensions/gh3/src/modout.rs`, `tests/modout.rs` | `cargo test X --features test-support --test modout` | With a synthetic game, a fixture pack and the neutral writer, the mod appears in `mod list` as `ok` and disabled; after enable and a fake-engine run the active set file lists the mod's file and the hash of the private image copy and of the original is unchanged before and after; a writer error leaves no mod installed; the extension wrote nothing into the mod store itself (a test snapshots the data directory before the install call and compares) |
| `TASK-422` | Latency offset (D-16, `FR-GH-009`): `latency get` and `latency set` through `SettingsStore` at per-game scope, range from the registry, a "stored, not applied" note. Waits for the `audio.latency_ms` registration of `EPIC-021` `TASK-370` | `extensions/gh3/src/latency.rs`, `tests/latency.rs` | `cargo test X --test latency` | A value set for the game survives reopening the store and does not change another game; global value untouched; a value outside the registry range is `RF-GH-007` and exit 2; if the key is absent from the registry the test fails with a message naming the missing precondition (the stop condition) |
| `TASK-423` | Release-content guard (`FR-GH-005`, `FR-GH-011`, D-15): a test that walks `extensions/gh3/` and refuses song, chart, audio, image, archive and model-weight file kinds by extension and by magic bytes, and any file over 1 MiB; a text scan for logo or asset file references; fixtures are created in `tempfile` at run time | `extensions/gh3/tests/release_content.rs` | `cargo test X --test release_content` | Pass on the tree; the test fails on a temporary copy of the tree with an added `.ogg`, `.chart`, `.mid`, `.safetensors`, `.onnx` or `.png` (each case proven by a mutation inside the test); the list of refused kinds is printed |
| `TASK-424` | CI job (`FR-VISION-011`): a job that runs fmt, clippy and the tests of the extension with `--locked`, and a step that proves the core is built and tested without it (root `cargo test --workspace` unchanged, root `cargo metadata --no-deps` lists no extension package); a second `cargo-deny` step in `deny.yml` with `manifest-path: extensions/gh3/Cargo.toml` and the root `deny.toml`, because the existing step checks only the root lock file. Needs the orchestrator's scope exception for `ci.yml` and `deny.yml`; the actions are pinned by commit SHA as the other jobs are, with `permissions: contents: read` and `persist-credentials: false` | `.github/workflows/ci.yml`, `.github/workflows/deny.yml` | `rg -n "extensions/gh3" .github/workflows/ci.yml .github/workflows/deny.yml` and the commands of AC-1, AC-2, AC-3, AC-4 run locally | The job and the deny step exist and use the same pinned actions and least-privilege permissions as the existing jobs; the local equivalents pass; the remote result is recorded by the orchestrator after the first push (an agent cannot push), and until then the criterion is "not verified remotely" |
| `TASK-425` | Song-limit feasibility record (D-17, `FR-GH-010`): status `not assessed`, what an assessment needs, the save-compatibility test to run, the merge rule, the evidence classes, and the statement that no code path exists | `docs/research/gh3-song-limit-feasibility.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/research/gh3-song-limit-feasibility.md` and `rg -n "TODO\|TBD" docs/research/gh3-song-limit-feasibility.md` | Lint 0 errors; no placeholder; the status line reads `not assessed`; no game data, no byte values, no listing |
| `TASK-426` | Reserved, `BLOCKED` (B-20-1, Q-1): the launcher panel for the song library (list, add, remove, import progress, error messages, the notice before the first import) rendered from the extension's `--json` output by a generic extension panel in `reforgeon-app`, with a testing backend. Not started | to be fixed after the extension-host ADR and a scope approval for `crates/reforgeon-app/` | not started | Needs the approved ADR, `EPIC-008` delivery 1 integrated and `EPIC-018`'s catalogue |
| `TASK-428` | Reserved, `BLOCKED` (B-20-2): the real `TargetWriter` for the game's song, chart and audio structures. Not started | not started | not started | Needs a specification from permitted sources or an owner-written behaviour description, a licence review of any source, and a decision on audio transcoding (no codec dependency is approved) |

### 8.2 Manual tasks for the owner

These need the real title, the pinned engine or the owner's own content. No agent runs them or reads their inputs; the owner records aggregates only (levels, counts, yes or no, durations), never a path, a BIOS name, a hash of a game or BIOS file, a song title list or a screenshot of the game. A manual task not run is stated as not run, never as passed.

| Task | Prerequisite | Checklist (exact) | Result to record |
| --- | --- | --- | --- |
| `TASK-427` | `EPIC-015` closed with a fix integrated in the fork, a new pin audited and `reforgeon engine prepare` run (B-1 and B-15-1 of `EPIC-015`), and owner evidence for levels up to C6 | 1. `reforgeon report SLUS-21672`; note the level and the `first_failing` reason. 2. `reforgeon-gh3 status SLUS-21672`; note the gate state. 3. If the level is below C6 the expected gate state is `Blocked` with that level; if C6 or higher it is `Offered`. 4. Confirm the original disc image is unchanged (size and modification time as before). | Level and fallback fraction ("not measured" while no counter exists), gate state, "gate matches level: yes/no", "original unchanged: yes/no". No path, no hash |
| `TASK-429` | `TASK-427` shows `Offered`; `TASK-428` delivered; the owner has songs and charts they have the right to use (own or properly licensed); `EPIC-012` and `EPIC-016` mod set option integrated | 1. Prepare one pack folder from content the owner may use. 2. `reforgeon-gh3 notice show` then `reforgeon-gh3 songs add SLUS-21672 <folder> --accept-notice`; note imported and rejected counts. 3. `reforgeon-gh3 mod build SLUS-21672`, then `reforgeon mod list SLUS-21672` to read the mod id and `reforgeon mod enable SLUS-21672 <mod-id>`. 4. `reforgeon run SLUS-21672 --max-seconds 300` (the flag is the Proposed one of `EPIC-015` `TASK-280`; without it, stop the run by hand after 300 seconds); note exit code. 5. Observe whether the game reaches its song selection and whether the imported song is listed (yes or no, no screenshot). 6. Using the audio tools of `EPIC-015`, record latency and drift for one song if the title plays audio. 7. `reforgeon-gh3 latency set SLUS-21672 <ms>` and note whether the engine reports it as applied. 8. Confirm the original disc image is unchanged. | Imported and rejected counts, exit code, "song listed in game: yes/no", latency and drift as numbers or "not measured", "offset applied by engine: yes/no", "original unchanged: yes/no". Reaching a menu is not a playability claim; no level is raised by this task |

Note (2026-11-28, implementation of `TASK-410` to `TASK-425`): the step 3 command lines of `TASK-429` took no game id and no mod id; fixed to the syntax of `EPIC-012` section 7. `clap` and `thiserror` are allow-listed but absent from the root `Cargo.lock`, so the lock-subset rule of `TASK-411` cannot hold if `TASK-419` adds them; the extension uses neither until the owner decides between a hand-written argument parser and relaxing that rule for these two crates (the root `cargo deny` would then not have checked them, which the extension's own deny step of `TASK-424` covers).

Startable order: `TASK-410`, `TASK-411`, `TASK-412`, then `TASK-413` to `TASK-415` in parallel (disjoint modules), `TASK-420`, `TASK-423`, `TASK-425`; after precondition P-1 (section 6.7) `TASK-416`, `TASK-417`, `TASK-418`, `TASK-419`; then `TASK-421` (after `EPIC-012`), `TASK-422` (after `EPIC-021` `TASK-370`), `TASK-424` (after the scope exception).

## 9. Test strategy

- Pure Rust, table-driven with property tests: the gate, both readers, the pack rules, the library rules, the notice and catalogue checks. They carry the logic of `FR-GH-002`, `003`, `005`, `007`, `011`, `012`.
- Filesystem tests with `tempfile`: the validator and the library on synthetic folders, including links, special files, sparse files, case and name collisions, and interrupted writes.
- End-to-end with the fake engine of `EPIC-004` and the mod store of `EPIC-012`: pack to mod to enable to run, image hash unchanged, active set file received.
- Privacy and content tests: outputs and events scanned for paths and file content; the tree scanned for forbidden file kinds, with mutation cases that prove the scan fails when it should.
- Documentation checks: markdown lint and a placeholder search on the two records.
- Not covered by any automated test, by design: whether the real title loads a converted song, whether the real chart structures are right, audio sync, the gate against a real report of the title, the CI job on the remote, Linux and macOS behaviour of the real title. These are the manual tasks and blocked tasks.
- Data: all synthetic. No game, BIOS, disc, song, chart of the game, audio or image enters the repository or an agent context.

## 10. Security

- Hostile input: a pack is untrusted user data. Every file is size-capped before a read, opened without following links, re-checked after open, and read with a take limit; parsers have caps on lines, events and bytes; no pack content is executed, evaluated or interpreted as a path; audio is never decoded, so no codec runs on hostile bytes.
- Code in packs: native-code and script files are refused by extension and magic bytes; the extension never launches anything from a pack.
- Data policy: the library file holds host paths and is local; it is not in reports or bundles. No excerpt, listing or byte pattern of the game is read, written or tested (ADR-0004). The notice tells the user the content must be theirs to use.
- Mod hand-off: only through the public mod API, whose validation applies again; the extension holds no write access to the mod store and never touches the image.
- Process and network: the extension starts no process and opens no socket; it adds no network use. Every typed or stored host path passes the core screening (section 6.7) before any access, so a UNC or NT-namespace path cannot make Windows contact a network share (and send credentials) on the extension's behalf; mapped drives and network mounts that look local are the residual the core documents.
- Content-named paths: names inside `song.ini` or a chart are matched against the validated entry list and never resolved (D-7).
- Resource limits: the caps of D-8 are checked before allocation or hashing; totals use checked arithmetic; the import is cancellable between files.
- Licensing: the chart format is implemented from public descriptions, recorded with their licences; no GPL or AGPL source is read or ported (ADR-0001); models and weights are neither bundled nor referenced.
- Supply chain: only allow-list dependencies at the core's pinned versions; the extension has its own lock file, kept a subset of the root lock by the independence test (`TASK-411`), built with `--locked` and checked by its own `cargo deny` step (`TASK-424`).
- Tests: `TASK-414` to `TASK-418`, `TASK-421`, `TASK-423`.

## 11. Performance

- No time budget is claimed. Parsing and validation are linear in input size and bounded by the caps of D-8; hashing a pack of up to 1 GiB is the dominant cost, done once at import with a progress event per file.
- The library list reads one JSON file of at most 2,000 records. Nothing here is on the game's run path.
- No frame-time or audio measurement of the title is produced.

## 12. Cross-platform

- Evidence platform for the manual tasks: Windows 11 x86-64, the owner's machine. The extension's tests run on Windows and Linux in CI (`TASK-424`); macOS is not built or run and no claim is made.
- Path rules follow the strictest platform (device names, trailing dots and colons refused on every platform), as the mod validator does. Link and FIFO tests are skipped with a message where the platform cannot create them (a recorded gap, not a pass).
- Line endings: documents LF; the library file is LF JSON.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` and `cargo fmt --manifest-path extensions/gh3/Cargo.toml --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo clippy --manifest-path extensions/gh3/Cargo.toml --all-targets --all-features -- -D warnings` | Exit code 0 |
| AC-3 | The core passes without the extension (`FR-GH-001`, `FR-VISION-011`) | `cargo test --workspace` and `cargo metadata --no-deps --format-version 1 \| rg -c "reforgeon-gh3"` | Tests exit 0 with no test added or ignored by this epic; the second command prints nothing and exits 1 |
| AC-4 | The extension passes | `cargo test --manifest-path extensions/gh3/Cargo.toml` and `cargo test --manifest-path extensions/gh3/Cargo.toml --features test-support` | Exit 0; the skipped tests (link or FIFO creation) are listed with their reason |
| AC-5 | Independence and layering | `cargo test --manifest-path extensions/gh3/Cargo.toml --test independence` and `cargo tree -p reforgeon-cli --depth 1` | Pass; no `crates/` manifest names the extension |
| AC-6 | Supported list and gate (`FR-GH-002`, `FR-GH-003`) | `cargo test --manifest-path extensions/gh3/Cargo.toml --test gate --test cli` | Pass; C3 blocked with reason, C6 offered, other serial unsupported |
| AC-7 | Notice and catalogue (`FR-GH-012`) | `cargo test --manifest-path extensions/gh3/Cargo.toml --test notice --test import` | Pass; notice found in both catalogues; import refused before acknowledgement |
| AC-8 | Packs, readers, library (`FR-GH-005`, `FR-GH-007` neutral half, `FR-GH-008` non-GUI half) | `cargo test --manifest-path extensions/gh3/Cargo.toml --test ini --test chart --test pack --test library --test import` | Pass; hostile corpus covered; user files never modified |
| AC-9 | Mod hand-off and disc untouched (`FR-GH-006`, fake engine) | `cargo test --manifest-path extensions/gh3/Cargo.toml --features test-support --test modout --test target` | Pass; image hash unchanged; shipping build has no writer |
| AC-10 | Latency offset persisted (`FR-GH-009`) | `cargo test --manifest-path extensions/gh3/Cargo.toml --test latency` | Pass; per game; survives reopen |
| AC-11 | No content, no weights (`FR-GH-005`, `FR-GH-011`) | `cargo test --manifest-path extensions/gh3/Cargo.toml --test release_content` | Pass; mutation cases fail as intended |
| AC-12 | No new dependency outside the allow-list, no `unsafe` | `cargo tree --manifest-path extensions/gh3/Cargo.toml --depth 1` and `git diff $(git merge-base release/v0.4.0 HEAD)..HEAD -- extensions \| rg -n '^\+[^/]*\bunsafe\b'` | Only allow-list crates and the core path dependency; the second exits 1 for no match; root `Cargo.toml` and `Cargo.lock` are not in `git diff --stat` |
| AC-13 | Documents lint | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/plans/020-gh3-extension.md docs/research/gh3-chart-formats.md docs/research/gh3-song-limit-feasibility.md` | 0 errors |
| AC-14 | No game data, no marks, no personal data in the diff | `git diff $(git merge-base release/v0.4.0 HEAD)..HEAD --stat` reviewed against section 5.3, plus the guard test | Only the listed paths; no disc, audio, chart, image, logo, local path or hash of a game file |
| AC-15 | Manual tasks (only after the owner's sessions) | the checklists of section 8.2 | Each recorded as aggregates, or stated as not run; the epic is not closed as `DONE` for `FR-GH-003`, `FR-GH-006` or `FR-GH-007` while `TASK-427` to `TASK-429` are not run |

## 14. Required evidence

Outputs of AC-1 to AC-14 summarised with test counts before and after; the list of skipped tests and why; the dependency statement (root lock files unchanged, the extension's lock listing allow-list crates only); the table used for code-file refusal (core function or local copy); the mutation cases of the guard; the remote CI result of `TASK-424` recorded by the orchestrator, or "not verified remotely"; for each manual task its recorded aggregate or the statement "not run" with the reason. Evidence class for the manual results: local result, with engine reference, date and environment. The fallback fraction of the title is "not measured" while no counter exists. Metadata only; no claim of playability.

## 15. Definition of done

- Every startable task committed separately, in order, each green on its own; the blocked tasks left as stated; the manual tasks stated as run (with their recorded result) or not run (with the reason).
- AC-1 to AC-14 run again at the final commit and passing; AC-15 stated as not run when no manual session happened.
- No file outside the file scope changed; the root manifests unchanged; the section 6.6 additions made by the orchestrator before the tasks that need them.
- The epic is `DONE` for the repository tools when `TASK-410` to `TASK-425` pass and `FR-GH-003`, `FR-GH-006`, `FR-GH-007` and `FR-GH-008` are marked partly open in the roadmap until `TASK-426` to `TASK-429` are done.
- Hand-off written; no background process left running.

## 16. Risks

| Id | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R-1 | The title never reaches C6, because the stall of `EPIC-015` stays unsolved | Medium | The gate keeps the extension blocked; the tools exist but never run on the real title | The gate is the designed outcome; the plan claims nothing about the title; the tools are tested on synthetic data |
| R-2 | No permitted source ever describes the game's structures or audio container | Medium | `TASK-428` never starts; the extension stays at the neutral model | Stated up front (D-6); the owner's behaviour descriptions under ADR-0004 are the only route; an alternative is to stop at the neutral model and say so |
| R-3 | A public format description is copyleft or unlicensed and tempts copying | Low | Licence contamination | `TASK-410` records each source's licence; the reader is written from behaviour only; review checks for copied structure or comments |
| R-4 | A pack carries hostile data (huge files, links, disguised code) | Medium | Resource exhaustion or code reaching the mod store | Caps, link refusal, magic-byte checks, the mod validator as a second gate, no decoding |
| R-5 | Packs are infringing content | Medium | Legal exposure | The notice before the first import; the project ships nothing; `FR-GH-012` test |
| R-6 | The extension host (Q-1) is rejected or redesigned | Medium | `TASK-426` changes | The extension is usable from its command line; the JSON output is the only contract; the panel is blocked, not designed in detail here |
| R-7 | `EPIC-012`'s mod set flag is not what the fork accepts | Medium | `TASK-421` real use fails | `TASK-421` uses the fake engine; the real use is `TASK-429`, which records the outcome |
| R-8 | `audio.latency_ms` is registered with a different type or range by `EPIC-021` | Low | `TASK-422` needs an update | The task reads the registry range and fails with a named precondition |
| R-9 | The core does not make a needed item public | Low | The extension cannot use it without editing the core | Stop condition; request the minimal export as a separate, approved change |
| R-10 | Another epic edits `ci.yml` at the same time | Medium | Merge conflict | One workflow-touching epic is integrated at a time; the job is added at the end of the file |
| R-11 | A trademark concern about the names used | Low | Takedown or confusion | Descriptive use only, a non-affiliation statement, no logos or assets, Q-7 for the shorthand `GH3` |

## 17. Stop conditions

The senior stops and reports (reason, what was tried, options, recommendation) instead of improvising when:

- A task would need a disc, a BIOS, the prepared engine, the reference emulator, a game file, a game audio file, a chart of the game, or any game-derived content (D-1). This is the first stop condition for every task of this epic.
- A premise is false: the core's public items, the report file shape, the settings registry or the mod API do not match this plan.
- A change outside the file scope, a dependency outside the allow-list, or `unsafe` would be needed; an edit of `crates/` or of the root manifests.
- A task still fails after three reasoned attempts at its cause.
- A test would have to be disabled, skipped (other than the documented platform skips) or weakened.
- The section 6.6 additions, the public screening entry point of precondition P-1 (section 6.7), the `audio.latency_ms` registration or the `EPIC-012` integration are missing when a dependent task starts. Copying the core's screening or device-name table into the extension is never the workaround.
- A source for the game's own structures would have to be read to proceed, or a source is copyleft, unlicensed or of unknown licence (D-6, D-7).
- A file, test or document would carry a song, a chart, audio, cover art, a logo, a model weight, a listing or a local path.

## 18. Rollback

The branch is discarded before integration, or the commits are reverted in reverse order. Nothing in `crates/` changes, so the core is unaffected by a revert. After release: the extension is a separate package; removing it leaves `games/<GameId>/extensions/gh3/` on disk as the user's data, which the core ignores. Mods installed by the extension stay in the mod store and are managed with `reforgeon mod`. The setting `audio.latency_ms` belongs to the settings registry and stays. The CI job is removed by reverting `TASK-424`.

## 19. Parallelisation

- `TASK-413` to `TASK-415` touch disjoint modules of the extension and can run side by side after `TASK-412`; `TASK-416` joins them once precondition P-1 is integrated.
- This epic edits no crate of the core, so it does not conflict with `EPIC-010`, `EPIC-011`, `EPIC-012`, `EPIC-013`, `EPIC-018` or `EPIC-021`; the shared points are the SDD-000 additions (orchestrator) and `ci.yml` (one job).
- `TASK-421` waits for `EPIC-012`; `TASK-422` waits for `EPIC-021` `TASK-370`; `TASK-426` waits for the ADR and `EPIC-008`.
- The manual tasks are serial and wait for the owner, `EPIC-015` and `EPIC-016`.
- The orchestrator integrates first: the section 6.6 additions.

## 20. Hand-off for review

The reviewer receives this epic, its acceptance criteria, the public contracts, the diff against the branch point and the final commit. The hand-off lists the commits with the verification result of each, each acceptance criterion as pass or fail, deviations with reasons, the open questions below, the manual tasks as run or not run, and what was not verified: the real title, the real engine, any real pack, the game's structures, audio, the remote CI job, Linux and macOS for the real title.

Blockers of this epic (roadmap format: reason, options, recommendation):

| Id | Blocker | Affects | Options | Recommendation |
| --- | --- | --- | --- | --- |
| B-15 (from `EPIC-015`) | The title stalls at start-up (level C3) and the cause is not found | `TASK-427`, `TASK-429`, and every real use | Wait for the `EPIC-015` finding and an `EPIC-016` fork fix | Keep the gate; build and test the tools on synthetic data meanwhile |
| B-1 (roadmap) | No pinned fork, no real `engine prepare` | `TASK-427`, `TASK-429`, real use of `TASK-421` | Create the fork and the pin (`EPIC-016`) | Maintainers create the fork first |
| B-20-1 | No ADR for the extension host; no panel mechanism in `reforgeon-app` | `TASK-426` (`FR-GH-008` GUI half, GUI part of `FR-GH-012`) | Separate-process extension with a generic JSON-driven panel; an in-process plugin API (needs the plugin ADR of `EPIC-012` B-3 and isolation work); no GUI, command line only | Separate process and generic panel, written as a Proposed ADR |
| B-20-2 | No verified, permitted source for the game's song, chart and audio structures; agents cannot read the game | `TASK-428`, the "game's chart structure" half of `FR-GH-007`, real use of `FR-GH-006` | Owner writes a behaviour description under ADR-0004; a licensed public specification is found; stop at the neutral model | Ask the owner for a metadata-only behaviour description after `EPIC-015` closes; do not consult the decompilation or the copyleft toolkits |
| B-20-3 | MIDI charts need a binary reader and a hostile-input review; audio transcoding needs a codec dependency that is not approved | MIDI input, any audio conversion | Own bounded reader; approve a codec crate after review; leave out | Leave out for now; `.chart` only (Q-3) |
| B-20-4 | `EPIC-012` and `EPIC-021` are not implemented | `TASK-421`, `TASK-422` | Wait; or stub the API in the extension | Wait; no stub |
| B-20-5 | Scope exception for `ci.yml` and `deny.yml` | `TASK-424` | Orchestrator grants it; or the job is added by the `EPIC-017` owner | The orchestrator grants it for one job and one deny step |
| B-20-6 | Precondition P-1: `reforgeon_core::user_path` is private and `screen`, `check`, `is_device_name` are `pub(crate)` on `release/v0.4.0` | `TASK-416` to `TASK-419`; also `EPIC-019` `library_add` | A small public core entry point (section 6.7) in a separate core change; copy the screening and the device-name table into the extension; skip screening | The public entry point of section 6.7, scheduled once with `EPIC-019`; never a copy, never skipped |
| B-4 (roadmap) | No archive crate approved | Zip packs | Approve a crate; own reader | Folders only, as `EPIC-012` |

Open questions for the owner:

- **Q-1 (open, architecture)**: Approve the extension host model of D-3 (separate executable, generic JSON-driven panel in `reforgeon-app`, as a Proposed ADR)? Recommendation: yes; it keeps per-game logic out of the launcher, needs no plugin ABI and works from the command line meanwhile.
- **Q-2 (open, layout)**: Keep the extension in `extensions/gh3/` with its own workspace and lock file, rather than as a member of the root workspace behind a feature? Recommendation: own workspace; the root stays untouched and the independence test is simple.
- **Q-3 (open, formats)**: Read `.chart` and `song.ini` only in this epic, and add MIDI later after a hostile-input review? Recommendation: yes, `.chart` only.
- **Q-4 (open, latency)**: Share `audio.latency_ms` (per game) with the in-game menu rather than add an extension key, with the range the registry defines? Recommendation: yes.
- **Q-5 (open, notice)**: Approve the notice content (rights sentence, no songs shipped, non-affiliation), per-game acknowledgement with a notice version, and who reviews the pt-BR text? Recommendation: as in D-12, with a native reader for pt-BR.
- **Q-6 (open, catalogue)**: Keep the extension catalogue as TOML now and move it to `EPIC-018`'s `.po` mechanism when the host exists? Recommendation: yes; the key names stay.
- **Q-7 (open, naming)**: Is `reforgeon-gh3` acceptable as a package name given that Guitar Hero is a third-party mark, or should it be `reforgeon-slus21672`? Recommendation: `reforgeon-gh3` as a serial-based shorthand, with descriptive-only use and the non-affiliation statement; rename if a trademark concern is raised.
- **Q-8 (open, scope)**: Leave the optional chart generator (`FR-GH-011`, priority "could") out of this epic and keep only the no-weights guard? Recommendation: yes.
- **Q-9 (open, caps)**: Confirm the caps of D-8 (pack of 1 GiB, 256 MiB per audio file, 128 entries, depth 3, 2,000 songs in the library and 2,000 song folders per import, the text caps of the two readers). Recommendation: as proposed; they can be raised by a reviewed change, never by a flag.
