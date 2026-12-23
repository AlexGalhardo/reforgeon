# ADR-0022: A game is built by packaging a prebuilt player, with no compiler

## Summary

- The release ships `reforgeon-player`, a program that already contains the recompilation engine and runtime.
- Building a game copies it under the game's name and writes a manifest next to it. It takes a moment and needs no Rust, no Microsoft build tools and no download.
- The goal it serves: download the launcher, three clicks, a game executable.
- Compiling code for one game is no longer part of the launcher's build. It may come back as an optional speed step.

## Status

**Accepted** on 2026-12-22. The maintainer set the goal, and confirmed this design the same day over compiling each game on the user's machine. Per-game compilation comes back only as an optional step, if a measurement shows a relevant speed gain.

**Deciders:** the maintainers.

## Context

The build generated a Rust project per game and compiled it with `cargo`, against the source of this repository. An installed release has neither the source nor a compiler, and the Windows toolchain needs the Microsoft build tools, which this project does not redistribute. So an installed release could not build any game.

## Decision

1. `crates/reforgeon-player` is the game window. It reads `<its own name>.reforgeon.json` for the title, the game identifier and the disc path.
2. `package_game` in `reforgeon-ps2` checks the disc, copies the player and writes that manifest. The launcher's build button calls it.
3. The player ships next to the launcher in the portable archive and the installer.

## Consequences

- A built game is the shared engine plus its own settings, not machine code made for that one game. How much per-game code would speed a title up has not been measured here yet.
- A built game still needs the disc image at the recorded path.
- A newer release improves a built game only when it is built again, because the player was copied.
- The code generator in `recompiler.rs` is still in the source for developers.
