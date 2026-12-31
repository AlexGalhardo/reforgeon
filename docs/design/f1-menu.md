# In-game settings menu (F1): three designs

Status: proposal for EPIC-021, for the owner to choose. Nothing is implemented. The designs follow the launcher decision: B (Shelf) tokens and components, with A (Arena) as the TV and full-screen variant. Research and principles F1-P1 to F1-P6 are in `research.md`, section "In-game menu (F1)". The game frame in every screen is a neutral placeholder; no game art is used.

## Summary

- **1 Side panel.** A translucent panel docked right over the paused game, with sections in a rail and rows in a scrolling list. The left part of the game stays visible, so HUD and graphics changes preview live. It is the default for keyboard and mouse.
- **2 Full overlay.** A blurred, dimmed full-screen hub with five category tiles, big rows and a button-prompt bar. It uses A's sizes and focus treatment, making it the TV and gamepad variant.
- **3 Menu bar and floating windows.** An ImGui-style bar with dropdowns and dense, movable windows, close to Ship of Harkinian. It is the densest and best for tinkering, and the weakest on a gamepad and a TV.
- **Decision (owner, 2026-11-28): design 1 is the default, design 2 is used automatically when the launcher is in A (TV) mode or a gamepad chord opens the menu.** Both are built from the same section definitions, rows and components, so they are one menu with two layouts. Design 3 is worth keeping as a later "advanced" option only.
- Every text and focus colour passes WCAG AA over a pure white and a pure black game pixel with no scrim or blur counted: lowest text 4.70:1, lowest focus ring 5.70:1.

## Files

FigCraft files and PNGs are local-only (git-ignored), in `development/launcher-ui/f1-menu/`. Rebuild them with `python -I tools/build_f1.py 1|2|3`, then `figcraft-cli export … --page Screens`.

| Design | FigCraft file | PNG folder |
| --- | --- | --- |
| 1 Side panel | `development/launcher-ui/f1-menu/f1-menu-1.figcraft` | `development/launcher-ui/f1-menu/1/` |
| 2 Full overlay | `development/launcher-ui/f1-menu/f1-menu-2.figcraft` | `development/launcher-ui/f1-menu/2/` |
| 3 Menu bar + windows | `development/launcher-ui/f1-menu/f1-menu-3.figcraft` | `development/launcher-ui/f1-menu/3/` |

Each folder holds seven screens, named `F1-<n> — <screen>.png`:

| Screen | Content |
| --- | --- |
| `Performance` | Menu open on Performance, with a live stats strip (1) or frame-time graph (3) |
| `Graphics (gamepad focus)` | Gamepad focus on "Upscaling filter" with its list open: None, Bilinear, FSR 1 (selected), DLSS disabled with its reason. Prompts switch to gamepad glyphs |
| `Audio` | Volumes, mute when unfocused, latency, output device |
| `Controls` | Active device, remap entry, profile, keyboard key and gamepad chord to open the menu, vibration |
| `System` | Resume, save and load state (shown disabled: "Not supported by this build"), restart, quit to launcher |
| `Corner HUD and hint` | Menu closed: the corner HUD in its on state, and the first-launch toast "Press F1 for settings · Select + Start" |
| `Performance 1280x720` | The 1280×720 check |

Each `.figcraft` file also has a Components page. Two components were added to the design systems for this menu: `Slider` (Default, Focus, Disabled) and `Select` (Default, Hover, Focus, Open, Disabled). Both are documented in `design-system-a.md` and `-b.md`.

## Sections and controls (all three designs)

| Section | Controls |
| --- | --- |
| Performance | FPS counter on/off; position (four corners); detail (FPS, frame time, full); frame-time graph on/off; maximum FPS cap (off, 30, 60, 120, 144, custom); minimum FPS warning (the HUD turns amber below it); VSync (off, on, adaptive); frame pacing (even, low latency, off) |
| Graphics | Display mode (fullscreen, borderless, windowed); resolution; internal resolution 1× to 8× (slider, labelled with the resulting size, "applies after a short reload"); aspect ratio (4:3, 16:9, stretch); upscaling filter (none, bilinear, FSR 1, DLSS disabled when unavailable, with the reason); texture filtering; anti-aliasing |
| Audio | Master, music and effects volume (sliders with the value printed); mute when unfocused; latency; output device |
| Controls | Active device; "Remap…" (opens the remap screen of EPIC-013); profile; key to open the menu (default F1); gamepad chord (default Select + Start, held); vibration |
| System | Resume; save state and load state, shown only as disabled with a reason unless the engine contract offers them; restart game; quit to launcher (confirm dialog, focus on Cancel) |

Which options really apply depends on the engine contract. Today `run.scale` exists and `run.fullscreen` and `run.backend` are "not applied". EPIC-021 has to mark each control as live, reload or unavailable, and the design already has a visual state for each.

## The three designs side by side

| Aspect | 1 Side panel | 2 Full overlay (TV) | 3 Menu bar + windows |
| --- | --- | --- | --- |
| Tokens | B dark | A dark (B colours in the product, A sizes) | B dark |
| Covers | Right 760 px (600 px at 1280); the left part of the game visible | Whole screen, scrim plus blur | 36 px bar plus movable windows; game lightly dimmed |
| Navigation | Rail of five sections plus a scrolling list | Five category tiles (LB/RB) plus big rows | Menu bar (Alt+arrows or LB/RB) with dropdowns; windows per section |
| Live preview | Yes: HUD and image changes visible beside the panel | Limited (blurred) | Yes |
| Row height | 44–56 px | 64–72 px | 28–32 px |
| Gamepad | Good | Best (prompt bar, big targets, A focus ring) | Usable, but windows and dropdowns are mouse-shaped |
| At 1280×720 | Holds; descriptions hidden, list scrolls, footer fixed | Holds; summaries hidden, list scrolls | Holds; windows reposition, density helps |
| Matches the launcher | B shell language (rail, rows, tags) | A mode (tiles, prompts, focus) | Neither; it looks like a developer tool |
| Research tie | Steam and MangoHud corner HUD plus Zelda 64 tabs (F1-P1, P3, P4) | RPCS3 handheld UI, Ship of Harkinian gamepad menu (F1-P1, P2) | Ship of Harkinian menu bar (F1-P6 density) |

## Open, pause and input capture (all designs)

1. **Open.** F1, or the gamepad chord (default Select + Start held 0.5 s; configurable in Controls). A key the game itself binds is rejected when chosen. The first time a game runs, a toast says "Press F1 for settings · Select + Start" for 4 s; it never shows again unless re-enabled.
2. **Pause.** Opening sends pause to the game (engine contract permitting) and shows a "Paused" tag. Audio fades out over 150 ms, or instantly under reduced motion. If the engine cannot pause, the tag reads "Not paused" in the warning tone, and the menu still captures input.
3. **Capture.** While open, every keyboard, mouse and gamepad event goes to the menu. No input reaches the game. The cursor is shown and confined to the window.
4. **Close.** F1, Escape, gamepad B on the top level, or Resume. Focus returns to the game, input capture ends, audio resumes and the game unpauses. Closing never discards a live change. A change marked "applies after a short reload" asks once: "Reload now · Later".
5. **Escape inside.** Escape and B close the innermost layer first (open list, window, dialog), then the menu (FR-INPUT-003).

## Focus order

| Design | Keyboard | Gamepad | Initial focus |
| --- | --- | --- | --- |
| 1 | Tab: rail → rows (top to bottom) → footer (Quit, Resume); Up/Down within a group; Ctrl+Tab next section | D-pad Up/Down rows, Left/Right changes the value, LB/RB section, A opens a list, B closes | The section last used, first row |
| 2 | Left/Right tiles, Down into rows, Up from the first row back to the tiles | LB/RB category, D-pad rows and values, A select, Y restore defaults, B resume | The last category tile |
| 3 | Alt or F10 focuses the bar, arrows open menus, Enter opens the section window, Tab cycles inside the window, Ctrl+Tab between windows | LB/RB bar, A open, D-pad inside the window, B closes the window and then the bar | The bar, on the last menu |

Values change with Left/Right (sliders in 5 percent steps; Shift for 1 percent). The focus ring is the design system's token: B 2 px ring plus 2 px gap, A 4 px ring with glow. Prompts follow the last device used (FR-INPUT-006); the Graphics screens show the gamepad set.

## Accessibility

**Readable over any game frame.** Each translucent layer has a minimum opacity: `overlay/panel` is 92 percent in B dark and A dark, and `overlay/hud` is 85 percent (B dark) and 90 percent (A dark). Design 1 adds a horizontal scrim (20 to 64 percent), design 2 the `overlay/scrim` token (64 percent B, 72 percent A) plus a 32 px background blur, and design 3 a 32 percent scrim plus a 16 px blur under windows. Contrast is computed conservatively: each layer is composited directly over a pure white and a pure black pixel, with no scrim and no blur counted (`tools/tokens.py`, `overlay_report`).

| System and mode | Layer | Lowest text ratio over white / black | Focus ring over white / black |
| --- | --- | --- | --- |
| B dark | panel | 5.08 / 6.45 (`text/muted`) | 7.26 / 9.22 |
| B dark | HUD | 4.72 / 7.14 (`text/muted`) | 6.75 / 10.20 |
| B light | panel | 5.36 / 4.70 (`status/success`) | 6.50 / 5.70 |
| B light | HUD | 5.36 / 4.79 (`status/success`) | 6.50 / 5.81 |
| A dark | panel | 4.81 / 6.01 (`accent/default`) | 14.69 / 18.36 |
| A dark | HUD | 5.08 / 6.44 (`accent/default`) | 15.53 / 19.68 |
| A and B high contrast | panel and HUD | 6.34 or higher | 16.37 or higher |

All 160 checked overlay pairs pass (4.5:1 for text, 3:1 for the focus ring). Two failed in the first draft (A dark HUD accent 4.31, B light HUD success 4.30) and were fixed by raising the HUD opacity. Controls inside the panel sit on opaque surfaces, so the launcher contrast tables apply to them.

- **Not colour alone.** The HUD prints numbers. The minimum-FPS warning turns the FPS number amber and keeps the value, and graph spikes are also taller. Disabled options carry their reason in text.
- **Scale.** The menu follows the launcher text scale (up to 200 percent, NFR-A11Y-003). Descriptions collapse first, then rows scroll; the footer with Resume never scrolls away. The HUD has its own scale (MangoHud `font_scale` precedent): 75, 100, 150 or 200 percent.
- **Reduced motion.** The menu appears without slide or fade, the blur is replaced by a stronger scrim (A 85 percent, B 80 percent), and the indeterminate states stop animating.
- **Screen readers.** The menu exposes the same names and roles as the launcher (NFR-A11Y-001). Opening announces "Settings, paused".

## Performance budget

- **Closed (HUD only).** The HUD redraws at most 4 times per second for numbers, and the graph keeps 120 samples. Target: under 0.1 ms per frame of GPU time and no allocation per frame. The HUD must never cause the stutter it measures.
- **Open.** The game is paused, so the budget is responsiveness: input to visual change under 50 ms. The blur (design 2) runs once on the paused frame and is cached, not recomputed each frame.
- **Not paused (engine cannot pause).** Drop the blur and use the solid scrim, keeping the menu under 0.5 ms per frame.
- **Measurement.** The HUD shows the frame time of the game frame, excluding the overlay's own draw. The overlay's cost is reported separately in the "Full" detail level.
- Hosting the menu inside the game window (drawn over the game's wgpu surface, or a separate always-on-top window) is an implementation question for EPIC-021. These numbers are budgets, not measurements.

## Recommendation

Choose **design 1 (side panel) as the default** and **design 2 (full overlay) as the TV and gamepad presentation**. Design 2 is used automatically when the launcher runs in A mode or the menu is opened with the gamepad chord, and it can be overridden in Settings.

- Design 1 keeps the game visible while you change HUD position, aspect ratio or filters, which is the main reason to open the menu mid-game (F1-P4). It reuses B's rail, rows and tags, so it feels like the launcher.
- Design 2 is the only one that reads well from a couch and at 1280×720 with a gamepad. It matches the A mode the owner chose for full screen.
- Both share the section data, rows and components, so the cost of having both is layout, not logic (inference: about 1.3 times one design).
- Design 3 is the most powerful, but it repeats the launcher's settings in a developer-tool idiom and is poor on a gamepad. Keep it as a possible "advanced overlay" later, not the default.

| If you choose | You gain | You give up |
| --- | --- | --- |
| 1 + 2 (recommended) | Live preview at the desk, couch-ready on a TV, one data model | Two layouts to test |
| 1 only | Least work, live preview | Weaker on a TV and with a gamepad at distance |
| 2 only | Best gamepad and TV experience, consistent with A mode | No live preview; heavy on a desktop monitor |
| 3 only | Density, many windows at once, familiar to Ship of Harkinian users | Gamepad and TV use; consistency with the launcher |

## Not verified

- Nothing runs: pause, input capture and the blur cost depend on the engine contract and on how the overlay is hosted (EPIC-021).
- DLSS detection, output-device enumeration and save-state support are shown as states, not tested.
- Contrast is computed for flat colours. Very busy game frames behind the 8 to 15 percent of light that the panel lets through were not tested with real content.
