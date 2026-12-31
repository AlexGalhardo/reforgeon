# Design system B, Shelf (clean desktop library)

Status: proposal for the GUI design gate. Nothing here is implemented. Token values are generated from `tools/tokens.py`, which also writes the W3C DTCG files under `tokens/b/`.

## Summary

- A clean desktop library in the manner of a modern productivity app: neutral greys, one blue accent, Inter throughout, 8 px radii and light shadows. It ships light, dark and high-contrast modes from the same variable collection, and it is navigable by keyboard and gamepad with the same focus model.
- Voice: Quiet and dense. The covers (the user's own images or placeholders) provide the colour; the chrome stays out of the way. Motion is short and ease-out only.
- Colour modes: light, dark, high-contrast (`ui.theme`).
- Fonts: display Inter, body Inter, mono Liberation Mono (all SIL OFL, bundled with FigCraft).
- Every text pair below meets WCAG 2.x AA (4.5:1); focus rings and control outlines meet 3:1. Disabled labels are below 4.5:1 on purpose (WCAG 1.4.3 exempts inactive controls) and are never the only cue.
- FigCraft: `development/launcher-ui/ds-b/ds-b.figcraft` (variables, styles, components) with its PNG exports in the same folder (local only, git-ignored).

## Colour

| Token | light | dark | high-contrast |
| --- | --- | --- | --- |
| `bg/base` | #F6F7F9 | #111318 | #000000 |
| `bg/raised` | #FFFFFF | #171A20 | #000000 |
| `surface/default` | #FFFFFF | #1C1F27 | #0D0D0D |
| `surface/sunken` | #EEF0F3 | #14161B | #000000 |
| `surface/hover` | #E9ECF1 | #252933 | #1F1F1F |
| `surface/pressed` | #DDE2EA | #2E3340 | #333333 |
| `surface/selected` | #E3EBFB | #1F2B45 | #00334D |
| `border/subtle` | #DDE1E7 | #2A2F3A | #8C8C8C |
| `border/strong` | #8A93A3 | #6E7788 | #FFFFFF |
| `text/primary` | #14171F | #ECEEF2 | #FFFFFF |
| `text/secondary` | #454D5C | #B4BAC6 | #E6E6E6 |
| `text/muted` | #5F6777 | #959CAA | #CCCCCC |
| `text/disabled` | #A0A6B1 | #5A606C | #8C8C8C |
| `text/on-accent` | #FFFFFF | #0B0E14 | #000000 |
| `accent/default` | #2456C7 | #7FA6F8 | #00E5FF |
| `accent/hover` | #1D47A8 | #9BBBFA | #66F0FF |
| `accent/pressed` | #173B8C | #6690EE | #00B8CC |
| `focus/ring` | #2456C7 | #9BBBFA | #FFFF00 |
| `focus/offset` | #FFFFFF | #111318 | #000000 |
| `status/success` | #1C7A44 | #5CD08F | #00FF7F |
| `status/warning` | #8A5A00 | #F2BD4C | #FFD700 |
| `status/danger` | #B42335 | #FF8590 | #FF6B6B |
| `status/info` | #1F5FA8 | #6FB6F2 | #00E5FF |
| `scrim` | #14171F66 | #000000A6 | #000000E6 |
| `overlay/scrim` | #14171F66 | #0B0D12A3 | #000000CC |
| `overlay/panel` | #FFFFFFF0 | #171A20EB | #000000F5 |
| `overlay/hud` | #FFFFFFF2 | #0B0D12D9 | #000000E6 |

### Compatibility levels

Each badge always shows the glyph, the level code and (size md) the level name; colour is the third cue (NFR-A11Y-002). The glyph marks the state group: `?` unknown, `◇` identified or analysed, `◆` recompiled, `▲` experimental range, `●` playable range, `★` campaign and full.

| Level | Name | Glyph | light: fg on bg | dark: fg on bg | high-contrast: fg on bg |
| --- | --- | --- | --- | --- | --- |
| C0 | Unknown | `?` | #4A5160 on #ECEEF2 (6.86:1) | #B4BAC6 on #262A33 (7.38:1) | #FFFFFF on #000000 (21.00:1) |
| C1 | Disc identified | `◇` | #3C4A66 on #E8ECF4 (7.50:1) | #B5C3DE on #232A38 (8.10:1) | #FFFFFF on #000000 (21.00:1) |
| C2 | Executable analysed | `◇` | #3446A0 on #E4E9FB (6.86:1) | #AFC0FF on #222A47 (7.92:1) | #C9D4FF on #000000 (14.34:1) |
| C3 | Recompiled | `◆` | #11616F on #DFF3F7 (6.18:1) | #7FD8E8 on #15343B (8.13:1) | #00E5FF on #000000 (13.65:1) |
| C4 | Boots | `▲` | #9A3B12 on #FDE9DF (5.95:1) | #FFAE8A on #3D2419 (7.97:1) | #FFA07A on #000000 (10.56:1) |
| C5 | Menus work | `▲` | #7A5100 on #FDF1D8 (6.24:1) | #F7C661 on #3A2E14 (8.35:1) | #FFD700 on #000000 (14.97:1) |
| C6 | Gameplay started | `●` | #466300 on #EDF6D8 (6.17:1) | #C8E57A on #2C3517 (9.18:1) | #D4FF6B on #000000 (18.32:1) |
| C7 | Gameplay stable | `●` | #1A6B3A on #DFF5E6 (5.72:1) | #7EDC9E on #163423 (8.14:1) | #00FF7F on #000000 (15.61:1) |
| C8 | Campaign completed | `★` | #0F6650 on #DBF4EC (5.98:1) | #6ED9B8 on #123329 (8.02:1) | #7FFFD4 on #000000 (17.16:1) |
| C9 | Full compatibility | `★` | #6E5600 on #FBF1C9 (6.19:1) | #F5D766 on #3A3214 (8.99:1) | #FFFF00 on #000000 (19.56:1) |

Badge style: Tinted chip, dark text in light mode and light text in dark mode.

## Typography

| Style | Family | Weight | Size/line (px) | Tracking (px) |
| --- | --- | --- | --- | --- |
| `display` | Inter | Semi Bold | 32/40 | -0.5 |
| `h1` | Inter | Semi Bold | 24/32 | -0.2 |
| `h2` | Inter | Semi Bold | 20/28 | 0 |
| `h3` | Inter | Semi Bold | 16/24 | 0 |
| `body` | Inter | Regular | 14/20 | 0 |
| `body-strong` | Inter | Semi Bold | 14/20 | 0 |
| `label` | Inter | Medium | 13/16 | 0.1 |
| `caption` | Inter | Regular | 12/16 | 0.1 |
| `mono` | Liberation Mono | Regular | 13/18 | 0 |

Text scales with `ui.text_scale` (planned) up to 200 percent; layouts reflow columns instead of shrinking type (NFR-A11Y-003).

## Spacing, radius, size

| Spacing token | px |
| --- | --- |
| `space/0` | 0 |
| `space/1` | 4 |
| `space/2` | 8 |
| `space/3` | 12 |
| `space/4` | 16 |
| `space/5` | 20 |
| `space/6` | 24 |
| `space/8` | 32 |
| `space/10` | 40 |
| `space/12` | 48 |
| `space/16` | 64 |
| `space/24` | 96 |

| Radius token | px |
| --- | --- |
| `radius/none` | 0 |
| `radius/sm` | 4 |
| `radius/md` | 8 |
| `radius/lg` | 12 |
| `radius/pill` | 999 |

| Size token | px |
| --- | --- |
| `size/control-height` | 36 |
| `size/touch-min` | 32 |
| `size/focus-ring-width` | 2 |
| `size/focus-ring-offset` | 2 |
| `size/tile-width` | 184 |
| `size/tile-height` | 300 |
| `size/sidebar-width` | 248 |
| `size/toolbar-height` | 56 |

## Elevation

| Token | x | y | blur | spread | colour |
| --- | --- | --- | --- | --- | --- |
| `shadow/1` | 0 | 1 | 2 | 0 | #14171F14 |
| `shadow/2` | 0 | 4 | 12 | 0 | #14171F1F |
| `shadow/3` | 0 | 16 | 40 | 0 | #14171F33 |

## Motion

| Token | Value |
| --- | --- |
| `duration/instant` | 0 ms |
| `duration/fast` | 100 ms |
| `duration/base` | 160 ms |
| `duration/slow` | 240 ms |
| `easing/standard` | `[0.2, 0.0, 0.0, 1.0]` |
| `easing/exit` | `[0.4, 0.0, 1.0, 1.0]` |
| `focus-scale` | 1.0 |

Reduced motion (OS setting, or the planned `ui.reduce_motion`): the FigCraft `motion` collection has a `reduced` mode where every duration is 0 and `focus-scale` is 1. Indeterminate progress stops moving and shows a static segment plus the text "working".

## Focus

2 px ring in `focus/ring` with a 2 px gap in `focus/offset`, drawn outside the control (two spread shadows), so it works on any fill. High contrast uses a yellow ring on black.

## Component states

| State | Treatment |
| --- | --- |
| Default | Fill per variant; secondary controls carry a 1 px `border/strong` outline (3:1). |
| Hover | `accent/hover` or `surface/hover`. |
| Focus | Ring and offset; the fill does not change, so focus and hover can both show. |
| Pressed | `accent/pressed` or `surface/pressed`. |
| Disabled | `text/disabled` on `surface/default`; outline `border/subtle`; not focusable. |

## Components

Names are the component names to use. Each is a FigCraft component set whose variant properties are the parameters of the component (for example `variant: primary`); the focus state comes from the focus of the component, not from a parameter.

| Component | Variants | Overridable parts |
| --- | --- | --- |
| Button | Variant (Primary, Secondary, Ghost, Danger) × State (Default, Hover, Focus, Pressed, Disabled) | `Label` (text), optional `Glyph` |
| Focus ring | Effect style `Focus/ring`, applied by every focusable component | n/a |
| GameTile | State (Default, Hover, Focus, Pressed, Disabled) | `Cover` (fills or user image), `Monogram`, `Title`, nested `Console` (ConsoleBadge sm), nested `Status` (Tag). Version 2: no level badge and no identifier on the tile |
| ListRow | State (Default, Hover, Focus, Pressed, Disabled, Selected) | `Title`, `LastPlayed`, nested `Console` (ConsoleBadge md), nested `Status` (Tag). Version 2: no level, identifier or region column |
| Tab | State (Default, Hover, Focus, Selected, Disabled) | `Label` |
| ProgressBar | Kind (Determinate, Indeterminate) | `Fill` width = percent |
| CBadge | Level (C0–C9) × Size (md, sm) | `Glyph`, `Code`, `Name` (md), `Meter` (system C, md) |
| Tag | Tone (Neutral, Info, Success, Warning, Danger) | `Label` = shared game state name |
| Toast | Kind (Info, Success, Warning, Danger) | `Glyph`, `Title`, `Message`, `Dismiss` |
| Dialog | single component; buttons are nested Button instances | `Title`, `Body`, `Actions` |
| NavItem | State (Default, Hover, Focus, Selected, Disabled) | `Glyph`, `Label`, `Count` |
| SearchField | State (Default, Hover, Focus, Filled, Disabled) | `Placeholder`, `Shortcut` |
| Toggle | State (Off, On, Focus, Disabled) | n/a (system C shows `[ON ]` / `[OFF]` text) |
| ButtonPrompt | Device (Gamepad, Keyboard) | `Glyph`, `Label` |
| Slider | State (Default, Focus, Disabled) | `Fill` width and `Knob` x = value, `Value` text |
| Select | State (Default, Hover, Focus, Open, Disabled) | `Value`, `Chevron` |
| ConsoleBadge | Guest (PlayStation 2, PlayStation Portable) × Size (md, sm) | `Glyph`, `Name` |
| ButtonLarge | Variant (Primary, Secondary) × State (Default, Hover, Focus, Pressed, Disabled) | `Label`, optional `Glyph` |
| DropZone | State (Default, Hover, Focus, DragOver, WrongType, Disabled) | `Glyph`, `Title`, `Subtitle`, `Hint` |
| PathField | State (Empty, Filled, Hover, Focus, Error, Disabled) | `Path`, nested `Button`, `Message` (Error) |
| TargetOption | State (Selected, Default, Hover, Focus, Disabled) | `Radio`, `Label`, `Detail` |
| Notice | Kind (Info, Success, Warning, Danger) | `Glyph`, `Title`, `Message` |
| Disclosure | State (Default, Hover, Focus) × Shown (No, Yes) | `Chevron`, `Label` |
| StepRow | State (Done, Running, Waiting, Failed) | `Marker`, `Name`, `Time` |

The Dialog is one component with its content as children: the download consent, the stop confirmation and the key-file prompt of `launcher-reforgeon.md` are dialogs with other content. The compatibility-level badge (CBadge) is kept, but only behind "Details".

## Contrast

Computed by `tools/tokens.py` with the WCAG 2.x relative-luminance formula. Alpha tokens (`scrim`, `scanline`, `overlay/*`) are not text and are excluded here; the worst case of text over the translucent F1-menu layers is checked in `f1-menu.md`.

| Pair | Use | light | dark | high-contrast | Minimum |
| --- | --- | --- | --- | --- | --- |
| `text/primary` on `bg/base` | text | 16.71 | 16.00 | 21.00 | 4.5 |
| `text/primary` on `surface/default` | text | 17.92 | 14.18 | 19.44 | 4.5 |
| `text/secondary` on `bg/base` | text | 7.93 | 9.54 | 16.83 | 4.5 |
| `text/secondary` on `surface/default` | text | 8.51 | 8.46 | 15.57 | 4.5 |
| `text/muted` on `bg/base` | text | 5.30 | 6.74 | 13.08 | 4.5 |
| `text/muted` on `surface/default` | text | 5.69 | 5.97 | 12.10 | 4.5 |
| `text/muted` on `surface/sunken` | text | 4.98 | 6.56 | 13.08 | 4.5 |
| `text/primary` on `surface/selected` | text | 14.97 | 12.14 | 13.29 | 4.5 |
| `text/on-accent` on `accent/default` | text | 6.50 | 8.01 | 13.65 | 4.5 |
| `text/on-accent` on `accent/hover` | text | 8.34 | 10.01 | 15.47 | 4.5 |
| `text/on-accent` on `accent/pressed` | text | 10.29 | 6.24 | 8.73 | 4.5 |
| `accent/default` on `surface/default` | text | 6.50 | 6.84 | 12.63 | 4.5 |
| `status/success` on `surface/default` | text | 5.36 | 8.53 | 14.45 | 4.5 |
| `status/warning` on `surface/default` | text | 5.93 | 9.54 | 13.86 | 4.5 |
| `status/danger` on `surface/default` | text | 6.50 | 7.07 | 7.00 | 4.5 |
| `status/info` on `surface/default` | text | 6.44 | 7.57 | 12.63 | 4.5 |
| `focus/ring` on `bg/base` | ui | 6.06 | 9.63 | 19.56 | 3.0 |
| `focus/ring` on `surface/default` | ui | 6.50 | 8.54 | 18.10 | 3.0 |
| `border/strong` on `surface/default` | ui | 3.10 | 3.65 | 19.44 | 3.0 |
| `text/disabled` on `surface/default` | disabled | 2.45 | 2.61 | 5.78 | exempt |
| `text/primary` on `surface/sunken` | text | 15.69 | 15.58 | 21.00 | 4.5 |
| `text/secondary` on `surface/sunken` | text | 7.45 | 9.29 | 16.83 | 4.5 |
| `text/primary` on `bg/raised` | text | 17.92 | 15.00 | 21.00 | 4.5 |
| `text/secondary` on `bg/raised` | text | 8.51 | 8.95 | 16.83 | 4.5 |
| `text/muted` on `bg/raised` | text | 5.69 | 6.32 | 13.08 | 4.5 |
| `text/primary` on `surface/hover` | text | 15.13 | 12.52 | 16.48 | 4.5 |
| `text/secondary` on `surface/hover` | text | 7.18 | 7.47 | 13.21 | 4.5 |
| `text/secondary` on `surface/selected` | text | 7.10 | 7.24 | 10.64 | 4.5 |
| `accent/default` on `surface/selected` | text | 5.43 | 5.85 | 8.64 | 4.5 |
| `accent/default` on `surface/sunken` | text | 5.69 | 7.51 | 13.65 | 4.5 |
| `status/success` on `bg/base` | text | 5.00 | 9.62 | 15.61 | 4.5 |
| `status/warning` on `bg/base` | text | 5.53 | 10.76 | 14.97 | 4.5 |
| `status/danger` on `bg/base` | text | 6.06 | 7.97 | 7.57 | 4.5 |
| `status/info` on `bg/base` | text | 6.01 | 8.54 | 13.65 | 4.5 |
| `status/danger` on `surface/sunken` | text | 5.69 | 7.76 | 7.57 | 4.5 |
| `status/warning` on `surface/sunken` | text | 5.19 | 10.48 | 14.97 | 4.5 |
| `focus/ring` on `surface/sunken` | ui | 5.69 | 9.38 | 19.56 | 3.0 |
| `focus/ring` on `surface/selected` | ui | 5.43 | 7.30 | 12.37 | 3.0 |
| `accent/default` on `surface/sunken` | ui | 5.69 | 7.51 | 13.65 | 3.0 |
| C0–C9 badge text, lowest of the ten | text | 5.72 | 7.38 | 10.56 | 4.5 |

Result: 147 of 147 checked pairs pass; failures: 0.

## Version 2 (EPIC-030)

Version 2 serves the simple flow of `launcher-reforgeon.md`. It adds tokens and components and changes no value of version 1.

### Changelog

| Area | Change |
| --- | --- |
| Colour | No colour value changes. The 47 colour tokens of version 1 are unchanged in every mode, so `tokens/b/color.<mode>.json` keep their content. |
| Typography | Two styles are added for the flow: `lead` and `lead-strong`, for the line under a heading and the status line of a build. |
| Size | Seven size tokens are added: a large control, the reading column, the drop zone, two dialog widths and two logo widths. |
| Components | Eight are added and two are changed: see Components above and `launcher-reforgeon.md`. |
| Contrast | The report covers the surfaces the flow adds (sunken, raised, selected, hover) and the status colours on the page background. |

The added tokens live in `tokens/b/typography.v2.json` and `tokens/b/dimension.v2.json`, not in the version 1 files, so the token test of that delivery keeps passing until delivery 2 merges them.

### Added typography

| Style | Family | Weight | Size/line (px) | Tracking (px) |
| --- | --- | --- | --- | --- |
| `lead` | Inter | Regular | 18/28 | 0 |
| `lead-strong` | Inter | Semi Bold | 18/28 | 0 |

### Added size

| Size token | px | Use |
| --- | --- | --- |
| `size/control-height-lg` | 48 | The one primary action of a screen (Build, Start the game) |
| `size/flow-width` | 760 | Width of the reading column of Home and of the game page |
| `size/drop-zone-height` | 208 | Minimum height of the drop zone |
| `size/dialog-width` | 480 | Stop confirmation and other short dialogs |
| `size/dialog-width-lg` | 600 | Download consent and key-file prompt |
| `size/logo-width` | 192 | The logo in the sidebar |
| `size/logo-width-lg` | 320 | The logo on the first-run welcome |

### Brand

- The approved brand asset is `docs/assets/brand/logo-light.png` (black) and `logo-dark.png` (white), the chip and anvil with the word REFORGEON. It is monochrome, so it brings no brand colour. Version 2 therefore keeps the blue accent of version 1 and invents no colour.
- Placement: the sidebar, top left, at `size/logo-width`, and the first-run welcome at `size/logo-width-lg`. Light mode uses the black file. Dark and high-contrast modes use the white file. The logo is never recoloured, stretched or placed on a cover.
- The files are versioned in the repository, so no text wordmark replaces them.

### Rules found by the contrast check

- `border/strong` reaches 3:1 only on `surface/default` in light mode (3.10). On `surface/sunken` it gives 2.71 and on `bg/base` 2.89. A control outline that must be seen (the drop zone, the folder field, a secondary button) therefore sits on `surface/default`; `surface/sunken` is for quiet panels without an outline.
- The status colours are tuned for `surface/default` and also pass on `bg/base`. They are not used on `surface/selected`.

## Not verified

- Rendering in the launcher (font hinting, shadow-based focus rings, gradient covers): FigCraft renders only.
- Contrast of text over user-supplied cover images: the title is always printed below or beside the cover, never on it.
- Colour-vision simulation of the compatibility palette; the glyph and text cues are the safeguard.
