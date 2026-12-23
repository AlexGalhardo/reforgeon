# Status

Last updated: 2026-12-22.

## Where things stand

- Branch `release/v0.8.0-polish` (PR #19). The console, picture and speed work of this round is integrated, and an independent Opus review ran over it and fixed what it found.
- The biggest goal (maintainer): download the launcher, three clicks, a ready game executable.
- No title is playable yet. A built game interprets the game's code (ADR-0022).
- Tag `v0.8.0` exists on the remote at an older commit (`6ec6f88`) with no GitHub release. The version stays `0.8.0`; the tag moves to the release commit when the maintainer confirms it.

## Next round

The maintainer chose three seniors, split by area (console, picture, speed), all aimed at Dragon Ball Z Budokai Tenkaichi 3, Naruto Ultimate Ninja 5 and Sonic Riders. The goal for each title is the menu, with a correct picture and working controls. Only the maintainer can confirm a picture: agents do not open rendered frames.

Read `.agents/skills/ps2-bringup/SKILL.md`, `docs/engine/ps2-bringup-lessons.md` and `.agents/workflows/ps2-parallel-bringup.md` first.

## Start here: findings for the three titles

The round was cut short for the end of the session, so these are diagnoses, not fixes. All three titles are still on 2D screens and start no VU1 program.

1. **Texel offset on 2D** (`raster_sprite`, `gs.rs`): pixels are sampled at `px + 0.5`, one texel too far in both axes on Dragon Ball Z's sprites. The GS samples at the integer position. `raster_triangle` uses the same offset and has inclusive edges, so shared diagonals are probably blended twice.
2. **512-wide games are left aligned:** `scanout_vram` ignores `DISPLAY`, leaving a bar on the right for Dragon Ball Z and Naruto. Scale into the output and keep `width` and `height`.
3. **Bilinear filtering:** all three set `TEX1.MMAG=1`; sampling is nearest.
4. **Sonic Riders** stops all RPC traffic at guest frame 1, after a call to its own module `0x534E4446` that gets the default answer. Unverified guess: it waits for a sound driver to write a status into main memory. Next: log the addresses the main thread polls.
5. **Controls:** nothing shows that a guest receives input. The path writes to pad buffer addresses that `handle_padman` guesses, and `0x80000101` is not handled.

## Where the time goes

One sampled run per title from boot, 150 seconds, shared machine.

| Phase | Dragon Ball Z BT3 | Naruto UN5 |
| --- | --- | --- |
| GS rasteriser | 73% | 43% |
| Interpreter | 16% | 45% |
| Events | 6% | 5% |

The rasteriser comes first for these titles. A free interpreter would give at most about 1.2x on Dragon Ball Z and 1.8x on Naruto, so neither block execution nor a JIT fixes them alone. Neither title ran a VU1 program in the window measured.

## Decisions waiting for the maintainer

- **Gamepad:** `reforgeon-input` only parses reports and lists devices. Reading a live controller needs `unsafe` (XInput) or a new dependency.
- **IOP emulation:** an R3000 interpreter, an IRX loader and the IOP kernel services, so that games' own modules answer for themselves. An epic of its own.
- **JIT or ahead-of-time code:** only pays off where the interpreter dominates.

## Open gaps

- **Speed:** compute-bound titles ran at 13 to 25 frames per second in their first 200 frames. `recompiler.rs` lifts very little today.
- **Player:** no sound output, keyboard only (a connected controller is named but not read), memory card kept in memory so saves are lost.
- **Games' own IOP modules:** their calls are not answered, which stops five titles. Emulating the IOP processor instead of answering for it is worth a study.
- **Graphics:** PACKED descriptors `0x06`-`0x09`, `0x0C`, `0x0D`, `FBMSK`, VRAM-to-VRAM transfers, `DBX`/`DBY` and depth formats are missing.
- **Privacy, decided:** the launcher only records runtime issues locally. Filing them as public GitHub issues is a manual step (`tools/telemetry/sync_github_issues.py --sync`).
- **Settings:** internal resolution and graphics back end have no effect; a build records level C3 although it only copies the player.
- **Limits:** a running game has no memory or time limit.
- **Launcher:** no keyboard focus or gamepad navigation, ignores `--reduced-motion`, and some texts still say "static recompiler".
- **Packages:** Linux, macOS and Windows ARM64 packages do not include the player. `gen_sbom.py` does not list it as a root.

## Title state

From a 30-second run per title on a loaded machine, taken before the picture and speed work was merged. Run `python tools/ps2/triage.py <games-dir>` for current numbers.

- Draws much: Dragon Ball Z BT3, Naruto UN5, Sonic Riders, Gran Turismo 4.
- The other titles of the library stop early.

## Not verified

The launcher buttons were never clicked, no installer was built locally and no rendered picture was looked at.
