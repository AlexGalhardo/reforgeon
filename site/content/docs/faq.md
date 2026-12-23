---
title: FAQ
description: Short answers about status, games, BIOS files, legality and how this differs from an emulator.
updated: 2026-12-22
---

## Can I play a game today?

No. The command line can identify, analyse and drive builds, but no game has reached gameplay through the project yet. The compatibility levels show how far each game gets.

## Does it include games or a BIOS?

No, and it never will. You bring a disc image you made from a disc you own. See [Legal](../legal/).

## How is this different from an emulator?

In this release, not by much. An emulator translates the game while it runs, and the player that a build copies does the same: it interprets the game's code. Static recompilation, which translates the code once, ahead of time, is planned as an optional speed step. Until then the engine is the project's own, but a built game holds no code translated for it.

## Which games work?

A small set of test titles is measured. Results are shown as compatibility levels with their evidence. See [Compatibility levels](../compatibility/).

## Does it send data anywhere?

No telemetry. The launcher does use the network by itself for two things: it asks GitHub for a newer release at start and every hour, which you can turn off in its settings, and it downloads the cover picture of a game that has none, which sends the game's serial to GitHub. The command line uses the network only for an online patch lookup that you allow. `--offline` forbids all of it. This website uses no analytics or cookies.

## Which systems are supported?

None is declared supported yet. A system is supported only after a real test on it.

## How do I report a problem or a result?

Open an issue on [GitHub](https://github.com/AlexGalhardo/reforgeon/issues). There are templates for bugs and for compatibility reports. Reports contain metadata only; never attach disc images, BIOS files or saves.

## Can I contribute?

Yes. Read `CONTRIBUTING.md` in the repository. AI-assisted contributions are accepted when the pull request says so and a person reviewed the change.

## What licence is it under?

REFORGEON, including the desktop launcher, is licensed `AGPL-3.0-or-later`. Versions published before 2026-12-22 keep the licences they had: `MIT OR Apache-2.0` for the libraries and GPL-3.0 for the launcher.

## Next step

Read [Legal](../legal/).
