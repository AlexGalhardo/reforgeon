# GUI design gate: design systems and launcher models

Status: the maintainers chose model B with model A as TV mode on 2026-11-28; the documents here are the proposals and the approved design. The launcher is built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)): screens, copy, focus order and tokens remain the reference, and what the documents say about components, properties and files of the earlier toolkit is historical. The colours the launcher uses are in `crates/reforgeon-app/src/theme.rs`. All names, serials and covers are generic placeholders. No game art, logo or console trademark appears in any file.

## Summary

- Three design systems (A Arena, B Shelf, C Phosphor) and three launcher models built on them, one model per system.
- They map onto the three directions the roadmap names: A is the **console experience**, B the **modern gaming launcher**, C the **technical recompilation studio**.
- Each system has colour tokens (semantic plus a C0–C9 compatibility palette), a type scale, spacing, radius, elevation and motion. It also has 16 core components with default, hover, focus, pressed and disabled states. Every text token pair passes WCAG AA (204 of 204 checked pairs; details in each system document).
- Built in FigCraft 0.18.1 through its stdio MCP server, driven by the scripts in `tools/`. The screens were exported to PNG with `figcraft-cli export`. OpenPencil was not needed. The `.figcraft` files and PNGs are in the local-only folder `development/launcher-ui/`; this folder keeps the documents, the DTCG tokens and the build scripts.
- Recommendation (details and trade-offs in `launcher-models.md`): **B as the base, with A's console layer as a full-screen mode on the same tokens and components**. C's ideas (status line, evidence ladder, inverse-block focus) are worth borrowing even if C is not chosen.

## Files

| Path | Content |
| --- | --- |
| `research.md` | Study of 12 launchers and front ends, with sources, and the 12 design principles P1–P12 |
| `design-system-a.md`, `-b.md`, `-c.md` | Token tables, components, states, focus, motion and contrast results for each system |
| `launcher-models.md` | The three models side by side: rationale, navigation map, focus order, accessibility and the recommendation |
| `tokens/<a\|b\|c>/*.json` | W3C DTCG tokens: `color.<mode>.json`, `typography.json`, `dimension.json`, `shadow.json`, `motion.json` |
| `tokens/<a\|b\|c>/figcraft-variables.css` | The same variables exported back from the FigCraft files (`variable.export`), as a round-trip check |
| `tokens/b/typography.v2.json`, `tokens/b/dimension.v2.json` | Version 2 additions of design system B (EPIC-030); version 1 files are unchanged |
| `tools/fcbuild_b2.py`, `screens_b2*.py`, `copy_b2.py`, `build_launcher_v2.py` | Version 2 of design system B: the added components, the screens of the REFORGEON launcher and their text (EPIC-030). Design systems A and C and launcher model B version 1 are built by the same files as before |
| `launcher-reforgeon.md` | REFORGEON launcher, version 2 of model B: audit, screens, focus order, copy and the implementation specification (EPIC-030) |
| `f1-menu.md` | Three designs for the in-game F1 settings menu (EPIC-021), the overlay contrast worst case and the recommendation |
| `tools/` | The driver and builders (Python, standard library only) |

The FigCraft files and PNG exports are kept out of the repository, in the local-only, git-ignored folder `development/launcher-ui/` (owner instruction). Rebuild them with the commands below.

| Local path (not committed) | Content |
| --- | --- |
| `development/launcher-ui/ds-<a\|b\|c>/ds-<k>.figcraft` | Each design system: variable collections `color` (one mode per theme), `dimension` and `motion` (default and reduced); text and effect styles; a Components page and a Tokens page |
| `development/launcher-ui/ds-<a\|b\|c>/*.png` | `Components.png` and `Tokens — <mode>.png`, one per colour mode |
| `development/launcher-ui/launcher-<a\|b\|c>/launcher-<k>.figcraft` | Each launcher model: the same variables, styles and component sets, plus a Screens page of instances |
| `development/launcher-ui/f1-menu/f1-menu-<1\|2\|3>.figcraft` and `f1-menu/<n>/*.png` | The in-game F1 menu designs and their seven screens each |
| `development/launcher-ui/launcher-b2/launcher-b2.figcraft` and `launcher-b2/<light\|dark\|high-contrast\|small-1280x720>/*.png` | The REFORGEON launcher, version 2 of model B: 32 screens at 1920×1080 in light and dark, three in high contrast, and every screen at 1280×720 (light). Status: approved on 2026-11-28 (section "Review of the REFORGEON launcher") |
| `development/launcher-ui/launcher-<a\|b\|c>/*.png` | Every screen at 1920×1080 plus a 1280×720 check (B also has a dark-mode library), named `<Model> — <Screen>.png` |

## The three systems compared

| Aspect | A Arena | B Shelf | C Phosphor |
| --- | --- | --- | --- |
| Direction | Console experience | Modern gaming launcher | Technical recompilation studio |
| Primary input | Gamepad, then keyboard and mouse | Mouse and keyboard, then gamepad | Keyboard (function keys), then gamepad |
| Colour modes | dark, high-contrast | light, dark, high-contrast | dark, high-contrast |
| Accent | Violet `#9B7FFF` with cyan | Blue `#2456C7` (light) / `#7FA6F8` (dark) | Amber `#FFB000` with phosphor green |
| Type | Montserrat display, Inter body | Inter | Liberation Mono labels and data, Source Sans 3 prose |
| Body size | 18 px | 14 px | 16 px (mono data 14 px) |
| Control height | 56 px | 36 px | 40 px |
| Radius | Pills and 12–20 px | 4–12 px | 0–2 px |
| Focus | 4 px white ring, 4 px gap, glow, 1.06 scale | 2 px blue ring, 2 px gap | Inverse amber block with a 2 px ring |
| C-level badge | Solid chip | Tinted chip | Outlined chip with a nine-cell meter |
| Motion | 120/200/320 ms, springy | 100/160/240 ms, ease-out | 0/80/120/200 ms, linear or two-step |
| Lowest text contrast | 4.78:1 (`text/on-accent` on `accent/pressed`) | 4.98:1 (`text/muted` on `surface/sunken`, light) | 5.81:1 (`text/muted` on `surface/default`) |
| Light theme | No (`system` and `light` fall back to dark) | Yes | No (`system` and `light` fall back to dark) |
| Density at 1920×1080 | 6 tiles per row, 1 row and a hero | 7 tiles per row, 3 rows | 5 tiles per row in a 1180 px pane, plus an inspector |

## Shared rules (all three)

- Compatibility levels always show code, name (or meter) and glyph; colour is never the only cue (NFR-A11Y-002).
- Game state labels are the shared state names (`playable`, `build-failed`, and the rest), never paraphrased (FR-LIB-002). The version 2 launcher has the approved exception recorded below (decision 2 of its review).
- Focus is never trapped. Escape and gamepad B close the topmost layer (FR-INPUT-003), and the button prompts follow the last used device (FR-INPUT-006).
- Reduced motion zeroes every duration through the `motion` collection's `reduced` mode (NFR-A11Y-004). Each system has a high-contrast mode with a yellow focus ring.
- Covers are neutral generated gradients with the title's number, or the user's own local image (FR-LIB-008). The title is always printed outside the cover, so cover contrast never carries information.

## Review of the REFORGEON launcher (EPIC-030)

The maintainer reviewed the screens of the REFORGEON launcher, version 2 of model B, and approved them on 2026-11-28 (`TASK-600`). The reviewed set is commit `e26be56`, with the screens in `launcher-reforgeon.md`. The maintainer changed none of the six recommendations put to them:

1. The button says "Start the game" (decision D-9).
2. The library shows a game's state in plain words. The canonical name stays in Details and in the accessible description. This is an exception to SDD-000 section 3.1 and `FR-LIB-002`.
3. "This folder works only on this computer" stays. `TASK-481` will be changed to allow it.
4. On F14, "Start the game" is the primary action (applied by `TASK-601`).
5. The PlayStation Portable key-file screens (E04, E05) stay as design only. Nothing is implemented now.
6. The console badge is text with a neutral glyph.

Delivery 2 starts after EPIC-028 is integrated.

## How to rebuild

Requires FigCraft 0.18.1 at `C:\Program Files\ArtCraft\FigCraft\` and Python 3 (standard library only). Run from `docs/design/`:

```bash
python -I tools/tokens.py                      # DTCG token files + contrast report
python -I tools/build_ds.py a                  # also b, c: development/launcher-ui/ds-<k>/ds-<k>.figcraft
python -I tools/build_launcher.py a            # also b, c: development/launcher-ui/launcher-<k>/launcher-<k>.figcraft
python -I tools/build_f1.py 1                   # also 2, 3: development/launcher-ui/f1-menu/f1-menu-<n>.figcraft
python -I tools/export_vars.py                 # tokens/<k>/figcraft-variables.css
python -I tools/check_roundtrip.py b           # FigCraft variables equal the token files (after export_vars.py b)
python -I tools/gen_ds_docs.py                 # design-system-<k>.md
python -I tools/build_launcher_v2.py           # REFORGEON launcher, version 2 of model B: launcher-b2.figcraft and its PNG exports (EPIC-030)
python -I tools/gen_copy_deck.py               # the copy deck of launcher-reforgeon.md (add --check to only verify)
UI=../../development/launcher-ui
"C:/Program Files/ArtCraft/FigCraft/figcraft-cli.exe" export $UI/launcher-a/launcher-a.figcraft --page Screens \
  --out $UI/launcher-a --automation-read-root $UI --automation-write-root $UI
```

The driver (`tools/fcmcp.py`) starts `figcraft-cli mcp` confined with `--automation-read-root` and `--automation-write-root` set to this folder and to `development/launcher-ui/`, and speaks newline-delimited JSON-RPC (protocol 2025-06-18). Each build is headless and leaves no process running. FigCraft's online sharing was never used.

### Tool versions

Checked again on 2026-11-28 for EPIC-030, before any design change (`TASK-591`). The commands above work from the repository root and from `docs/design/`, because every script finds its folders from its own file. The build scripts now create the output folder when it does not exist, so a fresh checkout needs no manual step.

| Tool | Version | Check |
| --- | --- | --- |
| FigCraft command line | 0.18.1 | `figcraft-cli --version` |
| FigCraft MCP server | 0.18.1, protocol 2025-06-18 | `serverInfo` of the `initialize` reply |
| Python | 3.14 (standard library only) | `python --version` |
| markdownlint | markdownlint-cli2 0.24.2 (markdownlint 0.42.2), run from the local cache | `npx --offline --no-install markdownlint-cli2 --config .markdownlint.jsonc "docs/design/*.md"` |

`python -I docs/design/tools/build_ds.py b` rebuilt `ds-b.figcraft` headless from a checkout with no `development/` folder, and `figcraft-cli info` read it back. Nothing was installed or updated.

## Not verified

- How any of this renders in the launcher. FigCraft exports no UI code, so components are written by hand from these documents.
- Gamepad behaviour, screen-reader output and 200 percent text scaling. These are designed and annotated, not tested; the 1280×720 frames are the only layout check performed.
- Real user covers in the grid; only placeholders were used.
