# Play-session checklist

> **Note of 2026-12-22: do not use this checklist as it is.** It describes the previous launcher and the runner of the external engine, which was removed ([ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md)). There is no Engine screen and nothing to prepare ([ADR-0022](../adrs/0022-prebuilt-player-no-compiler.md)). The player has no sound, reads only the keyboard and keeps no saves yet. The checklist has to be rewritten before `TASK-582` can be done.

## Summary

- For the person who plays one PlayStation 2 game that REFORGEON built from a disc image they own (EPIC-029 `TASK-582`, used by `TASK-585`). Target: Windows 11 x64, one controller.
- **Today this session cannot pass `TASK-585`.** `TASK-585` needs the whole path with no terminal, and the launcher cannot prepare the engine yet (`TASK-483`, see "What the launcher cannot do yet"). You can still do the session to learn what works. Write down that a terminal was needed. A step that you did in a terminal, or that needed one, is never a pass.
- It does not say that any game works or is playable or supported. Every box is empty until a person has done the step and looked at the result. Nobody ticks a box for you, and no program does. A level shown by the launcher comes from the program's own evidence files. Levels C5 and C6 need a person who has played, and this file is not that attestation. A screenshot alone attests nothing.
- **How to mark a box.** Write one letter inside it: `[P]` passed (you did the step and saw the result that the table asks for), `[F]` failed (you did the step and the result was wrong, or the step cannot be done today), `[N]` not checked (you did not do it, or could not tell). An empty box counts as not checked. Never write `P` for something you did not see or hear.
- Do not write a game's name, serial, hash, file name or disc text, and do not paste a path with your own name in it. Write only what you saw, in your own words, and numbers (minutes, counts).
- If a step fails, write the step number, what you did, what you saw, and what you expected. Then go on to the next step, or stop if the game cannot go on.
- Read "Read this before you start anything" first. It comes before the first start of any program.

**Note of 2026-12-22:** this file was written against the launcher as it was before its rebuild in GPUI Kit (`v0.8.0`, [ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The screen names, buttons and missing items below were not re-checked against the current launcher.

## Read this before you start anything

- **Back up your data folder before you start any new version, of the launcher or of `reforgeon.exe`.** Any start of either program with the normal data folder may migrate old data. It renames the folder `ps2-reforge` in `%LOCALAPPDATA%` to `reforgeon`, only when `reforgeon` does not exist yet and `ps2-reforge` does (`crates/reforgeon-core/src/data_dir.rs`, top of the file). It also marks every prepared engine as not prepared, so you must prepare the engine again and rebuild games built before (`docs/plans/028-rename-to-reforgeon.md`, `TASK-568`; `docs/release/rename-migration-check.md`, Summary). This is true for the command line step that prepares the engine too, so back up **before** it, not only before the launcher.
- Back up like this: close the launcher and every other REFORGEON program, then copy the whole folder somewhere else, and keep the copy until you have checked your library, settings and saves. **Check the free space first.** The data folder holds a private copy of every disc image you added, and the engine can keep one more copy of an image and the files of each build. In our own tests a large image needed several times its own size in total. A backup of that folder needs as much space again. Keep at least 30 GB free, plus twice the size of your image, on the drive of the data folder and on the drive of the backup. Do not start if there is less. These numbers come from our own test machine and are not a promise.
- Do the migration check of `docs/release/rename-migration-check.md` first if your data comes from a version before 0.7.0.
- A different data folder (the `--data-dir` option of the command line, or the `REFORGEON_DATA_DIR` variable) is never migrated. Use one if you want to keep your real data out of this session.
- Use a disc image you own. REFORGEON reads it and does not change it.
- Have the controller plugged in before you start the launcher.

## What the launcher cannot do yet

This list is checked against the code at commit `452f148`. Where a step needs something that is missing, the step says "not available yet" and the task number. Do not look for a button that is not there.

| Missing | Task | What you do instead |
| --- | --- | --- |
| A button to prepare the engine (the Engine screen says "there is no Prepare button yet") and its consent dialog | `TASK-483` of EPIC-025 | Not available yet. The engine is prepared with the command line, once, before this checklist (see `docs/testing/smoke-run.md`, section 3). **That is a terminal step. Back up first (see above). It means this session cannot pass `TASK-585`.** Write "needed a terminal" in the results table |
| The Home screen with one Build button, and the file chooser | `TASK-482`, `TASK-485`, `TASK-487` of EPIC-025 | Not available yet. Add the disc image by typing or pasting its path in the Library, then use the game page |
| Saving that you played, from the launcher | `TASK-580` of this epic | Not available yet. The game page shows no way to record it (the Reports tab only says that reports are written by the report command). Write your results in the table at the end of this file, outside the repository |
| A list of what each button does in the game | `TASK-578` of this epic | The map is not documented yet (see section 4). Do not assume one |
| A check that sound really started | `TASK-579` of this epic | Your ears are the only check (see section 5) |

## 1. What to write down about the build

Write these before step 2.1. They go in the table at the end. In this file "Windows Settings" is the Windows program, and "launcher Settings" is the **Settings** entry in the left list of the launcher (the list has Library, Jobs, Engine and Settings).

| Item | Where to find it | Write down |
| --- | --- | --- |
| Launcher version | Launcher Settings, the card named About at the end of the page (`REFORGEON <version>`) | the version number |
| Engine reference | The Engine screen, the line "Reference" | the reference text (it is a build reference, not a disc detail) |
| Engine state | The Engine screen, "State" and "Tools" | the words shown. The state must say `prepared` and the tools `present` |
| Windows version | Windows Settings, System, About | the Windows version and build number |
| Graphics card and its driver version | Windows Settings, System, Display, Advanced display, or Device Manager | the card model and the driver version |
| Graphics back end | Launcher Settings, "Graphics backend" (the button that is highlighted). For one game, use **Game settings** on the game page | the word highlighted; "not shown" if you cannot find it |
| Resolution (render scale) | Launcher Settings, "Render scale" (for one game, **Game settings**) | the number, and whether it says default or something you set |
| Controller | Windows Settings, Bluetooth and devices | the model name, wired or wireless |
| Region of the disc | The game page, the line under the title | the region word only, not the serial that is on the same line |
| Other programs | Task Manager | whether other builds, compilers, games or videos were running during the session (yes or no, and which kind). They slow the computer and can change what you see and hear |

## 2. Start

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 2.1 | Start `reforgeon-app.exe` by double-click | The launcher window opens and draws its content | Whether it opened, whether it was blank, any message on the screen | [ ] |
| 2.2 | Open the Library. Your disc image is in the list, added earlier with **Add disc** (a window named "Add a disc image": type or paste the path, then **Check**, then **Add to library**) | The game is listed with a state word | The state word shown (for example Imported or Built). A word such as "Playable" is only a launcher label and says nothing about your session | [ ] |
| 2.3 | Open the game page. Look at the buttons under the title | **Play** is not grey. If it is grey, a line under the buttons says why, for example "Play needs a successful build. Build the game first." or "A job is running for this game." | The line, word for word | [ ] |
| 2.4 | Click **Play** | A new game window opens. The launcher stays open. The first start of a large image can take a minute or more before the window opens | How many seconds it took; what the launcher said; whether any window opened at all | [ ] |
| 2.5 | Look at the game window for 30 seconds. Do not press F1 now | A picture appears that is not all black and is not frozen. It shows the first thing the game shows (a logo or a video) | Black screen, white screen, frozen picture, flicker, wrong colours, wrong shape, or a crash. How long each lasted | [ ] |

**If the window stays black, or the picture does not change for 2 minutes:** write the time you opened it and the time you noticed. Then use **Stop** on the game page. You can instead close the game window with its own X if you want the log that the game writes at its end. **The project documents do not say that closing the window with its X keeps the memory card safe** (`docs/sdds/030-engine-adapter.md` only says that a stopped run is a cancelled job). Do it only if you do not need the saves of this game, or after you have backed up the data folder. Do not close it while the game shows a saving message. If the game window never shows a picture, stop and go to section 8.

## 3. Menu

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 3.1 | Let the intro run. If the game lets you skip it, press the start button of your controller | The main menu of the game appears | How long it took; the last thing you saw if it did not appear | [ ] |
| 3.2 | Move through the menu with the controller: up, down, then select, then go back | The highlight moves with each press, and a screen changes when you select | Which direction or button did nothing, and which one did something else | [ ] |
| 3.3 | Look at the text and the pictures in the menu | Text can be read; pictures are whole; nothing flashes by itself | What looked wrong and where (for example "letters broken", "a block of wrong colour") | [ ] |

## 4. Level start and controller

The runner has a fixed button map for now (decision D-089 b). **This repository has no document of that map yet.** `docs/engine/runner-options.md` lists the back end, full screen and scale, and no buttons. So this list does not say which button does what, and you must not guess it for the test. `TASK-578` is to add it to that file.

What you can read from `docs/engine/runner-options.md`: in a window, `F11` toggles full screen.

**About F1.** The game window has a quick menu on **F1** (on a controller: hold Select, then press Start). While it is open the game is paused, and the sound can break up for a moment when it closes. You do not need it for this list. If you do use it (to change the resolution, save a state or anything else), write down that you did, at which minute, and what you changed, and mark the sound checks of the next minute as not checked.

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 4.1 | Start a new game or load a level, the way the game's own menu shows | Loading ends, and you can see the game world or scene | How long loading took; whether it ended; where it stopped | [ ] |
| 4.2 | Before you play, press each button of your controller once, one at a time, and watch the game | You can tell, for each button, whether something happened | A list: button name on your controller, and what happened ("nothing", "jumped", "menu opened"). This list is how the map gets written down. Do not copy a map from another place | [ ] |
| 4.3 | Push the left stick in all four directions and in a circle | The character or the camera moves in the direction you pushed, and stops when you let go | Which directions are reversed, stuck, drifting, or dead | [ ] |
| 4.4 | Do the same with the right stick, if the game uses it | The same: it follows you and stops | Same as above | [ ] |
| 4.5 | Press and hold a button that makes something happen, then let go | The action starts when you press and ends when you let go, without a long delay | Your guess of the delay (none, short, long), and whether a button stays "pressed" after you let go | [ ] |
| 4.6 | Play normally for one minute | You are in control of the game: what you do on the controller changes what happens on the screen | Anything that you cannot control, or that controls itself | [ ] |

If your controller is not detected at all, write down the model and whether Windows shows it. Do not change the settings of the launcher to fix it during the test.

## 5. Sound

Sound must be **heard**. A message in the launcher or in a log is not proof that sound works. A line that says an audio device was opened does not prove it either: it is not available yet as a launcher message (`TASK-579`), and even when it is, it only says that a device was opened. A log line that says the sound "ran dry" is not proof of a bad sound, and a log without it is not proof of a good one.

Before you start: turn on the speakers or headphones, raise the Windows volume to a level you can hear, and check that the Windows volume is not muted. Close other programs that make sound.

**Menu sound and play sound are two separate checks.** Write a result for each. Sound in the menus can be right while sound in play is wrong, and the other way round.

| Step | What you do | What must be heard | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 5.1 | **Menu sound.** In the game's menu, listen for 30 seconds without opening the F1 menu | You hear music or menu sounds | Silence, crackling, too fast, too slow, or stuttering. Which one, and whether it happens when you move between menu screens | [ ] |
| 5.2 | **Play sound.** In the level, make a sound (move, jump, hit something) | You hear the sound when it happens on screen, and not seconds later | Sound is late, missing, or repeats | [ ] |
| 5.3 | **Play sound.** Listen to music and effects together for one minute | Both are heard; music is not cut by effects, and nothing loops a short piece | What was missing or cut | [ ] |
| 5.4 | **Play sound.** Listen to voices, if the part you are in has any | Voices are heard and are understandable | Which kind of problem | [ ] |
| 5.5 | Stop the game with the **Stop** button on the game page, then start it again | Sound is heard again after the second start | Whether sound came back | [ ] |

If you hear nothing, check the Windows volume mixer: is the game's window listed and is its meter moving? Write down yes or no. That is a hint, not a pass.

## 6. Fifteen minutes of play

Use a clock. Count from the first moment you control the game, in step 4.6. Do not use F1 during these 15 minutes. If you must, note the time and start the 15 minutes again.

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 6.1 | Play for 15 minutes without a pause. Move, fight, open menus, and enter at least one other part of the level if you can | The game keeps going for the full 15 minutes with no crash, no freeze, and no window that closes | The minute when something went wrong, and what it was | [ ] |
| 6.2 | At minute 5, minute 10 and minute 15 look at the picture | It is correct and smooth enough to play. You do not need numbers. If the window title shows a number of frames per second, write it as "one moment, not a measurement": it is one moment of one picture and not a benchmark | Per time: slow, jerky, flicker, missing parts, wrong colours, or fine | [ ] |
| 6.3 | At the same times, listen | Sound is still there and in time | Per time: lost, late, crackle, or fine | [ ] |
| 6.4 | At the same times, check the controller | It still responds the same as at the start | Per time: any button or stick that stopped | [ ] |
| 6.5 | Watch the launcher's game page during play, without closing the game | The launcher is still open. It does not show an error | Any message that appeared, word for word | [ ] |
| 6.6 | Count freezes of more than 2 seconds | Zero | The number, and in which part of the game | [ ] |

Do not count a pause that you made yourself. If you must stop, note the time and the reason, and start the 15 minutes again.

## 7. Exit

| Step | What you do | What must be seen | If it fails, write down | Result |
| --- | --- | --- | --- | --- |
| 7.1 | Use the game's own menu to quit, if it has a way. If it has none, skip to 7.2 (write N for 7.1) | The game closes, and the launcher stays open | What happened | [ ] |
| 7.2 | If the game is still open, click **Stop** on the game page | The game window closes within a few seconds | How many seconds; whether the window stayed | [ ] |
| 7.3 | Look at Task Manager, Details | No `ps2run.exe` is left in the list | Yes or no, and how long you waited | [ ] |
| 7.4 | Look at the game page | **Play** can be clicked again | What the page shows | [ ] |
| 7.5 | Start the game a second time with **Play** and close it at once | It opens and closes without trouble | What happened | [ ] |
| 7.6 | Close the launcher | It closes, and no `reforgeon-app.exe` is left in Task Manager | Yes or no | [ ] |

## 8. Results table

Fill it in after the session. Keep it outside the repository, or copy it into a report that holds only these items.

| Item | Your answer |
| --- | --- |
| Date |  |
| Launcher version |  |
| Engine reference |  |
| Windows version and build |  |
| Graphics card, driver, back end |  |
| Resolution (render scale) and whether you changed it |  |
| Controller model and connection |  |
| Backup made before the first start of any program (yes or no) |  |
| Free disk space before the first build, in GB |  |
| Other programs running (yes or no, which kind) |  |
| Needed a terminal at any step (yes or no, which step). Yes means `TASK-585` cannot pass |  |
| Used the F1 menu (yes or no, at which minutes, what for) |  |
| Steps passed (P), failed (F) and not checked (N), as three counts |  |
| Steps failed (the step numbers) |  |
| Minutes played without a crash |  |
| Number of freezes of more than 2 seconds |  |
| Menu sound heard (yes, no, partly) |  |
| Play sound heard (yes, no, partly) |  |
| Window title numbers (if any), each marked "one moment" |  |
| Controller buttons that did not work |  |
| Anything else you saw |  |
| Your decision (the maintainer writes it) |  |

An attestation that you played is recorded in the compatibility report by the maintainer. That step is not available in the launcher yet (`TASK-580`). Nothing in this file marks a game as working, and a table with empty boxes means nothing was tested. Your own words, a screenshot or a window title are a personal report. They are not an attestation of level C5 or C6.
