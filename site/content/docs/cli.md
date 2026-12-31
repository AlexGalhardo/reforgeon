---
title: Command line
description: Every command of the reforgeon program, its common flags, output modes and exit codes.
updated: 2026-12-22
---

The program is called `reforgeon`. Every command prints plain text by default and a stable JSON document with `--json`.

## Common flags

| Flag | Meaning |
| --- | --- |
| `--json` | Machine-readable output |
| `--data-dir <path>` | Use another data directory (also `REFORGEON_DATA_DIR`) |
| `--offline` | Forbid all network use (also `REFORGEON_OFFLINE`) |
| `--verbose` | Show log lines and stage details |
| `--quiet` | Print only results and errors |
| `--yes` | Confirm a destructive action without a prompt |
| `--help`, `--version` | Show help or the version |

`--verbose` with `--quiet` is an error. Set `NO_COLOR` to turn colour off.

## Commands

| Command | What it does |
| --- | --- |
| `reforgeon identify <image>` | Reads a disc image and prints serial, region, version and boot file. Changes nothing |
| `reforgeon analyze <image or serial>` | Analyses the main executable and stores a metadata report |
| `reforgeon library add <path>...` | Adds images, or the images found in folders |
| `reforgeon library list` | Lists games with state, level and region |
| `reforgeon library show <serial>` | Shows one game in detail |
| `reforgeon library remove <serial>` | Removes the entry and derived data; add `--everything --yes` to remove saves and settings too |
| `reforgeon library scan` | Adds the images found in your configured folders |
| `reforgeon build <serial>` | Makes the executable of a game by copying the game player under its title; add `--player <path>` to copy a player that is not next to `reforgeon` |
| `reforgeon run <serial>` | Starts the built game |
| `reforgeon report <serial>` | Writes the compatibility report |
| `reforgeon saves list <serial>` | Lists the save files and backups of a game |
| `reforgeon saves backup <serial>` | Makes a backup of the saves |
| `reforgeon saves export <serial> <name> <file>` | Copies a save file out; add `--overwrite` to replace an existing file |
| `reforgeon saves import <serial> <file>` | Adds a save file |
| `reforgeon saves restore <serial> <backup> --yes` | Restores a backup; the current files are backed up first |
| `reforgeon saves delete <serial> <name or backup> --yes` | Deletes a save file or a backup; a save file is backed up first |
| `reforgeon config get`, `set`, `unset`, `list` | Reads and changes settings, globally or per game with `--game <serial>` |
| `reforgeon doctor` | Checks the environment |

## Exit codes

A script can rely on these codes.

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Another failure (for example an unknown game) |
| 2 | Wrong usage (bad arguments, unknown setting) |
| 10 | The image is invalid or unreadable |
| 11 | The image format is not supported |
| 12 | The image is not a PlayStation 2 disc |
| 20 | The game player (`reforgeon-player`) is missing |
| 21 | The build failed |
| 22 | The game could not be started |
| 30 | A file or disk error |
| 40 | Cancelled |
| 50 | The network was needed but is disabled |

## Example

```text
$ reforgeon library list
GAME ID     TITLE       STATE      LEVEL  REGION
SCUS-97481  SCUS-97481  built      C3     NTSC-U
```

Serials and values are examples only.

## Next step

Read [Compatibility levels](../compatibility/) to understand the LEVEL column.
