# macOS test checklist (M1 Mac)

> **Note of 2026-12-22:** the `engine` commands were removed (ADR-0021). Skip steps 3.4 and 3.5. The macOS archive does not include `reforgeon-player`, so no game can be built from it.


For the owner's session after `v0.6.0` (`TASK-467` of `docs/plans/024-macos-support.md`). Record **pass or fail** and, where noted, an aggregate (a duration, an exit code, a count). Do not record or paste a disc hash, a disc file name, a serial, a file listing, a screenshot of a game or any path with your name in it. If a step fails, write the step number, what you did and the exact message of the program in your own words, and go on with the next step.

Replace `X.Y.Z` with the version under test. Status of the build under test: experimental, untested on real hardware.

## 0. Before you start

| Step | Action | Record |
| --- | --- | --- |
| 0.1 | Apple menu, About This Mac: chip (must be Apple M1) and macOS version | the chip and the macOS number |
| 0.2 | Terminal: `uname -m` | must print `arm64` |
| 0.3 | Decide where the files go: a folder in Downloads is fine | nothing |

## 1. Download and check

| Step | Action | Pass when |
| --- | --- | --- |
| 1.1 | From the release page download `reforgeon-X.Y.Z-macos-arm64-portable.zip` and `SHA256SUMS` | both files are there |
| 1.2 | Terminal: `cd ~/Downloads`, then `shasum -a 256 reforgeon-X.Y.Z-macos-arm64-portable.zip` | the number equals the line for this file in `SHA256SUMS` |
| 1.3 | Double-click the zip (Archive Utility) | a folder `reforgeon-X.Y.Z` appears with `REFORGEON.app`, `reforgeon` and the documents |
| 1.4 | Open `README-MACOS.txt` | it says experimental, untested on real hardware, ad hoc, not notarised |

## 2. First open (Gatekeeper)

| Step | Action | Pass when |
| --- | --- | --- |
| 2.1 | Double-click `REFORGEON.app` | macOS warns that it cannot verify the app and does not open it (record yes or no; a warning is the expected result) |
| 2.2 | Apple menu, System Settings, Privacy & Security, scroll down, **Open Anyway**, confirm | the app opens; record whether the button was there, and whether a password was asked |
| 2.3 | Quit the app (menu or Command-Q) and open it again by double-click | it opens without a warning |

Do not turn off Gatekeeper or change "Allow apps from" at any point.

## 3. The command line

Open Terminal in the extracted folder (`cd ~/Downloads/reforgeon-X.Y.Z`).

| Step | Action | Pass when |
| --- | --- | --- |
| 3.1 | `./reforgeon --version` | prints the version `X.Y.Z`. If macOS blocks it, use Open Anyway as in 2.2 once, then repeat |
| 3.2 | `./reforgeon --help` | prints the command list |
| 3.3 | `./reforgeon doctor` then `echo $?` | prints the checks without a crash; record the exit code |
| 3.4 | `./reforgeon engine status` | prints a state. Today the engine is not available on macOS: record the state and the error code (if any) as printed |
| 3.5 | `REFORGEON_OFFLINE=1 ./reforgeon engine prepare` then `echo $?` (offline, so that nothing can be downloaded) | **Expected: a clear refusal with code `RF-ENGINE-001`** once the planned patch (`TASK-466`) is in. Before it, the command may print `prepared` with `tools_ok false`: record which, as a known gap, not as a failure of this session. Never run `build` or `run` |

## 4. The launcher

| Step | Action | Pass when |
| --- | --- | --- |
| 4.1 | Open `REFORGEON.app` | a window opens and draws its content (record: opens yes or no; blank window yes or no) |
| 4.2 | Resize the window, move it to a second display if you have one | the content follows the size without artefacts |
| 4.3 | System Settings, Appearance: switch between Light and Dark; in the app Settings switch the theme setting | the app follows the choice you made in its Settings (record whether it also follows the system) |
| 4.4 | Keyboard shortcuts. On macOS the project's Control shortcuts are expected on **Command**: Command-1 Library, Command-2 Jobs, Command-3 Engine, Command-4 Settings, Command-F or `/` focus the search, Escape back to the Library. `F5` (build) and `F6` (next region) need the Fn key on a laptop | record pass or fail for each of: Command-1 to Command-4, Command-F, `/`, Escape, Tab to move the focus, F6 with Fn |
| 4.5 | Open the Engine screen | it opens; it must not offer to build games. Record what it shows in one sentence |
| 4.6 | Use the app's menu bar: About, Quit | they work; record pass or fail |
| 4.7 | Quit with Command-Q | the app quits at once and leaves no process (`pgrep reforgeon-app` prints nothing) |

## 5. A library with your own disc image

Use an image you own. Do not write down its name, serial or hash.

| Step | Action | Pass when |
| --- | --- | --- |
| 5.1 | `./reforgeon identify "<path to your image>"` | prints a result without crashing (record pass or fail and the exit code only) |
| 5.2 | `./reforgeon library add "<path to your image>"`, then `./reforgeon library list` | the library lists one game (record the count) |
| 5.3 | In the app open the Library | the same game appears (record yes or no) |
| 5.4 | In the app add the image through its import control, if it has one | the import runs; record pass or fail and how long it took in seconds |
| 5.5 | `./reforgeon library remove <GameId> --yes` | the game is gone from the list |

## 6. Data directory

| Step | Action | Pass when |
| --- | --- | --- |
| 6.1 | In Finder: Go, Go to Folder, `~/Library/Application Support/reforgeon` | the folder exists and holds `config.toml` and the library files |
| 6.2 | `REFORGEON_DATA_DIR=/tmp/reforgeon-test ./reforgeon doctor` | the programs use that folder, not the default one (`ls /tmp/reforgeon-test`) |

## 7. Uninstall

| Step | Action | Pass when |
| --- | --- | --- |
| 7.1 | Quit the app, drag the extracted folder to the Bin | nothing else on the Mac was installed (no new item in Applications or Login Items) |
| 7.2 | Delete `~/Library/Application Support/reforgeon` and `/tmp/reforgeon-test` | gone |

## 8. Build from source on the same Mac

Follow `docs/release/macos.md` section 5, in a new folder.

| Step | Action | Pass when |
| --- | --- | --- |
| 8.1 | `cargo build --release --locked -p reforgeon-cli -p reforgeon-app` | finishes; record the duration in minutes |
| 8.2 | `./target/release/reforgeon --version` and `./target/release/reforgeon-app --version` | both print the version, with no Gatekeeper warning |
| 8.3 | `cargo test --workspace --locked` | passes; record the number of failed tests (0 expected) |

## 9. What to send back

One line per step number: pass or fail, plus the aggregates asked for above. If something failed, the exact message in your own words and the macOS version. Nothing else.
