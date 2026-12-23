# Credits

## Summary

REFORGEON was made with the help of many open source projects. This file names each one that the project used, studied or built on, says who wrote it, where it lives, under which licence it is published, and how this project used it.

- Credits are added to the required notices, never in place of them. The legal notices and licence texts that must travel with the software stay in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md), in [`LICENSE.md`](LICENSE.md) and in the licence files next to the code. Nothing here weakens, shortens or replaces them.
- Listing a project here does not mean that its authors know about, support or endorse REFORGEON.
- A statement about how a project was used is made only when a file in this repository, or in the engine fork, records it. The "Record" column names that file. Where no file says how a project was used, the entry says "use not recorded".
- Licence identifiers follow [SPDX](https://spdx.org/licenses/). The authors column repeats the copyright line of the project's own licence or source headers. Where a licence names no holder, the entry says so.
- This is not legal advice. Compatibility statements are engineering notes, as in [`docs/references.md`](docs/references.md).

Basis of this draft: the tracked files of `release/v0.6.0` at commit `113c4ea`, the engine fork branch `reforge/attribution`, and the licence file of each upstream repository, read on 2026-11-28. Reference sources that are kept outside the repository (the local `references/` folder) were not read for this file.

The six categories:

1. Code included, adapted or forked.
2. Linked dependencies.
3. Tools run as a separate process, or downloaded on the user's machine.
4. Test oracles and test fixtures.
5. Reference or research only. No code was copied.
6. Design and site inspiration.

Section 7 lists projects that were only considered. Section 8 lists open points.

## 1. Code included, adapted or forked

### 1.1 Fonts bundled in the desktop application

The two fonts are embedded in `reforgeon-app` unmodified. Their licence files are in `crates/reforgeon-app/ui/fonts/` and the full texts are in `THIRD_PARTY_NOTICES.md`.

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| Inter 4.1 | Copyright (c) 2016 The Inter Project Authors | <https://github.com/rsms/inter> | OFL-1.1 | Regular, Medium and SemiBold are bundled in the desktop application binary | `THIRD_PARTY_NOTICES.md` (sections "Distributed with the desktop application" and "Bundled fonts"), `crates/reforgeon-app/ui/fonts/Inter-LICENSE.txt` |
| Liberation Mono 2.1.5 | Digitized data copyright (c) 2010 Google Corporation with Reserved Font Arimo, Tinos and Cousine; copyright (c) 2012 Red Hat, Inc. with Reserved Font Name Liberation | <https://github.com/liberationfonts/liberation-fonts> | OFL-1.1 | Regular is bundled in the desktop application binary | `THIRD_PARTY_NOTICES.md`, `crates/reforgeon-app/ui/fonts/Liberation-LICENSE.txt` |

### 1.2 Installer runtime

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| Inno Setup 7.1.1 | Copyright (C) 1997-2026 Jordan Russell; portions copyright (C) 2000-2026 Martijn Laan | <https://github.com/jrsoftware/issrc> | Inno Setup License (its own text; it has no SPDX identifier) | The per-user installer is compiled with it, and the compiled installer contains Inno Setup's setup and uninstall code. The compiler is downloaded on the build runner only, pinned by size and SHA-256, and is not redistributed. The portable archive does not contain it | `THIRD_PARTY_NOTICES.md` (section "Installer runtime (Inno Setup)"), `tools/release/installer/inno-pin.toml`, `docs/release/installer.md`, `docs/adrs/0011-distribution-and-updates.md` |

### 1.3 The project website

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| Stuarty documentation site | Copyright (c) 2026 Alex Galhardo | <https://github.com/AlexGalhardo/stuarty> | MIT | The site header, mobile menu, sidebar, theme toggle, table of contents, search dialog, base layout and a few helpers under `site/` were copied and adapted. Each such file starts with the comment "Adapted from stuarty/site (MIT, same author)". The changelog page adapts the layout of Stuarty's changelog page (a release index on the left, the releases on the right), and the idea of rendering the repository changelog at build time (`site/src/pages/changelog.astro`, `site/src/lib/changelog.ts`); the parser itself was written for this project. The author of Stuarty is the maintainer of this project. The MDX pipeline, scenes and generated references were not copied | `docs/plans/022-website.md` (section 6.2), header comments of `site/src/components/*.tsx`, `site/src/layouts/Base.astro`, `site/src/lib/*.ts`, `site/src/pages/docs/[...slug].astro` and `site/src/pages/changelog.astro` |

## 2. Linked dependencies

Every crate in the release dependency graph is listed, with its licence, in the table of [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). The licence and copyright files that each crate ships are collected into `THIRD_PARTY_LICENSES.txt` by `tools/release/gen_licenses.py`, and every component is listed in `SBOM.cdx.json`. Both files are part of the release archive. This section names only the main ones.

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| GPUI Kit (`gpui-kit` 1.0.0) | See the licence files of its crates | crates.io | Apache-2.0 | The user interface toolkit of `reforgeon-app` | `docs/adrs/0020-launcher-ui-in-gpui-kit.md`, `crates/reforgeon-app/Cargo.toml`, `THIRD_PARTY_NOTICES.md` |
| chd (crate) 0.4.0 | Copyright (c) 2022 Ronny Chan | <https://github.com/SnowflakePowered/chd-rs> | BSD-3-Clause | CHD disc image reading in `reforgeon-disc` | `crates/reforgeon-disc/Cargo.toml`, `THIRD_PARTY_NOTICES.md` |
| sha2 (crate) 0.11.2 | Copyright (c) 2016-2026 The RustCrypto Project Developers; copyright (c) 2016 Artyom Pavlov | <https://github.com/RustCrypto/hashes> | MIT OR Apache-2.0 | SHA-256 of disc images, pinned archives and files | `crates/*/Cargo.toml`, `THIRD_PARTY_NOTICES.md` |
| serde 1.0.229 and serde_json 1.0.154 | No holder named in the licence files | <https://github.com/serde-rs/serde>, <https://github.com/serde-rs/json> | MIT OR Apache-2.0 | Data files, JSON output of the command line | `crates/*/Cargo.toml`, `THIRD_PARTY_NOTICES.md` |
| toml (crate) 1.2.3 | Copyright (c) Individual contributors | <https://github.com/toml-rs/toml> | MIT OR Apache-2.0 | Configuration files | `crates/reforgeon-core/Cargo.toml`, `THIRD_PARTY_NOTICES.md` |
| ulid (crate) 3.0.0 | Copyright (c) 2017 Dylan Hart | <https://github.com/dylanhart/ulid-rs> | MIT | Job identifiers in `reforgeon-core` | `crates/reforgeon-core/Cargo.toml`, `THIRD_PARTY_NOTICES.md` |
| proptest 1.12.0 | Copyright (c) 2026 FullContact, Inc | <https://github.com/proptest-rs/proptest> | MIT OR Apache-2.0 | Property-based tests (a development dependency of the GH3 extension; the dependency rules allow it for tests only) | `extensions/gh3/Cargo.toml`, `.agents/rules/dependencies.md` |
| tempfile 3.27.0 | Copyright (c) 2015 Steven Allen | <https://github.com/Stebalien/tempfile> | MIT OR Apache-2.0 | Temporary directories in tests (development dependency) | `crates/reforgeon-cli/Cargo.toml`, `extensions/gh3/Cargo.toml` |

The website is built from the npm packages below. They are bundled into the published site, except TypeScript, which is a development tool. The full licence texts of everything that ships in the site, copied from the installed packages, are published at `licenses/third-party-licenses.txt` on the site and linked from its legal page. A build step (`site/scripts/licenses.ts`) generates that file from the files that the build puts in `dist/`, and fails the build when a shipped package has no licence text.

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| Astro 7.4.13 | Copyright (c) 2021 Fred K. Schott (the licence file of the package also carries notices of Svelte Kit and Vite contributors) | <https://github.com/withastro/astro> | MIT | Static site generator. Its island runtime is written into the pages, and its React renderer package ships in the client script | `site/package.json`, `docs/plans/022-website.md` |
| React 19.3.1 (with react-dom 19.3.1, scheduler 0.28.0 and use-sync-external-store 1.7.0) | Copyright (c) Meta Platforms, Inc. and affiliates | <https://github.com/facebook/react> | MIT | Interactive parts of the site (header, menu, search) | `site/package.json` |
| Tailwind CSS 4.3.5 | Copyright (c) Tailwind Labs, Inc. | <https://github.com/tailwindlabs/tailwindcss> | MIT | Styling | `site/package.json` |
| Base UI 1.9.0 (with @base-ui/utils 0.5.0) | Copyright (c) 2019 Material-UI SAS | <https://github.com/mui/base-ui> | MIT | Dialog and collapsible primitives | `site/package.json` |
| Floating UI utils 0.2.12 | Copyright (c) 2021-present Floating UI contributors | <https://github.com/floating-ui/floating-ui> | MIT | A dependency of Base UI that ships in the sidebar script | `site/scripts/licenses.ts` output (`dist/licenses/shipped-packages.json`) |
| Shiki themes 4.6.0 (@shikijs/themes) | Copyright (c) 2021 Pine Wu; copyright (c) 2023 Anthony Fu | <https://github.com/shikijs/shiki> | MIT | The colours of the github-light and github-dark code themes, which are written into the code blocks of the documentation pages. See section 8.1 about the origin of the colours | `site/astro.config.mjs` |
| Lucide 1.83.0 | Copyright (c) 2026 Lucide Icons and Contributors; the licence file also carries Copyright (c) 2013-present Cole Bemis | <https://github.com/lucide-icons/lucide> | ISC | Icons | `site/package.json` |
| Fontsource Inter 5.3.0 | Copyright (c) 2024 Ayuhito (packaging); the font itself is Inter, see section 1.1 | <https://github.com/fontsource/fontsource> | MIT (packaging); OFL-1.1 (Inter) | Self-hosted Inter font files for the site | `site/package.json`, `site/src/layouts/Base.astro` |
| TypeScript 6.0.3 | Microsoft Corporation | <https://github.com/microsoft/TypeScript> | Apache-2.0 | Type checking (development only) | `site/package.json` |

## 3. Tools run as a separate process, or downloaded on the user's machine

None of these is part of a release archive, and none is downloaded on the user's machine by the program.

### 3.1 Development and release tools

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| Ghidra and the Emotion Engine extension (ghidra-emotionengine-reloaded) | Ghidra: no holder in the first lines of its licence file. Extension: none stated in the first lines | <https://github.com/NationalSecurityAgency/ghidra>, <https://github.com/chaoticgd/ghidra-emotionengine-reloaded> | Apache-2.0 (both) | The rules require headless Ghidra, installed locally by a contributor, for metadata-only analysis. Ghidra is never part of the product. Whether it was run is not recorded | `.agents/rules/reverse-engineering.md`, `docs/sdds/020-analysis.md`, `THIRD_PARTY_NOTICES.md` (section "Not distributed"). Use not recorded |
| FigCraft 0.18.1 | Copyright (c) 2026 ArtCraft Team and the FigCraft contributors | <https://github.com/storytold/figcraft> | MIT OR Apache-2.0 | Drove the design systems and launcher screens through its MCP server and exported PNG files. The `.figcraft` files stay outside the repository | `docs/design/README.md`, `docs/research/figcraft.md` |
| cargo-deny and cargo-deny-action | Copyright (c) 2019 Embark Studios | <https://github.com/EmbarkStudios/cargo-deny>, <https://github.com/EmbarkStudios/cargo-deny-action> | MIT OR Apache-2.0 | Dependency licence and advisory checks in CI | `.github/workflows/deny.yml`, `deny.toml` |
| markdownlint-cli2 and its GitHub Action | Copyright (c) David Anson | <https://github.com/DavidAnson/markdownlint-cli2>, <https://github.com/DavidAnson/markdownlint-cli2-action> | MIT | Markdown lint in CI and for the documentation | `.github/workflows/ci.yml`, `.markdownlint.jsonc` |
| rust-cache (GitHub Action) | The licence file is the LGPL-3.0 text; no holder in its first lines | <https://github.com/Swatinem/rust-cache> | LGPL-3.0 | Build cache in CI; run on the CI runner and not distributed | `.github/workflows/ci.yml` |
| actions/checkout, configure-pages, upload-pages-artifact, deploy-pages, upload-artifact, download-artifact, attest-build-provenance | Copyright GitHub, Inc. and contributors | <https://github.com/actions> | MIT | CI, release and Pages workflows, each pinned by commit SHA | `.github/workflows/*.yml`, `docs/adrs/0011-distribution-and-updates.md` |
| action-semantic-pull-request | Copyright (c) 2020 Contributors | <https://github.com/amannn/action-semantic-pull-request> | MIT | Pull request title check | `.github/workflows/pr-title.yml` |
| setup-bun | Copyright (c) 2022 Jozef Steinhübl | <https://github.com/oven-sh/setup-bun> | MIT | Installs Bun in the website workflows | `.github/workflows/pages.yml`, `.github/workflows/site.yml` |
| Bun | Bun itself is MIT; it statically links JavaScriptCore (LGPL-2) | <https://github.com/oven-sh/bun> | MIT | Package manager and script runner of the website build | `site/package.json` |
| Lighthouse 12 | Google (Apache-2.0 licence file; no holder in its first lines) | <https://github.com/GoogleChrome/lighthouse> | Apache-2.0 | Measured the website's performance, accessibility and SEO | `docs/plans/022-website.md` |
| minisign | Copyright (c) 2015-2026 Frank Denis | <https://github.com/jedisct1/minisign> | ISC | Planned signer of the update manifest. The key format is checked by a release script. No signing with it is recorded and the verifier crate `minisign-verify` (MIT) is not in `Cargo.lock` at this commit | `docs/adrs/0012-launcher-auto-update.md`, `tools/release/check_update_key.py` |

## 4. Test oracles and test fixtures

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| PCSX2 | Copyright 2002-2026 PCSX2 Dev Team (SPDX header of its source files; its `COPYING.GPLv3` is the licence text) | <https://github.com/PCSX2/pcsx2> | GPL-3.0-or-later (source file headers); GitHub reports GPL-3.0 | The reference emulator for differential testing, run only as a separate, separately installed program. So far the project has a read-only client for its PINE protocol (`reforgeon-oracle`), written from the public protocol description and tested against an in-process fake server. No emulator is started by the tests, and a real run is not recorded. The repository sources were read in a sparse checkout kept outside the repository for test, oracle and audit work, and its `GameIndex.yaml` data was read for the compatibility matrix. No PCSX2 code is copied, linked or ported | `docs/adrs/0001-project-license.md`, `docs/plans/014-oracle-and-differential-harness.md`, `crates/reforgeon-oracle/src/transport.rs`, `docs/research/emulators.md`, `docs/research/game-compatibility.md`, `docs/references.md` |
| ps2autotests | Copyright (c) 2014, ps2autotests project contributors | <https://github.com/unknownbrackets/ps2autotests> | ISC | Chosen in research as the redistributable set of fixtures with expected outputs, to be used after a licence check of the per-file notices. It was acquired for study. Its use as fixtures in this repository is not recorded | `docs/references.md`, `docs/research/emulators.md`. Use not recorded |
| ps2sdk, ps2toolchain and ps2dev | ps2sdk: no holder in the first lines of its licence file. ps2toolchain: Copyright (c) 2019, ps2dev members. ps2dev: Copyright (c) 2020 PS2 Homebrew Development | <https://github.com/ps2dev/ps2sdk>, <https://github.com/ps2dev/ps2toolchain>, <https://github.com/ps2dev/ps2dev> | ps2sdk: AFL-2.0. ps2toolchain: BSD-2-Clause. ps2dev: MIT | Named as the way to build the project's own test programs, to be kept as separate artefacts with their own notice. No such fixture is recorded in the repository. For ps2sdk as a reference see section 5 | `docs/adrs/0001-project-license.md`, `docs/research/emulators.md`. Use not recorded |

## 5. Reference or research only

No code was copied from these projects, unless the entry says otherwise. The licence column matters mostly for the rule in ADR-0001: copyleft sources may be read only for test, oracle and audit work, and what that work produces is observations of behaviour.

| Project | Authors or holder (per its licence) | Upstream | Licence | What was learned or used | Record |
| --- | --- | --- | --- | --- | --- |
| PINE protocol draft | Copyright (c) 2020 Gauvain "GovanifY" Roussel-Tarbouriech | <https://github.com/GovanifY/pine> | MIT | The wire format, opcodes and endpoint rules of PCSX2's IPC, implemented in `reforgeon-oracle` from the public specification. No third-party code was read | `crates/reforgeon-oracle/src/wire.rs`, `crates/reforgeon-oracle/src/transport.rs` |
| pine-ipc-rs (crate 1.0.2) | Copyright (c) 2024 triph | <https://github.com/entriphy/pine-ipc-rs> | MIT | Its public command enum was used only to settle a numbering error in the draft above. No code was read | `crates/reforgeon-oracle/src/wire.rs` |
| ps2sdk | No holder in the first lines of its licence file | <https://github.com/ps2dev/ps2sdk> | AFL-2.0 | The public layout of IOP modules (`.iopmod`) was used for module inspection. No SDK code was read or copied | `crates/reforgeon-analysis/src/iop.rs`, `docs/references.md` |
| ps2-native-recomp | Copyright (c) 2026 Samir Nuri; Copyright (c) 2026 exoteric33 | <https://github.com/exoteric33/ps2-native-recomp> | MIT | Releases published before 2026-12-22 downloaded a fork of it and ran it as a separate process. It was removed then (ADR-0021); no code of it is in the repository now. The notices for the material it carries are in the fork's own `THIRD_PARTY_NOTICES.md` | `docs/adrs/0003-engine-fork-in-cpp.md`, `docs/adrs/0021-agpl-licence-and-own-rust-engine.md`, `docs/engine/pin-record.md`, `docs/research/spike-s1.md` |
| ps2-web-recomp | Copyright (c) 2026 Samir Nuri | <https://github.com/snuri00/ps2-web-recomp> | MIT | The ancestor of that fork, and a design reference of this project. No code was taken from it directly | `docs/references.md` |
| N64Recomp | Copyright (c) 2024 Wiseguy | <https://github.com/N64Recomp/N64Recomp> | MIT | Design reference: function-per-symbol code emission, lookup table for indirect calls, overlay and patch model | `docs/references.md`, `docs/research/compiler-architecture.md` |
| XenonRecomp | Copyright (c) 2025 hedge-dev and contributors | <https://github.com/hedge-dev/XenonRecomp> | MIT | Design reference: jump-table detection, hash dispatch, output splitting | `docs/references.md`, `docs/research/compiler-architecture.md` |
| kirikae | Copyright (c) 2026 The Kirikae authors | <https://github.com/Cor3Duo/kirikae> | MIT OR Apache-2.0 (the repository has both licence files) | Design reference for a Rust recompiler with an interpreter fallback (spike S2) | `docs/references.md`, `docs/research/compiler-architecture.md` |
| PS2e | Copyright 2026 yuinshielAs | <https://github.com/yuias/PS2e> | MIT | Read as a Rust emulator; kept as a candidate secondary oracle, not used | `docs/references.md`, `docs/research/emulators.md` |
| iris | Copyright (c) 2025 Allkern/Lisandro Alarcon | <https://github.com/allkern/iris> | MIT | Listed as a reference and candidate secondary oracle; use beyond the listing is not recorded | `docs/research/emulators.md`. Use not recorded |
| google/skills (`migrate-to-rust`) | Google (Apache-2.0 licence file; no holder in its first lines) | <https://github.com/google/skills> | Apache-2.0 | Methodology only. Ideas were adapted and nothing was executed | `docs/references.md`, `docs/research/testing.md` |
| PS2Recomp | The licence file is the GPL-3.0 text; no holder in its first lines | <https://github.com/ran-j/PS2Recomp> | GPL-3.0 | Restricted reading of the analyzer, decoder, runtime and per-game model, for test, oracle and audit work. No code was reused | `docs/references.md`, `docs/adrs/0001-project-license.md`, `CONTRIBUTING.md` |
| paraLLEl-GS | No holder named at the usual licence file names | <https://github.com/Arntzen-Software/parallel-gs> | LGPL-3.0 (GitHub reports this; no licence file found at the usual names; not confirmed) | Candidate GS renderer for later evaluation. Not a dependency | `docs/references.md`, `docs/research/ps2-hardware.md` |
| gh3-decomp | The licence file is the AGPL-3.0 text | <https://github.com/Ketbome/gh3-decomp> | AGPL-3.0 | Restricted reading about the Guitar Hero III title: function names and structure were surveyed. Legal review is required before any use of even its symbol names. The extension's readers are written from the project's own record of community formats, and the decompilation is not read, ported or linked | `docs/references.md`, `docs/research/guitar-hero.md`, `docs/research/gh3-chart-formats.md` (section 5) |
| GHClassic | The licence file is the GPL-3.0 text | <https://github.com/noahbaxter/GHClassic> | GPL-3.0 | Restricted reading as a precedent for a rhythm-game recompilation. No reuse | `docs/references.md`, `docs/research/guitar-hero.md` |
| GH-Toolkit-NET, Honeycomb-GUI, FastGH3 | The licence files are the GPL-3.0 text (the first two) and the AGPL-3.0 text (FastGH3) | <https://github.com/AddyMills/GH-Toolkit-NET>, <https://github.com/AddyMills/Honeycomb-GUI>, <https://github.com/donnaken15/FastGH3> | GPL-3.0, GPL-3.0, AGPL-3.0 | Surveyed only as the existing community workflow for Guitar Hero custom songs. Not read, ported or linked | `docs/research/guitar-hero.md`, `docs/research/gh3-chart-formats.md` |
| audio2chart, chartgen | audio2chart: no licence file found. chartgen: Copyright (c) 2026 Ernest Sarna | <https://github.com/3podi/audio2chart>, <https://github.com/ErnestSarna/chartgen> | audio2chart: none found (not confirmed). chartgen: MIT | Listed in the Guitar Hero survey. Use beyond the listing is not recorded | `docs/research/guitar-hero.md`. Use not recorded |
| DobieStation | The licence file is the GPL-3.0 text | <https://github.com/PSI-Rockin/DobieStation> | GPL-3.0 | Reading material only; discarded as a dependency | `docs/references.md`, `docs/research/emulators.md` |
| PS2BiosRebuild | Copyright (C) 2026 yuinshielAs | <https://github.com/yuias/PS2BiosRebuild> | 0BSD (its licence text is the permission-only ISC wording; the tracked research says 0BSD; not confirmed as an SPDX match) | Surveyed and not adopted without legal review | `docs/research/emulators.md` |
| QEMU | The licence file describes the GPL-2.0-or-later distribution | <https://github.com/qemu/qemu> | GPL-2.0-or-later | Its R5900 decoder and tests were noted for reading and cross-checking only. No GPL code copied | `docs/research/emulators.md` |
| ps2tek | No licence file found | <https://github.com/PSI-Rockin/ps2tek>, <https://psi-rockin.github.io/ps2tek/> | None stated (not confirmed) | Hardware documentation consulted online to understand the console. Not copied | `docs/references.md`, `docs/research/ps2-hardware.md`, `docs/research/licensing.md` |
| luisbraganca/ps2n, plaught-armor/ps-recomp, UnleashedRecomp, BT3-Recomp | The licence files are the GPL-3.0 text (ps2n, ps-recomp, UnleashedRecomp) and the GPL text (BT3-Recomp) | <https://github.com/luisbraganca/ps2n>, <https://github.com/plaught-armor/ps-recomp>, <https://github.com/hedge-dev/UnleashedRecomp>, <https://github.com/z3xox/BT3-Recomp> | GPL-3.0 (ps2n, ps-recomp, UnleashedRecomp); GPL (BT3-Recomp, version not read) | Named in the compiler research, or discarded or deferred. Not acquired and not read as source | `docs/research/compiler-architecture.md`, `docs/research/recompilers.md`, `docs/references.md` |
| morluto/rea | Copyright (c) 2026 morluto | <https://github.com/morluto/rea> | MIT | An MCP server and CLI that orchestrates reverse-engineering analysis. Assessed for its interface and privacy behaviour in the research. Not installed or run | `docs/research/reverse-engineering.md`, `docs/research/security.md` |
| GhidraMCP | No holder in the first lines of its licence file | <https://github.com/LaurieWired/GhidraMCP> | Apache-2.0 | A Ghidra plugin that exposes a local HTTP interface. Described in the security research for its network behaviour. Not adopted | `docs/research/security.md` |

## 6. Design and site inspiration

No code, text, image or asset was taken from these. Only the way they are organised or behave was studied.

| Project | Authors or holder (per its licence) | Upstream | Licence | What was studied | Record |
| --- | --- | --- | --- | --- | --- |
| gow-ascension.com.br | Not an open source project; no licence applies | <https://gow-ascension.com.br/> | Not applicable | The order of sections of a fan project landing page (hero with two buttons, a row of three cards, a short list of milestones, a footer notice). No text, image, game art or trademark was copied | `docs/plans/022-website.md` (section 6.3) |
| Playnite | Copyright (c) 2020 Josef Nemec | <https://github.com/JosefNemec/Playnite> | MIT | Desktop and fullscreen launcher modes | `docs/design/research.md` |
| RetroArch | The licence file is the GPL-3.0 text | <https://github.com/libretro/RetroArch> | GPL-3.0 | Launcher menu layouts (the Ozone interface), from its documentation | `docs/design/research.md` |
| RPCS3 | The licence file is the GPL-2.0 text | <https://github.com/RPCS3/rpcs3> | GPL-2.0 | Overlay and handheld interface behaviour, from READMEs and public pages; no code read | `docs/design/research.md`, `docs/plans/021-in-game-menu.md` |
| Ship of Harkinian and 2 Ship 2 Harkinian | Shipwright: no licence identified by GitHub. 2ship2harkinian: the licence file is the CC0 1.0 text | <https://github.com/HarbourMasters/Shipwright>, <https://github.com/HarbourMasters/2ship2harkinian> | Shipwright: not confirmed. 2ship2harkinian: CC0-1.0 as seen in the file (not confirmed for the code) | Key bindings and menu structure of the in-game menu, from READMEs | `docs/design/research.md`, `docs/plans/021-in-game-menu.md` |
| Zelda64Recomp and N64ModernRuntime | The licence files are the GPL-3.0 text | <https://github.com/Zelda64Recomp/Zelda64Recomp>, <https://github.com/N64Recomp/N64ModernRuntime> | GPL-3.0 | In-game configuration menu and launcher ideas, from READMEs | `docs/design/research.md`, `docs/plans/021-in-game-menu.md` |
| RT64 | Copyright (c) 2024 RT64 Contributors | <https://github.com/rt64/rt64> | MIT | Frame-rate and widescreen options, from its README | `docs/plans/021-in-game-menu.md` |
| libultraship | Copyright (c) 2022 kenix3 | <https://github.com/Kenix3/libultraship> | MIT | The library behind the Harkinian menus, from its README | `docs/plans/021-in-game-menu.md` |
| Perfect Dark port | Copyright (c) 2022 Ryan Dwyer | <https://github.com/fgsfdsfgs/perfect_dark> | MIT | Frame-rate cap behaviour, from its README | `docs/plans/021-in-game-menu.md`, `docs/design/research.md` |
| sm64ex and Render96ex | No licence file found by the usual names | <https://github.com/sm64pc/sm64ex>, <https://github.com/Render96/Render96ex> | Not confirmed | Options menu and remapping, from READMEs | `docs/plans/021-in-game-menu.md`, `docs/design/research.md` |
| MangoHud | Copyright (c) 2020 flightlessmango | <https://github.com/flightlessmango/MangoHud> | MIT | Overlay vocabulary: FPS-only mode, frame-time graph, opacity, frame limit | `docs/plans/021-in-game-menu.md`, `docs/design/research.md` |
| Dear ImGui and RmlUi | Dear ImGui: Copyright (c) 2014-2026 Omar Cornut. RmlUi: Copyright (c) 2008-2014 CodePoint Ltd, Shift Technology Ltd, and contributors | <https://github.com/ocornut/imgui>, <https://github.com/mikke89/RmlUi> | MIT (both) | Named in the in-game menu survey as the toolkits other ports use. Not used by this project | `docs/plans/021-in-game-menu.md` |
| AMD FidelityFX FSR 1 | Copyright (c) 2021 Advanced Micro Devices, Inc. | <https://github.com/GPUOpen-Effects/FidelityFX-FSR> | MIT | Its licence was read to decide whether FSR 1 can be considered for the in-game menu. Not used | `docs/plans/021-in-game-menu.md` |
| ES-DE, Pegasus Frontend, Heroic Games Launcher | ES-DE: no licence file found by the usual names. Pegasus: its licence text names the GPL version 3 or later. Heroic: the licence file is the GPL-3.0 text | <https://github.com/ES-DE/emulationstation-de>, <https://github.com/mmatyas/pegasus-frontend>, <https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher> | ES-DE: not confirmed. Pegasus: GPL-3.0-or-later. Heroic: GPL-3.0 | Launcher layouts and navigation, from public pages | `docs/design/research.md` |

Closed or proprietary products named in the same research (Steam, GOG Galaxy, LaunchBox, the DLSS and XeSS SDKs, and others) are not open source and are not credited here. They are listed in `docs/design/research.md` and `docs/plans/021-in-game-menu.md`.

### 6.1 Conventions and formats the project follows

| Project | Authors or holder (per its licence) | Upstream | Licence | How it was used | Record |
| --- | --- | --- | --- | --- | --- |
| Keep a Changelog | Copyright (c) 2014 Olivier Lacan | <https://github.com/olivierlacan/keep-a-changelog> | MIT | Format of `CHANGELOG.md`. | `.agents/rules/releases.md`, `CHANGELOG.md` |
| Semantic Versioning | Not confirmed from its repository | <https://semver.org/> | Not confirmed (the repository has no licence file) | Version numbers of releases and tags | `.agents/rules/releases.md` |
| Conventional Commits | Copyright (c) 2018 Conventional Changelog | <https://github.com/conventional-commits/conventionalcommits.org> | MIT | Commit message format | `.agents/rules/commits.md` |
| Shields.io | Copyright (c) 2026 Thaddée Tyl, Paul Melnikow, Pierre-Yves Bigourdan and contributors | <https://github.com/badges/shields> | MIT | Badge images shown in the README (static badges, loaded from the service) | `README.md` |

## 7. Considered and not used

These appear in the project's records only as options that were looked at or ruled out. No use is recorded.

| Project | Upstream | What the record says | Record |
| --- | --- | --- | --- |
| gfx-rs/wgpu, bytecodealliance/wasmtime (Cranelift), gimli-rs/object | <https://github.com/gfx-rs/wgpu>, <https://github.com/bytecodealliance/wasmtime>, <https://github.com/gimli-rs/object> | Possible future direct dependencies through crates.io. No source was acquired | `docs/references.md` |
| git-cliff, cargo-dist, release-plz, cargo-release, cargo-auditable, cargo-cyclonedx | various | Release tooling surveyed in research. cargo-cyclonedx was rejected for an own generator. Use not recorded for the others | `docs/research/release-engineering.md`, `docs/adrs/0011-distribution-and-updates.md` |
| rsign2 | <https://github.com/jedisct1/rsign2> | MIT. A fallback signer, an alternative only | `docs/adrs/0012-launcher-auto-update.md` |
| WiX Toolset, NSIS, MSIX | various | Installer builders reviewed and not used | `docs/adrs/0011-distribution-and-updates.md` |
| RustEE, ps2rs, AnyPS2 | not linked here | Rust or homebrew PS2 emulators found in the survey and discarded as negligible or unlicensed. Their licences were not checked for this file | `docs/references.md`, `docs/research/ps2-hardware.md`, `docs/research/emulators.md` |

## 8. Open points

### 8.1 Licences not confirmed

- paraLLEl-GS: GitHub reports LGPL-3.0, but no licence file was found at the usual names.
- ps2tek: no licence file found. Consulted online and not copied.
- Shipwright, sm64ex, Render96ex, ES-DE, audio2chart, Semantic Versioning: no licence file found by the usual names.
- The colours of the Shiki code themes: the package licence file names Pine Wu and Anthony Fu. The github-light and github-dark colours come from the GitHub themes that Shiki bundles. Where those themes originate, and under which licence, was not read for this file.
- PS2BiosRebuild: the SPDX identifier is not confirmed (the licence text is permission-only wording).

### 8.2 Uses not recorded

Ghidra and its Emotion Engine extension, ps2autotests as fixtures, ps2sdk-built test programs, iris, audio2chart and chartgen, the release tools surveyed only in research, and the PCSX2 oracle run against a real installation.

### 8.3 PCSX2 (decision pending)

No PCSX2 code is copied, linked or ported in this repository, and this file records only that. If any PCSX2 code is ever ported, the PCSX2 entry shall be rewritten as category 1 before that code is merged, with, for every ported file: the upstream path, the upstream commit, the copyright line of the file as it stands there, the SPDX identifier of the file, the path in this repository, what was ported, and what was changed.
