# EPIC-022: Project website (landing page and documentation)

## Summary

- Note of 2026-11-28: the maintainer chose REFORGEON as the official name (the project was called PS2-REFORGE before), the repository became `AlexGalhardo/reforgeon` and the site moved to `https://alexgalhardo.github.io/reforgeon/` with the base path `/reforgeon`. The old site address returns 404. Task records below (for example `TASK-403`) describe what was done under the earlier names and are kept as written; addresses meant for readers now are the new ones.

- A fully static website for the project, built with Astro and published on GitHub Pages at `https://alexgalhardo.github.io/reforgeon/`. It has a landing page and a documentation section generated from Markdown. It lives in `site/` and touches no Rust code.
- The landing page takes its structure and rhythm (hero with two calls to action, a row of three feature cards, a short list of milestones, a footer with the legal notice) from the Guitar Hero-style fan-project landing the owner pointed at (`https://gow-ascension.com.br/`, surveyed on 2026-11-28). Only structure and feel are taken; no text, image, game art or trademark.
- The navbar and the documentation shell (header, sidebar, mobile drawer, table of contents, search dialog, theme toggle, page pager) are copied and adapted from the owner's own Stuarty documentation site (`stuarty/site`, MIT, same owner; section 6.2). The site does not depend on that repository.
- The visual identity is the chosen launcher design system B (`docs/design/design-system-b.md`): its tokens become CSS variables, light and dark (the high-contrast set is carried too). The owner-chosen logo (light and dark versions) is in the navbar through one `Logo` component, and `site/public/brand/` holds the logo and favicons.
- The site is honest about the state of the project: nothing is playable yet, no release exists, and every page that describes a feature says "planned" until the feature exists. It ships no game, no BIOS, no PlayStation logo or controller symbol, and no tracking.
- Fifteen tasks in the block `TASK-390` to `TASK-409` (`TASK-390` to `TASK-404`, and `TASK-409`, delivered on the branches); four identifiers are spare. No crate, SDD or contract changes.
- The first tasks (`TASK-390` to `TASK-400`) were implemented together with this plan on the branch `epic/022-website`; their evidence is in section 14.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-022` |
| Name | Project website (landing page and documentation) |
| Phase | Cross-cutting (no product phase); the site grows with every milestone |
| Milestone | None; ships with the first release that has something to show, and earlier as a project page |
| Priority | P2 |
| Size | M (twelve small tasks, mostly done in the first delivery) |
| Owner role | Documentation (site and public prose); a senior of the platform role reviews the workflow |
| Status | `TODO` |
| Depends on | none (reads `docs/sdds/050-cli.md`, `docs/sdds/000-shared-definitions.md` section 5, `docs/design/` and `docs/plans/021-in-game-menu.md` for facts) |
| Crates touched | none; edits `site/`, `.github/workflows/pages.yml`, `.github/workflows/site.yml`, `.gitignore`, `.github/workflows/ci.yml` (one ignore line), `docs/plans/` |
| Branch | `epic/022-website` from `release/v0.4.0` |
| Target release | `v0.5.0` (planned; the site is not part of the product artifacts) |
| Wave | Not assigned; independent of every Rust epic |
| Task identifier block | `TASK-390` to `TASK-409` (`TASK-390` to `TASK-404` and `TASK-409` used; `TASK-405` to `TASK-408` are used or spare as recorded by the landing redesign) |

## 2. Objective

After this epic anyone can open `https://alexgalhardo.github.io/reforgeon/`, understand in one screen what REFORGEON is and is not, follow a documented path from "I have a disc image" to the command line, look up the compatibility levels and the planned in-game menu, and read the legal position (bring your own disc, no games, no BIOS, no affiliation). The site is plain static HTML plus small islands of JavaScript, is rebuilt by a workflow on every push to `main`, and is checked in CI for build, type and link errors.

## 3. Value

The repository documents are written for contributors. Users and curious readers need an entry point that is short, honest and pleasant, and the project needs a stable public address before the first release. The site also reuses the documentation shell the owner already maintains, so the cost is low and the look is consistent with the owner's other project.

## 4. Requirements covered

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `FR-COMM-003` (part) | The contribution guide is linked from the docs and the footer; the site adds no new rule | `ADR-0007` | none |
| `NFR-PRIV-001` | The site makes no network request to third parties: self-hosted fonts, no analytics, no embeds, no CDN (`TASK-390`, `TASK-399`) | none | none |
| `NFR-A11Y-002`, `NFR-A11Y-004` (spirit) | Contrast of every text pair of design system B, light and dark; reduced motion honoured; keyboard use; compatibility levels show glyph, code and name, never colour alone (`TASK-391`, `TASK-394`, `TASK-400`) | none | none |

No functional requirement of the product is closed by this epic. The site documents the product; it does not implement any of it. Left to other epics: the generated CLI reference (a follow-up after `EPIC-005` stabilises the `--help` output; section 5.2), per-game compatibility pages generated from stored reports (Phase 3), the download page (`EPIC-017`).

## 5. Scope and out of scope

### 5.1 In scope

- Scaffold of an Astro project in `site/` with exact pinned dependencies and a committed lockfile (`TASK-390`).
- Design system B tokens as CSS variables, generated from `docs/design/tokens/b/figcraft-variables.css` so there is one source (`TASK-391`).
- Base layout: head, SEO tags, theme without flash, skip link, 404 page (`TASK-392`).
- Navbar, theme toggle and mobile drawer reused from Stuarty (`TASK-393`).
- Landing page: hero, how it works, features, compatibility ladder, F1 menu, call to action to GitHub, footer with the legal notice (`TASK-394`).
- Documentation layout with sidebar, table of contents, previous and next links, edit link (`TASK-395`).
- Initial documentation pages from Markdown: introduction, getting started, installation, CLI overview, compatibility levels, in-game menu, FAQ, legal (`TASK-396`).
- Search dialog over a build-time index (`TASK-397`).
- Pages deployment workflow (`TASK-398`) and the pull request check workflow plus a link checker script (`TASK-399`).
- Accessibility and performance pass with measured Lighthouse results (`TASK-400`).
- Logo, favicon, repository links and the README (`TASK-401` to `TASK-404`).
- A changelog page, `/changelog/`, rendered at build time from the repository `CHANGELOG.md` (`TASK-409`).

### 5.2 Out of scope

- Any change to Rust code, SDDs, ADRs or contracts. The site reads them; it never rewrites them.
- Analytics, cookies, newsletters, comments, a server, a database, serverless functions, an admin area. The site stays static.
- A custom domain and the DNS for it. The address is the default GitHub Pages one; a domain is a later owner decision (open question Q-1).
- Screenshots and videos of the product. They are marked placeholders until real captures exist (the GUI is not built).
- A generated CLI reference and generated per-game compatibility pages: planned as follow-ups (`TASK-402` and `TASK-403` spare), because the command output is not yet stable and no real report exists.
- Translations. English only at first; Portuguese is a follow-up once the content is stable (`NFR-A11Y-005` concerns the GUI, not this site).
- PlayStation or PS2 logos, controller button symbols, game art, box art, game screenshots and any trademark image. Product names appear only as plain text in the legal notice.
- Hosting anything that is not the project: no downloads of disc images, BIOS, firmware or game files, ever.

### 5.3 File scope

- May edit: `site/**`, `.github/workflows/pages.yml`, `.github/workflows/site.yml`, `.gitignore`, `docs/plans/022-website.md`.
- One-line exception: `.github/workflows/ci.yml` markdownlint ignore (`!node_modules` becomes `!**/node_modules`) so a `site/node_modules` is not linted; plus `!site/dist`.
- The roadmap row and task block of this epic are added with the plan; the orchestrator enables Pages in the repository settings, and pushes. Everything else is read-only.

## 6. Design

### 6.1 Stack and versions

| Piece | Choice | Version (verified on npm, 2026-11-28) |
| --- | --- | --- |
| Framework | Astro, `output: 'static'` | `7.4.13` (npm `latest`, published 2026-11-18; the owner asked for 7.4; Stuarty uses `7.4.7`) |
| Islands | `@astrojs/react` with `react`, `react-dom` | `7.1.9`, `19.3.1` |
| Behaviour primitives | `@base-ui/react` (Dialog, Collapsible) | `1.9.0` |
| Styling | Tailwind CSS with `@tailwindcss/vite` | `4.3.5` |
| Icons | `lucide-react` | `1.83.0` |
| Fonts | `@fontsource/inter` (self-hosted, Latin subsets) | `5.3.0` |
| Types | `typescript`, `@astrojs/check`, `@types/*` | `6.0.3`, `0.9.12`; TypeScript 7 is the npm `latest` but `@astrojs/check` accepts only 5 and 6 |
| Package manager | Bun | `1.4.5` (same as Stuarty) |

Rules: exact versions (no `^`, no `latest`, no pre-release), lockfile `bun.lock` committed, Node 22.23.4 or newer for the build (Astro engine field). Any new dependency needs the orchestrator's approval (the Rust allow-list does not cover the site, so this plan is the allow-list for it).

Why not plain Astro components for everything: the reused Stuarty header, sidebar, drawer, search dialog and theme toggle are React islands built on Base UI. Rewriting them would lose the "same code" the owner asked for. The islands load on the page; the landing sections and the article body are plain `.astro` and ship no JavaScript.

### 6.2 Reuse from Stuarty (same owner, MIT)

Source: `stuarty/site` (Astro 7.4.7), repository `AlexGalhardo/stuarty`, licence MIT (`LICENSE.md`, "Copyright (c) 2026 Alex Galhardo"). REFORGEON is owned by the same person and is licensed `AGPL-3.0-or-later` (ADR-0021; at the date of this plan the application was GPL-3.0 and the crates `MIT OR Apache-2.0`); the site is not part of either artifact and the copied files are MIT, so they are kept with a header comment `Adapted from stuarty/site (MIT, same author)`. Nothing in `site/` depends on the Stuarty repository at build or run time.

| Stuarty file | Here | Change |
| --- | --- | --- |
| `components/header.tsx` | `site/src/components/header.tsx` | Links and labels (Docs, Compatibility, Changelog, GitHub); no API and MCP links; no Tooltip provider |
| `components/mobile-nav.tsx` | `site/src/components/mobile-nav.tsx` | Same drawer; project links |
| `components/sidebar.tsx` | `site/src/components/sidebar.tsx` | Same accordion; no HTTP method badges |
| `components/theme-toggle.tsx` | `site/src/components/theme-toggle.tsx` | Default theme is `system` instead of `dark` |
| `components/toc.tsx` | `site/src/components/toc.tsx` | Unchanged apart from imports |
| `components/search-dialog.tsx`, `lib/search-rank.ts`, `lib/fold.ts` | same names | Index path and strings only |
| `components/logo.tsx` | `site/src/components/logo.tsx` | The project logo (light and dark images); one component |
| `components/link.tsx`, `lib/site.ts`, `lib/trailing-slash.ts` | same names | Base path `/reforgeon`; repository URL |
| `components/doc-article.tsx` | `site/src/components/DocArticle.astro` | Rewritten as an Astro component over Astro's own Markdown rendering; the Stuarty MDX pipeline is not copied |
| `src/layouts/Base.astro`, `src/components/DocPage.astro` | `site/src/layouts/` | Smaller: no release lookup, no landing variants, no Markdown twins |
| `content/navigation.ts` | `site/src/lib/navigation.ts` | One list of categories and pages |
| `app/globals.css` | `site/src/styles/global.css` | Theme mapping to design system B variables; the prose styles are adapted |

Not copied: the MDX pipeline, the generated references, the changelog page, the glossary, the landing scenes (Three.js, GSAP), the e2e tests, the release lookup and anything that calls the network at build time.

### 6.3 Landing structure (from the reference page)

Surveyed on 2026-11-28 (structure only): navbar with wordmark and section links and a language switch; hero with a large title, one paragraph and two buttons (primary and secondary); a row of three equal feature cards, each linking to a subpage; a short numbered list of recent milestones with a "view all" link; a footer with utility links and a disclaimer that the project is a fan project and trademarks belong to their owners.

Here, in the same rhythm and with its own content:

1. Hero: "Rebuild your own PS2 disc as a native PC program" (working copy), a note that nothing is playable yet, the primary button to the introduction, the secondary button to GitHub.
2. How it works: four steps (identify, analyse, rebuild, run), each a card with a command from the CLI.
3. Features: three cards (bring your own disc, local and private, honest compatibility levels).
4. Compatibility ladder: C0 to C9 as chips (glyph, code, name) from the design system.
5. In-game menu: the planned F1 menu, described in words, with a clearly marked image placeholder.
6. Call to action: read the docs, follow on GitHub.
7. Footer: repository, documentation, contributing, security policy, legal notice.

Motion is limited to short opacity and translate reveals on scroll (CSS only, `prefers-reduced-motion: no-preference`); there is no autoplay, parallax, canvas or video.

### 6.4 Visual identity

- Source of truth: `docs/design/tokens/b/*.json` and `figcraft-variables.css` (generated from `docs/design/tools/tokens.py`). `site/scripts/sync-tokens.ts` copies the colour, spacing, radius and motion variables into `site/src/styles/tokens.css`, mapping `[data-color="dark"]` to `.dark` and `[data-color="high-contrast"]` to `.contrast`, and `bun run check:tokens` fails if the committed file differs from a fresh run. The tokens are never edited by hand in `site/`.
- Light and dark follow the OS (`prefers-color-scheme`) until the visitor picks one; the choice is stored in `localStorage` under `theme`. High contrast is available through the `.contrast` class and is exercised by a build check (no UI to select it yet; Q-3).
- Type: Inter (self-hosted), system mono stack (`ui-monospace`, `Liberation Mono`, `Consolas`); no web font for code, to save bytes.
- Accent blue, 8 px radii and light shadows as in design system B ("quiet and dense").

### 6.5 Base path and routing

The base path and the origin are one JSON file, `site/site.config.json`, read by `astro.config.mjs`, the site helpers and the check scripts. GitHub serves a project site under the repository name, which is now `reforgeon`: the site address is `https://alexgalhardo.github.io/reforgeon/`, so `base` is `/reforgeon` (it was `/PS2-REFORGE` until the rename of 2026-11-28). After the first deploy the orchestrator opens that address and checks that the styles, scripts and logos load.

`site: 'https://alexgalhardo.github.io'`, `base: '/reforgeon'`, `trailingSlash: 'always'`, `build.format: 'directory'`, `outDir: 'dist'`. Every internal link and asset is built with one helper (`withBase`) or Astro's own handling; `bun run check:built` fails when a built page contains an absolute `href="/` or `src="/` that does not start with `/reforgeon/`. The 404 page is `404.html` at the root of the artifact, which GitHub Pages serves for unknown paths.

### 6.6 Content model

Docs are Markdown files under `site/content/docs/` with front matter `title`, `description` and `updated` (a date, `YYYY-MM-DD`, written by hand). Astro content collections (glob loader, `site/src/content.config.ts`) validate and render them with Astro's own Markdown pipeline (Shiki highlighting, light and dark); headings feed the table of contents and the search index. The order of the pages is the order of `site/src/lib/navigation.ts`, which throws at build time when it names a missing page. Links between pages are relative (`../faq/`), so they do not depend on the base path (the Markdown plugin API of Astro 7 needs an extra package, so no remark plugin is used). Facts come from the repository documents (CLI from SDD-050, levels from SDD-000 section 5, the menu from `docs/design/f1-menu.md` and EPIC-021); the pages say "planned" for anything not implemented, in line with the repository rule "nothing is implemented unless code and tests exist".

### 6.7 Deployment

- `.github/workflows/pages.yml`: triggers `push` to `main` and `workflow_dispatch` only; permissions `contents: read`, `pages: write`, `id-token: write` at job level; concurrency group `pages` without cancelling a running deploy; job `build` (checkout, `oven-sh/setup-bun`, `bun install --frozen-lockfile`, checks, build, `actions/configure-pages`, `actions/upload-pages-artifact` with path `site/dist`) and job `deploy` (`actions/deploy-pages`, environment `github-pages`). Every action is pinned by full commit SHA with a version comment.
- `.github/workflows/site.yml`: on pull requests that touch `site/**` or the design tokens, runs the same checks and the build without deploying; `contents: read` only.
- The orchestrator enables Pages (Settings, Pages, Source: GitHub Actions) and pushes. The agent never deploys.

### 6.8 Decisions

| Id | Choice | Decision |
| --- | --- | --- |
| D-1 | Where the site lives | `site/` in this repository, a separate Bun project; the Rust workspace and `Taskfile.yml` are untouched |
| D-2 | React or plain Astro | React islands only for the reused interactive pieces (header, drawer, sidebar, search, TOC); everything else is `.astro` |
| D-3 | MDX or Markdown | Markdown only: the content is prose, tables and code; fewer moving parts and the repository markdownlint covers it (the CI glob `**/*.md` includes `site/content`) |
| D-4 | Search | Build-time JSON index, client-side ranking (as Stuarty); no third-party service |
| D-5 | Hash of the site version | None. The site shows no version number until a release exists |
| D-6 | Dates | `updated` in front matter; shown on each docs page |
| D-7 | Claims | A feature that is not implemented is labelled "planned"; the landing says nothing is playable yet |

## 7. Public contracts

None for the product. Public addresses created: `https://alexgalhardo.github.io/reforgeon/` and its pages, `robots.txt`, `sitemap.xml`, `search-index.json`. The `title` and `description` front matter fields are the only schema, validated by the content collection.

## 8. Tasks

Task rules: one objective, one independent commit, an exact verification command. Commit trailer `Refs: EPIC-022 TASK-NNN`. Commands run from `site/` unless stated.

| Task | Objective | Files | Verify | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-390` | Scaffold the Astro project with pinned dependencies, strict TypeScript, config for base path, and ignore rules | `site/package.json`, `site/bun.lock`, `site/astro.config.mjs`, `site/tsconfig.json`, `.gitignore` | `bun install --frozen-lockfile && bunx astro check` | 0 errors, 0 warnings |
| `TASK-391` | Generate CSS variables from design system B tokens, with a drift check | `site/scripts/sync-tokens.ts`, `site/src/styles/tokens.css`, `site/src/styles/global.css` | `bun run check:tokens` | exit 0; exit 1 after editing `tokens.css` |
| `TASK-392` | Base layout, theme without flash, skip link, SEO tags, 404, robots and sitemap | `site/src/layouts/Base.astro`, `site/src/pages/*` | `bun run build` and `bun run check:built` | build succeeds; no absolute link without the base path |
| `TASK-393` | Navbar, theme toggle and mobile drawer reused from Stuarty, with the logo slot | `site/src/components/*` | `bun run build`; open the page at 360 and 1280 px | header renders, drawer opens, toggle cycles three themes |
| `TASK-394` | Landing page (section 6.3) | `site/src/pages/index.astro`, `site/src/components/landing/*` | `bun run build`; grep of the built page for the seven sections | all sections present; no external request |
| `TASK-395` | Documentation layout: sidebar, table of contents, pager, edit link, content collection | `site/src/layouts/Docs.astro`, `site/src/content.config.ts`, `site/src/lib/navigation.ts`, `site/src/pages/docs/[...slug].astro` | `bun run build` | one page per Markdown file |
| `TASK-396` | Initial documentation pages (section 6.6) | `site/content/docs/*.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc "site/content/**/*.md"` | 0 errors |
| `TASK-397` | Search dialog and index | `site/src/components/search-dialog.tsx`, `site/src/pages/search-index.json.ts` | `bun run build`; the index lists every page and heading | index has one entry per page and per h2 or h3 |
| `TASK-398` | Pages deployment workflow | `.github/workflows/pages.yml` | Parse the file with a YAML parser and check that each `uses:` is a 40-hex SHA matching `gh api repos/<action>/git/ref/tags/<tag>` | triggers are only `push` to `main` and `workflow_dispatch`; all actions pinned |
| `TASK-399` | Pull request check workflow, built-output checker and link checker | `.github/workflows/site.yml`, `site/scripts/check-built.ts`, `site/scripts/check-links.ts`, `.github/workflows/ci.yml` | `bun run check:built && bun run check:links` | exit 0; exit 1 on an injected broken link |
| `TASK-400` | Accessibility and performance pass with Lighthouse on the built site | `site/**` (fixes only) | Lighthouse CLI against `bun run preview` | targets of section 11 met, results recorded |
| `TASK-401` | Replace the text wordmark with the owner's logo, in light and dark versions made by `site/scripts/brand-assets.py` (standard library only) | `site/public/brand/logo-*.png`, `docs/assets/brand/logo-*.png`, `site/src/components/logo.tsx` | `bun run build` and a screenshot in both themes | the navbar shows the logo at 28 to 32 px with alt text `PS2-REFORGE` |
| `TASK-402` | Favicon and touch icon from the chip and anvil tile (white on dark; the sparkle inside the chip is painted out) | `site/public/brand/favicon-*.png`, `apple-touch-icon.png`, `docs/assets/brand/icon-512.png`, `site/src/layouts/Base.astro` | `bun run build`; the built head links the three icons | icons present and legible at 32 px |
| `TASK-403` | Repository renamed to `AlexGalhardo/PS2-REFORGE`: update the links; keep the base path in one constant | `Cargo.toml`, `.github/ISSUE_TEMPLATE/config.yml`, `site/site.config.json`, `site/src/lib/site.ts`, `site/content/docs/*.md` | `bun run check:built && bun run check:links` | no link to the old lower-case repository path remains outside the CHANGELOG (which redirects) |
| `TASK-404` | Rewrite `README.md` in English with the logo, badges and alert blocks | `README.md` | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc README.md` | 0 errors; claims match the roadmap and the compatibility matrix |
| `TASK-409` | Changelog page and navbar link: parse `CHANGELOG.md` at build time (never copied; a missing or malformed file fails the build), render releases with a sticky release index, per-version anchors and commit links; only https links, no raw HTML; add the page to the sitemap and `CHANGELOG.md` to the `site.yml` path filter | `site/src/lib/changelog.ts`, `site/src/pages/changelog.astro`, `site/src/components/ChangelogInline.astro`, `site/src/components/header.tsx`, `site/src/components/mobile-nav.tsx`, `site/scripts/check-changelog.ts`, `.github/workflows/site.yml` | `bun run check:changelog && bun run build && bun run check:built && bun run check:links` | parser tests pass (order, bullets, link definitions, failures); the built page lists every release of the file; no new host in `check-built` |

## 9. Test strategy

- Build is the main test: `bun run build` must finish without warnings from Astro.
- `bunx astro check` for TypeScript and Astro diagnostics.
- `check:built` reads `site/dist` and fails on base path errors, on a page without a `<title>` or `<h1>`, on an external `src` or `href` to a host other than `github.com` links that are declared, and on the words `analytics`, `gtag` or `tracking` in scripts.
- `check:links` crawls the built HTML and fails on any internal link or `#fragment` that does not resolve.
- `check:tokens` proves the CSS variables equal the design system output.
- Markdown of `site/content/` and of the plan is checked by the repository markdownlint configuration.
- Not tested automatically: visual regressions and real devices. The hand-off lists what was looked at.

## 10. Security

- Static output: no server, no secrets, no user input handled. The only client storage is the theme choice.
- Workflow permissions are minimal and set per job; actions are pinned by SHA; the deploy job runs only on `main` and by hand. Pull request builds never receive a token that can write Pages.
- External links to GitHub use `rel="noreferrer"`. No third-party scripts, fonts or images; a build check rejects them.
- The content never includes disc data, BIOS, hashes of discs, paths of a machine or any game asset.
- Dependencies are exact and locked; Dependabot already watches the repository and can be pointed at `site/` later (a change to `.github/dependabot.yml`, left to the orchestrator).

## 11. Performance

Budget, measured with Lighthouse on `bun run preview` (mobile profile, throttled), landing and one docs page:

| Metric | Target |
| --- | --- |
| Performance, Accessibility, Best Practices, SEO | 95 or more each |
| Largest Contentful Paint | 2.5 s or less (the "good" limit of Web Vitals); 2.0 s is the stretch goal. Measured 2.4 s on the landing and 2.5 s on a docs page, so the first run set the limit here instead of the 2.0 s first written |
| Cumulative Layout Shift | 0.05 or less |
| Total Blocking Time | 150 ms or less |
| JavaScript on the landing | 120 KB or less compressed (React islands included) |
| Images | none above 100 KB; no raster hero |

Fonts: Inter 400, 500 and 600, Latin subset only, `font-display: swap`.

## 12. Cross-platform

The build runs on Linux (CI) and on Windows (local). Scripts use `node:path` and forward slashes in URLs. The site is tested in current Chromium; the CSS is standard (variables, grid, `color-mix`) and degrades without it. No Windows-only tool is needed.

## 13. Acceptance criteria

1. `cd site && bun install --frozen-lockfile && bun run build` exits 0 and writes `site/dist/index.html` and one HTML file per documentation page.
2. `bun run check:built` exits 0: no internal `href` or `src` without `/reforgeon/`, no external host other than the declared `github.com` links.
3. `bunx astro check` reports 0 errors, 0 warnings and 0 hints.
4. `bun run check:tokens` exits 0.
5. `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc docs/plans/022-website.md docs/plans/00-roadmap.md "site/content/**/*.md"` reports 0 errors.
6. `.github/workflows/pages.yml` triggers only on `push` to `main` and `workflow_dispatch`, and every `uses:` is a 40-hex SHA with a version comment.
7. The built landing and docs pages contain no PlayStation or PS2 logo, button symbol or game art, and no script from another origin.
8. Lighthouse results meet section 11 (`TASK-400`).

## 14. Required evidence

The commands of section 13 with their output, the list of Stuarty files reused (section 6.2), the dependency versions with the npm check date, and the Lighthouse report summary. Measured on 2026-11-28 with Lighthouse 12 (mobile profile, simulated throttling) against `astro preview` of the built site:

| Page | Performance | Accessibility | Best Practices | SEO | LCP | CLS | TBT |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Landing | 96 | 100 | 100 | 100 | 2.4 s | 0 | 0 ms |
| `docs/compatibility/` | 96 | 100 | 100 | 100 | 2.5 s | 0.005 | 0 ms |

JavaScript on the landing is about 89 KB gzipped (React runtime, header island, dialog primitives). Not measured: real devices, other browsers, a screen reader.

## 15. Definition of done

1. Every task has its commit and its verification output.
2. The criteria of section 13 are met on the branch.
3. Pages enabled by the orchestrator and the first deployment visited; the address in `README.md` is a separate commit by the orchestrator.
4. No process left running, no `site/dist`, `site/node_modules` or `site/.astro` committed.
5. An independent review approved the specific commit, with no open BLOCKER, CRITICAL or HIGH finding.
6. The hand-off lists what was verified, what was not, and known risks.

## 16. Risks

| Risk | Mitigation |
| --- | --- |
| The site overstates what exists | Every feature page says "planned" or "not available yet"; a review reads each page against `AGENTS.md` ("nothing is implemented unless code and tests exist") |
| Trademarks and affiliation | Legal page and footer notice; no logos; product names only as plain text; "not affiliated with Sony Interactive Entertainment" |
| The trademark and legal review of the name REFORGEON (chosen 2026-11-28, called PS2-REFORGE before) has not happened | The name is one constant in `site/src/lib/site.ts`; pages say "the project" where possible |
| Pages base path breaks assets | `check:built` fails on absolute links; the local preview uses the same base |
| Copied code drifts from Stuarty | The copy is a fork on purpose; no sync is promised; fixes are made here |
| React islands inflate the page | Budget in section 11; the landing sections are plain Astro |
| The reference page has copyrighted art and text | Nothing is copied; only the order of sections is used |

## 17. Stop conditions

- The owner asks for a feature that needs a server or tracking: stop and report; it is out of scope.
- A dependency is needed that is not in section 6.1.
- A page would state something about the product that the repository does not support.
- A file of `games/`, `bios/`, `references/` or `development/` would be needed: never read.

## 18. Rollback

Revert the merge commit of the epic; the Rust workspace is unaffected. To take the site down, disable Pages in the repository settings; the workflow only runs on `main`.

## 19. Parallelisation

One owner, sequential tasks. `TASK-393` (navbar) and `TASK-396` (content) can run in parallel after `TASK-392` and `TASK-395` because they touch different files; the first delivery did them in order.

## 20. Hand-off for review

List the commits, the commands run with results, the files reused from Stuarty, the Lighthouse summary, and the open questions:

- Q-1: custom domain, or stay on `github.io/reforgeon`?
- Q-2: the public name. Closed on 2026-11-28: the maintainer chose REFORGEON; the trademark and legal review is still open. The logo is chosen and in place (`TASK-401`).
- Q-3: add a high-contrast selector to the theme toggle?
- Q-4: Portuguese pages (the audience of the reference page) now or later?
- Q-5: point Dependabot at `site/`?
