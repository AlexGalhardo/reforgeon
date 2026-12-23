---
title: Getting started
description: The path from a disc image you own to a built program, step by step, with the commands to use.
updated: 2026-12-22
---

This page shows the full flow with the command line. You need a disc image of a game you own and a copy of the program ([Install](../install/) explains how to get one today).

> **Not playable yet.** The commands below exist, but no game has reached gameplay through the project so far. Use this page to learn the flow, not to expect a finished game.

## Before you start

- A disc image you made yourself from a disc you own (an ISO or a CHD file).
- About the size of the disc image in free space for the data directory.
- A terminal. The program is called `reforgeon`.

## Step 1: identify the disc

```bash
reforgeon identify path/to/game.iso
```

The command prints the serial, region, version and boot file. It only reads the image. It does not add the game to your library.

## Step 2: add the game to the library

```bash
reforgeon library add path/to/game.iso
reforgeon library list
```

The library keeps a record of the game and where its image is. Your image is never changed or moved.

## Step 3: analyse the executable

```bash
reforgeon analyze SCUS-97481
```

Use the game's serial as printed by `library list`. The result is a metadata file stored in your data directory. It never holds instructions or game content.

## Step 4: build and run

```bash
reforgeon build SCUS-97481
reforgeon run SCUS-97481
```

A build takes a moment. It copies `reforgeon-player`, the program that holds the recompilation engine, under the game's title and writes a small settings file next to it. No compiler and no download are needed. The player ships in the Windows x64 installer and portable archive. The built game reads your disc image from where it is, so keep the image there.

## Step 5: write a report

## Step 6: write a report

```bash
reforgeon report SCUS-97481
```

The report records the compatibility level reached and the evidence for it. Read [Compatibility levels](../compatibility/) to learn what each level means.

## Updating from version 0.6.0 or older

> **Make a backup first.** The move of the data folder has automated tests, but it has not been tested with a real user's data yet. Before you start version 0.7.0 for the first time, close every game and every version of the program. Then copy the whole data folder to another place.

### What changes

- **The programs have new names.** `reforge` is now `reforgeon`, and `reforge-app` is now `reforgeon-app`. The old names no longer work, so update your shortcuts and scripts.
- **The data folder has a new name.** The first start renames the default folder. It does not copy it or delete your data. It updates stored paths that point into the folder.

| System | Old folder | New folder |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%\ps2-reforge` | `%LOCALAPPDATA%\reforgeon` |
| Linux | `$XDG_DATA_HOME/ps2-reforge` (usually `~/.local/share/ps2-reforge`) | `$XDG_DATA_HOME/reforgeon` |
| macOS | `~/Library/Application Support/ps2-reforge` | `~/Library/Application Support/reforgeon` |

- A folder that you chose yourself (with `--data-dir` or an environment variable) is not renamed.
- **If the folder cannot be renamed safely, the program keeps using the old one and tells you why.** This happens, for example, when another program is using it. If both folders exist, the program uses the new one and leaves the old one alone.
- **Environment variables now start with `REFORGEON_`.** The old `REFORGE_` names still work in this version, with a warning.

### Build your games again

There is no engine to prepare any more, and games that were built before have to be built again with `reforgeon build <serial>`. Old `engine` settings in your files are ignored.

### If the program cannot read its files

If the library list is damaged and a file needed to repair it cannot be read, the program stops with an `RF-IO` error and keeps the list. If the settings cannot be read, no save backup is deleted to stay within the backup limit.

### Going back to version 0.6.0

Do not start version 0.6.0 before you rename the folder back: it would create a new, empty `ps2-reforge` folder.

1. Close every game and every version of the program.
2. Check that there is no `ps2-reforge` folder next to `reforgeon`. If there is one, stop: do not replace or merge it.
3. Rename the `reforgeon` folder to `ps2-reforge`. What the new version saved stays in it.
4. If a disc image or a library folder was inside the data folder, its stored path still has the new name. Add it again with the old version.
5. Prepare the engine again with the old version. Games that you built with version 0.7.0 may have to be built again.

Going back has not been tested with a real user's data either, so keep your backup.

## Next step

Read the [command line reference](../cli/) for every command and flag.
