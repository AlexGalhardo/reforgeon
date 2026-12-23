# FigCraft: assessment for GUI design

Sources: `storytold/figcraft` @ main `b86fffdbfde438a3e157d9422c9c514204e741a7` and its site, consulted 2026-11-28. Nothing was cloned, installed or run. Licence statements are inferences, not legal advice.

Evidence classes: verified fact / developer claim / inference / hypothesis.

## Summary

- FigCraft is real: an open-source, clean-room, pure-Rust interface design and prototyping app (verified fact; high).
- It is a Figma-like editor, not a UI toolkit; no export to the launcher toolkit considered then was found (high).
- Licence: README and LICENSE files say MIT OR Apache-2.0; the GitHub API reports Apache-2.0 only (verified fact; open discrepancy). Update 2026-11-28: the repository root holds `LICENSE-MIT` and `LICENSE-APACHE`, and its README says "dual-licensed under MIT or Apache-2.0, at your option" (<https://raw.githubusercontent.com/storytold/figcraft/HEAD/LICENSE-MIT>, <https://raw.githubusercontent.com/storytold/figcraft/HEAD/LICENSE-APACHE>). The licence is MIT OR Apache-2.0; the file text, not the API value, is taken as the licence statement.
- Maturity: alpha, 7 weeks old (created 2026-10-09), v0.18.1 on 2026-11-12, 310 open issues; stability and longevity unknown (verified fact; high).
- Real headless CLI (`render|export|run|commands|mcp`) and an MCP server over stdio (verified in README and docs).
- Exports PNG/JPG/WebP/SVG/PDF, Android VD XML, `.fig`, `.penpot`; Dev Mode code generation for CSS/HTML/React/Vue/Leptos/SwiftUI/Compose/ArkUI/Flutter (CLI formats verified; editor features are developer claims).
- Privacy: offline by default, but Share > Online uploads the file to `collab.craftapps.dev`, not end-to-end encrypted; never use it for private material.
- For a later GUI-design gate: an optional headless mockup tool exporting SVG/PNG for review (inference); not a dependency.

## 1. What it is

- Claim: FigCraft exists and is a Rust interface-design app.
  Class: verified fact | Confidence: high
  Source: <https://github.com/storytold/figcraft> @ main `b86fffdbfde438a3e157d9422c9c514204e741a7`; <https://getartcraft.com/apps/figcraft>; consulted 2026-11-28
  Evidence: description "interface design and prototyping; an open-source, clean-room reimplementation of collaborative design workflows in pure Rust". Created 2026-10-09, pushed 2026-11-28, 5.5k stars, 310 open issues, not archived. Releases v0.18.1 (2026-11-12), v0.18.0, v0.17.0 (2026-11-09), v0.16.0, v0.15.1 (2026-11-05): very fast cadence. Self-declared status: "early alpha ... about 49% of the way to replacing proprietary tools, by our own estimate" (developer claim).
  Limits: very young project (7 weeks); stability and longevity unknown.

- Do not confuse with similarly named Figma plugins. README images link to a `storytold/vectorcraft` brand folder (same organisation, ArtCraft family).

## 2. Licence

- Claim: MIT OR Apache-2.0.
  Class: verified fact (README badge and `LICENSE-MIT` / `LICENSE-APACHE`) | Confidence: medium
  Source: repository files @ `b86fffd`
  Evidence: the GitHub API reports Apache-2.0 only; the site does not name a licence.
  Limits: unresolved discrepancy. Both options are permissive.
  Update 2026-11-28: settled by the licence files named in the summary; both `LICENSE-MIT` ("Copyright (c) 2026 ArtCraft Team and the FigCraft contributors") and `LICENSE-APACHE` exist in the repository. The text above is the record of what was believed before.

## 3. Maturity, platforms, formats

- Platforms (developer claim, README): macOS (universal, signed/notarised), Windows x64/ARM64, Linux (AppImage/deb/rpm/Flatpak/Arch/tar), FreeBSD, Web (wasm).
- File format: `.figcraft` archive; opens `.fig` best effort; imports REST-API file JSON; `.fig` and `.penpot` export are experimental ("from public format notes").
- CLI (verified, README and `docs/cli.md`): `figcraft-cli render|export|run|commands|mcp`; export formats `png|jpg|svg|webp|pdf|xml|fig|penpot`, `--scale`, `--node`. `xml` is Android Vector Drawable.
- MCP (verified, `docs/mcp.md`): newline-delimited JSON-RPC over stdio, protocol 2025-06-18; headless (`figcraft-cli mcp`, CPU renderer) or attached to the running app (`--attach <port>`, loopback-only control channel). Read/write roots confine file access (`--automation-read-root`, `--automation-write-root`). 32 MiB inbound line cap. The README claims 400+ commands from one registry (developer claim).
- Features claimed (README): frames, auto layout (wrap, grid), components/variants, variables with modes/aliases (colour/number/string/boolean), styles, prototyping, Dev Mode code generation, measurements, annotations, sandboxed WASM plugins, live sessions with a self-hosted server, AccessKit.

## 4. Tokens, variables, auto layout

| Topic | What the notes say | Class |
| --- | --- | --- |
| Variables / tokens | Exist inside the app (modes, aliases); the `.penpot` export carries tokens | developer claim (app); `.penpot` carries tokens: verified fact in the notes |
| JSON token export | Not found in the CLI docs read; the `docs/mcp.md` command list was not read in full | not verified |
| Auto layout | Frames, auto layout with wrap and grid | developer claim |
| Export to the launcher toolkit considered then | No generator found | verified fact (absence in search); medium confidence |

## 5. Privacy

- Offline, no account, no telemetry (developer claim).
- Share > Online uploads the file to `collab.craftapps.dev` by default, not end-to-end encrypted (developer claim, README). Treat sharing as off; never use it for anything private.

## 6. Risks

| Risk | Detail | Class |
| --- | --- | --- |
| Young project | 7 weeks, alpha, 310 open issues, experimental export formats | verified fact |
| Longevity | Single organisation/maintainer dependency | inference |
| Leak via sharing | Default Share upload to the vendor's server | developer claim |
| No direct bridge to UI code | Components must be hand-written from the mock-ups | inference |
| Licence ambiguity | MIT OR Apache-2.0 vs Apache-2.0 | verified fact (discrepancy) |
| CLI/MCP stability | Very fast release cadence; commands may change | inference |

## 7. Fit for the GUI-design gate

- Claim: an AI agent can build and render mockups headlessly and export SVG/PNG for review.
  Class: inference | Confidence: medium
  Source: <https://github.com/storytold/figcraft> `docs/cli.md`, `docs/mcp.md` @ `b86fffd`, consulted 2026-11-28
  Evidence: headless CLI and stdio MCP verified in the docs.
  Limits: nothing was run; there is no bridge to UI code, which has to be hand-written; a FigCraft `.fig` export might be importable into Figma, untested.
- Conclusion (inference): usable as an optional headless mockup tool; do not adopt it as a project dependency or source of truth for the GUI until a hands-on trial. See `security.md`.

## Open inconsistencies

- Licence: README and `LICENSE-*` say MIT OR Apache-2.0; the GitHub API says Apache-2.0 only; the site names no licence.
- The README claims "400+ commands"; the `docs/mcp.md` list was not read in full, so the number is unconfirmed.
- 5.5k stars on a 7-week-old project was not investigated (popularity metrics are unreliable).

## Not verified

- JSON/token export via commands (`docs/mcp.md` list not read in full).
- Project longevity.
- Apache vs MIT-OR-Apache-2.0 duality.
- Whether a FigCraft `.fig` export imports into Figma.
- Any real run of the CLI/MCP; platforms and features listed are README claims.
