# Clean Windows profile check

> **Note of 2026-12-22: do not use this check as it is.** It describes the previous launcher and the external engine, which was removed ([ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md)). There is no Engine screen and no `reforgeon engine prepare`: a build copies the prebuilt player and needs no download ([ADR-0022](../adrs/0022-prebuilt-player-no-compiler.md)). Parts C.2 and C.3 no longer apply, and the steps after them name screens that changed. The check has to be rewritten before `TASK-584` can be done.

## Summary

- A manual check for EPIC-029 `TASK-584` (it feeds `TASK-585`): a fresh Windows profile, the release archive, no settings, and no terminal. The goal is to reach a built game with the launcher alone.
- Target: Windows 11 x64. It is done by a person with a disc image they own. Nobody ticks a box for you, and no program does. Every box is empty until you have done the step and looked at the result.
- **Today the goal cannot be reached, and `TASK-585` cannot pass.** The launcher cannot prepare the engine yet (`TASK-483`), so a terminal is needed (part C). **A step done in a terminal, or that needs one, is never a pass.** Run the steps that exist, write down where you had to stop, and do not call the check passed. This file does not mark `TASK-584`, `TASK-585` or any other manual task as done.
- **How to mark a box.** Write one letter inside it: `[P]` passed (you did the step and saw the result that the table asks for), `[F]` failed (you did the step and the result was wrong, or the step cannot be done today), `[N]` not checked (you did not do it, or could not tell). An empty box counts as not checked. Never write `P` for something you did not see.
- Do not write a game's name, serial, hash, file name or disc text, and no path that holds your own name. Write what you saw and numbers.
- It does not say that any game works, is playable or is supported. The play itself is the [play-session checklist](../testing/play-session-checklist.md). A level shown by the launcher comes from the program's own evidence files, and levels C5 and C6 need a person who has played. A screenshot or your own words are not that attestation.
- Read part A before you start any program.

**Note of 2026-12-22:** this file was written against the launcher as it was before its rebuild in GPUI Kit (`v0.8.0`, [ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The screen names, buttons and missing items below were not re-checked against the current launcher, whose left list is Forge, Library, Jobs, Shortcuts and Settings.

## Part A. Before you start anything

- **Do this check only in a clean profile.** A new launcher version that starts with the normal data folder can migrate old data (`crates/reforgeon-core/src/data_dir.rs`, top of the file; `docs/release/rename-migration-check.md`, Summary). It renames the folder `ps2-reforge` in `%LOCALAPPDATA%` to `reforgeon`, only when `reforgeon` does not exist yet, and it marks every prepared engine as not prepared. This happens at the start of **either** program, the launcher or `reforgeon.exe`, so it also applies to the terminal step in part C. A clean profile has no old data, so there is nothing to migrate.
- If you ever start the new version in your own profile instead, back up the whole data folder first, with every REFORGEON program closed, and check the free space first: the data folder holds a private copy of every disc image you add, the engine can keep one more copy of an image, and every build adds files. In our own tests a large image needed several times its own size in total, and a backup needs as much space again. Keep at least 30 GB free, plus twice the size of your image, on the drive of the data folder and on the drive of the backup. These numbers come from our own test machine and are not a promise.
- Never use a profile that holds your real REFORGEON data.

## Part B. What you need and what is not available yet

What you need:

- A new standard Windows account, or a clean virtual machine, on Windows 11 x64.
- The release archive `reforgeon-X.Y.Z-windows-x64-portable.zip` and the file `SHA256SUMS` from the release page (`docs/release/platforms.md`). Replace `X.Y.Z` with the version under test.
- A disc image of a game you own, copied to that profile. REFORGEON reads it and does not change it.
- A controller, plugged in, for the play session that follows.
- A network connection for the engine download (step 3.2). Enough free disk space (see part A: 30 GB plus twice the size of your image).

What is not available yet. Checked against the code at commit `452f148`; the screens are the same at `9b9ab22`:

| Missing | Task | Effect on this check |
| --- | --- | --- |
| A button to prepare the engine, and the consent dialog before the download. The Engine screen says "there is no Prepare button yet" | `TASK-483` of EPIC-025 | Step 3.1 fails (F) and step 3.2 needs the command line. **The check cannot pass today.** Write "needed a terminal" |
| The Home screen with one Build button, and the file chooser and drop of a disc image | `TASK-482`, `TASK-485`, `TASK-487` of EPIC-025 | Step 4.1 uses the Library and a typed path |

Other facts checked in the code: the engine default needs no setting (`crates/reforgeon-core/tests/engine_default.rs`, `TASK-471`), and the game page has a **Build** button (it reads **Build again** after a build) and a **Play** button. In this file, "launcher Settings" is the **Settings** entry in the left list of the launcher (Library, Jobs, Engine, Settings), and "Windows Settings" is the Windows program.

## Part C. Check

### C.1 Archive and start

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 1.1 | Sign in to the clean profile. In File Explorer type `%LOCALAPPDATA%` in the address bar and press Enter. Look for a folder named `reforgeon` and a folder named `ps2-reforge` | Neither folder is there | Which folder was there. Stop: the profile is not clean | [ ] |
| 1.2 | Copy the zip and `SHA256SUMS` to a folder you made. Open PowerShell there and run `Get-FileHash .\reforgeon-X.Y.Z-windows-x64-portable.zip`. **This uses a terminal on purpose, only to check the file. It does not count for step 4.4** | The hash equals the line for this file in `SHA256SUMS` | Equal or not equal. Do not write the hash | [ ] |
| 1.3 | In Explorer, right-click the zip, Extract All | A folder with `reforgeon-app.exe`, `reforgeon.exe`, `README-PORTABLE.txt`, licence files and `MANIFEST.json` (`docs/release/installer.md`, the file table) | Which of these is missing | [ ] |
| 1.4 | Double-click `reforgeon-app.exe` | Windows may warn that the program is unsigned (`docs/release/platforms.md`: unsigned). Choose "More info", then "Run anyway". The launcher opens | Whether a warning appeared and its words; whether the launcher opened | [ ] |
| 1.5 | Write down the version: launcher Settings, the card named About at the end of the page | The version equals `X.Y.Z` | The version shown | [ ] |
| 1.6 | Open launcher Settings and look at every setting. Each has a small tag that says where its value comes from | You changed nothing, and every tag says `default` | Any tag that says something else (`global`, `game`, `env`, `flag`), and anything you had to change | [ ] |
| 1.7 | Close the launcher, then open it again | It opens with no message about missing settings and no error | The message, word for word | [ ] |

### C.2 Engine

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 2.1 | Open the Engine screen | It shows a "Reference" and a "State". It does not say "No engine is pinned yet", and it needs no setting from you | The words shown | [ ] |
| 2.2 | Write down the engine reference and the state | The state says `not-prepared` (the engine is not prepared yet in a clean profile) | The state shown | [ ] |

### C.3 Prepare the engine (not available yet in the launcher, `TASK-483`)

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 3.1 | Look on the Engine screen for a button that prepares the engine, and for a window that asks your consent before the download | A button exists, and it prepares the engine with no terminal. **Today none exists: write `F`.** If one exists in the version under test, use it and go to step 3.3 | Whether a button exists | [ ] |
| 3.2 | Only if there was no button: **back up first if this is not a clean profile (part A)**, then open the terminal, in the folder of the archive, and run `reforgeon.exe engine prepare` once. It downloads the toolchain and needs the network. **This is a terminal step and is never a pass: write `F`, and write "needed a terminal" in the results** | The command ends with no error. This lets you go on, and nothing more | The error code printed, if any, and how long it took | [ ] |
| 3.3 | Open the Engine screen again (close and reopen the launcher if the state did not change) | The state says `prepared` and "Tools" says `present` | The words shown | [ ] |

### C.4 Add the disc and build, with no terminal

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 4.1 | In the Library click **Add disc**. In the window named "Add a disc image" type or paste the path of your image, click **Check**, then **Add to library** (a file chooser is not available yet, `TASK-485`, `TASK-487`) | The game appears in the Library. Your image file is not changed | The message shown, word for word | [ ] |
| 4.2 | Open the game page. Click **Build** | A progress shows. It ends without an error. Enough free disk space is needed | How long it took in minutes; the error text; whether the launcher stayed open; the free disk space before, in GB | [ ] |
| 4.3 | When the build ends, look at the game page | The state word is `Built` and the button now reads **Build again**. **Play** can be clicked | The state word shown; the line under the buttons, if **Play** is grey (for example "Play needs a successful build. Build the game first.") | [ ] |
| 4.4 | Did any step from 2.1 to 4.3 need a terminal? (Step 1.2 does not count.) | Answer no. **Today the answer is yes because of step 3.2, so write `F`** | Which step needed it, and why | [ ] |

### C.5 Hand over to the play session

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 5.1 | Click **Play** and look at the game window for 30 seconds. Do not press F1. The first start of a large image can take a minute or more before the window opens | A window opens and shows a picture. Nothing more is judged here | What you saw, and how long it took to open | [ ] |
| 5.2 | Click **Stop**, then close the launcher | The game ends, and no `ps2run.exe` or `reforgeon-app.exe` is left in Task Manager | Yes or no | [ ] |
| 5.3 | Go on with the [play-session checklist](../testing/play-session-checklist.md) | That file has its own boxes | | [ ] |

If the game window stays black or does not change for 2 minutes, write the time it opened and the time you noticed, then use **Stop**. The project documents do not say that closing the window with its own X keeps the memory card safe, so do not close it that way unless you do not need the saves of this game or you made a backup.

## Part D. Results

Keep this outside the repository, or add it to a report that holds only these items.

| Item | Your answer |
| --- | --- |
| Date |  |
| Windows version and build |  |
| Release version under test |  |
| Archive hash equal to `SHA256SUMS` (yes or no) |  |
| Engine reference |  |
| Warning on first start (yes or no, and its words) |  |
| Steps that needed a terminal (the step numbers). Any entry here means `TASK-585` cannot pass |  |
| Free disk space before the build, in GB |  |
| Other programs running during the build (yes or no, which kind) |  |
| Time to prepare the engine, in minutes |  |
| Time to build, in minutes |  |
| Steps passed (P), failed (F) and not checked (N), as three counts |  |
| Anything else you saw |  |
| Your decision (the maintainer writes it) |  |

`TASK-584` stays open until a person has run this check. A check where a terminal was needed is a result to report, not a pass.
