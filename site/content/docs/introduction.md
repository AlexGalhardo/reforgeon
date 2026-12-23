---
title: Introduction
description: What REFORGEON is, what it is not, and where the project stands today.
updated: 2026-12-22
---

REFORGEON turns a PlayStation 2 disc image that you own into a program that runs on your own PC. The goal is static recompilation: translating the game's machine code ahead of time, instead of emulating it while you play. This release does not do that yet. A built game is a copy of the project's own player, which interprets the game's code while it runs.

> **Status.** The project is experimental. The launcher and the command line can identify a disc, analyse its main executable and build and start a game program on Windows, but **no game is playable yet**. Everything on this site that is not yet built is marked as planned.

## What it does

- Reads a disc image you provide and identifies the game from the disc itself.
- Analyses the main executable and records metadata only (counts, sizes, names).
- Builds a program for the game on your PC, with the project's own engine written in Rust.
- Keeps a library of your games with settings, saves and compatibility reports (partly planned).

## What it is not

- It is not a game store and it does not download games.
- It does not include, and will never include, disc images, BIOS files, firmware, keys or game assets.
- It is not a front end for another emulator. A run that falls back to one is not counted as a success.
- It is not affiliated with Sony Interactive Entertainment or any game publisher. See [Legal](../legal/).

## How it works

1. **Identify.** The disc image is read and the game serial, region and boot file are shown.
2. **Analyse.** The main executable is examined and a metadata report is written.
3. **Build.** The prebuilt game player, which holds the engine, is copied under the game's title. Translating a game's code ahead of time is planned as an optional speed step.
4. **Run.** You start the built program like any other application.

Each step maps to a command. The [command line page](../cli/) lists them.

## Next step

Read [Getting started](../getting-started/) to see the whole flow on one page.
