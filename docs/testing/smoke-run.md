# Smoke run of the test set

## Summary

- `tools/smoke/run_test_set.py` drives the `reforgeon` program over the disc images the maintainer names and writes one metadata record per title: the level the program reports, the first stage that failed, the durations and the exit statuses.
- It is a tool of the compatibility lab (layer 6 of the [test strategy](strategy.md)) and of EPIC-029 `TASK-573`. It runs only on the maintainer's machine, never in CI. Its unit tests run in CI (`smoke-script` in `ci.yml`, and `task smoke-script`) with a fake program and no disc, on Linux, macOS and Windows.
- The script never claims a level, never attests one and never calls a title playable. The level in a record is copied from the program's own `report`; a person attests levels C5 and C6.
- Records hold no path, hash, file name, disc text or machine name. They stay in a local folder; a row goes into the [compatibility matrix](../compatibility/matrix.md) only when the maintainer copies it there.
- The run limit is a time limit. The command line has no frame limit (section 6).

## 1. What it does

For each image, in the order given:

| Step | Command (global flags `--json --offline --data-dir <folder>` come first) | Why |
| --- | --- | --- |
| identify | `reforgeon identify <image>` | reads the disc and gives the `GameId` |
| add | `reforgeon library add <image>` | puts the game in the library of the smoke data folder; a game that is already there is accepted (`RF-LIB-002`) |
| build | `reforgeon build <GameId>` | copies the game player under the game's title |
| run | `reforgeon run <GameId>` | starts the built game; the script stops it when the time limit ends |
| report | `reforgeon report <GameId>` | writes the compatibility report; the level comes from here |

- Before the first title it runs `reforgeon --version`.
- A failed step is recorded as the first failing stage and the titles that follow still run. After a failed identify or add, the later steps are `skipped`. After a failed build the run **and the report** are `skipped`: `run` and `report` act on the latest *successful* build, which after a failed build is an older one (`crates/reforgeon-core/src/core_report.rs`, `run.rs`), so a level read then would belong to another run. The `level` of a record is also set only when the report is about the build this run made: the build id in the `job.started` event of the `report` must equal the one of the `build` (checked in memory, never written to a record). Otherwise the report step is `invalid-output` and the level is `null`.
- Every command gets `--offline`, so the script cannot download. It never changes a setting.
- The images are given to `reforgeon` as plain arguments, never through a shell. The script does not open, list, search or check an image: only `reforgeon` reads it. Everything the program prints is treated as untrusted text and is parsed, not copied.
- The program that runs is the file named by `--reforgeon`, which is required. `PATH` and the current folder are never searched.
- When a step ends for any reason (time limit, failure, output limit, Ctrl+C, hang-up) the whole process tree of the program ends with it, **the game included** (section 8 says how). Ctrl+C also writes the record of the interrupted title with `completed` false and the step `interrupted`. Records of finished titles are already on disk. The exit status is 130.

## 2. What it needs

- Windows x64 with the project's `reforgeon` and `reforgeon-player` programs in one folder (built, or a release archive extracted), and Python 3. Nothing is installed; the script uses the standard library only.
- A **separate data folder** for the smoke run, given with `--data-dir`. The script refuses to run without one. It refuses a folder that is, is inside or contains a default data folder of the program (`reforgeon` and the older name, under `LOCALAPPDATA`, `XDG_DATA_HOME`, the home folder and `AppData\Local` of the home folder), however the path is written (`..`, a trailing separator, another letter case), and also when it reaches one through a link, a junction or a short name. The check runs again before every command, in case a folder is swapped for a link during the run. Variables of the program that name a data folder (`REFORGEON_*` and the older prefix) are removed from its environment, and the folder is always given with `--data-dir`, which the program never migrates. The smoke folder and the records folder must not be inside each other.
- Free space on the drive of the data folder. Every build writes its own folder with a copy of the player; check the free space with `reforgeon --data-dir <folder> doctor` before a six-title run and leave a margin.
- The six disc images of the test set, owned by the maintainer, on a local disk. They are named on the command line or in a local list file.
- A free output folder for the records: it must be new or empty, and its parent must exist (the script creates one folder, never its parents). The script never overwrites: each record is created exclusively.

## 3. Before you start

Pick an empty data folder for the smoke run, for example one next to your other project folders. It is not the folder the launcher uses. Nothing has to be prepared or downloaded (since 2026-12-22, ADR-0022).

## 4. Running it: the steps for `TASK-574` (maintainer only)

This part is manual and is not done by an agent: it needs the real discs and a person to read the result.

1. Close the launcher and any running game. Check the free space (section 2). Run the unit tests of the script once, which need no disc: `python -I -m unittest discover -s tools/smoke/tests`.
2. Write a local list file with one image per line (blank lines and lines that start with `#` are ignored). Keep it outside the repository; it is never committed.
3. Run, from the repository root, with the placeholders replaced:

   ```text
   python -I tools/smoke/run_test_set.py --data-dir <smoke data folder> --out <new records folder> --list <local list file> --reforgeon <full path to reforgeon.exe>
   ```

   `--reforgeon` is required and is the only program that runs. The records folder must not exist yet (or be empty), its parent must exist, and it must not be inside the smoke data folder. To see the whole flow before the long run, name one image on the command line instead of `--list`. The script prints one line per title and never an image name or path.

   Useful limits: `--run-seconds` (default 120), `--build-seconds` (default 10800), `--step-seconds` (default 600, for identify, add and report) and `--max-output-mib` (default 64). A build can take long; do not interrupt it unless you mean to.
4. Watch the screen: one line per title with the game id, the level and the first failing stage. When a run starts, a game window opens. The script ends the game, with the program, when the time limit ends, when a step fails, and when you press Ctrl+C (exit status 130; a hang-up or a kill on Linux and macOS does the same). Check anyway, once, that no game window or game process is left behind (Task Manager on Windows) and end it by hand if one is. If one is, that is a bug of the script: write it down as a `BUG-NNN` with the step that was running, and do not repeat the run until it is fixed.
5. For each title, read its `title-NNN.json` (section 5). For the titles that reached a level, also run `reforgeon --data-dir <smoke data folder> report <GameId>` yourself and read the report, as the plan's verify step says.
6. Update [the compatibility matrix](../compatibility/matrix.md) and the title pages by hand, in one change per title, using the rules in "Updating the matrix": level, evidence, first failure and next step together, with the program version. Copy only the allow-listed fields. Add the changelog entry the matrix asks for.
7. Keep the records folder local. Delete it when you no longer need it. The smoke data folder holds the builds: delete it too when the work is done. Neither folder is ever committed. The images themselves are only read, by `reforgeon`.

## 5. How to read a record

A record is one JSON file with only these fields. Each comes from one place; none is copied from free text.

| Field | Value | Comes from |
| --- | --- | --- |
| `schema_version` | `2` | the script |
| `index` | position of the image in the run | the script |
| `started_at` | UTC time when the title started | the script's clock |
| `reforgeon_version` | `X.Y.Z` or `null` | `reforgeon --version`, only if it matches `reforgeon X.Y.Z` |
| `game_id` | the serial, for example `SLUS-21672`, or `null` | `identify`, `result.game_id`, only if it matches four capitals, a hyphen and five digits |
| `level` | `C0` to `C9`, or `null` | `report`, `result.level`. `null` when the report step did not succeed, was not asked for (after a failed build), or was not about the build of this run |
| `first_failing_level` | `C0` to `C9`, or `null` | `report`, `result.first_failing.level`. The reason text is never copied |
| `first_failing_stage` | `identify`, `add`, `build`, `run`, `report`, or `null` | the script's own order of steps: the first step whose outcome is a failure |
| `build_stage` | `disc`, `executable`, `check`, `player`, `manifest`, `ready`, or `null` | the last `build.stage` event with status `failed` of the build step |
| `error_code` | `RF-AAAA-NNN` or `null` | `job.failed.code` (or the error document's code) of the first failing step |
| `completed` | `true`, or `false` when interrupted | the script |
| `run.limit_seconds` | the time limit used | the options |
| `run.ended_by` | `limit`, `exited`, `failed` or `not-run` | the run step: `limit` means the game was still running when the limit ended |
| `steps[]` | `name`, `outcome`, `exit_status`, `duration_ms` per step | the script's clock and the process exit status |

Step outcomes: `ok`; `failed` (non-zero exit status); `timeout` (the time limit of a step other than run ended and the process tree was ended); `limit-reached` (run only: not a failure); `invalid-output` (exit status 0 but no valid final event, or output that could not be read); `output-limit` (more output than `--max-output-mib`); `not-started` (the program could not be started); `interrupted`; `skipped`. `exit_status` is `null` when the script ended the process.

A value that does not match its pattern becomes `null`; the script never repairs or shortens text to fit. A `null` level means "no level was reported", not "level zero".

## 6. Difference from the plan: a time limit, not a frame limit

The plan asks for a run "for a fixed number of frames". At the commit this was written for, the command line has no such option: `--frames` is a flag that the parser rejects as unknown, and a test keeps it that way (`proposed_flags_are_unknown` in `crates/reforgeon-cli/src/args.rs`). The script therefore limits the run by **time** (`--run-seconds`) and ends the process tree when the time is up. A time limit says how long the game ran, not how many frames it drew. A frame-limited run needs a change to the command line, which this task does not make.

## 7. What it does not prove

- A record is not a compatibility report. The only evidence for a level is the program's own report and, for C5 and C6, a play session attested by a person (`TASK-585`).
- A run that reaches the time limit shows that the process was still running; it shows nothing about the picture, the sound or the controls.
- A level of `null` or a missing field is not a failure of the game; it can be a failed step or a program that printed something the script could not read.
- The fallback share of the executed code is not measured by this script.
- A pass of the unit tests proves the script against a fake program built from the program's documented output; it does not prove the script against the real program, which only a run on the maintainer's machine shows.

## 8. Limits and safety

| Item | Limit |
| --- | --- |
| Titles per run | 64 |
| List file | 256 KiB, UTF-8, no control characters, no line that starts with a dash |
| One output line read | 64 KiB; a longer line is dropped and counted as unreadable |
| All output of one step | 64 MiB by default, then the process tree is ended |
| One record | 8 KiB; built from the allow-list above |
| Time of a step | the options of section 4 |
| Program environment | variables that start with the program's prefix `REFORGEON_`, or with its deprecated older prefix, are removed, so that only `--data-dir` and `--offline` decide |

- Messages on the screen are fixed sentences plus the serial, the level and the stage name. No argument and no text from the program is repeated, including in usage errors.
- Output of the program on its error stream is read and discarded.
- If the script itself fails unexpectedly (or is interrupted outside a step) it prints one fixed line and no traceback, so no path of the script's folder, no user name and no text from the program can appear in an error. An argument that is not valid text is refused or passed on without being printed.
- A record is created exclusively (`x` mode): a record, or a link in its place, that appeared meanwhile is never overwritten or followed, and a failed write removes its partial file.

### 8.1 How the game is ended

The program starts the built game as its own child and keeps no job object (`crates/reforgeon-core/src/run.rs`). The program installs no signal handler: when it is killed it cannot end its game. So the script ends the tree itself:

| Host | What the script does at a time limit, a failure, the output limit, Ctrl+C or a hang-up |
| --- | --- |
| Windows | Puts the program in a job object that kills its processes when closed (`open_job`), starting right after it is created. Closing the job ends the program, the game and anything below them, also when the script is killed. If no job can be made it falls back to `taskkill /T /F` on the program. The job is also closed after a step that ended normally, which ends a game the program left behind |
| Linux and macOS | The program runs in its own session. Because the game is **not** in the program's group, `killpg` alone would leave it running; the script reads the process table with `ps`, stops every descendant (a stopped process cannot start another), reads again until no new one shows up, then kills them all and the group. `SIGTERM` and `SIGHUP` to the script are handled like Ctrl+C |

Limits of this: a descendant that leaves the tree before the script looks (an intermediate process that exits, so the game is re-parented) is not found on POSIX; a game left behind by a program that exited by itself is ended on Windows only; the unit tests prove it with a synthetic process tree on Windows and Linux, not with the real game. The real program's cleanup (its lock and pid files in the smoke data folder) does not run when it is killed; the next start of the program repairs stale ones, and this was not run for this document.

## 9. Tests

`python -I -m unittest discover -s tools/smoke/tests` runs the tests with `tools/smoke/tests/fake_reforgeon.py`, a fake program that prints synthetic JSON and is started in the same way as the real one (a list of arguments, no shell). The structure of its documents is taken from `crates/reforgeon-core/src/events.rs` and the golden files `crates/reforgeon-cli/tests/golden/*.json.txt` at the commit of this work, and a test compares the fake's event names and keys with those goldens. The tests cover every step failing, a timeout, invalid and oversized output, hostile strings in every field, an interruption, two titles where the first fails, the refusals, and a scan of the whole output against a list of forbidden content. They also cover:

- the default data folders reached through a link or junction, inside, above and under other spellings, and the check before every command;
- a report that is about another build, or names none, or follows a failed build;
- a synthetic process tree whose last member is in a group of its own, like the game, ended at a time limit, at a build timeout, at Ctrl+C (also a second Ctrl+C while the tree is being ended) and when it holds the output pipe open, on Windows and on Linux (CI runs them on both and on macOS);
- failures of the script itself and Ctrl+C anywhere, with no traceback, and arguments that are not valid text.

The time limit in those tests is reached by a clock that jumps ahead once the tree exists, so no test depends on the speed of the machine. Tests that only make sense on one family of hosts (Windows job objects, POSIX signals, a disk that ignores letter case) say so and are the only ones that are skipped there.

## References

- [EPIC-029](../plans/029-first-playable-ps2-title.md) `TASK-573` and `TASK-574`
- [Test strategy](strategy.md), [compatibility matrix](../compatibility/matrix.md), [benchmark protocol](benchmark-protocol.md)
- [SDD-050](../sdds/050-cli.md), [SDD-000](../sdds/000-shared-definitions.md)
