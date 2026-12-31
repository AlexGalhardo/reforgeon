# Runner options

> About the runner of the C++ engine, which is not the PlayStation 2 runtime since 2026-12-22. The Rust engine does not take these options.

How the pinned runner (`ps2run`) accepts the graphics back end, full screen and the internal scale. Read from the engine source at the pinned commit `955a125621343c5dfbb08d3e9724fea4d6bfb299` (`docs/engine/pin-record.md`); nothing was copied. Line numbers are those of that commit.

| Option | Mechanism | Accepted values | Default | A bad value | Source |
| --- | --- | --- | --- | --- | --- |
| Back end | Environment variable `PS2_GPU_BACKEND`. No command-line flag and no settings-file line | `vulkan`, `dx12`, `d3d12` (any letter case). Nothing else: there is no `metal`, no `auto` | Unset: Direct3D 12 first, then Vulkan if it cannot start (Windows; Vulkan first when `PS2_GPU_HW=1`); the best API elsewhere | Printed (`[gpu] PS2_GPU_BACKEND=... is not vulkan, dx12 or d3d12: ignored`) and ignored; the default order is used | `runtime/src/gs/gpu/gpu.cpp:4774-4782`, `4822-4823` |
| Back end (second way) | A line `PS2_GPU_BACKEND=<value>` in `switches.txt` in the game's folder, applied only when the variable is not already set | as above | none | as above; unknown names are listed as ignored in the log head | `host/main.cpp:600-637` |
| Full screen | Command-line flag `--fullscreen` (a runner built with `PS2_WINDOW`; `--window` has the same condition). It also means `--window`, so it replaces `--window`; giving both is harmless. In a window, F11 toggles it | flag present or absent | absent (a window) | not applicable | `host/main.cpp:752`, `847`, `946`; `host/window.cpp:1877`, `1209` |
| Internal scale | Environment variable `PS2_SCALE`; when unset, the `scale` line of `keys.ini` (in the memory card's folder); else 1 | whole numbers 1 to 4 | 1 | A number outside 1 to 4 is clamped (the window code clamps as signed, `gpu.cpp` as unsigned: from reading, a negative number ends as 4 there); text that is not a number counts as 0 and so becomes 1; a bad `keys.ini` line is reported and ignored. No error | `host/window.cpp:1857-1869`; `runtime/src/gs/gpu/gpu.cpp:4847`; `host/keymap.cpp:280-283` |

Notes:

- The launcher's process starts the runner with a cleared environment and a short list of allowed variables; `PS2_SCALE` and `PS2_GPU_BACKEND` are on it. The launcher sets `PS2_GPU_BACKEND` only from its typed back end (`dx12` or `vulkan`); the automatic choice sets nothing, and a value in the user's own environment is removed. `dx12` and `vulkan` are the two values that the runner reads (`runtime/src/gs/gpu/gpu.cpp:4777-4780` at the pin: read from source). The launcher's process checks that value again before the start and refuses any other. That the variable reaches a child process, and only for a run, was tested with a fake runner. That a real runner starts with either back end was never observed. A `switches.txt` that you write in the saves folder can still name a back end when the choice is automatic (`host/main.cpp:632-635`: it applies only when the variable is not set).
- A back end the runner does not know (`metal`) is not an error in the runner; the launcher must refuse it before the start.
- The log line `[gpu] NVIDIA ... on Direct3D 12` names the API actually used, and `(asked for by PS2_GPU_BACKEND)` appears only when a value was accepted.

## Controllers (`TASK-578`)

Read from `host/window.cpp` and `host/keymap.hpp` at the pinned commit. Line numbers are those of that commit.

| Question | What the source says | Source |
| --- | --- | --- |
| How does the runner find a controller? | Through SDL's game controller layer, started with the window. Controllers present at the start are opened, and so are controllers plugged in later. The first two take ports 1 and 2; a third is not used and a log line says so | `host/window.cpp:1837`, `1352`, `1939`, `287-298` |
| What is a "standard" controller? | One for which SDL knows a button layout (its built-in list). The fixed map from those buttons to the console's pad is a table in the runner (face buttons, shoulders, stick presses, back and start, the directional pad); the two sticks and the two triggers are read as axes | `host/window.cpp:73-86`, `796-805`, `244-246` |
| A controller SDL has no layout for | Not used; the log says `[pad] <name> is not used: SDL knows no button layout for it`. A layout file `gamecontrollerdb.txt` beside the runner is added when present, and SDL's own variables `SDL_GAMECONTROLLERCONFIG` and `SDL_GAMECONTROLLERCONFIG_FILE` work too (the launcher clears the environment, so they never reach the runner) | `host/window.cpp:1354-1355`, `1841-1845` |
| Can a mapping of the gamepad be given? | **No option takes one.** No command-line flag, variable or file maps controller buttons to the console's pad: the table is compiled in | `host/window.cpp:73-86` |
| What can be bound? | The keyboard and the mouse, in `keys.ini` (inputs are key codes and mouse buttons only). Its place is the variable `PS2_KEYS`, else beside the memory card. The runner also writes this file itself | `host/keymap.hpp` (`Config`), `host/window.cpp:1849-1850`, `498-513` |
| Is the launcher's run snapshot read? | **No.** The text `REFORGEON_SETTINGS_SNAPSHOT` (and the overlay prefix) does not occur in the pinned sources, so the profile channel of `EPIC-013` D-12 has no reader yet | a search of the whole pinned tree for those names: no match |
| Test inputs | `PS2_PAD_SCRIPT` plugs in virtual controllers from a file, `PS2_PAD_LOG` logs the pad, `PS2_TEST_KEYS` presses keys on given frames, and the flags `--press` and `--axis` press buttons on given frames. None is passed by the launcher, and none of the variables is forwarded from the user's environment | `host/window.cpp:93`, `311-313`, `1833`; `runtime/src/quick_keys.inc:945`; `host/main.cpp:835`, `840` |

What the launcher does for a run today: the profile is not carried, because nothing in the runner could take it. **The acceptance of `TASK-578` ("the run request carries the profile") is therefore not met.** Plan 029 section 17 says to stop when the runner does not accept an option and adding it needs an engine design change; this is that case, and it needs a decision of the maintainer. The tests pin only that the command line has no input option and that none of the variables above reaches the runner (`input_profile_*`).

Missing for a mapping to take effect, without designing it: the runner would have to read a mapping (from the snapshot of `EPIC-021`, from a file or from an option) and apply it in the table above. That is a change of the engine, not of the launcher.

Not observed: input with a real controller in a built game. One earlier smoke run (`export-smoke.md`) printed a `[pad] ... in port 1` line for a connected device, which shows the line exists and nothing more. `TASK-585` is the manual check.

## Sound (`TASK-579`)

Read from `host/window.cpp` and `host/main.cpp`. The runner writes all of these lines to its error stream (the console, a pipe or a file that the parent passed); its own log file only copies them (`host/main.cpp`, comment of the log copy).

| Line (start of the text) | When | Source |
| --- | --- | --- |
| `[audio] sound device <name> (<driver>): <rate> Hz, <channels> channels; the game's sound is 48000 Hz stereo` | The device opened and SDL could name the default device | `host/window.cpp:1918` |
| `[audio] when the game runs slower than real time its sound is played slower, with the same pitch (...)` or `[audio] stretching is off: the sound is played as it comes, with silence where the game was too slow` | The device opened (printed whether or not it could be named) | `host/window.cpp:1931-1932` |
| `[audio] no sound device: <SDL error>` | The device could not be opened | `host/window.cpp:1936` |

The device is opened once, when the window opens (`host/window.cpp:1912`, called from `host/main.cpp:946`), before the game's code runs. A run without a window (no `--window`) prints none of these lines. Later lines that start with `[audio]` (the sound ran dry, no sound taken for a second) say nothing about opening and are not read.

The launcher's reader (`AudioWatch`, `crates/reforgeon-engine/src/audio.rs`) reads only these forms, only from the error stream, only lines up to 512 bytes without control characters, only the first 256 lines of that stream, and the first decisive line wins. No line gives `Unknown`.

What cannot be prevented: the runner's text and a game's text reach the same stream and can be identical. What the game writes to its standard output (the `printf` of its libraries, a file write to descriptor 1 or 2) is echoed raw to the runner's error stream, with no prefix and no check (`runtime/src/iop/sif.cpp:1197`; text printed by the console services of the emulated I/O processor is prefixed `[iop-tty]`, `runtime/src/iop/libs.cpp:117`, `runtime/src/iop/io.cpp:235`). So a game can print a line of any of the forms above. A forged line is taken if it is the first one that the reader accepts, inside the first 256 error lines. That can happen when the real line is missing, and also when it is there but the reader cannot use it: it is over 512 bytes (also after invalid bytes are replaced, which makes them longer), it holds a control character, or it comes later. For example, a long SDL error in the `no sound device` line and then a forged open line give `Opened`. The window, and with it the sound device, is opened before the game runs (`host/main.cpp:946`), so the real line, when it is printed, comes before any text of the game; and the launcher passes `--window` or `--fullscreen` for every run (`input_profile_the_run_command_has_no_input_option` pins the arguments). The result is a hint for the user, not a proof, and never a reason to say that sound works. That the device is a real one, and that anything is audible, is not known: even the runner's own line says only that SDL opened a device. The reader keeps only its state and a counter, never a line. The line itself, which can hold the device name (and so the name of a person), still goes to the run's log and to the log events, as before. Those stay local and sensitive.

How lines reach the reader: the supervisor splits the error stream at line feed, carriage return line feed and lone carriage return (the C library of the runner ends lines with carriage return line feed on Windows), cuts lines at 64 KiB, and hands them over in order for that stream. The tests (`audio_event_*`) run the real supervisor with a fake runner for each case, including split writes, carriage return line feed, repeated, long, late and look-alike lines, and count the lines that came through, so that "unknown" cannot come from a fake that printed nothing.

The limits (512 bytes per line, 256 lines of the error stream) are choices of the launcher, not facts of the runner. The bytes are counted after invalid bytes are replaced. Lines that are too long also count towards the 256. Lines after the log budget of the run ends never reach the reader. A real named line is about 110 bytes plus the device name; a line over 512 bytes (a very long error text) is ignored. Alone, it gives `Unknown`, but a later line can still decide (see above). Nothing printed before the audio line is expected to come near 256 lines, but that count was not measured on a real run.

Not observed: sound from a built game on a real device.

## Method

Read only: the source files named in the table were read at the pinned commit. Nothing was run for this record. The scale limit is 1 to 4 in the runner, while the launcher's `run.scale` setting allows up to 8; a value above 4 therefore runs as 4 without any message. Deciding what to do about that belongs to the settings code of `reforgeon-core`.

The `Controllers` and `Sound` sections were also read only, from the files named there. The launcher side of both is tested with a fake runner. Nothing was run with a real controller or sound device for them.
