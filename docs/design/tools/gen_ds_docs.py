"""Write docs/design/design-system-<a|b|c>.md from tokens.py plus the per-system narrative below,
so the token tables and contrast ratios in the documents never drift from the token files.

Usage: python -I gen_ds_docs.py
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from tokens import DS, LEVEL_GLYPH, LEVEL_NAMES, SPACE, compat_pairs, contrast, contrast_report  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))

NARRATIVE = {
    "a": {
        "intro": "A dark, high-energy console dashboard for a television, a handheld or a desk: large type, pill controls, a violet accent with a cyan secondary, and a white focus ring with a soft glow. It is designed for gamepad first and stays fully usable with keyboard and mouse.",
        "voice": "Big and calm. One focused thing per screen, everything else recedes. Motion is quick and springy, and it disappears under reduced motion.",
        "focus": "4 px white ring (`focus/ring`) outside a 4 px gap in `bg/base`, plus a violet glow (`shadow/focus-glow`). Focused tiles also scale by `motion/focus-scale` (1.06), except under reduced motion. The high-contrast mode uses a yellow ring.",
        "states": [
            ("Default", "Fill per variant; text at full contrast."),
            ("Hover", "Primary: `accent/hover` and `shadow/1`; others: `surface/hover`."),
            ("Focus", "Focus ring and glow; the tile scales 1.06 (off under reduced motion)."),
            ("Pressed", "`accent/pressed` or `surface/pressed`; the glow is removed."),
            ("Disabled", "`surface/default` fill, `text/disabled` label, `border/subtle` outline; not focusable."),
        ],
    },
    "b": {
        "intro": "A clean desktop library in the manner of a modern productivity app: neutral greys, one blue accent, Inter throughout, 8 px radii and light shadows. It ships light, dark and high-contrast modes from the same variable collection, and it is navigable by keyboard and gamepad with the same focus model.",
        "voice": "Quiet and dense. The covers (the user's own images or placeholders) provide the colour; the chrome stays out of the way. Motion is short and ease-out only.",
        "focus": "2 px ring in `focus/ring` with a 2 px gap in `focus/offset`, drawn outside the control (two spread shadows), so it works on any fill. High contrast uses a yellow ring on black.",
        "states": [
            ("Default", "Fill per variant; secondary controls carry a 1 px `border/strong` outline (3:1)."),
            ("Hover", "`accent/hover` or `surface/hover`."),
            ("Focus", "Ring and offset; the fill does not change, so focus and hover can both show."),
            ("Pressed", "`accent/pressed` or `surface/pressed`."),
            ("Disabled", "`text/disabled` on `surface/default`; outline `border/subtle`; not focusable."),
        ],
    },
    "c": {
        "intro": "A technical recompilation studio with a restrained CRT voice: warm black, phosphor amber accent, phosphor green for success, Liberation Mono for labels and data and Source Sans 3 for prose. Square corners, 1 px rules and no gradients outside the cover placeholders. An optional scanline overlay (`scanline`, 12 percent black every 2 px) is off by default and always off in high contrast and under reduced motion.",
        "voice": "Precise, keyboard first, information dense. Focus is an inverse block (amber fill, black text) like a terminal cursor, which reads at a glance from across a room. Motion is instant or two-step.",
        "focus": "Focused rows, tiles and toggles become an inverse block (`accent/default` fill, `text/on-accent` text) with a 2 px amber ring outside a 2 px gap. Buttons keep their fill and gain the ring. High contrast uses yellow.",
        "states": [
            ("Default", "Outlined with `border/strong`, or amber fill for the primary action."),
            ("Hover", "`surface/hover` fill, or `accent/hover` for the primary action."),
            ("Focus", "Inverse block or ring (see above), and a `▶` caret in lists."),
            ("Pressed", "`surface/pressed` or `accent/pressed`."),
            ("Disabled", "`text/disabled` with a `border/subtle` outline; not focusable."),
        ],
    },
}

COMPONENTS = [
    ("Button", "Variant (Primary, Secondary, Ghost, Danger) × State (Default, Hover, Focus, Pressed, Disabled)", "`Label` (text), optional `Glyph`"),
    ("Focus ring", "Effect style `Focus/ring`, applied by every focusable component", "n/a"),
    ("GameTile", "State (Default, Hover, Focus, Pressed, Disabled)", "`Cover` (fills or user image), `Monogram`, `Title`, `Serial`, nested `Badge` (CBadge sm)"),
    ("ListRow", "State (Default, Hover, Focus, Pressed, Disabled, Selected)", "`Title`, `Serial`, `Region`, `State`, `LastPlayed`, nested `Badge` (CBadge md)"),
    ("Tab", "State (Default, Hover, Focus, Selected, Disabled)", "`Label`"),
    ("ProgressBar", "Kind (Determinate, Indeterminate)", "`Fill` width = percent"),
    ("CBadge", "Level (C0–C9) × Size (md, sm)", "`Glyph`, `Code`, `Name` (md), `Meter` (system C, md)"),
    ("Tag", "Tone (Neutral, Info, Success, Warning, Danger)", "`Label` = shared game state name"),
    ("Toast", "Kind (Info, Success, Warning, Danger)", "`Glyph`, `Title`, `Message`, `Dismiss`"),
    ("Dialog", "single component; buttons are nested Button instances", "`Title`, `Body`, `Actions`"),
    ("NavItem", "State (Default, Hover, Focus, Selected, Disabled)", "`Glyph`, `Label`, `Count`"),
    ("SearchField", "State (Default, Hover, Focus, Filled, Disabled)", "`Placeholder`, `Shortcut`"),
    ("Toggle", "State (Off, On, Focus, Disabled)", "n/a (system C shows `[ON ]` / `[OFF]` text)"),
    ("ButtonPrompt", "Device (Gamepad, Keyboard)", "`Glyph`, `Label`"),
    ("Slider", "State (Default, Focus, Disabled)", "`Fill` width and `Knob` x = value, `Value` text"),
    ("Select", "State (Default, Hover, Focus, Open, Disabled)", "`Value`, `Chevron`"),
]


# Design system B, version 2 (EPIC-030): rows that replace or follow the shared ones above.
COMPONENTS_B2_CHANGED = {
    "GameTile": ("GameTile", "State (Default, Hover, Focus, Pressed, Disabled)",
                 "`Cover` (fills or user image), `Monogram`, `Title`, nested `Console` (ConsoleBadge sm), nested `Status` (Tag). Version 2: no level badge and no identifier on the tile"),
    "ListRow": ("ListRow", "State (Default, Hover, Focus, Pressed, Disabled, Selected)",
                "`Title`, `LastPlayed`, nested `Console` (ConsoleBadge md), nested `Status` (Tag). Version 2: no level, identifier or region column"),
}
COMPONENTS_B2_ADDED = [
    ("ConsoleBadge", "Guest (PlayStation 2, PlayStation Portable) × Size (md, sm)", "`Glyph`, `Name`"),
    ("ButtonLarge", "Variant (Primary, Secondary) × State (Default, Hover, Focus, Pressed, Disabled)", "`Label`, optional `Glyph`"),
    ("DropZone", "State (Default, Hover, Focus, DragOver, WrongType, Disabled)", "`Glyph`, `Title`, `Subtitle`, `Hint`"),
    ("PathField", "State (Empty, Filled, Hover, Focus, Error, Disabled)", "`Path`, nested `Button`, `Message` (Error)"),
    ("TargetOption", "State (Selected, Default, Hover, Focus, Disabled)", "`Radio`, `Label`, `Detail`"),
    ("Notice", "Kind (Info, Success, Warning, Danger)", "`Glyph`, `Title`, `Message`"),
    ("Disclosure", "State (Default, Hover, Focus) × Shown (No, Yes)", "`Chevron`, `Label`"),
    ("StepRow", "State (Done, Running, Waiting, Failed)", "`Marker`, `Name`, `Time`"),
]


def table(headers, rows):
    out = ["| " + " | ".join(headers) + " |", "| " + " | ".join("---" for _ in headers) + " |"]
    out += ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]
    return "\n".join(out)


def doc(key):
    d = DS[key]
    n = NARRATIVE[key]
    modes = d["modes"]
    L = [f"# {d['title']}", ""]
    L += ["Status: proposal for the GUI design gate. Nothing here is implemented. Token values are generated from `tools/tokens.py`, which also writes the W3C DTCG files under `tokens/" + key + "/`.", ""]
    L += ["## Summary", ""]
    L += [f"- {n['intro']}", f"- Voice: {n['voice']}", f"- Colour modes: {', '.join(modes)} (`ui.theme`).",
          f"- Fonts: display {d['fonts']['display']}, body {d['fonts']['body']}, mono {d['fonts']['mono']} (all SIL OFL, bundled with FigCraft).",
          "- Every text pair below meets WCAG 2.x AA (4.5:1); focus rings and control outlines meet 3:1. Disabled labels are below 4.5:1 on purpose (WCAG 1.4.3 exempts inactive controls) and are never the only cue.",
          f"- FigCraft: `development/launcher-ui/ds-{key}/ds-{key}.figcraft` (variables, styles, components) with its PNG exports in the same folder (local only, git-ignored).", ""]
    L += ["## Colour", ""]
    rows = [[f"`{tok}`"] + [vals[m] for m in modes] for tok, vals in d["color"].items()]
    L += [table(["Token"] + modes, rows), ""]
    L += ["### Compatibility levels", "",
          "Each badge always shows the glyph, the level code and (size md) the level name; colour is the third cue (NFR-A11Y-002). The glyph marks the state group: `?` unknown, `◇` identified or analysed, `◆` recompiled, `▲` experimental range, `●` playable range, `★` campaign and full.", ""]
    rows = []
    for lvl in LEVEL_NAMES:
        cells = [lvl, LEVEL_NAMES[lvl], f"`{LEVEL_GLYPH[lvl]}`"]
        for m in modes:
            fg, bg = {lv: (f, b) for lv, f, b in compat_pairs(key, m)}[lvl]
            cells.append(f"{fg} on {bg} ({contrast(fg, bg):.2f}:1)")
        rows.append(cells)
    L += [table(["Level", "Name", "Glyph"] + [f"{m}: fg on bg" for m in modes], rows), ""]
    style = {"a": "Solid chip, dark text.", "b": "Tinted chip, dark text in light mode and light text in dark mode.",
             "c": "Outlined chip: coloured text and 1 px border on `surface/default`; md adds a nine-cell meter (`▮` reached, `▯` not) so the level also reads as length."}[key]
    L += [f"Badge style: {style}", ""]
    L += ["## Typography", ""]
    rows = [[f"`{k}`", d["fonts"][f], w, f"{s}/{lh}", ls] for k, (f, w, s, lh, ls) in d["type"].items()]
    L += [table(["Style", "Family", "Weight", "Size/line (px)", "Tracking (px)"], rows), ""]
    L += ["Text scales with `ui.text_scale` (planned) up to 200 percent; layouts reflow columns instead of shrinking type (NFR-A11Y-003).", ""]
    L += ["## Spacing, radius, size", ""]
    L += [table(["Spacing token", "px"], [[f"`space/{k}`", v] for k, v in SPACE.items()]), ""]
    L += [table(["Radius token", "px"], [[f"`radius/{k}`", v] for k, v in d["radius"].items()]), ""]
    L += [table(["Size token", "px"], [[f"`size/{k}`", v] for k, v in d["size"].items()]), ""]
    L += ["## Elevation", ""]
    L += [table(["Token", "x", "y", "blur", "spread", "colour"],
                [[f"`shadow/{k}`", s["x"], s["y"], s["blur"], s["spread"], s["color"]] for k, s in d["shadow"].items()]), ""]
    L += ["## Motion", ""]
    m = d["motion"]
    rows = [[f"`duration/{k}`", f"{v} ms"] for k, v in m["duration"].items()]
    rows += [[f"`easing/{k}`", f"`{v}`"] for k, v in m["easing"].items()]
    rows += [["`focus-scale`", m["focus-scale"]]]
    L += [table(["Token", "Value"], rows), ""]
    L += ["Reduced motion (OS setting, or the planned `ui.reduce_motion`): the FigCraft `motion` collection has a `reduced` mode where every duration is 0 and `focus-scale` is 1. Indeterminate progress stops moving and shows a static segment plus the text \"working\".", ""]
    L += ["## Focus", "", n["focus"], ""]
    L += ["## Component states", ""]
    L += [table(["State", "Treatment"], n["states"]), ""]
    L += ["## Components", "",
          "Names are the component names to use. Each is a FigCraft component set whose variant properties are the parameters of the component (for example `variant: primary`); the focus state comes from the focus of the component, not from a parameter.", ""]
    comps = COMPONENTS
    if key == "b":
        comps = [COMPONENTS_B2_CHANGED.get(c[0], c) for c in COMPONENTS] + COMPONENTS_B2_ADDED
    L += [table(["Component", "Variants", "Overridable parts"], comps), ""]
    if key == "b":
        L += ["The Dialog is one component with its content as children: the download consent, the stop confirmation and the key-file prompt of `launcher-reforgeon.md` are dialogs with other content. The compatibility-level badge (CBadge) is kept, but only behind \"Details\".", ""]
    L += ["## Contrast", "", "Computed by `tools/tokens.py` with the WCAG 2.x relative-luminance formula. Alpha tokens (`scrim`, `scanline`, `overlay/*`) are not text and are excluded here; the worst case of text over the translucent F1-menu layers is checked in `f1-menu.md`.", ""]
    rows = contrast_report(key)
    byp = {}
    for mode, fg, bg, kind, r, need in rows:
        if fg.startswith("compat/"):
            continue
        byp.setdefault((fg, bg, kind, need), {})[mode] = r
    trows = [[f"`{fg}` on `{bg}`", kind] + [f"{mm[x]:.2f}" for x in modes] + [need if need else "exempt"]
             for (fg, bg, kind, need), mm in byp.items()]
    mins = {mo: min(r for mode, fg, bg, kind, r, need in rows if mode == mo and fg.startswith("compat/")) for mo in modes}
    trows.append(["C0–C9 badge text, lowest of the ten", "text"] + [f"{mins[x]:.2f}" for x in modes] + [4.5])
    L += [table(["Pair", "Use"] + modes + ["Minimum"], trows), ""]
    fails = [r for r in rows if r[4] < r[5]]
    L += [f"Result: {len(rows) - len(fails)} of {len(rows)} checked pairs pass; failures: {len(fails)}.", ""]
    if key == "b":
        L += version2(d, rows)
    L += ["## Not verified", "",
          "- Rendering in the launcher (font hinting, shadow-based focus rings, gradient covers): FigCraft renders only.",
          "- Contrast of text over user-supplied cover images: the title is always printed below or beside the cover, never on it.",
          "- Colour-vision simulation of the compatibility palette; the glyph and text cues are the safeguard.", ""]
    return "\n".join(L)


def version2(d, rows):
    """Design system B, version 2 (EPIC-030): what changed, the added tokens and the brand decision."""
    v2 = d["v2"]
    L = ["## Version 2 (EPIC-030)", "",
         "Version 2 serves the simple flow of `launcher-reforgeon.md`. It adds tokens and components and changes no value of version 1.", "",
         "### Changelog", "",
         table(["Area", "Change"], [
             ["Colour", "No colour value changes. The 47 colour tokens of version 1 are unchanged in every mode, so `tokens/b/color.<mode>.json` keep their content."],
             ["Typography", "Two styles are added for the flow: `lead` and `lead-strong`, for the line under a heading and the status line of a build."],
             ["Size", "Seven size tokens are added: a large control, the reading column, the drop zone, two dialog widths and two logo widths."],
             ["Components", "Eight are added and two are changed: see Components above and `launcher-reforgeon.md`."],
             ["Contrast", "The report covers the surfaces the flow adds (sunken, raised, selected, hover) and the status colours on the page background."],
         ]), "",
         "The added tokens live in `tokens/b/typography.v2.json` and `tokens/b/dimension.v2.json`, not in the version 1 files, so the token test of that delivery keeps passing until delivery 2 merges them.", "",
         "### Added typography", "",
         table(["Style", "Family", "Weight", "Size/line (px)", "Tracking (px)"],
               [[f"`{k}`", d["fonts"][f], w, f"{s}/{lh}", ls] for k, (f, w, s, lh, ls) in v2["type"].items()]), "",
         "### Added size", "",
         table(["Size token", "px", "Use"], [
             ["`size/control-height-lg`", v2["size"]["control-height-lg"], "The one primary action of a screen (Build, Start the game)"],
             ["`size/flow-width`", v2["size"]["flow-width"], "Width of the reading column of Home and of the game page"],
             ["`size/drop-zone-height`", v2["size"]["drop-zone-height"], "Minimum height of the drop zone"],
             ["`size/dialog-width`", v2["size"]["dialog-width"], "Stop confirmation and other short dialogs"],
             ["`size/dialog-width-lg`", v2["size"]["dialog-width-lg"], "Download consent and key-file prompt"],
             ["`size/logo-width`", v2["size"]["logo-width"], "The logo in the sidebar"],
             ["`size/logo-width-lg`", v2["size"]["logo-width-lg"], "The logo on the first-run welcome"],
         ]), "",
         "### Brand", "",
         "- The approved brand asset is `docs/assets/brand/logo-light.png` (black) and `logo-dark.png` (white), the chip and anvil with the word REFORGEON. It is monochrome, so it brings no brand colour. Version 2 therefore keeps the blue accent of version 1 and invents no colour.",
         "- Placement: the sidebar, top left, at `size/logo-width`, and the first-run welcome at `size/logo-width-lg`. Light mode uses the black file. Dark and high-contrast modes use the white file. The logo is never recoloured, stretched or placed on a cover.",
         "- The files are versioned in the repository, so no text wordmark replaces them.", "",
         "### Rules found by the contrast check", "",
         "- `border/strong` reaches 3:1 only on `surface/default` in light mode (3.10). On `surface/sunken` it gives 2.71 and on `bg/base` 2.89. A control outline that must be seen (the drop zone, the folder field, a secondary button) therefore sits on `surface/default`; `surface/sunken` is for quiet panels without an outline.",
         "- The status colours are tuned for `surface/default` and also pass on `bg/base`. They are not used on `surface/selected`.", ""]
    return L


def main():
    for key in DS:
        with open(os.path.join(ROOT, f"design-system-{key}.md"), "w", encoding="utf-8", newline="\n") as f:
            f.write(doc(key))
        print("wrote", key)


if __name__ == "__main__":
    main()
