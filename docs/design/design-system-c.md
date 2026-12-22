# Design system C, Phosphor (retro CRT, restrained)

Status: proposal for the GUI design gate. Nothing here is implemented. Token values are generated from `tools/tokens.py`, which also writes the W3C DTCG files under `tokens/c/`.

## Summary

- A technical recompilation studio with a restrained CRT voice: warm black, phosphor amber accent, phosphor green for success, Liberation Mono for labels and data and Source Sans 3 for prose. Square corners, 1 px rules and no gradients outside the cover placeholders. An optional scanline overlay (`scanline`, 12 percent black every 2 px) is off by default and always off in high contrast and under reduced motion.
- Voice: Precise, keyboard first, information dense. Focus is an inverse block (amber fill, black text) like a terminal cursor, which reads at a glance from across a room. Motion is instant or two-step.
- Colour modes: dark, high-contrast (`ui.theme`).
- Fonts: display Liberation Mono, body Source Sans 3, mono Liberation Mono (all SIL OFL, bundled with FigCraft).
- Every text pair below meets WCAG 2.x AA (4.5:1); focus rings and control outlines meet 3:1. Disabled labels are below 4.5:1 on purpose (WCAG 1.4.3 exempts inactive controls) and are never the only cue.
- FigCraft: `development/launcher-ui/ds-c/ds-c.figcraft` (variables, styles, components) with its PNG exports in the same folder (local only, git-ignored).

## Colour

| Token | dark | high-contrast |
| --- | --- | --- |
| `bg/base` | #0D0F0B | #000000 |
| `bg/raised` | #12150F | #000000 |
| `surface/default` | #171B13 | #0D0D0D |
| `surface/hover` | #20261A | #1F1F1F |
| `surface/pressed` | #2A3122 | #333333 |
| `border/subtle` | #2F3627 | #8C8C8C |
| `border/strong` | #6B735C | #FFFFFF |
| `text/primary` | #ECE8D6 | #FFFFFF |
| `text/secondary` | #BDB8A0 | #E6E6E6 |
| `text/muted` | #9A9580 | #CCCCCC |
| `text/disabled` | #5E5B4C | #8C8C8C |
| `text/on-accent` | #0D0F0B | #000000 |
| `accent/default` | #FFB000 | #FFFF00 |
| `accent/hover` | #FFC233 | #FFFF66 |
| `accent/pressed` | #E09A00 | #CCCC00 |
| `accent/secondary` | #7CE38B | #00FF7F |
| `focus/ring` | #FFB000 | #FFFF00 |
| `status/success` | #7CE38B | #00FF7F |
| `status/warning` | #FFB000 | #FFD700 |
| `status/danger` | #FF7A5C | #FF6B6B |
| `status/info` | #8FD3E0 | #00E5FF |
| `scanline` | #0000001F | #00000000 |
| `scrim` | #0D0F0BD9 | #000000E6 |

### Compatibility levels

Each badge always shows the glyph, the level code and (size md) the level name; colour is the third cue (NFR-A11Y-002). The glyph marks the state group: `?` unknown, `◇` identified or analysed, `◆` recompiled, `▲` experimental range, `●` playable range, `★` campaign and full.

| Level | Name | Glyph | dark: fg on bg | high-contrast: fg on bg |
| --- | --- | --- | --- | --- |
| C0 | Unknown | `?` | #9A9580 on #171B13 (5.81:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C1 | Disc identified | `◇` | #BDB8A0 on #171B13 (8.75:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C2 | Executable analysed | `◇` | #D2CB9F on #171B13 (10.63:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C3 | Recompiled | `◆` | #8FD3E0 on #171B13 (10.45:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C4 | Boots | `▲` | #FF9466 on #171B13 (8.05:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C5 | Menus work | `▲` | #FFB000 on #171B13 (9.53:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C6 | Gameplay started | `●` | #D4E157 on #171B13 (12.23:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C7 | Gameplay stable | `●` | #7CE38B on #171B13 (10.99:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C8 | Campaign completed | `★` | #4FD8A8 on #171B13 (9.75:1) | #FFFFFF on #0D0D0D (19.44:1) |
| C9 | Full compatibility | `★` | #FFE08A on #171B13 (13.54:1) | #FFFFFF on #0D0D0D (19.44:1) |

Badge style: Outlined chip: coloured text and 1 px border on `surface/default`; md adds a nine-cell meter (`▮` reached, `▯` not) so the level also reads as length.

## Typography

| Style | Family | Weight | Size/line (px) | Tracking (px) |
| --- | --- | --- | --- | --- |
| `display` | Liberation Mono | Bold | 36/44 | 0 |
| `h1` | Liberation Mono | Bold | 28/36 | 0 |
| `h2` | Liberation Mono | Bold | 20/28 | 0 |
| `h3` | Liberation Mono | Bold | 16/24 | 0.5 |
| `body` | Source Sans 3 | Regular | 16/24 | 0 |
| `body-strong` | Source Sans 3 | Semi Bold | 16/24 | 0 |
| `label` | Liberation Mono | Regular | 14/20 | 0.5 |
| `caption` | Source Sans 3 | Regular | 14/20 | 0 |
| `mono` | Liberation Mono | Regular | 14/20 | 0 |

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
| `radius/sm` | 2 |
| `radius/md` | 2 |
| `radius/lg` | 4 |
| `radius/pill` | 2 |

| Size token | px |
| --- | --- |
| `size/control-height` | 40 |
| `size/touch-min` | 36 |
| `size/focus-ring-width` | 2 |
| `size/focus-ring-offset` | 2 |
| `size/row-height` | 40 |
| `size/statusline-height` | 32 |
| `size/list-width` | 760 |

## Elevation

| Token | x | y | blur | spread | colour |
| --- | --- | --- | --- | --- | --- |
| `shadow/glow` | 0 | 0 | 12 | 0 | #FFB00033 |

## Motion

| Token | Value |
| --- | --- |
| `duration/instant` | 0 ms |
| `duration/fast` | 80 ms |
| `duration/base` | 120 ms |
| `duration/slow` | 200 ms |
| `easing/standard` | `[0.0, 0.0, 1.0, 1.0]` |
| `easing/steps` | `steps(2)` |
| `focus-scale` | 1.0 |

Reduced motion (OS setting, or the planned `ui.reduce_motion`): the FigCraft `motion` collection has a `reduced` mode where every duration is 0 and `focus-scale` is 1. Indeterminate progress stops moving and shows a static segment plus the text "working".

## Focus

Focused rows, tiles and toggles become an inverse block (`accent/default` fill, `text/on-accent` text) with a 2 px amber ring outside a 2 px gap. Buttons keep their fill and gain the ring. High contrast uses yellow.

## Component states

| State | Treatment |
| --- | --- |
| Default | Outlined with `border/strong`, or amber fill for the primary action. |
| Hover | `surface/hover` fill, or `accent/hover` for the primary action. |
| Focus | Inverse block or ring (see above), and a `▶` caret in lists. |
| Pressed | `surface/pressed` or `accent/pressed`. |
| Disabled | `text/disabled` with a `border/subtle` outline; not focusable. |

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
| `text/primary` on `bg/base` | text | 15.67 | 21.00 | 4.5 |
| `text/primary` on `surface/default` | text | 14.20 | 19.44 | 4.5 |
| `text/secondary` on `bg/base` | text | 9.66 | 16.83 | 4.5 |
| `text/secondary` on `surface/default` | text | 8.75 | 15.57 | 4.5 |
| `text/muted` on `bg/base` | text | 6.41 | 13.08 | 4.5 |
| `text/muted` on `surface/default` | text | 5.81 | 12.10 | 4.5 |
| `text/on-accent` on `accent/default` | text | 10.51 | 19.56 | 4.5 |
| `text/on-accent` on `accent/hover` | text | 11.94 | 19.75 | 4.5 |
| `text/on-accent` on `accent/pressed` | text | 8.06 | 12.20 | 4.5 |
| `accent/default` on `bg/base` | text | 10.51 | 19.56 | 4.5 |
| `status/success` on `surface/default` | text | 10.99 | 14.45 | 4.5 |
| `status/warning` on `surface/default` | text | 9.53 | 13.86 | 4.5 |
| `status/danger` on `surface/default` | text | 6.81 | 7.00 | 4.5 |
| `status/info` on `surface/default` | text | 10.45 | 12.63 | 4.5 |
| `focus/ring` on `bg/base` | ui | 10.51 | 19.56 | 3.0 |
| `focus/ring` on `surface/default` | ui | 9.53 | 18.10 | 3.0 |
| `border/strong` on `bg/base` | ui | 3.88 | 21.00 | 3.0 |
| `text/disabled` on `surface/default` | disabled | 2.56 | 5.78 | exempt |
| C0–C9 badge text, lowest of the ten | text | 5.81 | 19.44 | 4.5 |

Result: 56 of 56 checked pairs pass; failures: 0.

## Not verified

- Rendering in the launcher (font hinting, shadow-based focus rings, gradient covers): FigCraft renders only.
- Contrast of text over user-supplied cover images: the title is always printed below or beside the cover, never on it.
- Colour-vision simulation of the compatibility palette; the glyph and text cues are the safeguard.
