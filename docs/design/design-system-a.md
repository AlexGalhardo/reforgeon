# Design system A, Arena (console dashboard)

Status: proposal for the GUI design gate. Nothing here is implemented. Token values are generated from `tools/tokens.py`, which also writes the W3C DTCG files under `tokens/a/`.

## Summary

- A dark, high-energy console dashboard for a television, a handheld or a desk: large type, pill controls, a violet accent with a cyan secondary, and a white focus ring with a soft glow. It is designed for gamepad first and stays fully usable with keyboard and mouse.
- Voice: Big and calm. One focused thing per screen, everything else recedes. Motion is quick and springy, and it disappears under reduced motion.
- Colour modes: dark, high-contrast (`ui.theme`).
- Fonts: display Montserrat, body Inter, mono Liberation Mono (all SIL OFL, bundled with FigCraft).
- Every text pair below meets WCAG 2.x AA (4.5:1); focus rings and control outlines meet 3:1. Disabled labels are below 4.5:1 on purpose (WCAG 1.4.3 exempts inactive controls) and are never the only cue.
- FigCraft: `development/launcher-ui/ds-a/ds-a.figcraft` (variables, styles, components) with its PNG exports in the same folder (local only, git-ignored).

## Colour

| Token | dark | high-contrast |
| --- | --- | --- |
| `bg/base` | #0A0C12 | #000000 |
| `bg/raised` | #121622 | #000000 |
| `surface/default` | #1A2030 | #0D0D0D |
| `surface/hover` | #232B3F | #1F1F1F |
| `surface/pressed` | #2C3650 | #333333 |
| `border/subtle` | #2E374D | #8C8C8C |
| `border/strong` | #6A7590 | #FFFFFF |
| `text/primary` | #F4F6FB | #FFFFFF |
| `text/secondary` | #AEB6C8 | #E6E6E6 |
| `text/muted` | #8E98AE | #CCCCCC |
| `text/disabled` | #5F687D | #8C8C8C |
| `text/on-accent` | #0A0C12 | #000000 |
| `accent/default` | #9B7FFF | #00E5FF |
| `accent/hover` | #B09AFF | #66F0FF |
| `accent/pressed` | #8466F0 | #00B8CC |
| `accent/secondary` | #38D6F5 | #FFFF00 |
| `focus/ring` | #FFFFFF | #FFFF00 |
| `focus/glow` | #9B7FFF | #FFFF00 |
| `status/success` | #3DDC97 | #00FF7F |
| `status/warning` | #FFC24B | #FFD700 |
| `status/danger` | #FF6B78 | #FF6B6B |
| `status/info` | #38D6F5 | #00E5FF |
| `scrim` | #05060ACC | #000000E6 |
| `overlay/scrim` | #05060AB8 | #000000D9 |
| `overlay/panel` | #121622EB | #000000F5 |
| `overlay/hud` | #0A0C12E6 | #000000E6 |

### Compatibility levels

Each badge always shows the glyph, the level code and (size md) the level name; colour is the third cue (NFR-A11Y-002). The glyph marks the state group: `?` unknown, `◇` identified or analysed, `◆` recompiled, `▲` experimental range, `●` playable range, `★` campaign and full.

| Level | Name | Glyph | dark: fg on bg | high-contrast: fg on bg |
| --- | --- | --- | --- | --- |
| C0 | Unknown | `?` | #0A0C12 on #8E98AE (6.75:1) | #000000 on #8E98AE (7.25:1) |
| C1 | Disc identified | `◇` | #0A0C12 on #B7BFD1 (10.60:1) | #000000 on #B7BFD1 (11.39:1) |
| C2 | Executable analysed | `◇` | #0A0C12 on #94AEFF (9.08:1) | #000000 on #94AEFF (9.76:1) |
| C3 | Recompiled | `◆` | #0A0C12 on #5CC8E8 (10.13:1) | #000000 on #5CC8E8 (10.88:1) |
| C4 | Boots | `▲` | #0A0C12 on #FF9466 (9.01:1) | #000000 on #FF9466 (9.68:1) |
| C5 | Menus work | `▲` | #0A0C12 on #FFB547 (11.13:1) | #000000 on #FFB547 (11.95:1) |
| C6 | Gameplay started | `●` | #0A0C12 on #C6E86B (14.11:1) | #000000 on #C6E86B (15.16:1) |
| C7 | Gameplay stable | `●` | #0A0C12 on #6EE08A (11.82:1) | #000000 on #6EE08A (12.69:1) |
| C8 | Campaign completed | `★` | #0A0C12 on #3CCFA5 (9.92:1) | #000000 on #3CCFA5 (10.66:1) |
| C9 | Full compatibility | `★` | #0A0C12 on #FFD54A (13.84:1) | #000000 on #FFD54A (14.87:1) |

Badge style: Solid chip, dark text.

## Typography

| Style | Family | Weight | Size/line (px) | Tracking (px) |
| --- | --- | --- | --- | --- |
| `display` | Montserrat | Bold | 56/64 | -1 |
| `h1` | Montserrat | Bold | 40/48 | -0.5 |
| `h2` | Montserrat | Semi Bold | 28/36 | 0 |
| `h3` | Inter | Semi Bold | 22/28 | 0 |
| `body` | Inter | Regular | 18/28 | 0 |
| `body-strong` | Inter | Semi Bold | 18/28 | 0 |
| `label` | Inter | Semi Bold | 16/20 | 0.2 |
| `caption` | Inter | Medium | 14/20 | 0.2 |
| `mono` | Liberation Mono | Regular | 15/22 | 0 |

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
| `radius/sm` | 6 |
| `radius/md` | 12 |
| `radius/lg` | 20 |
| `radius/pill` | 999 |

| Size token | px |
| --- | --- |
| `size/control-height` | 56 |
| `size/touch-min` | 48 |
| `size/focus-ring-width` | 4 |
| `size/focus-ring-offset` | 4 |
| `size/tile-width` | 264 |
| `size/tile-height` | 352 |
| `size/nav-height` | 88 |
| `size/prompt-bar-height` | 64 |

## Elevation

| Token | x | y | blur | spread | colour |
| --- | --- | --- | --- | --- | --- |
| `shadow/1` | 0 | 4 | 12 | 0 | #00000066 |
| `shadow/2` | 0 | 12 | 32 | 0 | #00000080 |
| `shadow/focus-glow` | 0 | 0 | 32 | 2 | #9B7FFF99 |

## Motion

| Token | Value |
| --- | --- |
| `duration/instant` | 0 ms |
| `duration/fast` | 120 ms |
| `duration/base` | 200 ms |
| `duration/slow` | 320 ms |
| `easing/standard` | `[0.2, 0.0, 0.0, 1.0]` |
| `easing/emphasis` | `[0.2, 0.9, 0.3, 1.15]` |
| `focus-scale` | 1.06 |

Reduced motion (OS setting, or the planned `ui.reduce_motion`): the FigCraft `motion` collection has a `reduced` mode where every duration is 0 and `focus-scale` is 1. Indeterminate progress stops moving and shows a static segment plus the text "working".

## Focus

4 px white ring (`focus/ring`) outside a 4 px gap in `bg/base`, plus a violet glow (`shadow/focus-glow`). Focused tiles also scale by `motion/focus-scale` (1.06), except under reduced motion. The high-contrast mode uses a yellow ring.

## Component states

| State | Treatment |
| --- | --- |
| Default | Fill per variant; text at full contrast. |
| Hover | Primary: `accent/hover` and `shadow/1`; others: `surface/hover`. |
| Focus | Focus ring and glow; the tile scales 1.06 (off under reduced motion). |
| Pressed | `accent/pressed` or `surface/pressed`; the glow is removed. |
| Disabled | `surface/default` fill, `text/disabled` label, `border/subtle` outline; not focusable. |

## Components

Names are the component names to use. Each is a FigCraft component set whose variant properties are the parameters of the component (for example `variant: primary`); the focus state comes from the focus of the component, not from a parameter.

| Component | Variants | Overridable parts |
| --- | --- | --- |
| Button | Variant (Primary, Secondary, Ghost, Danger) × State (Default, Hover, Focus, Pressed, Disabled) | `Label` (text), optional `Glyph` |
| Focus ring | Effect style `Focus/ring`, applied by every focusable component | n/a |
| GameTile | State (Default, Hover, Focus, Pressed, Disabled) | `Cover` (fills or user image), `Monogram`, `Title`, `Serial`, nested `Badge` (CBadge sm) |
| ListRow | State (Default, Hover, Focus, Pressed, Disabled, Selected) | `Title`, `Serial`, `Region`, `State`, `LastPlayed`, nested `Badge` (CBadge md) |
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

## Contrast

Computed by `tools/tokens.py` with the WCAG 2.x relative-luminance formula. Alpha tokens (`scrim`, `scanline`, `overlay/*`) are not text and are excluded here; the worst case of text over the translucent F1-menu layers is checked in `f1-menu.md`.

| Pair | Use | dark | high-contrast | Minimum |
| --- | --- | --- | --- | --- |
| `text/primary` on `bg/base` | text | 18.08 | 21.00 | 4.5 |
| `text/primary` on `surface/default` | text | 15.02 | 19.44 | 4.5 |
| `text/secondary` on `bg/base` | text | 9.61 | 16.83 | 4.5 |
| `text/secondary` on `surface/default` | text | 7.98 | 15.57 | 4.5 |
| `text/muted` on `bg/base` | text | 6.75 | 13.08 | 4.5 |
| `text/muted` on `surface/default` | text | 5.61 | 12.10 | 4.5 |
| `text/on-accent` on `accent/default` | text | 6.40 | 13.65 | 4.5 |
| `text/on-accent` on `accent/hover` | text | 8.30 | 15.47 | 4.5 |
| `text/on-accent` on `accent/pressed` | text | 4.78 | 8.73 | 4.5 |
| `text/primary` on `surface/hover` | text | 13.05 | 16.48 | 4.5 |
| `status/success` on `surface/default` | text | 9.19 | 14.45 | 4.5 |
| `status/warning` on `surface/default` | text | 10.11 | 13.86 | 4.5 |
| `status/danger` on `surface/default` | text | 5.90 | 7.00 | 4.5 |
| `status/info` on `surface/default` | text | 9.36 | 12.63 | 4.5 |
| `focus/ring` on `bg/base` | ui | 19.55 | 19.56 | 3.0 |
| `focus/ring` on `surface/default` | ui | 16.24 | 18.10 | 3.0 |
| `accent/default` on `bg/base` | ui | 6.40 | 13.65 | 3.0 |
| `border/strong` on `bg/base` | ui | 4.24 | 21.00 | 3.0 |
| `text/disabled` on `surface/default` | disabled | 2.91 | 5.78 | exempt |
| C0–C9 badge text, lowest of the ten | text | 6.75 | 7.25 | 4.5 |

Result: 58 of 58 checked pairs pass; failures: 0.

## Not verified

- Rendering in the launcher (font hinting, shadow-based focus rings, gradient covers): FigCraft renders only.
- Contrast of text over user-supplied cover images: the title is always printed below or beside the cover, never on it.
- Colour-vision simulation of the compatibility palette; the glyph and text cues are the safeguard.
