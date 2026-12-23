---
title: Compatibility levels
description: What the levels C0 to C9 mean, what evidence each one needs, and why a level is never a promise.
updated: 2026-12-22
---

Every game has a compatibility level from C0 to C9. A level is claimed only when its evidence exists, and each level includes the ones before it for the same engine version.

## The levels

| Level | Name | What must be true |
| --- | --- | --- |
| C0 | Not tested | Nothing is known. This is the default |
| C1 | Disc identified | The disc was read and its serial, region and boot file recorded |
| C2 | Executable analysed | The main executable was analysed and the metadata report exists |
| C3 | Recompilation completed | A build finished with every stage successful and a program was produced |
| C4 | Boots | The built game reaches its first non-black frame without crashing |
| C5 | Menus work | Menu navigation by input changes the picture without a crash |
| C6 | Gameplay started | A person or a scripted run confirms interactive play |
| C7 | Gameplay stable | Thirty minutes of play without a crash, with frame times recorded |
| C8 | Campaign completed | The main story was played to the end, with problems noted |
| C9 | Full compatibility | The criteria written on the game's own page are all met |

Levels C0 to C3 are about the build. C4 and C5 are experimental. C6 and above are playable.

In this release C3 says little: a build copies the prebuilt player, so almost any disc that can be read reaches it. No code of the game is translated, and the report says so with the fallback kind `interpreter`.

## Rules

- A level needs evidence. If a result is uncertain, the highest confirmed level is shown with a note.
- Evidence is metadata only: counts, statistics, exit codes and durations. A report never holds images, audio or game content.
- A result reached only through a fallback to an emulator does not count as a recompilation success.
- A level belongs to one engine version. Results of different versions are not merged.

## Where you see them

`reforgeon library list` shows the level of each game. `reforgeon report <serial>` writes a report with the evidence behind it. Per-game compatibility pages are planned for when real results exist.

## Next step

Read about the planned [in-game menu](../in-game-menu/).
