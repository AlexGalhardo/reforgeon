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

## Open gaps

- **Speed:** compute-bound titles ran at 13 to 25 frames per second in their first 200 frames. Tuning the interpreter alone is not expected to close the gap. Ahead-of-time code (`recompiler.rs` lifts very little today) or a JIT inside the player are the options; both need a maintainer decision.
- **Player:** no sound output, keyboard only (a connected controller is named but not read), memory card kept in memory so saves are lost.
- **Games' own IOP modules:** their calls are not answered, which stops five titles. Emulating the IOP processor instead of answering for it is worth a study.
- **Graphics:** PACKED descriptors `0x06`-`0x09`, `0x0C`, `0x0D`, `FBMSK`, VRAM-to-VRAM transfers, `DBX`/`DBY` and depth formats are missing.
- **Privacy, needs a decision:** after a game exits, the launcher runs `tools/telemetry/sync_github_issues.py --sync`, which opens public GitHub issues naming the title without asking (only from a source checkout with `gh` signed in). This conflicts with `NFR-PRIV-001`.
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
