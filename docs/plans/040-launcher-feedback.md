# EPIC-040: Launcher feedback of v0.6.0

**Note of 2026-12-22:** this plan was written for the earlier launcher toolkit. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). Toolkit names, APIs and files below are historical; do not dispatch the app tasks as written.

## Summary

- Answers the maintainer's feedback after a manual test of v0.6.0 on Windows on 2026-11-28, where no other epic already covers it.
- The launcher window gets the REFORGEON icon and opens **without a terminal**. Errors at start-up become visible in a window, and no child process opens a terminal.
- A game enters the library with a **name taken from its file name**, which the user can edit. The user can set a **cover from a local image** in Game settings. The maintainer asked for a game saved with its name; taking it from the file name is the orchestrator's reading of that request, not a decision of the maintainer, and the maintainer can still change it (section 6, item 6).
- Nothing is downloaded, and no title database or cover ships with the project.
- Two requests stay where they are: the built-in engine default and the automatic preparation (EPIC-025, `TASK-471` onwards, and EPIC-026), and the system dialog that picks the disc image (`TASK-487`).
- Delivery 1 is small: the app, one function of the engine crate and the release tools. Delivery 2 changes the core, so it waits for the core tasks of EPIC-025 and for the maintainer to confirm the name rule.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-040` |
| Name | Launcher feedback of v0.6.0 |
| Phase | M-A |
| Milestone | M-A |
| Priority | P1 |
| Size | M (delivery 1 is S, delivery 2 is M) |
| Owner role | Delivery 1: launcher UI (`senior-d`). Delivery 2: Rust systems for core and CLI, then launcher UI |
| Status | `TODO` |
| Depends on | 028. Delivery 2 also depends on the core tasks of 025 (`TASK-471` to `TASK-479`), on 030 delivery 2 for its app tasks, on `TASK-480` and `TASK-487` of 025 for `TASK-851`, and on the maintainer's confirmation of the name rule for `TASK-845` |
| Crates touched | Delivery 1: `reforgeon-app`, one function in `reforgeon-engine`, and `tools/release/`. Delivery 2: `reforgeon-core`, `reforgeon-cli`, `reforgeon-app` |
| Branch | `epic/040-launcher-feedback` (delivery 1), `epic/040-names-and-covers` (delivery 2) |
| Target release | `v0.7.0` for delivery 1; delivery 2 when it fits, never ahead of work that leads to M-A |
| Wave | delivery 1 before 030 delivery 2 (same crate); delivery 2 after 025 core |
| Task identifier block | `TASK-840` to `TASK-859` |

## 2. Objective

A user starts the launcher from Explorer and sees one window with the project's icon and no terminal. When start-up fails, they read why. Imported games have readable names, and the user can change the name and the cover.

## 3. Value

A serial such as `SLUS-00000` does not tell a person which game it is, and a terminal next to the window looks like an error. Hiding the terminal without showing errors would make failures silent, so both change together.

## 4. Requirements covered

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-LIB-008` (display name and cover from a local file) | Delivery 2. `TASK-845` adds the name taken from the file name to the requirement and to PRD-010 once the maintainer confirms the rule; PRD-010 today allows a user-set name and the serial only | none | `SDD-000` 11.7, `SDD-040`, `SDD-050` |
| Roadmap blocker B-11, the name and cover accessors only | Delivery 2 | none | `SDD-040` |
| Maintainer feedback of 2026-11-28: icon, no terminal | Delivery 1 | none | none |

## 5. Scope and out of scope

### 5.1 In scope

- The window icon (title bar and task bar) from the versioned brand asset.
- The Windows graphical subsystem for release builds of `reforgeon-app`, visible start-up errors, and no visible child terminals.
- A name from the file name at import, editing it, and a cover from a local image, in the core and the CLI first and then in the launcher.

### 5.2 Out of scope

- The engine default, preparing the engine and the simple flow (EPIC-025, EPIC-026).
- The system dialog for the disc image (`TASK-487`) and the simple-flow screens.
- A title database, any download of names or covers, and reading names from the disc's content.
- Running the engine inside the launcher process (ADR-0002 and ADR-0014).
- Any change to the published v0.6.0.
- The icon of the `.exe` file in Explorer: it needs a Windows resource and probably a new crate, and nobody asked for it. Ask the maintainer if it is wanted.
- An audit of the progress shown while an image is identified: nobody asked for it, and the "Checking" state with its progress bar belongs to EPIC-025 (`TASK-483`). `TASK-844` is dropped; the number is not reused.
- Running `check_exe.py --subsystem` as its own step in the CI and release workflows (`.github/` is not in section 5.3). The release path is covered without a new step: the content checks that `release.yml`, `release-check.yml`, the installer build and the Windows ARM64 packaging dry run already run (`check_content.py`, `check_content_portable.py`) read the subsystem of both Windows programs and fail on a console launcher or a graphical command line.

### 5.3 File scope

- Delivery 1: `crates/reforgeon-app/src/main.rs`, `src/startup.rs` (new), `src/lib.rs` (declare `startup` only; integration tests reach the library, not `main.rs`), the window's UI file (the icon, and the start-up window), a new start-up window UI file, `ui/assets/` (the icon copy), `crates/reforgeon-app/tests/window_icon.rs` and `tests/startup.rs` (new); `crates/reforgeon-engine/src/process.rs` (`run_utility` only) and `crates/reforgeon-engine/tests/hidden_window.rs` (new); `tools/release/check_exe.py` and `tools/release/tests/test_check_exe.py`.
- Delivery 2: `crates/reforgeon-core/src/library.rs`, `src/title.rs` and `src/cover.rs` (new), `src/error.rs`, `src/layout.rs` and `src/lib.rs` (declare and re-export only), and `crates/reforgeon-core/tests/` for the new tests; the CLI files of one new command group and the goldens `crates/reforgeon-cli/tests/golden/library-add.json.txt`, `library-list.json.txt` and `library-show.json.txt`, which hold `"title":null` today and change when `TASK-846` fills the name; in the app, `src/backend.rs`, `src/bridge.rs`, `src/controller.rs`, `src/view/library.rs`, the Settings and game screens, the game tile and list row components, and new tests `tests/game_name.rs` and `tests/game_cover.rs`; `docs/design/launcher-reforgeon.md` and `docs/design/tools/copy_b2.py` (`TASK-853`); `docs/sdds/000-shared-definitions.md`, `040-core.md` and `050-cli.md`; `docs/prds/010-launcher-and-library.md` and `traceability.md`.
- The root `Cargo.toml` and `Cargo.lock` are not edited. A change outside this scope is a stop condition.

## 6. Design

1. **Icon.** The window gets its icon from a copy of `docs/assets/brand/icon-512.png` or from the file itself, whichever the embedding supports. A test compares a copy with the source, byte for byte. The test also checks that the window is set to use that file, because a byte comparison alone passes when the window never uses it.
2. **No terminal.** `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` in `main.rs` only. Debug builds keep the terminal. `--version` must still print to a redirected output, because release checks read it (`ci.yml` captures it with `$(...)`). Typed in a terminal without redirection, the release launcher prints nothing; that is accepted, and attaching a console would need `unsafe` (stop condition).
3. **Visible start-up errors.** Every early exit in `main` that a double click can reach (today: `Core::open` fails with exit 1, `AppWindow::new` fails with exit 1, `window.run` fails with exit 1; argument errors with exit 2 only through a shortcut with arguments) shows a plain message in a small window, and still writes to stderr. The window shows the error code where the error has one (core errors do; usage and window errors have none), a fixed sentence, and never the error's detail or the text of an argument, because both can hold a path (`error_text` in `controller.rs` appends the detail, so it is not reused as it is). A pure function in `startup.rs` maps each failure to its exit code, code and text, and `main` only calls it, so the mapping is tested through the library. If no window can be created at all, the same text goes to a file with a fixed name in the system temporary directory, created without following an existing link, with no other content. The exit codes do not change. The `--version` request never opens a window. A panic at start-up is not covered; it stays silent in a release build.
4. **Warnings** from `args` and the migration notice are also invisible without a terminal. The controller has one notice slot (`notice` in `controller.rs`), so they are joined into one message and shown once after the window opens.
5. **Child processes.** `run_utility` in `reforgeon-engine` (it runs `taskkill` on Windows) sets `CREATE_NO_WINDOW` on Windows, as `ProcessSpec::command` already does. The guard is a source test that reads the non-test code of `reforgeon-core`, `reforgeon-engine` and `reforgeon-app` (the text before the first `#[cfg(test)]` of each file) and finds every `Command::new`. It holds an explicit table of the allowed places: `ProcessSpec::command` and `run_utility` (Windows: the same function must contain `CREATE_NO_WINDOW`), and `process_list` of the engine and `terminate` of the core (Unix only). A place that is not in the table fails, so a later task has to classify its own; `opener.rs` of `TASK-480` (EPIC-025) is the next one. The mklink call in `manifest.rs` is inside its test module and the oracle crate is developer tooling, so neither is in scope.
6. **Name from the file name.** A pure function takes the file stem. It drops trailing groups in round or square brackets only when every part of the group is on a fixed list (regions, languages, disc, version and revision marks). It turns underscores into spaces, removes control and bidirectional format characters, collapses spaces and limits the length. If nothing readable is left, or the result is only the serial, the result is `None` and the serial is shown. It runs only when a game is first added, and never replaces a stored name. Existing entries keep their state; there is no batch rename. The rule is the orchestrator's reading of "a game saved with its name", not a maintainer decision, and `TASK-845` waits for the maintainer to confirm or change it. A name is stored only in `library.json`, and `recovery.rs` (`entry_from`) rebuilds a lost index from the identity records with `title: None`, so a name is lost when the index is rebuilt. This is recorded as a known limit and tested; a schema change to avoid it is a stop condition.
7. **Editing.** Setting a name validates and cleans the text with the same rules; an empty text clears it and the serial is shown again.
8. **Cover.** The core reads the chosen file through the existing path screening and bounded reads, accepts PNG and JPEG by content and not by extension, checks the size in bytes and the width and height from the header, and copies it into the game's directory with an atomic write. The stored file has a fixed name chosen from the detected type (`cover.png` or `cover.jpg`), never from the original extension, because an image library can pick its decoder from the extension; no path of the user's original is kept. Removing a cover brings the generated one back, and removing the game removes the cover with its directory. The decoder that draws the file runs on untrusted input, so the limits apply before decoding, and a file that fails to decode shows the generated cover. Only PNG and JPEG are accepted. A new feature or crate is a stop condition.

## 7. Public contracts

| Contract | Change |
| --- | --- |
| `library.json` | No new field. `title` is filled at import from the file name; its meaning text in SDD-000 11.7 changes in `TASK-845`. `schema_version` does not change |
| Core | New operations to set and clear a name, and to set, clear and read a cover. Their exact names and error codes are added to SDD-000 and SDD-040 in `TASK-845`, before any code uses them |
| Data layout | One optional cover file in each game's directory, added to SDD-040 |
| CLI | One command group for names and covers, with JSON output, defined in SDD-050 by `TASK-845` |
| `reforgeon-app` | Release builds on Windows use the graphical subsystem. Options and exit codes do not change |

## 8. Tasks

Commit trailer: `Refs: EPIC-040 TASK-NNN`. For every task that changes code, the test comes first and is seen to fail without the change.

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-840` | Delivery 1: a guard for processes started without a hidden window, and the fix of `run_utility` | `crates/reforgeon-engine/src/process.rs`, `crates/reforgeon-engine/tests/hidden_window.rs` | `cargo test -p reforgeon-engine --test hidden_window` | The guard of section 6 item 5 fails before the fix and passes after it; the output names each place it checked; a `Command::new` that is not in its table fails |
| `TASK-841` | Delivery 1: the window icon | the window's UI file, `ui/assets/`, `crates/reforgeon-app/tests/window_icon.rs` | `cargo test -p reforgeon-app --test window_icon` | The embedded copy equals `docs/assets/brand/icon-512.png` byte for byte, and the window uses it |
| `TASK-842` | Delivery 1: visible start-up errors and warnings | `crates/reforgeon-app/src/main.rs`, `src/startup.rs`, `src/lib.rs`, the window and start-up UI files, `crates/reforgeon-app/tests/startup.rs` | `cargo test -p reforgeon-app --test startup` | Each early exit maps to a window with its text, and to its code where it has one; a test with a path in the error detail and in an argument finds no path in the text; exit codes are unchanged; `--version` opens no window; joined warnings appear once |
| `TASK-843` | Delivery 1: the graphical subsystem in release builds, and its check in the release tools | `crates/reforgeon-app/src/main.rs`, `tools/release/check_exe.py`, `tools/release/tests/test_check_exe.py` | `python -I -m unittest discover -s tools/release/tests -p "test_check_exe.py"`, `cargo build --release -p reforgeon-app -p reforgeon-cli`, then `python -I tools/release/check_exe.py --kind pe --cpu x64 --subsystem gui target/release/reforgeon-app.exe` and the same with `--subsystem console target/release/reforgeon.exe` (on an x64 host), and `target/release/reforgeon-app.exe --version` with its output redirected to a file | The new `--subsystem` option (default: not checked) reads `gui` and `console` from the existing `exe_formats.py`, exits 1 on a console launcher in a synthetic fixture (`make_pe(gui=...)`), and the redirected `--version` file holds the version |
| `TASK-844` | **Dropped** (see section 5.2). The number is not reused | none | none | none |
| `TASK-845` | Delivery 2, after the maintainer confirms the name rule: canonical names, error codes, layout and requirement text before the code | `docs/sdds/000-shared-definitions.md`, `040-core.md`, `050-cli.md`, `docs/prds/010-launcher-and-library.md`, `docs/prds/traceability.md` | markdownlint | 0 errors; every contract of section 7 is defined; PRD-010 allows the name from the file name and still excludes title databases and downloads |
| `TASK-846` | Delivery 2: the name function and its use when a game is added | `crates/reforgeon-core/src/title.rs`, `library.rs`, `lib.rs`, `crates/reforgeon-cli/tests/golden/library-add.json.txt`, `library-list.json.txt`, `library-show.json.txt` | `cargo test -p reforgeon-core title::` and `cargo test -p reforgeon-cli --test golden` | Table and property tests pass, including Unicode, bidirectional marks, long names, names that are only marks, and a real title that contains brackets; a stored name is never replaced; the three goldens are updated and reviewed |
| `TASK-847` | Delivery 2: set and clear a name in the core | `crates/reforgeon-core/src/library.rs`, `error.rs` | `cargo test -p reforgeon-core set_title` | The name persists across a reopen; locks and atomic writes are used; other fields are unchanged; a test records that an index rebuilt by recovery has no name (section 6 item 6) |
| `TASK-848` | Delivery 2: store, clear and read a cover in the core | `crates/reforgeon-core/src/cover.rs`, `layout.rs`, `error.rs`, `lib.rs` | `cargo test -p reforgeon-core cover::` (the filter `cover` alone also runs the `recovery` tests) | Valid PNG and JPEG round trip; wrong content, SVG, truncated headers, oversized files and dimensions, links, device and network paths are refused; a failed replacement keeps the old cover; removing the game removes the cover |
| `TASK-849` | Delivery 2: the command line for names and covers | `crates/reforgeon-cli/src/`, `crates/reforgeon-cli/tests/` and its goldens | `cargo test -p reforgeon-cli wired_names_and_covers` | Human and JSON output, exit codes and a reopen are covered |
| `TASK-853` | Delivery 2: draw the name field and the "Choose a cover image" and "Remove cover" controls in Game settings, with their texts. The approved screens do not draw them, and plan 025 D-7 left Game settings unchanged | `docs/design/launcher-reforgeon.md`, `docs/design/tools/copy_b2.py` | `python -I docs/design/tools/gen_copy_deck.py --check` and markdownlint | The placement, focus order and text are in the document and the copy deck check passes; the maintainer approves them before `TASK-850` starts |
| `TASK-850` | Delivery 2: show and edit the name in Game settings, on tiles and on the game page | `crates/reforgeon-app/src/backend.rs`, `src/bridge.rs`, `src/controller.rs`, `src/view/library.rs`, the Settings and game screens, the game tile and list row components, `tests/game_name.rs` | `cargo test -p reforgeon-app --test game_name` | Keyboard and gamepad reach the field; saving updates every screen; the serial stays visible on the game page |
| `TASK-851` | Delivery 2: "Choose a cover image" and "Remove cover" in Game settings, through the system dialog of `TASK-487` (an image filter is added to `pick_file` if `TASK-480` has none) | the same app files as `TASK-850`, and `tests/game_cover.rs` | `cargo test -p reforgeon-app --test game_cover` | With a fake dialog: choose, cancel, refuse and remove; a generated PNG and JPEG load through the toolkit in the testing backend; a file that cannot be decoded shows the generated cover |
| `TASK-852` | **Manual, maintainer:** start the release build from Explorer, read one start-up error, rename a game and set a cover | none | The checklist the hand-off prepares | Signed off by the maintainer |

`TASK-854` to `TASK-859` are spare. `TASK-844` is dropped and never reused. `TASK-851` waits for `TASK-480` and `TASK-487`, and `TASK-850` waits for `TASK-853`. A test filter that matches no test exits with 0, so every new test file above is run with `--test <file>`, which fails while the file does not exist.

## 9. Test strategy

- Unit and property tests for the name and the cover checks. The images are tiny files generated by the tests; no real cover is used.
- Headless UI tests for the icon, the start-up window, the name and the cover.
- The release tools read the subsystem of a synthetic program in their tests and of the real one in `TASK-843`.
- Not covered automatically: what Explorer and the task bar show, and whether a terminal flashes. Both are in `TASK-852`.

## 10. Security

- A cover is untrusted input: it uses the path screening, bounded reads, limits before decoding, and no link or network path. `specialist-security` reviews `TASK-848` and `TASK-851`.
- A name is untrusted text: control and bidirectional format characters are removed, the length is limited, and it is shown as plain text only. A name is never used to build a path.
- Start-up messages carry the error code where there is one, a fixed sentence, and no path, no error detail and no argument text. The fallback file has the same content and is created without following a link.
- The stored cover has a name chosen from the detected type, so it is never decoded as SVG.
- File names, names and covers stay on the machine. Logs, reports and diagnostics of this epic do not add them.

## 11. Performance

Checking a cover reads a bounded file once. The name costs nothing measurable. Covers must not slow the library's scrolling; if they do, record the measurement before changing the design.

## 12. Cross-platform

The subsystem, the hidden windows and the window flag are Windows only, behind `cfg(windows)`. The start-up window, names and covers work on every host. Unix code that this machine does not compile is proven by CI only.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0 |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | All tests pass | `cargo test --workspace` | Exit code 0 |
| AC-4 | The release launcher is a graphical program and reports its version | the check of `TASK-843` | `gui`, and the version on redirected output |
| AC-5 | No child process opens a terminal | `cargo test -p reforgeon-engine --test hidden_window` | Pass, with each checked place named |
| AC-6 | Names and covers persist and are refused as designed (delivery 2) | the commands of `TASK-846` to `TASK-851` | Pass |
| AC-7 | A person confirms it | `TASK-852` | Signed off by the maintainer |

## 14. Required evidence

For each task, the failing output before the change and the passing output after it. For `TASK-851`, a test that loads a generated PNG and JPEG through the toolkit (reading the decoder sources is not a run). For delivery 1, the subsystem that the release check reads.

## 15. Definition of done

Delivery 1: `TASK-840` to `TASK-843` done and AC-1 to AC-5 pass. Delivery 2: `TASK-845` to `TASK-851` and `TASK-853` done and AC-6 passes. The epic closes after AC-7. Each delivery is reviewed on its own commit.

## 16. Risks

| Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| Start-up fails silently without the terminal | High without the design | High | `TASK-842` is integrated before `TASK-843` |
| The name from the file name is wrong, or is not what the maintainer meant | Medium | Low | It is the orchestrator's reading; `TASK-845` waits for the maintainer; the user can edit it; only known marks are removed; the serial stays visible |
| A hostile image reaches the decoder | Medium | High | Limits and content checks before decoding, security review, generated cover on failure |
| The same work is done here and in 025 | Medium | Medium | Section 5.2, and the system dialog is used only through `TASK-487` |
| Delivery 2 delays M-A | Medium | High | It waits for its slot and never goes ahead of M-A work |

## 17. Stop conditions

Stop and report when: a new crate, a new toolkit feature or `unsafe` is needed (including to attach a console, or for a start-up message without the toolkit); a stored schema has to change; the decoder cannot be limited before it runs; a file outside section 5.3 is needed; or another agent owns the crate.

## 18. Rollback

Delivery 1: revert its commits; `TASK-843` is the last one, and reverting it alone brings the terminal back. Delivery 2: revert its commits. Stored names stay valid for older versions, which already have the field, and older versions ignore a cover file.

## 19. Parallelisation

Delivery 1 owns `reforgeon-app` and `run_utility` (not `launcher.rs` or `types.rs` of the engine crate, which `senior-c` owns), so it is integrated before EPIC-030 delivery 2, and it is sequenced with any other work in `reforgeon-engine`. Delivery 2 owns `reforgeon-core` and `reforgeon-cli` only after the core tasks of EPIC-025, and `reforgeon-app` only after EPIC-030 delivery 2. The shared definitions have one editor at a time.

## 20. Hand-off for review

Each review receives this epic, the diff and one commit. `specialist-ui` reviews the app tasks, `specialist-release` reviews `TASK-843`, and `specialist-security` reviews `TASK-840`, `TASK-842`, `TASK-848` and `TASK-851`. Approval applies to one commit.
