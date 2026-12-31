# Launcher models A, B and C

Status: proposal for the GUI design gate (EPIC-008, section 6). The maintainers choose one model, reject all three or combine them. Principles P1 to P12 are defined in `research.md`; tokens and components are in `design-system-a.md`, `-b.md` and `-c.md`. Screen exports are local-only, in `development/launcher-ui/launcher-<a|b|c>/` (git-ignored); the build scripts in `tools/` regenerate them.

## Summary

- **A Arena (console experience).** A gamepad-first dashboard with top tabs (LB/RB), a hero for the focused game, large tiles and a permanent button-prompt bar. It is the best fit for a TV, a handheld or a couch. It is the weakest at showing many games or long technical detail at once.
- **B Shelf (modern gaming launcher).** A desktop library with a sidebar, filters, a toolbar, a dense grid or table, and a persistent jobs tray. It has light, dark and high-contrast modes. It is the best fit for the main use case (manage your discs, build, play, inspect) with mouse and keyboard, and it stays fully navigable by gamepad.
- **C Phosphor (technical recompilation studio).** Keyboard-first panes with function keys, a status line, an inspector, a stage pipeline with a live log, and a raw `config.toml` view. It is the most honest about what the engine does, but the least welcoming for someone who only wants to play.
- **Recommendation: B as the product, with A as its full-screen "TV mode" on shared tokens, and three ideas taken from C.** The trade-offs are below; the owner chooses.

## Screens delivered (per model)

| Screen | A | B | C |
| --- | --- | --- | --- |
| Library, grid | `A — Library grid 1920x1080.png` | `B — Library grid.png` | `C — Library grid.png` |
| Library, list | `A — Library list.png` | `B — Library list.png` | `C — Library list.png` |
| Game detail | `A — Game detail.png` | `B — Game detail.png` | `C — Game detail.png` |
| Build/run progress | `A — Build progress.png` | `B — Build progress.png` | `C — Build progress.png` |
| Engine status and prepare | `A — Engine status.png` | `B — Engine status.png` | `C — Engine status.png` |
| Settings | `A — Settings.png` | `B — Settings.png` | `C — Settings.png` |
| First run (empty library, add disc) | `A — First run.png` | `B — First run.png` | `C — First run.png` |
| 1280×720 check | `A — Library grid 1280x720.png` | `B — Library grid 1280x720.png` | `C — Library grid 1280x720.png` |
| Extra | | `B — Library grid dark.png` (dark mode, same frame) | |

All library screens show the same 18 placeholder games (`Game Title 01` to `18`, serials `SLUS-00001` style), the same states and levels, and the same focused game (`Game Title 03`, C6, `playable`), so the models can be compared one to one.

## Side by side

| Aspect | A Arena | B Shelf | C Phosphor |
| --- | --- | --- | --- |
| Shell | Top bar with tabs Library · Jobs · Engine · Settings (LB/RB) and status tags; bottom prompt bar | Left sidebar (nav, filters, offline switch); toolbar; bottom jobs tray | Top status line (sections on F1/F3/F4/F9, engine, network, jobs); bottom key-hint line; two panes |
| Library | Hero of the focused game, filter chips with counts, 6-wide tile grid, or 96 px rows | Sidebar filters, toolbar (search, sort, Grid/List), 7-wide grid or a sortable table | Filter bar (`state=… level>=…`), list or grid in the left pane, inspector on the right |
| Compatibility | Solid C-badge; detail shows a nine-step ladder with the next level's requirement | Tinted C-badge; detail lists each level with the evidence behind it | Outlined C-badge with a nine-cell meter; detail has an `[x]`/`[ ]` ladder with evidence files |
| Build/run | Full-screen card: six stage tiles, overall bar, recent log, background or cancel | Jobs page: queue on the left, stage list, bar and log on the right; tray on every other screen | Pipeline `[ OK ]`/`[ .. ]` rows with durations, block meter, full-height following log |
| Engine | Status card with offline/download switches; per-artifact progress with SHA-256 result | Warning banner, three status cards, a prepare panel with per-artifact bars | Key/value pane plus an artifact table (size, state, SHA-256) |
| Settings | Category list plus big option rows (segmented, toggle, stepper) | Category list plus a form in cards | `config.toml` key/value/scope/note table, edited in place |
| First run | Three-step stepper, empty-shelf drop zone, ownership switch | Welcome card over the empty library: drop zone, ownership check, folders | Terminal-style checklist panel with a drop prompt |
| Density (games visible at 1920×1080) | 6 (one row plus a hero) | 18 | 17 rows or 10 tiles, plus the inspector |
| Main risk | Wasted space on a desktop monitor; detail-heavy screens get long | Looks generic; gamepad use needs the focus model designed in, not added later | Intimidating for players; the mono font and dense tables weaken readability at 200 percent |

## Rationale against the principles

| Principle | A | B | C |
| --- | --- | --- | --- |
| P1 Own discs, no shipped art | Placeholder covers; first run states it | Same; "Add cover" for a local image | Same; the cover is small in the inspector |
| P2 Compatibility text first | Code, name, glyph, ladder | Code, name, glyph, evidence list | Code, name, glyph, meter, evidence files (strongest) |
| P3 One UI, three inputs | Gamepad native; mouse and keyboard work | Mouse and keyboard native; gamepad via the focus model | Keyboard native; gamepad mapped (hint shown) |
| P4 Visible focus | Strongest (4 px ring, glow, scale) | Clear 2 px ring with gap | Inverse block, very visible |
| P5 Prompts follow device | Prompt bar on every screen | Prompts appear in tooltips and in TV mode (planned) | Key-hint line; gamepad line beside it |
| P6 Jobs never block | Jobs tab plus a background action | Persistent tray plus a Jobs page (strongest) | Status line counter plus a Jobs section |
| P7 Status always visible | Tags in the top bar | Sidebar counts plus tray | Status line (strongest) |
| P8 Consent before network | Engine screen plus first-run step 3 | Engine banner, consent copy, settings switches | Engine pane plus a checklist |
| P9 Grid and list | Chip toggle | Segmented toggle | `G` and tabs |
| P10 Filter presets | Chips with counts (LB/RB-friendly) | Sidebar checkboxes with counts | Filter expression |
| P11 Tokens, high contrast, reduced motion | dark + HC | light + dark + HC | dark + HC; scanlines off by default |
| P12 Handheld to TV | Designed for it; 1280 check holds 4 tiles | 1280 check: filters collapse, 4 columns | 1280 check needed a compact inspector and filter bar (fixed) |

## Navigation map

The same for all models; only the presentation differs.

```text
First run ──(disc added)──▶ Library ◀───────────────┐
   │                          │  grid ⇄ list (G)     │
   └─(step 3)─▶ Engine        ├─ Enter/A ─▶ Game detail ── Esc/B ──┘
                 ▲            │                │
                 │            │                ├─ Build (F5/X) ─▶ Build progress ── background ─▶ (tray / Jobs)
   Settings ◀────┤            │                ├─ Play (F6/A) ─▶ game process (launcher shows `running`)
   (F9 / tab)    │            │                ├─ Sections: Builds · Saves · Patches · Mods · Reports
                 │            │                └─ Remove ─▶ Dialog (focus on Cancel; Esc/B closes)
                 └─ Jobs (F3 / tab / tray) ◀────┘
```

- Top-level destinations: Library, Jobs, Engine, Settings. A uses tabs with LB/RB, B the sidebar (Ctrl+1 to 4), C function keys F1, F3, F4 and F9.
- Back (Escape, gamepad B) always goes up one level and never leaves the app. On the Library it does nothing, except in A's full screen, where it opens the menu.
- Dialogs and the build card are layers: Back closes the top layer first (FR-INPUT-003).

## Focus order and input mapping

### Library

| Model | Order (Tab / D-pad) | Notes |
| --- | --- | --- |
| A | Tabs (LB/RB, never with Tab) → filter chips → search → Grid/List → first tile of the grid → hero actions (Up from the first row) | Initial focus on the last focused tile, otherwise the first. The hero follows the focused tile. |
| B | Sidebar nav → filters → toolbar (search, sort, view, Add disc) → grid → jobs tray | Initial focus on the grid. Arrow keys move in the grid; Tab jumps between regions (F6 cycles regions as in desktop apps). |
| C | List pane → inspector actions; the status-line sections use F-keys only | Tab switches panes. `/` or F2 focuses the filter, Escape returns to the list. |

### Game detail

| Model | Order | Initial focus |
| --- | --- | --- |
| A | Play → Build again → Game settings → Remove… → Sections tabs → ladder (read-only, skipped) → cards | Play |
| B | Breadcrumb → Play → Build again → Settings → Remove… → section tabs → Compatibility card → Last build → Identity | Play |
| C | F6 RUN → F5 REBUILD → F7 REPORT → DEL REMOVE → ladder → Builds pane → Sections pane | F6 RUN |

### Common input mapping

| Action | Keyboard | Gamepad | Mouse |
| --- | --- | --- | --- |
| Move focus | Arrows; Tab and Shift+Tab between groups | D-pad or left stick | Hover (no focus change) |
| Activate | Enter or Space | A | Click |
| Back or close | Escape | B | Back button or ✕ |
| Search | `/` or Ctrl+F (B), F2 (C) | Y | Search field |
| Build or rebuild | F5 | X | Button |
| Run | F6 | A on Play | Button |
| Switch section | Ctrl+1–4 (B), F-keys (C), Ctrl+Tab (A) | LB / RB | Nav item |
| Grid or list | G | View (select) button | Toggle |

Gamepad mapping is implemented by the project (`gilrs` events mapped to focus actions). Prompts switch on the last device used (FR-INPUT-005, FR-INPUT-006).

## Accessibility notes

- **Contrast.** Every text token pair passes 4.5:1 in every mode (A 58/58, B 90/90, C 56/56 checked pairs, including all C0–C9 badges); focus rings pass 3:1 (lowest 6.06:1, B light). The lowest text ratios are A 4.78 (`text/on-accent` on `accent/pressed`), B 4.98 (`text/muted` on `surface/sunken`, light) and C 5.81. Disabled labels are deliberately lower (WCAG 1.4.3 exemption) and are never the only cue.
- **Not colour alone.** C-level badges carry code, name and glyph; C adds a length meter. Game states are always the shared word. Job states use a glyph (✓ ◐ ○, or `[ OK ]` `[ .. ]` `[    ]`) and a word.
- **Focus.** Visible on every interactive component in every state set (see each `Components.png`). Never trapped; Back closes the top layer.
- **Reduced motion.** The `motion` variable collection has a `reduced` mode (every duration 0, focus scale 1). Indeterminate bars stop and read "working". C's scanline overlay and caret blink are off.
- **Scale.** The 1280×720 frames show reflow. A and B held. C needed a compact inspector and filter bar, which is now part of the design. The 200 percent text test (NFR-A11Y-003) is not done; B's two-column detail and C's tables are the most likely to need a single-column breakpoint.
- **Screen readers.** Every component has a text label in its structure (the glyph-only parts sit next to text). Accessible names follow the visible label (NFR-A11Y-001); the C-badge name reads as "Compatibility C6, Gameplay started".
- **High contrast.** Each system has a high-contrast mode (black, white, yellow focus), selectable through `ui.theme`.

## Recommendation

Take **B (Shelf) as the default launcher**, add **A (Arena) as a full-screen TV mode** on the same tokens and components, and fold in **three ideas from C (Phosphor)**.

1. B fits the main job best. The library is the user's own discs, mostly managed at a desk: import, filter by state and level, build, read evidence, play. B shows 18 games and a running job at once and is the only system with a light theme (`ui.theme` includes `light`). It also carries the evidence-rich detail page that sets this project apart from other launchers (P2, P6, P7, P9).
2. A is the right second presentation, not a second app. Playnite and Steam show that users want a couch mode, and Playnite shows the cost of restricting the controller to that mode (research pattern 1). B must therefore be gamepad-complete on its own (FR-INPUT-002). A then reuses B's components (GameTile, ListRow, CBadge, Tab, Button) with a "TV" token set: larger sizes and A's focus ring. That keeps one component library.
3. Borrow from C regardless: the status line (engine reference, network, jobs), shown in B as sidebar footer plus tray; the evidence ladder in the detail view; and the inverse-block focus style as an option in high-contrast mode.

Trade-offs the owner should weigh:

| If you choose | You gain | You give up |
| --- | --- | --- |
| B + A mode (recommended) | Best desktop density and clarity, light theme, a couch mode, one component library | A generic look unless covers carry the colour; two layouts to test (desktop and TV) |
| A only | The strongest gamepad and handheld experience, a strong identity | Density on a monitor (6 games visible), long detail pages, no light theme |
| C only | Maximum transparency of the engine and evidence; very fast for keyboard users; distinctive | Approachability for players; readability at 200 percent; needs a separate TV treatment |
| B only | Least work (one layout) | No couch or handheld presentation beyond B's own gamepad support |

Effort (inference): B plus A is about 1.4 times B alone if the components are shared from the start; C would need the most custom components (tables, pipeline, log).

## Not verified

- Nothing was rendered in a launcher. Spread-shadow focus rings, gradient covers and font metrics need a prototype before the epic is written.
- Gamepad navigation, screen-reader output and 200 percent text were designed, not tested.
- No user testing; the recommendation is a design judgement grounded in `research.md`, not measured preference.
