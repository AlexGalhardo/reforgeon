# Export smoke check without a disc

> A record made with the C++ engine, which is not the PlayStation 2 runtime since 2026-12-22. It says nothing about the Rust engine.

A run of a copied runner, started by a hand-written start file, with a synthetic program and a synthetic disc image. It answers the questions of `EPIC-025` section 6.1 before any export code exists (`TASK-470`). It uses no game, no BIOS and no real disc, and it proves nothing about any game.

Recorded on 2026-11-28 and 2026-11-29 on Windows 11 x86-64, against the engine prepared for the pin of `docs/engine/pin-record.md` (commit `955a12562134`), with the debug build of `reforgeon` from the `epic/029-runner-options` branch. Aggregates only; durations vary by machine. Every result below is a locally proven result of one machine, one run per row (confidence: medium); a statement about a cause is marked as an inference.

## 1. Outcome

**Outcome 2 of `EPIC-025` section 6.1.2: runs after a stated change.** The change is not in the files copied or in the start file (the examples of that section) but in which folders the export may write to. It is the nearest of the three outcomes: the runner does run outside the data directory, so outcome 3 does not apply, and outcome 1 does not apply because the folder name `a;b,c=d` of the `TASK-470` row did not start. The synthetic program does nothing (the log shows 0 primitives drawn and 0 DMA starts), so "runs" means that the runner starts, reads the image, runs 120 frames and stops. The copied runner starts and runs from a folder outside the data directory, with `--disc` on a synthetic image, `--game-dir .` and `--memcard ..\saves\card.ps2`, and exits 0 on its own with `[ee] halted: frame limit reached`. One change is needed:

- **A `;` anywhere in the full path of the new folder (the chosen folder or any folder above it, or the new folder's own name) makes the runner fail to start**, with exit code 3221225781 (`0xC0000135`, a missing DLL) after 0.6 s and no log. The cause is not in the runner's own code: the same failure happens when `ps2run.exe` is started directly, with no start file, from a folder whose name holds `;` (checked for the folder name and for an ancestor folder). The mechanism was not inspected: that the loader splits the search path of the program's folder at `;` is an inference, and which DLL was missing was not checked (`SDL2.dll` is the only non-system import). A `;` in the working directory only (the exe's folder clean) is harmless. The export must refuse a final path with `;` (the plan adopted `RF-OUT-001`, reason "unsupported character") and the folder step must say so in plain words. No other character was found to break the loader, but only the characters of the table in section 2 were tried.

No change in the engine, the fork or the pin is needed. A lead, not adopted: pointing the start file at the 8.3 short name of the runner (`%~sdp0native\ps2run.exe`) made the `;` case start (exit 0, `vu1-live` created) on the test volume, but 8.3 names can be turned off per volume, so it cannot be relied on.

## 2. What was run

`<data>` is the temporary data directory (a prepared engine, the synthetic image under `cache\disc`), `<work>` the scratch folder. The real data folders of the maintainer were never read or written: every program was started with an explicit `--data-dir` and with `LOCALAPPDATA`, `TEMP` and `TMP` set to scratch folders.

| Step | Result |
| --- | --- |
| `engine prepare` on a fresh temporary data directory (10 verified downloads) | exit 0, 220 s |
| Write the 100-byte ELF, translate, configure, build `ps2run` as in `smoke-without-disc.md` | exit 0; 1 s, 4 s and 40 s (88 steps) |
| Build a synthetic ISO 9660 image of 43,008 bytes (21 sectors) holding `SYSTEM.CNF` (`BOOT2` line) and the ELF, by hand | accepted by `--disc`: log line `[disc] 2 files, 21 sectors`, then `[elf] read cdrom0:\SLUS_000.00;1 from disc (100 bytes)` |
| Copy the exact list (`ps2run.exe`, `SDL2.dll`, `dxcompiler.dll`, `dxil.dll`) to `native\`, create `game\` and `saves\` | all four files were present and needed no other file |
| Start file, user `PATH` without the toolchain (`System32` and `Windows` only) | exit 0, 8 s, log ends `[ee] halted: frame limit reached`, `[run] started with` line shows the expected arguments |
| Start file, user `PATH` with the toolchain first | exit 0, 8 s, same log |
| Start file without its `PATH` line, user `PATH` without the toolchain | exit 0, 18 s, same log (so this synthetic runner does not need the toolchain on `PATH`) |
| Folder names `a b`, `a&b`, `a(b)`, `a^b`, `a%b`, `a!b` and a name with two non-ASCII letters (`é`, `λ`) | each: exit 0, 8 to 13 s, `frame limit reached`, expected arguments, `game\vu1-live` and `saves\keys.ini` created in that folder |
| Folder name `a;b,c=d` | exit 3221225781 after 0.6 s, no log (section 1). `a,b` and `a=b` alone start; `a;b` alone fails |
| Step 6: rename the data folder, run the start file, rename it back | exit 1 and the three plain lines of label `nodata`; the data folder was restored |

Deviations from the template of `EPIC-025` section 6.2.1, all for the test only: `--frames 120` was added after `--window` so that the run ends by itself (the template has no frame limit and plays until the window is closed, which a person does; that exact form was **not** run), the `pause` lines were removed so that the labels end without waiting for a key, the label `failed` ends with `exit /b %RC%` (the template ends it with the pause and no exit code, so the exit codes in this record are those of the test file, not of the template), and the data prefix was the absolute form (`C:\...`), not `%LOCALAPPDATA%\reforgeon` (the default form was exercised only through the copy of section 5). The command line was `cmd.exe /c ""<start file>""`, which is what a double click does.

## 3. The exact file list

| File | Bytes | Needed |
| --- | --- | --- |
| `native\ps2run.exe` | 21,026,304 | yes |
| `native\SDL2.dll` | 1,785,344 | yes (the only non-system DLL in the import table) |
| `native\dxcompiler.dll` | 22,274,872 | present in the build; loaded at run time (log: `Direct3D 12 shader compiler: DXC`); a run without it was not tried |
| `native\dxil.dll` | 1,995,584 | as above |

Total of `native\`: 47,082,104 bytes in 4 files. Nothing else was needed: the import table of `ps2run.exe` (read with the toolchain's `llvm-objdump -p`) lists 29 distinct DLL names, all system libraries except `SDL2.dll`; `libwinpthread-1.dll` is **not** among them, so `EPIC-025` section 6.1's statement that the runner needs the thread library from the `PATH` is wrong for the runner executable of this build; it also started with the toolchain absent from `PATH`. Libraries that the runner compiles at run time were not examined (a synthetic ELF never meets unseen code), so the start file's `PATH` line stays as a precaution for them.

For the size caps of `TASK-474` (`saves\` is never counted): the selection of this check is 8 regular files (4 in `native\`, 4 headers in `game\`), the largest of 22,274,872 bytes, a total of 47,197,462 bytes (47,082,104 plus 115,358) and the deepest file 4 folders below the exported folder (`game\vu1-live\include\ps2\`). `game\NVIDIA Corporation\umdlogs\` is an empty folder that the graphics driver made in the working directory during a run; it is not part of a build. These are numbers of a synthetic program and a real game's `game\` is not measured here, so caps of ten times these numbers are a starting point that `TASK-489` (item 3, size and file count of the saved folder) must confirm.

## 4. What the runner wrote

After two runs (the list is per folder; nothing was written outside the copied folder, `<data>` or the scratch `LOCALAPPDATA`):

| Where | What | Size |
| --- | --- | --- |
| `game\vu1-live\include\ps2\` | four header files (`cpu.hpp`, `fpu.hpp`, `vu.hpp`, `vu_ops.hpp`) for the run-time compiler | 115,358 bytes in total for `game\` |
| `game\NVIDIA Corporation\umdlogs\` | an empty folder made by the graphics driver in the working directory | 0 |
| `saves\keys.ini` | the key bindings (beside the memory card, **not** in `game\`) | 4,482 bytes |
| `saves\logs\ps2run_<time>.log` | one log per run | about 3.7 KB |
| `saves\states\run_<time>_f000000.inputs` and `.inputs.ps2` | the input recording and a state file of frame 0 per run | 542 bytes and 8,650,752 bytes |

`game\ee-live` was not made (no unseen code). The card file `saves\card.ps2` was not written by a run that did not save (the log says `new, unformatted`). `saves\` therefore grows by about 8.7 MB per run: the export's size caps must not count `saves\`, and the README should not promise an empty `saves\` after a run. The log files hold absolute paths; they are never copied by the export (the list excludes them).

The runner reads about 280 distinct `PS2_*` names in its sources (most are test aids); the log line `[env]` lists the ones that are set and said `no PS2_ variable is set` here. For the compiler it reads `PS2_VU_CXX` and `CXX`. The start file clears none of them, as documented.

## 5. A prepared engine after its data folder moves (decision D-051)

The temporary data directory was copied to a new location under a different name (a copy, not a rename, so that the original stayed intact; the effect on the engine is the same) and used there with `--data-dir`.

| Check | Result |
| --- | --- |
| `engine status` | `prepared`, `tools_ok true`, same toolchain manifest hash |
| `engine verify` | exit 0, no mismatches, 9 s |
| Translate, configure and build the synthetic runner with the moved engine and run it | exit 0, `frame limit reached` |
| The start file in its default form `%LOCALAPPDATA%\reforgeon` with the copy in that place | not run separately: the start file of section 2 refers to the data folder by a prefix only, and its `nodata` branch was shown; the default prefix itself stays untested |

Files of the moved engine that hold the absolute path of the old location: **12 text files**: 11 under `build\` (the translator's CMake cache and Ninja files: `cxx_flags`, `tools\build.ninja`, `tools\CMakeCache.txt`, `tools\cmake_install.cmake`, and files under `tools\CMakeFiles\`) and `tools\portable\shell.cmd`, which `prepare` writes. The reviewer could not reproduce the exact count in the scratch copy, which had been used since; the logs of the data folder also hold the old path. A runner built **before** the move also carries the old compiler path (compiled in; one match in `ps2run.exe`), which the runtime tries before `CXX` and `PATH`, so it falls back to the `PATH`. An existing translator build folder inside the moved engine asks to re-run CMake (`ninja -n`); whether that succeeds was not tried. A fresh configure of the runner from the moved engine works. `verify` does not look at these files.

## 6. Not verified

- The exact template without `--frames` (it plays until a person closes the window), and so the exit code of the runner when a person closes the window. If it is not 0, the start file shows "The game stopped with an error" after a normal quit (`TASK-489`, item 4).
- Characters other than those of the table in section 2: `'`, `+`, `[`, `]`, `{`, `}`, `@`, `~`, `#`, `$`, a leading or trailing space, names of other scripts or beyond the basic plane, and a path near the 240-character limit.
- Whether the runner copied here is what `reforgeon build` leaves in `builds\<game>\<build>\native` (it was built by hand as in `smoke-without-disc.md`, so the layout and names of the adapter's output were not compared), and what a fresh build's `game\` holds before any run (section 4 lists it after two runs).
- A run with `dxcompiler.dll` and `dxil.dll` absent.
- Compiling unseen code at run time from the copy, and anything about a real game (`TASK-489`).
- Whether `game\` of a real build holds anything that came from a disc (`TASK-489`).
- A mapped network drive, a OneDrive folder, a removable drive and long paths.
- The default data prefix `%LOCALAPPDATA%\reforgeon` through a real run.
