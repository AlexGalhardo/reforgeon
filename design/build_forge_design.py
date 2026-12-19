"""Build the Reforgeon native desktop launcher design in FigCraft via MCP.

Saves:
  design/reforgeon-launcher.figcraft
  design/01-forge-empty-dark.png
  design/02-forge-empty-light.png
  design/03-forge-ready-dark.png
  design/04-forge-building-dark.png
  design/05-library-dark.png
  design/06-library-light.png

Uses the characteristic molten fire-orange palette from the Reforgeon website.
Placeholder titles/serials only (no proprietary game art or names).
"""
import json
import os
import shutil
import struct
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
DESIGN_DIR = os.path.join(ROOT, "design")
BRAND_SRC = os.path.join(ROOT, "docs", "assets", "brand")
BRAND_LOCAL = os.path.join(DESIGN_DIR, "_brand_tmp")

sys.path.insert(0, os.path.join(ROOT, "docs", "design", "tools"))
from fcmcp import FigCraft, export_png  # noqa: E402

W, H = 1440, 900

THEMES = {
    "dark": {
        "bg/base": "#0D0E12",
        "bg/rail": "#090A0D",
        "bg/surface": "#151820",
        "bg/elevated": "#1C202B",
        "bg/sunken": "#101218",
        "border/subtle": "#242834",
        "border/strong": "#3B4152",
        "text/primary": "#F4F2EE",
        "text/secondary": "#B9B6B0",
        "text/muted": "#82807C",
        "accent/primary": "#FF6A1A",
        "accent/hover": "#FF833D",
        "accent/glow": "#FFC24D",
        "accent/text": "#FF9955",
        "accent/soft": "#2D180C",
        "accent/border": "#6E3314",
        "accent/on": "#180A02",
        "status/ok": "#4ADE80",
        "status/ok-soft": "#122B1E",
        "status/warn": "#FBBF24",
        "status/warn-soft": "#2E240E",
        "status/err": "#FB7185",
        "status/err-soft": "#2E141A",
        "toggle/bg": "#151820",
        "toggle/active": "#FF6A1A",
        "toggle/active-fg": "#180A02",
        "cover/a1": "#261712",
        "cover/a2": "#1B1E2A",
        "cover/a3": "#221A18",
        "cover/a4": "#172126",
    },
    "light": {
        "bg/base": "#F6F7F9",
        "bg/rail": "#ECEEF2",
        "bg/surface": "#FFFFFF",
        "bg/elevated": "#F2F4F7",
        "bg/sunken": "#F0F2F5",
        "border/subtle": "#DCE0E7",
        "border/strong": "#AEB6C4",
        "text/primary": "#14161B",
        "text/secondary": "#454A54",
        "text/muted": "#666D7A",
        "accent/primary": "#C84009",
        "accent/hover": "#A93406",
        "accent/glow": "#F76707",
        "accent/text": "#B93C08",
        "accent/soft": "#FFE9DC",
        "accent/border": "#F2B694",
        "accent/on": "#FFFFFF",
        "status/ok": "#16794B",
        "status/ok-soft": "#E3F7EC",
        "status/warn": "#A16207",
        "status/warn-soft": "#FEF5DB",
        "status/err": "#C92A2A",
        "status/err-soft": "#FCE8E8",
        "toggle/bg": "#E4E7ED",
        "toggle/active": "#C84009",
        "toggle/active-fg": "#FFFFFF",
        "cover/a1": "#FBEAE0",
        "cover/a2": "#E7ECF5",
        "cover/a3": "#F6ECE4",
        "cover/a4": "#E4F0F2",
    },
}


def _j(res):
    return json.loads(res["content"][0]["text"])


def png_size(path):
    with open(path, "rb") as f:
        return struct.unpack(">II", f.read(24)[16:24])


class ForgeDesign:
    def __init__(self, fc):
        self.fc = fc
        self.mode = "dark"

    def rc(self, cmd, params):
        return _j(self.fc.call_tool("run_command", {"command": cmd, "params": params}))

    def c(self, tok):
        if tok is None or tok == "none":
            return "none"
        if tok.startswith("#"):
            return tok
        return {"$var": tok}

    def hex_of(self, tok):
        if tok.startswith("#"):
            return tok
        return THEMES[self.mode][tok]

    def node(self, type_, parent=None, name=None, text=None, props=None, **kw):
        args = {"type": type_, "props": props or {}}
        if parent is not None:
            args["parent"] = parent
        if name:
            args["name"] = name
        if text is not None:
            args["text"] = text
        args.update(kw)
        return _j(self.fc.call_tool("create_node", args))["id"]

    def set(self, nid, **props):
        self.fc.call_tool("set_properties", {"ids": [nid], "props": props})

    def setup_variables(self):
        self.rc("variable.createCollection", {"name": "theme", "modes": ["dark", "light"]})
        all_tokens = sorted(THEMES["dark"].keys())
        for tok in all_tokens:
            self.rc("variable.create", {
                "collection": "theme",
                "name": tok,
                "type": "color",
                "values": {"dark": THEMES["dark"][tok], "light": THEMES["light"][tok]},
            })

    def frame(self, parent, name, layout=None, gap=0, pad=0, fill=None, radius=0,
              w=None, h=None, sh="hug", sv="hug", stroke=None, sw=1,
              align=None, cross=None, clip=False, **extra):
        props = {"fill": self.c(fill) if fill else "none", "clip": clip}
        if layout:
            props["layout"] = layout
            props["gap"] = gap
            props["padding"] = pad
            if align:
                props["mainAlign"] = align
            if cross:
                props["crossAlign"] = cross
        if radius:
            props["cornerRadius"] = radius
        if stroke:
            props["stroke"] = self.c(stroke)
            props["strokeWeight"] = sw
            props["strokeAlign"] = "inside"
        props.update(extra)
        kw = {}
        if w is not None:
            kw["width"] = w
        if h is not None:
            kw["height"] = h
        nid = self.node("frame", parent, name, props=props, **kw)
        if w is not None and sh == "hug":
            sh = "fixed"
        if h is not None and sv == "hug":
            sv = "fixed"
        sizing = {"sizingH": sh, "sizingV": sv}
        if not layout:
            sizing = {k: v for k, v in sizing.items() if v != "hug"}
        if sizing:
            try:
                self.set(nid, **sizing)
            except RuntimeError:
                if sh == "fill":
                    sizing.pop("sizingH", None)
                if sv == "fill":
                    sizing.pop("sizingV", None)
                if sizing:
                    self.set(nid, **sizing)
        return nid

    def text(self, parent, s, size=14, weight="Regular", color="text/primary",
             mono=False, lh=None, ls=0, w=None, fill_w=False, name=None, **extra):
        fam = "Liberation Mono" if mono else "Inter"
        if lh is None:
            lh = round(size * 1.42)
        props = {
            "fontFamily": fam,
            "fontStyle": weight,
            "fontSize": size,
            "lineHeight": lh,
            "letterSpacing": ls,
            "fill": self.c(color),
        }
        props.update(extra)
        kw = {}
        if w is not None:
            kw["width"] = w
            props["textAutoResize"] = "height"
        nid = self.node("text", parent, name or s[:36], text=s, props=props, **kw)
        if fill_w:
            self.set(nid, sizingH="fill", textAutoResize="height")
        return nid

    def rect(self, parent, name, w, h, fill, radius=0, stroke=None, sw=1, **extra):
        props = {"fill": self.c(fill)}
        if radius:
            props["cornerRadius"] = radius
        if stroke:
            props["stroke"] = self.c(stroke)
            props["strokeWeight"] = sw
            props["strokeAlign"] = "inside"
        props.update(extra)
        return self.node("rectangle", parent, name, props=props, width=w, height=h)

    def pill(self, parent, label, bg="accent/soft", fg="accent/text", stroke=None, size=12, weight="Semi Bold", pad=(5, 11)):
        f = self.frame(
            parent, f"Pill {label}", layout="horizontal", gap=6, pad=pad,
            fill=bg, radius=999, stroke=stroke, sw=1 if stroke else 0,
            cross="center", align="center",
        )
        self.text(f, label, size=size, weight=weight, color=fg, lh=16)
        return f

    def button(self, parent, label, variant="primary", h=44, pad_x=20, full_w=False, disabled=False):
        if variant == "primary":
            bg = "bg/elevated" if disabled else "accent/primary"
            fg = "text/muted" if disabled else "accent/on"
            st = "border/subtle" if disabled else None
        elif variant == "secondary":
            bg = "bg/elevated"
            fg = "text/primary"
            st = "border/strong"
        elif variant == "danger":
            bg = "status/err-soft"
            fg = "status/err"
            st = "status/err"
        else:
            bg = "none"
            fg = "text/secondary"
            st = "border/subtle"
        f = self.frame(
            parent, f"Btn {label}", layout="horizontal", gap=8, pad=(0, pad_x),
            fill=bg, radius=10, h=h, sh="fill" if full_w else "hug", sv="fixed",
            stroke=st, sw=1 if st else 0, align="center", cross="center",
        )
        self.text(f, label, size=14, weight="Semi Bold", color=fg, lh=20)
        return f

    def place_logo(self, parent, width=132):
        fname = "logo-dark.png" if self.mode == "dark" else "logo-light.png"
        path = os.path.join(BRAND_LOCAL, fname)
        pw, ph = png_size(path)
        return self.rc("image.place", {
            "path": path,
            "parent": parent,
            "width": width,
            "height": round(width * ph / pw),
            "name": "Reforgeon Logo",
        })["id"]

    def make_shell(self, screen_name, mode, active_nav="Forge", job_badge=None, x=0):
        self.mode = mode
        root = self.frame(
            None, screen_name, w=W, h=H, sh="fixed", sv="fixed",
            fill="bg/base", clip=True, x=x, y=0,
        )
        self.rc("variable.setMode", {"id": root, "collection": "theme", "mode": mode})

        # Subtle molten forge ambient glow (softly blurred) at top of main canvas
        glow_color = "#FF6A1A" if mode == "dark" else "#F76707"
        glow_opacity = 0.14 if mode == "dark" else 0.08
        self.node(
            "ellipse", root, "Forge Ambient Glow",
            x=440, y=-220, width=820, height=340,
            props={
                "fill": glow_color,
                "opacity": glow_opacity,
                "effects": [{"type": "layerBlur", "radius": 140}],
            },
        )

        # Window frame vertical stack: Topbar + Body
        win = self.frame(
            root, "Window", layout="vertical", gap=0, pad=0,
            w=W, h=H, sh="fixed", sv="fixed", fill="none",
        )

        # ---- Topbar (56px) ----
        topbar = self.frame(
            win, "Topbar", layout="horizontal", gap=16, pad=(0, 20),
            h=56, sh="fill", sv="fixed", fill="bg/rail",
            stroke="border/subtle", sw=1, align="space-between", cross="center",
        )
        left_tb = self.frame(topbar, "TopLeft", layout="horizontal", gap=14, cross="center")
        self.place_logo(left_tb, width=136)
        self.rect(left_tb, "Sep", 1, 20, "border/subtle")
        self.pill(left_tb, "PS2  •  Windows 11", bg="accent/soft", fg="accent/text", stroke="accent/border", size=11)

        right_tb = self.frame(topbar, "TopRight", layout="horizontal", gap=12, cross="center")

        # Engine status indicator
        status_pill = self.frame(
            right_tb, "Engine Status", layout="horizontal", gap=8, pad=(6, 12),
            fill="bg/surface", radius=999, stroke="border/subtle", sw=1, cross="center",
        )
        self.rect(status_pill, "Dot", 8, 8, "status/ok", radius=999)
        self.text(status_pill, "PS2 Engine Ready", size=12, weight="Medium", color="text/secondary", lh=16)

        # Light / Dark Theme Toggle (requested!)
        toggle = self.frame(
            right_tb, "Theme Toggle", layout="horizontal", gap=4, pad=3,
            fill="toggle/bg", radius=999, stroke="border/subtle", sw=1, cross="center",
        )
        light_active = mode == "light"
        dark_active = mode == "dark"
        t_light = self.frame(
            toggle, "Toggle Light", layout="horizontal", gap=5, pad=(5, 11),
            fill="toggle/active" if light_active else "none", radius=999, cross="center",
        )
        self.text(
            t_light, "Light", size=12,
            weight="Semi Bold" if light_active else "Medium",
            color="toggle/active-fg" if light_active else "text/muted", lh=16,
        )
        t_dark = self.frame(
            toggle, "Toggle Dark", layout="horizontal", gap=5, pad=(5, 11),
            fill="toggle/active" if dark_active else "none", radius=999, cross="center",
        )
        self.text(
            t_dark, "Dark", size=12,
            weight="Semi Bold" if dark_active else "Medium",
            color="toggle/active-fg" if dark_active else "text/muted", lh=16,
        )

        # ---- Body (Sidebar + Main) ----
        body = self.frame(
            win, "Body", layout="horizontal", gap=0, pad=0,
            sh="fill", sv="fill", fill="none",
        )

        # Left Navigation Rail (232px)
        rail = self.frame(
            body, "Sidebar", layout="vertical", gap=0, pad=(20, 14),
            w=232, sh="fixed", sv="fill", fill="bg/rail",
            stroke="border/subtle", sw=1, align="space-between",
        )
        nav_top = self.frame(rail, "NavTop", layout="vertical", gap=6, sh="fill")
        self.text(nav_top, "WORKSPACE", size=11, weight="Semi Bold", color="text/muted", ls=1.1, lh=16)
        self.frame(nav_top, "Spacer", h=4, sv="fixed")

        nav_items = [
            ("Forge", "Recompile ISO", None),
            ("Library", "3 native games", "3"),
            ("Jobs", "Background queue", job_badge),
            ("Settings", "Video, HUD & paths", None),
        ]
        for title, _sub, badge in nav_items:
            is_act = title == active_nav
            row = self.frame(
                nav_top, f"Nav {title}", layout="horizontal", gap=10, pad=(10, 12),
                sh="fill", fill="accent/soft" if is_act else "none",
                radius=10, stroke="accent/border" if is_act else None, sw=1 if is_act else 0,
                align="space-between", cross="center",
            )
            left_n = self.frame(row, "L", layout="horizontal", gap=10, cross="center")
            self.rect(
                left_n, "Indicator", 4, 18,
                "accent/primary" if is_act else "border/strong",
                radius=999,
            )
            self.text(
                left_n, title, size=14,
                weight="Semi Bold" if is_act else "Medium",
                color="accent/text" if is_act else "text/secondary", lh=20,
            )
            if badge:
                self.pill(
                    row, badge,
                    bg="accent/primary" if is_act else "bg/elevated",
                    fg="accent/on" if is_act else "text/muted",
                    size=11, pad=(2, 8),
                )

        # Sidebar Footer: Hotkeys & Forge Spec card
        foot = self.frame(
            rail, "Sidebar Footer", layout="vertical", gap=10, pad=14,
            sh="fill", fill="bg/surface", radius=12, stroke="border/subtle", sw=1,
        )
        self.text(foot, "IN-GAME HOTKEYS", size=10, weight="Semi Bold", color="text/muted", ls=1.0, lh=14)
        for key, desc in [("F1", "FPS Counter"), ("F10", "Tech HUD Menu"), ("F11", "Fullscreen")]:
            kr = self.frame(foot, f"Key {key}", layout="horizontal", gap=8, sh="fill", align="space-between", cross="center")
            kb = self.frame(kr, "Keycap", layout="horizontal", pad=(2, 7), fill="bg/elevated", radius=5, stroke="border/subtle", sw=1)
            self.text(kb, key, size=11, weight="Semi Bold", color="accent/text", mono=True, lh=15)
            self.text(kr, desc, size=12, weight="Regular", color="text/secondary", lh=16)

        # Main workspace canvas
        main = self.frame(
            body, "Main Canvas", layout="vertical", gap=24, pad=(36, 48),
            sh="fill", sv="fill", fill="none",
            cross="center" if active_nav in ("Forge", "Jobs", "Settings") else "min",
        )
        return root, main

    def forge_stepper(self, parent, step_states):
        """Compact 3-step horizontal forge progress indicator."""
        bar = self.frame(parent, "Steps", layout="horizontal", gap=16, sh="fill", cross="center")
        labels = [("1", "Upload ISO"), ("2", "Output Folder"), ("3", "Forge Native")]
        for idx, ((num, lbl), st) in enumerate(zip(labels, step_states)):
            item = self.frame(bar, f"Step {num}", layout="horizontal", gap=10, cross="center")
            if st == "done":
                bg, fg, tc = "status/ok", "accent/on", "text/primary"
                num_txt = "OK"
            elif st == "active":
                bg, fg, tc = "accent/primary", "accent/on", "text/primary"
                num_txt = num
            else:
                bg, fg, tc = "bg/elevated", "text/muted", "text/muted"
                num_txt = num
            circle = self.frame(
                item, "Num", layout="horizontal", w=28, h=28, sh="fixed", sv="fixed",
                fill=bg, radius=999, align="center", cross="center",
            )
            self.text(circle, num_txt, size=11, weight="Bold", color=fg, lh=14)
            self.text(item, lbl, size=13, weight="Semi Bold" if st != "idle" else "Medium", color=tc, lh=18)
            if idx < 2:
                self.frame(bar, f"Line {idx}", h=2, sh="fill", sv="fixed",
                           fill="accent/primary" if st == "done" else "border/subtle", radius=999)
        return bar

    # ---------------- SCREEN 1 & 2: FORGE UPLOAD (EMPTY) ----------------
    def screen_forge_empty(self, name, mode, x):
        root, main = self.make_shell(name, mode, active_nav="Forge", x=x)

        # Centered container (max-width 860px)
        center = self.frame(main, "Center", layout="vertical", gap=24, w=860, sh="fixed")

        # Header
        hdr = self.frame(center, "Header", layout="vertical", gap=8, sh="fill")
        self.pill(hdr, "MOLTEN STATIC RECOMPILER  •  PS2 -> WINDOWS 11", bg="accent/soft", fg="accent/text", stroke="accent/border", size=11)
        self.text(hdr, "Forge a native PC executable", size=30, weight="Bold", color="text/primary", lh=38, ls=-0.6)
        self.text(
            hdr,
            "Drop a PlayStation 2 disc image, choose where to save the native binary, and start recompiling in the background.",
            size=14, weight="Regular", color="text/secondary", fill_w=True,
        )

        self.forge_stepper(center, ["active", "idle", "idle"])

        # Step 1 Card: Drop ISO
        card1 = self.frame(
            center, "Step 1 Card", layout="vertical", gap=14, pad=24,
            sh="fill", fill="bg/surface", radius=16, stroke="border/subtle", sw=1,
        )
        c1_top = self.frame(card1, "C1Top", layout="horizontal", sh="fill", align="space-between", cross="center")
        self.text(c1_top, "1. Select PS2 Disc Image", size=16, weight="Semi Bold", color="text/primary", lh=22)
        self.text(c1_top, "Supported: .iso  .chd", size=12, weight="Medium", color="text/muted", mono=True, lh=16)

        drop = self.frame(
            card1, "Drop Zone", layout="vertical", gap=12, pad=(34, 24),
            sh="fill", fill="bg/sunken", radius=14, stroke="accent/primary", sw=2,
            align="center", cross="center",
        )
        badge_ico = self.frame(
            drop, "Drop Icon", layout="horizontal", w=52, h=52, sh="fixed", sv="fixed",
            fill="accent/soft", radius=14, stroke="accent/border", sw=1, align="center", cross="center",
        )
        self.text(badge_ico, "ISO", size=14, weight="Bold", color="accent/text", mono=True, lh=18)
        self.text(drop, "Drop your PlayStation 2 .iso file here", size=16, weight="Semi Bold", color="text/primary", lh=22)
        self.text(drop, "Read-only — your original disc image is never modified", size=13, weight="Regular", color="text/muted", lh=18)
        self.button(drop, "Browse ISO File...", variant="secondary", h=40, pad_x=18)

        # Step 2 Card: Output Folder
        card2 = self.frame(
            center, "Step 2 Card", layout="vertical", gap=12, pad=22,
            sh="fill", fill="bg/surface", radius=16, stroke="border/subtle", sw=1,
        )
        c2_top = self.frame(card2, "C2Top", layout="horizontal", sh="fill", align="space-between", cross="center")
        self.text(c2_top, "2. Output Folder for Native Executable", size=16, weight="Semi Bold", color="text/primary", lh=22)
        self.text(c2_top, "Windows 11 x64 (.exe)", size=12, weight="Medium", color="text/muted", mono=True, lh=16)

        path_row = self.frame(card2, "Path Row", layout="horizontal", gap=12, sh="fill", cross="center")
        path_box = self.frame(
            path_row, "Path Input", layout="horizontal", pad=(0, 14), h=44,
            sh="fill", sv="fixed", fill="bg/sunken", radius=10, stroke="border/subtle", sw=1, cross="center",
        )
        self.text(path_box, "Choose destination folder on your PC...", size=13, weight="Regular", color="text/muted", mono=True, lh=18)
        self.button(path_row, "Select Folder", variant="secondary", h=44, pad_x=18)

        # Step 3 Action Bar
        act = self.frame(
            center, "Action Bar", layout="horizontal", gap=16, pad=(16, 22),
            sh="fill", fill="bg/surface", radius=14, stroke="border/subtle", sw=1,
            align="space-between", cross="center",
        )
        specs = self.frame(act, "Specs", layout="horizontal", gap=8, cross="center")
        self.pill(specs, "60 FPS Target", bg="bg/elevated", fg="text/secondary", size=11)
        self.pill(specs, "10 Aspect Ratios", bg="bg/elevated", fg="text/secondary", size=11)
        self.pill(specs, "F10 HUD  •  F11 Fullscreen  •  F1 FPS", bg="bg/elevated", fg="text/secondary", size=11)
        self.button(act, "Start Recompilation", variant="primary", h=44, pad_x=26, disabled=True)

        return root

    # ---------------- SCREEN 3: FORGE READY (ISO + FOLDER SELECTED) ----------------
    def screen_forge_ready(self, name, mode, x):
        root, main = self.make_shell(name, mode, active_nav="Forge", x=x)
        center = self.frame(main, "Center", layout="vertical", gap=22, w=860, sh="fixed")

        hdr = self.frame(center, "Header", layout="vertical", gap=8, sh="fill")
        self.pill(hdr, "READY TO FORGE  •  PLAYSTATION 2 -> WINDOWS 11", bg="accent/soft", fg="accent/text", stroke="accent/border", size=11)
        self.text(hdr, "Ready to recompile", size=30, weight="Bold", color="text/primary", lh=38, ls=-0.6)
        self.text(
            hdr,
            "Disc verified and output destination selected. Click Start to run static recompilation in the background.",
            size=14, weight="Regular", color="text/secondary", fill_w=True,
        )

        self.forge_stepper(center, ["done", "done", "active"])

        # Step 1 Selected ISO Card
        card1 = self.frame(
            center, "Selected ISO Card", layout="vertical", gap=14, pad=22,
            sh="fill", fill="bg/surface", radius=16, stroke="accent/border", sw=1,
        )
        row1 = self.frame(card1, "Row1", layout="horizontal", gap=16, sh="fill", align="space-between", cross="center")
        left1 = self.frame(row1, "Left1", layout="horizontal", gap=16, cross="center")
        disc_art = self.frame(
            left1, "Disc Badge", layout="vertical", gap=2, w=60, h=60, sh="fixed", sv="fixed",
            fill="accent/soft", radius=14, stroke="accent/primary", sw=1, align="center", cross="center",
        )
        self.text(disc_art, "PS2", size=15, weight="Bold", color="accent/text", lh=18)
        self.text(disc_art, "DVD", size=10, weight="Semi Bold", color="text/muted", mono=True, lh=12)

        meta1 = self.frame(left1, "Meta1", layout="vertical", gap=4)
        title_r = self.frame(meta1, "TitleR", layout="horizontal", gap=10, cross="center")
        self.text(title_r, "Game Title 01", size=18, weight="Bold", color="text/primary", lh=24)
        self.pill(title_r, "Verified ISO", bg="status/ok-soft", fg="status/ok", size=11)
        self.text(meta1, "C:\\Games\\Discs\\GameTitle01.iso   •   2.01 GB   •   SLUS-00001 (NTSC-U)",
                  size=12, weight="Regular", color="text/secondary", mono=True, lh=18)

        self.button(row1, "Change ISO", variant="secondary", h=38, pad_x=14)

        # Quick analysis chips
        chips = self.frame(card1, "Analysis Chips", layout="horizontal", gap=10, sh="fill")
        for k, v in [("Main ELF", "SLUS_000.01 (3.7 MB)"), ("Architecture", "MIPS R5900 + VU0/VU1"), ("IOP Modules", "11 IRX detected")]:
            chip = self.frame(chips, k, layout="vertical", gap=2, pad=(10, 14), sh="fill",
                              fill="bg/sunken", radius=10, stroke="border/subtle", sw=1)
            self.text(chip, k, size=11, weight="Medium", color="text/muted", lh=14)
            self.text(chip, v, size=13, weight="Semi Bold", color="text/primary", mono=True, lh=18)

        # Step 2 Selected Output Folder Card
        card2 = self.frame(
            center, "Output Folder Card", layout="vertical", gap=12, pad=22,
            sh="fill", fill="bg/surface", radius=16, stroke="border/subtle", sw=1,
        )
        c2_top = self.frame(card2, "C2Top", layout="horizontal", sh="fill", align="space-between", cross="center")
        self.text(c2_top, "2. Output Destination", size=15, weight="Semi Bold", color="text/primary", lh=20)
        self.pill(c2_top, "Writable  •  48 GB free", bg="status/ok-soft", fg="status/ok", size=11)

        path_row = self.frame(card2, "PathRow", layout="horizontal", gap=12, sh="fill", cross="center")
        path_box = self.frame(
            path_row, "PathBox", layout="horizontal", pad=(0, 14), h=44,
            sh="fill", sv="fixed", fill="bg/sunken", radius=10, stroke="border/strong", sw=1, cross="center",
        )
        self.text(path_box, "C:\\Games\\Reforgeon\\GameTitle01\\", size=13, weight="Medium", color="text/primary", mono=True, lh=18)
        self.button(path_row, "Change Folder", variant="secondary", h=44, pad_x=16)

        # Step 3 Prominent Start Forge Bar
        act = self.frame(
            center, "Start Forge Card", layout="horizontal", gap=16, pad=(20, 24),
            sh="fill", fill="accent/soft", radius=16, stroke="accent/primary", sw=2,
            align="space-between", cross="center",
        )
        act_l = self.frame(act, "ActL", layout="vertical", gap=4)
        self.text(act_l, "Native Windows 11 Build Profile", size=15, weight="Bold", color="text/primary", lh=20)
        self.text(act_l, "60 FPS pacing  •  10 desktop aspect ratios  •  F10 Tech HUD  •  F11 Fullscreen  •  F1 FPS",
                  size=12, weight="Medium", color="accent/text", lh=16)
        self.button(act, "Start", variant="primary", h=48, pad_x=38)

        return root

    # ---------------- SCREEN 4: BACKGROUND BUILDING ----------------
    def screen_forge_building(self, name, mode, x):
        root, main = self.make_shell(name, mode, active_nav="Jobs", job_badge="1", x=x)
        center = self.frame(main, "Center", layout="vertical", gap=22, w=880, sh="fixed")

        # Header
        hdr_row = self.frame(center, "HdrRow", layout="horizontal", sh="fill", align="space-between", cross="center")
        hdr_l = self.frame(hdr_row, "HdrL", layout="vertical", gap=6)
        self.pill(hdr_l, "FORGING IN BACKGROUND  •  STAGE 4 OF 6", bg="accent/soft", fg="accent/text", stroke="accent/border", size=11)
        self.text(hdr_l, "Forging Game Title 01", size=28, weight="Bold", color="text/primary", lh=36, ls=-0.5)
        self.text(hdr_l, "Output: C:\\Games\\Reforgeon\\GameTitle01\\GameTitle01.exe", size=13, weight="Regular", color="text/muted", mono=True, lh=18)

        hdr_r = self.frame(hdr_row, "HdrR", layout="horizontal", gap=12, cross="center")
        elapsed = self.frame(hdr_r, "Elapsed", layout="vertical", gap=2, pad=(8, 14),
                             fill="bg/surface", radius=10, stroke="border/subtle", sw=1, cross="max")
        self.text(elapsed, "ELAPSED", size=10, weight="Semi Bold", color="text/muted", ls=0.8, lh=13)
        self.text(elapsed, "01:42", size=18, weight="Bold", color="accent/text", mono=True, lh=22)
        self.button(hdr_r, "Cancel", variant="danger", h=42, pad_x=18)

        # Progress bar card
        pcard = self.frame(
            center, "Progress Card", layout="vertical", gap=16, pad=24,
            sh="fill", fill="bg/surface", radius=16, stroke="accent/border", sw=1,
        )
        phead = self.frame(pcard, "PHead", layout="horizontal", sh="fill", align="space-between", cross="center")
        self.text(phead, "Compiling native C++ translation units (clang-21 / x86_64-windows)", size=14, weight="Semi Bold", color="text/primary", lh=20)
        self.text(phead, "Stage 4 / 6", size=13, weight="Bold", color="accent/text", mono=True, lh=18)

        # Molten progress track
        track = self.frame(pcard, "Track", layout="horizontal", h=10, sh="fill", sv="fixed", fill="bg/sunken", radius=999, clip=True)
        self.frame(track, "Fill", w=540, h=10, sh="fixed", sv="fixed", fill="accent/primary", radius=999)

        # 6 pipeline stages grid
        stages = [
            ("1. Extract & verify disc", "0:08", "done"),
            ("2. Analyze MIPS R5900 ELF", "0:14", "done"),
            ("3. Lift instructions & VU1", "0:39", "done"),
            ("4. Compile native x64 code", "0:41...", "running"),
            ("5. Link runtime & F10 HUD", "Pending", "pending"),
            ("6. Package Windows .exe", "Pending", "pending"),
        ]
        st_grid = self.frame(pcard, "Stage List", layout="vertical", gap=8, sh="fill")
        for label, tm, st in stages:
            row = self.frame(
                st_grid, label, layout="horizontal", pad=(10, 14), sh="fill",
                fill="accent/soft" if st == "running" else "bg/sunken",
                radius=10, stroke="accent/border" if st == "running" else "border/subtle", sw=1,
                align="space-between", cross="center",
            )
            rl = self.frame(row, "L", layout="horizontal", gap=10, cross="center")
            dot_c = "status/ok" if st == "done" else ("accent/primary" if st == "running" else "border/strong")
            self.rect(rl, "Dot", 8, 8, dot_c, radius=999)
            self.text(rl, label, size=13,
                      weight="Semi Bold" if st == "running" else "Medium",
                      color="text/primary" if st != "pending" else "text/muted", lh=18)
            self.text(row, tm, size=12, weight="Medium",
                      color="accent/text" if st == "running" else "text/muted", mono=True, lh=16)

        # Live build log preview
        logcard = self.frame(
            center, "Log Card", layout="vertical", gap=8, pad=18,
            sh="fill", fill="bg/sunken", radius=14, stroke="border/subtle", sw=1,
        )
        self.text(logcard, "LIVE ENGINE OUTPUT", size=11, weight="Semi Bold", color="text/muted", ls=0.9, lh=15)
        log_lines = [
            "[1/6] ISO 9660 mounted read-only, main ELF SLUS_000.01 verified (CRC OK)",
            "[2/6] Discovered 6,412 R5900 functions, 11 IOP IRX modules, 18 VU1 microprograms",
            "[3/6] Emitted 32 C++20 translation units + WGSL compute GS shaders",
            "[4/6] ninja: [21/32] Building CXX object recompiled_chunk_21.cpp.obj ...",
        ]
        for ln in log_lines:
            self.text(logcard, ln, size=12, weight="Regular", color="text/secondary", mono=True, lh=18)

        return root

    # ---------------- SCREEN 5 & 6: LIBRARY ----------------
    def screen_library(self, name, mode, x):
        root, main = self.make_shell(name, mode, active_nav="Library", x=x)

        # Header row
        hdr = self.frame(main, "Lib Header", layout="horizontal", sh="fill", align="space-between", cross="center")
        hl = self.frame(hdr, "HL", layout="vertical", gap=4)
        self.text(hl, "Library", size=28, weight="Bold", color="text/primary", lh=36, ls=-0.5)
        self.text(hl, "Native Windows 11 executables forged from your PlayStation 2 discs", size=14, weight="Regular", color="text/secondary", lh=20)

        hr = self.frame(hdr, "HR", layout="horizontal", gap=12, cross="center")
        search = self.frame(hr, "Search", layout="horizontal", pad=(0, 14), w=260, h=42, sh="fixed", sv="fixed",
                            fill="bg/surface", radius=10, stroke="border/subtle", sw=1, cross="center")
        self.text(search, "Search library...", size=13, weight="Regular", color="text/muted", lh=18)
        self.button(hr, "+ Forge New ISO", variant="primary", h=42, pad_x=18)

        # Filter pills
        filters = self.frame(main, "Filters", layout="horizontal", gap=8, cross="center")
        self.pill(filters, "All (3)", bg="accent/primary", fg="accent/on", size=12, pad=(6, 14))
        self.pill(filters, "PlayStation 2 (3)", bg="bg/surface", fg="text/secondary", stroke="border/subtle", size=12, pad=(6, 14))
        self.pill(filters, "Ready to Play (2)", bg="bg/surface", fg="text/secondary", stroke="border/subtle", size=12, pad=(6, 14))

        # 3 Game Cards Grid
        grid = self.frame(main, "Game Grid", layout="horizontal", gap=20, sh="fill")
        games = [
            ("Game Title 01", "SLUS-00001", "Ready to Play", "status/ok", "status/ok-soft", "60 FPS  •  16:9 / 21:9", "cover/a1", True),
            ("Game Title 02", "SLUS-00002", "Ready to Play", "status/ok", "status/ok-soft", "60 FPS  •  16:9", "cover/a2", True),
            ("Game Title 03", "SLUS-00003", "Forging 66%", "accent/text", "accent/soft", "Building in background", "cover/a3", False),
        ]
        for title, serial, st_lbl, st_fg, st_bg, meta, cover_tok, ready in games:
            card = self.frame(
                grid, f"Card {title}", layout="vertical", gap=0, sh="fill",
                fill="bg/surface", radius=16, stroke="accent/border" if title == "Game Title 01" else "border/subtle",
                sw=2 if title == "Game Title 01" else 1, clip=True,
            )
            # Minimal geometric cover art placeholder
            cover = self.frame(
                card, "Cover", layout="vertical", gap=8, pad=20, h=190, sh="fill", sv="fixed",
                fill=cover_tok, align="space-between",
            )
            ctop = self.frame(cover, "CTop", layout="horizontal", sh="fill", align="space-between", cross="center")
            self.pill(ctop, "PS2", bg="bg/surface", fg="text/primary", stroke="border/subtle", size=11, pad=(3, 9))
            self.pill(ctop, st_lbl, bg=st_bg, fg=st_fg, size=11, pad=(3, 9))

            cbot = self.frame(cover, "CBot", layout="vertical", gap=2)
            self.text(cbot, serial, size=11, weight="Semi Bold", color="accent/text", mono=True, lh=15)
            self.text(cbot, title, size=20, weight="Bold", color="text/primary", lh=26)

            # Card body
            cbody = self.frame(card, "CBody", layout="vertical", gap=14, pad=20, sh="fill")
            self.text(cbody, meta, size=13, weight="Medium", color="text/secondary", lh=18)
            self.text(cbody, "C:\\Games\\Reforgeon\\" + title.replace(" ", "") + "\\", size=11, weight="Regular", color="text/muted", mono=True, lh=16)

            actions = self.frame(cbody, "Actions", layout="horizontal", gap=10, sh="fill")
            if ready:
                self.button(actions, "Play", variant="primary", h=40, pad_x=20, full_w=True)
                self.button(actions, "Folder", variant="secondary", h=40, pad_x=14)
            else:
                self.button(actions, "View Progress", variant="secondary", h=40, pad_x=16, full_w=True)

        # Bottom compact featured detail strip
        strip = self.frame(
            main, "Runtime Strip", layout="horizontal", gap=20, pad=(18, 24),
            sh="fill", fill="bg/surface", radius=14, stroke="border/subtle", sw=1,
            align="space-between", cross="center",
        )
        sl = self.frame(strip, "SL", layout="vertical", gap=4)
        self.text(sl, "Selected: Game Title 01  —  Native Runtime Controls", size=14, weight="Semi Bold", color="text/primary", lh=20)
        self.text(sl, "60 FPS frame pacing • 10 aspect ratios (16:9, 21:9, 32:9, 16:10, 4:3, 5:4, 3:2...) • F10 HUD • F11 Fullscreen • F1 FPS",
                  size=12, weight="Regular", color="text/secondary", lh=18)
        self.button(strip, "Open Settings", variant="secondary", h=38, pad_x=16)

        return root


def main():
    os.makedirs(DESIGN_DIR, exist_ok=True)
    os.makedirs(BRAND_LOCAL, exist_ok=True)
    for fn in ("logo-light.png", "logo-dark.png"):
        shutil.copyfile(os.path.join(BRAND_SRC, fn), os.path.join(BRAND_LOCAL, fn))

    fig_path = os.path.join(DESIGN_DIR, "reforgeon-launcher.figcraft")
    screens = [
        ("01-forge-empty-dark", "forge_empty", "dark"),
        ("02-forge-empty-light", "forge_empty", "light"),
        ("03-forge-ready-dark", "forge_ready", "dark"),
        ("04-forge-building-dark", "forge_building", "dark"),
        ("05-library-dark", "library", "dark"),
        ("06-library-light", "library", "light"),
    ]

    with FigCraft(roots=(DESIGN_DIR,)) as fc:
        d = ForgeDesign(fc)
        d.setup_variables()
        d.rc("page.rename", {"name": "Launcher Screens"})
        for idx, (sname, kind, mode) in enumerate(screens):
            x = idx * (W + 120)
            if kind == "forge_empty":
                d.screen_forge_empty(sname, mode, x)
            elif kind == "forge_ready":
                d.screen_forge_ready(sname, mode, x)
            elif kind == "forge_building":
                d.screen_forge_building(sname, mode, x)
            elif kind == "library":
                d.screen_library(sname, mode, x)
        fc.call_tool("save_file", {"path": fig_path})
        print("Saved:", fig_path)

    exported = export_png(fig_path, "Launcher Screens", DESIGN_DIR, scale=1, roots=(DESIGN_DIR,))
    print("Exported:", exported)

    shutil.rmtree(BRAND_LOCAL, ignore_errors=True)


if __name__ == "__main__":
    main()
