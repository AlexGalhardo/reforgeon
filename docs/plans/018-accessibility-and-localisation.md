# EPIC-018: Accessibility and localisation

**Note of 2026-12-22:** this plan was written for the earlier launcher toolkit. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). Toolkit names, APIs and files below are historical; the translation mechanism and the app tasks need a new plan.

## Summary

- Detailed plan, written on 2026-11-28 against `release/v0.4.0` and the EPIC-008 plan as finalised (tasks `TASK-210` to `TASK-226`; Q-7, Q-8 and Q-9 closed; the lint decision accepted). Reviewed by specialist-ui. Nothing in this file is implemented.
- Goal: the GUI meets the accessibility requirements that need more than the first pass of EPIC-008 (a complete contrast matrix, text at 200 percent without clipping, reduced motion from a flag, an environment variable, a setting or the system, a high-contrast mode with a choice of focus style, an accessible name and role on every interactive control, announcements for job progress), and every user-visible string comes from a translation catalogue with English and Brazilian Portuguese delivered and a pseudo-locale that proves coverage.
- Division of labour with EPIC-008, so nothing is built twice. EPIC-008 already provides: the token generator and the drift and contrast test of its text pairs in all three modes of B (`TASK-212`), the components with accessible name, role and state (`TASK-213`, `TASK-214`), the per-screen focus-order and state tests, the cross-screen pass `TASK-225` (focus order, no trap, names, level and job state never by colour alone, zero durations with reduced motion, high contrast with the inverse-block focus, 1280 by 720 reflow), and the reduced-motion flag `--reduced-motion` and variable `REFORGEON_REDUCED_MOTION` (EPIC-008 D-17, names added to SDD-000 by the orchestrator). This epic does not repeat those: it adds what they leave out, the contrast matrix of the TV set A and the overlay layers, the `ui.reduce_motion` setting and the precedence of all sources, text scale to 200 percent, a measured clipping test, the catalogue and language switch, announcements, the focus-style setting, and the audit of the TV mode and the in-game menu values on the same tokens.
- Translation mechanism: translations come from `.po` files bundled at build time, with no C `gettext` library in the build. Strings built in Rust use a small catalogue in the app that reads the same `.po` files (hand-written reader, no new crate) or, if the owner prefers, a crate (Q-2).
- Twenty tasks in the block `TASK-330` to `TASK-349`: nineteen used (`TASK-330` to `TASK-348`), `TASK-349` reserved. Sixteen are startable once EPIC-008 delivery 1 and EPIC-013 `TASK-255` are integrated and the SDD-000 additions of section 6.4 are made; `TASK-344` waits for EPIC-021, `TASK-346` and `TASK-347` are manual sessions on Windows. Q-2 and Q-3 (new crate or tool for `.po` handling) are the only open owner questions; each has a recommendation that adds nothing to the dependency tree.
- Not in scope: localising the CLI (messages stay English, as the summary form said), right-to-left layout, scripts that need fonts not bundled (CJK), and screen-reader support inside the running game (the runtime half is EPIC-021).

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-018` |
| Name | Accessibility and localisation |
| Phase | 2 Universal Launcher MVP |
| Milestone | M2 |
| Priority | P2 |
| Size | L |
| Owner role | Senior, launcher UI and UX |
| Status | `TODO` (waits for EPIC-008 delivery 1, EPIC-013 `TASK-255` and the section 6.4 additions) |
| Depends on | `EPIC-008` delivery 1 (components `TASK-213` and `TASK-214`, tokens `TASK-212`, the cross-screen pass `TASK-225`, the reduced-motion flag and variable of its D-17), `EPIC-009` (settings registry and store), `EPIC-013` (focus report, `ActiveDevice`, prompts, `TASK-255`); linked: `EPIC-021` (overlay values), `EPIC-020` (a catalogue entry for its notice, `FR-GH-012`) |
| Crates touched | `crates/reforgeon-app/` and `crates/reforgeon-core/src/settings.rs` (keys only) |
| Branch | `epic/018-accessibility-localisation` from the active release branch |
| Target release | planned `v0.5.0` (planning label; the roadmap row said `v0.3.0` before the GUI gate) |
| Wave | To be set by the orchestrator |
| Task identifier block | `TASK-330` to `TASK-349` (`TASK-330` to `TASK-348` used, `TASK-349` reserved). Roadmap assignment: `008` `TASK-210` to `TASK-229`, `012` `TASK-230` to `TASK-249`, `013` `TASK-250` to `TASK-269`, `015` `TASK-270` to `TASK-289`, `016` `TASK-290` to `TASK-309`, `017` `TASK-310` to `TASK-329`, `018` this block, `019` `TASK-350` to `TASK-369`, `021` `TASK-370` to `TASK-389`, `020` `TASK-410` to `TASK-429` |

## 2. Objective

After this epic a script computes the contrast of every text and background pair in every theme of the desktop and TV token sets and fails below 4.5 to 1 (3 to 1 for focus rings and control outlines); every game state, job state and compatibility level has a text word in addition to colour or glyph; the GUI is usable at 200 percent text size on the main screens without a clipped control at 1280 by 720; reduced motion comes from `--reduced-motion`, `REFORGEON_REDUCED_MOTION`, a setting or (where it can be read) the system, in that order, and with it set no transition animates; the high-contrast theme and a choice of focus style are complete; an automated check finds no interactive control without an accessible name and role, and job progress is announced without flooding; and `ui.language` switches the interface between English and Brazilian Portuguese at run time, with a lint and a pseudo-locale test that find any literal user-visible string outside the catalogue.

## 3. Value

Meets `NFR-A11Y-001` to `NFR-A11Y-005` and the accessibility half of `FR-SET-007`, so the GUI can be offered to users with low vision, motion sensitivity, screen readers and non-English users, and so the in-game menu of EPIC-021 and the later Guitar Hero extension inherit one tested set of tokens and strings.

## 4. Requirements covered

### 4.1 Closed or partly closed by this epic

| Requirement | Covered how | ADR | SDD |
| --- | --- | --- | --- |
| `NFR-A11Y-001` | Automated enumeration of interactive controls by accessible role and label on every screen (`TASK-341`); announcements of job progress (`TASK-348`); a Windows screen-reader pass recorded (`TASK-346`); the accessibility feature of the toolkit is enabled by EPIC-008 | none | none |
| `NFR-A11Y-002` | Full contrast matrix over the DTCG tokens of all themes and both token sets (`TASK-330`); a text label for every state (`TASK-331`) | none | none |
| `NFR-A11Y-003` | Text scale up to 200 percent with reflow, tested for clipping on every main screen at 1280 by 720 and 1920 by 1080 (`TASK-335`); a real-window check (`TASK-347`) | none | none |
| `NFR-A11Y-004` | Reduced motion from flag and environment (EPIC-008 D-17), setting and, only if the toolkit exposes it, the system (`TASK-333`, `TASK-334`); high-contrast theme and focus style (`TASK-342`, `TASK-343`). Stays partly open if the toolkit exposes no system value (D-9) | none | SDD-000 |
| `NFR-A11Y-005` | Catalogue mechanism, language switch, lint and pseudo-locale test (`TASK-336` to `TASK-339`); English and pt-BR catalogues (`TASK-340`) | none | SDD-000 |
| `FR-SET-007` | `ui.language` and `ui.theme` applied to the GUI; a test switches each value and finds the labels and tokens change (`TASK-338`, `TASK-343`) | none | SDD-000 |
| `FR-INPUT-001`, `FR-INPUT-003`, `FR-INPUT-006` (accessibility side) | Focus visibility, focus never hidden by scrolling, prompts localised and scaled; the flows themselves are EPIC-013 | none | none |
| `FR-GH-012` | Only the mechanism: a notice string registered in the catalogue and a test hook that finds it. The text and the placement belong to EPIC-020 (Phase 7) | none | none |

### 4.2 Left to other epics or blocked

| Item | Owner or reason |
| --- | --- |
| Keyboard and gamepad flows, prompts logic | EPIC-013 |
| First pass of accessibility checks on delivery 1 | EPIC-008 `TASK-213`, `TASK-214`, `TASK-225` and the screen tasks |
| Accessibility of the in-game menu drawn by the runtime | EPIC-021 (runtime half, B-1); this epic only supplies the values it follows (`TASK-344`) |
| CLI message localisation | Not scheduled |
| Right-to-left layout, CJK fonts, input method editors | Not scheduled (section 5.2) |
| A legal accessibility statement or conformance claim (for example a WCAG level) | No claim is made; the epic reports measured criteria only |

## 5. Scope and out of scope

### 5.1 In scope

- Contrast matrix and state-text tests (`TASK-330`, `TASK-331`).
- Settings keys and the reduced-motion resolution (`TASK-332` to `TASK-334`).
- Text scale and reflow (`TASK-335`).
- Localisation infrastructure, Rust-side catalogue, language switch, lint, catalogues and formatters (`TASK-336` to `TASK-340`, `TASK-345`).
- Accessible names and roles (`TASK-341`), announcements (`TASK-348`), focus style, high contrast (`TASK-342`, `TASK-343`).
- Values handed to the in-game menu (`TASK-344`).
- Manual sessions on Windows 11 (`TASK-346`, `TASK-347`).

### 5.2 Out of scope

- The CLI and the engine: messages and `--help` stay English. Error messages that come from the core (the registered message of a code) stay English in this epic; the GUI shows the code, the core message and a localised surrounding sentence (D-7).
- Right-to-left scripts and languages that need a font the app does not bundle (Chinese, Japanese, Korean). Inter covers Latin scripts; a missing glyph falls back to the system font and is not tested.
- Live captions, audio cues and anything that is about the game's own audio or picture.
- A formal accessibility conformance claim.
- Changes to the component structure of EPIC-008 beyond the properties and tokens listed here.

### 5.3 File scope

- `crates/reforgeon-app/` entirely except the parts EPIC-008 and EPIC-013 own in flight: `ui/` (properties, tokens use), `ui/i18n/` (new: catalogue files), `src/i18n/` (new), `src/a11y/` (new: reduced motion resolution, announcements), `build.rs` (one call added), `tests/a11y_*.rs`, `tests/i18n_*.rs`, `tools/pseudo_locale.py` (new) and, for `TASK-335` only, `tools/gen_tokens.py` with the regenerated `ui/tokens/` (the `text-scale` property, D-19).
- `crates/reforgeon-core/src/settings.rs` and `tests/settings_registry_drift.rs` for the three keys only (`TASK-332`).
- Shared files: the root `Cargo.toml` is never edited. No dependency is added; `Cargo.lock` must not change. A request for a crate or tool (Q-2, Q-3) is a stop condition for the task that needs it.
- Everything else is read-only, including `docs/`.

## 6. Design

### 6.1 Decisions

| Id | Question | Decision |
| --- | --- | --- |
| D-1 | Translation mechanism for UI text | Bundled `.po` translations: files live at `ui/i18n/<lang>/LC_MESSAGES/reforgeon-app.po`; the language is selected at run time; an empty string or `en` selects the source text. No C `gettext` library or `gettext-rs` enters the tree (EPIC-008 D-14); `TASK-336` proves it in a build and records the dependency count unchanged |
| D-2 | Strings built in Rust | The `@tr` mark works in UI files only. Text composed in Rust (state words, error sentences, durations) goes through `i18n::tr("...")` and the plural variant, which read a catalogue parsed from the same `.po` files embedded with `include_str!`. The `.po` subset parsed is `msgid`, `msgstr`, `msgctxt` and plural forms, with a strict cap on size and entry count; a hand-written reader of about 150 lines, tested with property tests. No crate is added; the alternative is a crate such as `rspolib` and is Q-2. Dynamic text that a core or disc string contributes is never translated, only wrapped |
| D-3 | Extraction | A tool generates the `.pot` of the UI strings. It is a developer tool, never a dependency of the workspace, and its version is pinned. A small standard-library script extracts the `tr(...)` calls of the Rust side. Both write one `reforgeon-app.pot` that is committed. Whether to adopt an existing tool or write one script for both is Q-3 |
| D-4 | Catalogues delivered | `en` (source, so the `.pot` is the template) and `pt-BR`. Folder name `pt-BR` equals the BCP 47 tag of `ui.language` after the mapping rule of D-5. The first pt-BR text is written for this epic, covering every string of EPIC-008 delivery 1 and of the in-game menu strings that live in the launcher, and is reviewed by a native reader (Q-4: the owner or a volunteer; until reviewed it is marked `Language-Team: draft` in the `.po` header and the About screen says so) |
| D-5 | Choosing a catalogue from `ui.language` | `ui.language` is a BCP 47 tag, default `en` (SDD-000). The app looks up, in order, the exact tag (`pt-BR`), then its primary language (`pt`), then `en`. A tag with no catalogue falls back to `en` and `config list` shows it is "not available" in the GUI settings note. `system` is added as a value that means "use the system locale" if `TASK-338` confirms that the toolkit detects the locale for bundled translations when none is selected; if it does not, `system` is not added and only tags are accepted (Q-5 closed on that condition) |
| D-6 | Pseudo-locale | A generated catalogue `qps` (`tools/pseudo_locale.py`, standard library) replaces every source string with a marked, lengthened, accented version (each string wrapped in a visible marker such as `[!! ... ~~~ !!]`, accented letters substituted, about 40 percent longer, placeholders kept). It is built from the `.pot` by a test, never committed hand-edited, and is not offered to users. Two uses: a **coverage test** renders every screen under it and fails if any visible text lacks the marker (a literal string outside the catalogue), and a **length test** feeds the longer strings to the clipping test of `TASK-335`. This is the answer to "a lint finds no literal user-visible string": a static scan plus a dynamic one |
| D-7 | What stays English | Registered error messages from the core, engine log lines, file names, serials, titles from disc metadata, key names of the settings registry, and the legal texts (licence, notices). The GUI wraps each in a translated sentence ("Error {code}: {message}") so the structure is localised even when the message is not. The decision is recorded because `NFR-A11Y-005` says "every user-visible string": the lint allow-list states exactly these classes and nothing else |
| D-8 | Numbers, dates, sizes | A small formatter module (`i18n::fmt`) formats durations, sizes and percentages with the decimal separator and digit grouping of the selected language (`en`: `1,234.5`; `pt-BR`: `1.234,5`), pure functions with table tests. Dates are not shown by the GUI beyond elapsed time in this release. A decimal-separator feature of the toolkit is used for UI-side number text if it exists, to be verified in `TASK-345`; otherwise the Rust formatter feeds strings |
| D-9 | Reduced motion sources | Precedence, highest first: the flag `--reduced-motion` and the environment variable `REFORGEON_REDUCED_MOTION` (both owned by EPIC-008 D-17 and parsed there; `1`, `true`, `0`, `false`; an empty value is unset, as EPIC-009 fixed for `REFORGEON_OFFLINE`), the setting `ui.reduce_motion` (enum `system`, `on`, `off`, default `system`), then the system setting. This epic adds the setting and the resolution function that combines all four. Reading the system setting needs a platform call; the owner decided for EPIC-008 that it is read only if the toolkit exposes it, and EPIC-008 `TASK-217` records whether it does. Own `unsafe` is not allowed in project code and no crate is added for it (Q-6 closed): if the toolkit exposes nothing, `system` behaves as `off`, the setting note says the system value is not read, and `NFR-A11Y-004` ("honour the operating-system setting") stays partly open, stated plainly |
| D-10 | What reduced motion changes | The `Motion` global (EPIC-008 section 6.4) sets every duration to zero and the focus scale to one; indeterminate progress shows a static segment with text; the menu, toasts and dialogs appear without slide or fade; blur is replaced by the stronger scrim of the design; scrolling does not animate. A registry of animated components makes the test total: every component that declares an `animate` block or a transition is listed, and the test fails if one is missing from the list or still animates under reduced motion |
| D-11 | Text scale | `ui.text_scale` (integer percent, 100 to 200, step 5, default 100, global). `Metrics.text-scale` multiplies the `Type` sizes and the minimum control heights; layouts reflow (a grid loses columns, a toolbar wraps or moves actions into an overflow menu, descriptions collapse before rows scroll, the footer with the primary action never scrolls away, as the in-game menu design says). Text is never shrunk to fit and never elided at 200 percent on the main screens. Applied live |
| D-12 | How clipping is detected | With the headless testing backend (an approved dev-dependency, EPIC-008 Q-7 closed): for every visible element with text, its allocated size is at least its implicit text size, and every interactive element lies inside its window or scroll area. What the backend cannot query is recorded by the EPIC-008 `TASK-217` spike; the manual check of `TASK-347` covers it and the hand-off says which applies |
| D-13 | Focus style | `ui.focus_style` (enum `ring`, `block`, default `ring`). `ring` is the token ring of the design; `block` is the inverse block of model C (the focused element inverts its colours), offered because it survives low-vision and screen-magnifier use better; high-contrast defaults the display to `block` when the user has not chosen. Both meet 3 to 1 against every neighbouring colour in the contrast matrix. The focus never leaves the visible area: focused elements inside scroll areas are scrolled into view (`ensure-visible`) and a test checks it for the library grid and the settings list |
| D-14 | Accessible names and roles | Rules: every interactive component sets role and label; the label equals the visible text (translated) or a translated description for icon-only controls; state is exposed (checked, selected, expanded, value) rather than written into the label; a decorative element has no role. The automated check enumerates interactive elements through the testing backend and fails on any without both |
| D-15 | Announcements | Job progress is announced through a live region on the jobs tray: stage changes and terminal results are announced at once; percentage updates at most once every 2 seconds and only while the tray is focused or the job is the selected one; nothing is announced for log lines. A failed or cancelled job is announced with its code and word. This avoids the usual flood. Whether the toolkit's live region produces a screen-reader announcement on Windows is not assumed: `TASK-346` records the result |
| D-16 | The launcher's accessibility values for the in-game menu | EPIC-021 has `overlay.reduced_motion`, `overlay.high_contrast` and `overlay.scale`, global keys the runtime cannot change. Proposal: the effective launcher values (`ui.reduce_motion` resolved, `ui.theme`, `ui.text_scale`) are written into the run snapshot (`ui` object) and the overlay uses the stronger of the two (launcher value or overlay key) so a user who set reduced motion once is not asked again (`TASK-344`; Q-7 asks whether the overlay keys should then be removed as redundant) |
| D-17 | No colour-only information | Every state and level already has a word or glyph in EPIC-008; `TASK-331` makes it a test over the core enums (a new `GameState`, job state or level without a word fails the build) and the lint rejects a state indicator whose only differentiator is a colour token |
| D-18 | Language of the About screen and legal text | The licence text, notices and source link are English only (they are legal texts); the labels around them are translated |
| D-19 | Where `text-scale` lives | `Metrics.text-scale` and the scaled `Type` sizes are in generated files (EPIC-008 D-4), so they are not edited by hand. `TASK-335` extends `tools/gen_tokens.py` to emit a `text-scale` property (default 1.0) in `Metrics` and to multiply the `Type` sizes and minimum control heights by it, regenerates `ui/tokens/`, and updates the drift test of EPIC-008 so the new property is expected. The globals keep their names (EPIC-008 section 7) |

### 6.2 What EPIC-008 already provides and what this epic adds

| Area | EPIC-008 delivery 1 (`TASK-212` to `TASK-214`, `TASK-225`) | This epic |
| --- | --- | --- |
| Contrast | Drift and contrast test of the text pairs listed in `design-system-b.md` in the three modes of B (`TASK-212`) | Every pair in every mode of B and of the TV set A, level badges, focus rings and outlines, overlay panel layers; the test extends the helpers of `tests/tokens.rs` and does not copy them; any new token fails until it has a pair (`TASK-330`) |
| Reduced motion | `Motion.reduced` boolean set by `--reduced-motion` and `REFORGEON_REDUCED_MOTION` (EPIC-008 D-17), system value only if the toolkit exposes it | The `ui.reduce_motion` setting and the precedence of all sources, the registry of animated components (`TASK-333`, `TASK-334`) |
| Text size | Reflow at 1280 by 720 at 100 percent; layouts use `Metrics` and flexible containers | Scale to 200 percent with clipping tests (`TASK-335`) |
| Names and roles | Name, role and state in every component and the per-screen tests (`TASK-213`, `TASK-214`, the screen tasks), the cross-screen walk (`TASK-225`) | Complete enumeration over all components and gallery states under three languages, and the live regions with the limiter (`TASK-341`, `TASK-348`) |
| High contrast | Palette mode and the inverse-block option | Complete coverage of every component with tokens only, focus style setting (`TASK-342`, `TASK-343`) |
| Strings | `@tr` everywhere, English passes through (D-14 of EPIC-008) | The mechanism, catalogues, switch, lint (`TASK-336` to `TASK-340`) |

### 6.3 Contrast matrix

Source of truth: the DTCG files of `docs/design/tokens/b/` and `docs/design/tokens/a/` (every mode present). The test reads them with the helpers of the EPIC-008 drift test (`tests/tokens.rs`, extended, not copied), builds the pairs, and checks 4.5 to 1 for text and 3 to 1 for focus rings, control outlines and graphical state glyphs. Pairs: each text token on each surface it is used on (a declared list in the test, not inferred, so adding a token forces a decision), each of the ten level badge pairs in each mode, disabled labels are exempt as the design states and never the only cue, and the overlay panel and HUD layers at their minimum opacity over a pure white and a pure black pixel (the check the design documents already report, recomputed so it cannot drift). The test prints the lowest ratio per mode so the number in the hand-off comes from the run, not from the design document.

### 6.4 Proposed additions to the shared definitions (before `TASK-332`)

The orchestrator adds these to `docs/sdds/000-shared-definitions.md`. No new error code.

| Key | Type | Default | Scope | Meaning |
| --- | --- | --- | --- | --- |
| `ui.text_scale` | integer, 100 to 200 in steps of 5 (percent) | `100` | global | Text and control size of the GUI |
| `ui.reduce_motion` | enum `system`, `on`, `off` | `"system"` | global | Reduced motion; `system` follows the operating system where it can be read (D-9) |
| `ui.focus_style` | enum `ring`, `block` | `"ring"` | global | Style of the keyboard and gamepad focus indicator |
| `ui.language` | existing key; the value `system` is proposed (D-5, Q-5) | `"en"` | global | Interface language; validated as a BCP 47 tag, an unavailable tag falls back to English |

The flag `--reduced-motion` and the variable `REFORGEON_REDUCED_MOTION` are added to SDD-000 by the EPIC-008 preconditions (its section 6.3 item 5) and are not repeated here; this epic only extends their precedence with the setting. If `system` is accepted for `ui.language` (D-5), its value is added to the `ui.language` row of SDD-000 section 9.1.

### 6.5 Modules

- `src/i18n/`: `catalog.rs` (the `.po` subset reader, bounded), `lang.rs` (tag to catalogue rule of D-5), `fmt.rs` (D-8), `mod.rs` (`tr`, `tr_n`). `ui/i18n/` holds the `.pot`, `en` and `pt-BR` files.
- `src/a11y/`: `motion.rs` (`ReducedMotion` resolution of D-9, pure), `announce.rs` (rate limiter of D-15 over an injected clock).
- `tools/pseudo_locale.py`: the pseudo catalogue generator.
- Tests: `tests/a11y_contrast.rs`, `a11y_states.rs`, `a11y_motion.rs`, `a11y_scale.rs`, `a11y_names.rs`, `a11y_announce.rs`, `a11y_focus.rs`, `i18n_catalog.rs`, `i18n_lint.rs`, `i18n_switch.rs`.

## 7. Public contracts

Planned, internal to `reforgeon-app` except the three keys:

```rust
// module a11y::motion
pub enum MotionSource { Flag, Env, Setting, System, Default }
pub struct ReducedMotion { pub on: bool, pub source: MotionSource }
pub fn resolve(flag: bool, env: Option<&str>, setting: &str, system: Option<bool>) -> Result<ReducedMotion, AppError>; // bad env value is an error

// module a11y::announce
pub struct Announcer<C: Clock>;
impl<C: Clock> Announcer<C> { pub fn offer(&mut self, kind: AnnounceKind, text: &str) -> Option<String>; } // None when rate limited

// module i18n
pub fn tr(msgid: &str) -> String;
pub fn tr_n(singular: &str, plural: &str, n: u64) -> String;
pub fn select_language(tag: &str) -> LanguageChoice;      // exact, primary, or en
pub struct LanguageChoice { pub requested: String, pub applied: String, pub available: bool }
```

Crate `reforgeon-core`: the three `ui.*` keys in the registry (no new function). The UI token globals `Metrics.text-scale` and `Motion.reduced` are the interface with EPIC-008 and keep their names. A later epic may use only what is listed here; exact signatures are fixed by the tests of `TASK-333`, `TASK-337` and `TASK-341`.

## 8. Tasks

Task rules: one objective, one independent commit, tests with or before the code, an exact verification command and expected result. Commit trailer `Refs: EPIC-018 TASK-NNN`. Commands from the repository root.

### 8.1 Tasks

| Task | Objective | Files | Verify (exact command) | Expected result |
| --- | --- | --- | --- | --- |
| `TASK-330` | Contrast matrix over every mode of the B and A token sets: text pairs on their declared surfaces, ten level badges per mode, focus rings and outlines, overlay layers over white and black; prints the lowest ratio per mode | `crates/reforgeon-app/tests/a11y_contrast.rs` | `cargo test -p reforgeon-app --test a11y_contrast -- --nocapture` | Every text pair at least 4.5 to 1 and every ring and outline at least 3 to 1 in light, dark and high-contrast; a token without a declared pair fails; the lowest ratios are printed |
| `TASK-331` | State words test over the core enums: every game state, job state, compatibility level and engine state has a non-empty word and a glyph in the view model; a state indicator with colour as its only cue fails | `crates/reforgeon-app/tests/a11y_states.rs`, `src/view/` | `cargo test -p reforgeon-app --test a11y_states` | All values covered by exhaustive matches; adding an enum value without a word breaks compilation or the test |
| `TASK-332` | Core: the keys `ui.text_scale`, `ui.reduce_motion`, `ui.focus_style` with ranges, steps, defaults and scope, and the drift test against SDD-000 | `crates/reforgeon-core/src/settings.rs`, `tests/settings_registry_drift.rs` | `cargo test -p reforgeon-core --test settings_registry_drift` | Three keys present and equal to the SDD table; 205 is rejected for `ui.text_scale` (not a step), 99 and 201 are rejected, `huge` is rejected for the enums |
| `TASK-333` | App: the `ReducedMotion` resolution combining the flag and variable already parsed by EPIC-008 (D-17), the setting and the system value, and the check of whether the toolkit offers a system value (confirm the result of the EPIC-008 `TASK-217` spike) | `crates/reforgeon-app/src/a11y/motion.rs`, `tests/a11y_motion.rs` | `cargo test -p reforgeon-app --test a11y_motion` | Table of 4 sources by values: the flag wins, `1` and `true` turn it on, `0` and `false` off, an empty variable is unset, `maybe` is an error; with no system source `system` resolves to off and says so; the hand-off states what the toolkit exposes |
| `TASK-334` | App: wire the resolution to `Motion.reduced` live; the registry of animated components and the test that none animates under reduced motion | `crates/reforgeon-app/ui/`, `src/`, `tests/a11y_motion_ui.rs` | `cargo test -p reforgeon-app --test a11y_motion_ui` | Under reduced motion every listed component has zero duration and focus scale one, indeterminate progress is static with its text, and a component with an `animate` block missing from the registry fails the test (`NFR-A11Y-004`) |
| `TASK-335` | App: the `text-scale` property through the token generator (D-19), `Metrics.text-scale` from `ui.text_scale` applied live, reflow rules of D-11, and the clipping test on the main screens at 100, 150 and 200 percent at 1280 by 720 and 1920 by 1080, also with the pseudo-locale strings | `crates/reforgeon-app/tools/gen_tokens.py`, `ui/tokens/`, `ui/`, `tests/a11y_scale.rs` | `python -I crates/reforgeon-app/tools/gen_tokens.py` then `git diff --exit-code crates/reforgeon-app/ui/tokens` after the commit, and `cargo test -p reforgeon-app --test a11y_scale --test tokens` | The generator is a no-op on the committed tree; at 200 percent no text is elided or clipped and no interactive control leaves its container on library, detail, jobs, engine and settings (`NFR-A11Y-003`); the footer action stays visible; the token drift test still passes |
| `TASK-336` | Localisation infrastructure: `build.rs` bundled translations, the folder layout, the committed `.pot` and `en` catalogue, the extraction step documented, proof that the dependency count did not change and `gettext` is off | `crates/reforgeon-app/build.rs`, `ui/i18n/`, `tests/i18n_build.rs` | `cargo test -p reforgeon-app --test i18n_build` | The manifest has no `gettext` feature; a test catalogue changes a label through `select_bundled_translation`; `Cargo.lock` is unchanged by the task |
| `TASK-337` | Rust-side catalogue: the bounded `.po` subset reader, `tr`, `tr_n` with plural forms, context support, and property tests | `crates/reforgeon-app/src/i18n/catalog.rs`, `mod.rs`, `tests/i18n_catalog.rs` | `cargo test -p reforgeon-app --test i18n_catalog` | A golden `.po` parses; a missing id returns the source; plural forms for 0, 1 and 2 in en and pt-BR are right; a file over the size cap or with more than the entry cap is refused; a property test over random bytes never panics |
| `TASK-338` | Language application: the tag to catalogue rule, live switch of both mechanisms on `ui.language` change, the settings note for an unavailable tag, `system` if Q-5 allows | `crates/reforgeon-app/src/i18n/lang.rs`, `src/`, `tests/i18n_switch.rs` | `cargo test -p reforgeon-app --test i18n_switch` | `pt-BR` selects the pt-BR catalogue, `pt` too, `fr` falls back to `en` and is reported not available; switching changes the visible labels on an open screen without a restart (`FR-SET-007`) |
| `TASK-339` | Lint and pseudo-locale coverage: the generator, the static scan for literal text in the UI files and `tr` misuse in Rust, and the dynamic test that renders every screen under the pseudo catalogue and finds an unmarked visible text | `crates/reforgeon-app/tools/pseudo_locale.py`, `tests/i18n_lint.rs` | `cargo test -p reforgeon-app --test i18n_lint` | With the allow-list classes of D-7 only, no literal user-visible string outside the catalogue; introducing one in a test fixture makes the test fail (`NFR-A11Y-005`) |
| `TASK-340` | The pt-BR catalogue for every string of the delivery 1 screens and the launcher-side strings of EPIC-021, header marked draft until reviewed | `crates/reforgeon-app/ui/i18n/pt-BR/LC_MESSAGES/reforgeon-app.po` | `cargo test -p reforgeon-app --test i18n_switch -- catalog_complete` | Every msgid of the `.pot` has a non-empty msgstr in pt-BR, placeholders match the source exactly, no trailing or leading whitespace differs, plural forms present |
| `TASK-341` | Accessible names and roles: the enumeration of interactive elements through the testing backend on every screen and every gallery state, under `en`, pt-BR and the pseudo-locale | `crates/reforgeon-app/tests/a11y_names.rs`, `ui/` fixes | `cargo test -p reforgeon-app --test a11y_names` | No interactive element without role and label; labels equal the translated visible text; state is exposed as state, not in the label; a decorative element has no role (`NFR-A11Y-001`) |
| `TASK-342` | Focus style: `ui.focus_style` ring and block, high-contrast default, `ensure-visible` for the library grid and settings list, focus contrast in the matrix | `crates/reforgeon-app/ui/components/`, `tests/a11y_focus.rs` | `cargo test -p reforgeon-app --test a11y_focus` | In both styles every focusable component shows a distinct state; a focused tile outside the viewport is scrolled into view; both styles keep 3 to 1 against neighbours in every mode |
| `TASK-343` | High-contrast mode complete: a lint that rejects any colour literal in the UI files outside the generated tokens, every component renders only tokens, `ui.theme` switch test over light, dark, high-contrast, system | `crates/reforgeon-app/tests/a11y_theme.rs` | `cargo test -p reforgeon-app --test a11y_theme` | No hard-coded colour in `ui/` outside `tokens/`; each theme value changes the palette mode and the labels' tokens; the high-contrast palette passes the matrix (`FR-SET-007`, `NFR-A11Y-004`) |
| `TASK-344` | Hand the effective accessibility values to the in-game menu: a `ui` object in the EPIC-021 run snapshot (reduced motion, theme, text scale) and the rule "the stronger of launcher and overlay". Waits for EPIC-021 `TASK-376` and `TASK-377` | `crates/reforgeon-core/src/runtime_settings.rs`, `tests/runtime_snapshot_ui.rs` | `cargo test -p reforgeon-core --test runtime_snapshot_ui` | The snapshot read by the fake engine carries the resolved values and their sources; a user with reduced motion on in the launcher gets it on in the snapshot even if `overlay.reduced_motion` is false |
| `TASK-345` | Number, size and duration formatters per language and the toolkit decimal-separator check | `crates/reforgeon-app/src/i18n/fmt.rs`, `tests/i18n_fmt.rs` | `cargo test -p reforgeon-app --test i18n_fmt` | Table in en and pt-BR (`1,234.5` and `1.234,5`, sizes, percentages, elapsed time); the hand-off states whether the toolkit offers a separator selection |
| `TASK-346` | Manual: a screen-reader pass on Windows 11 with Narrator, and NVDA if installed: library, detail, import, jobs (with a running job), settings, dialogs; record names read, order, announcements, failures | none (manual) | manual checklist of section 9 | Result recorded as aggregates in the hand-off (pass or fail per screen and what was not read); no claim for a reader not tried |
| `TASK-347` | Manual: real-window check at 200 percent, high contrast, reduced motion and pt-BR on Windows 11 at 1280 by 720 and 1920 by 1080; screenshots kept local | none (manual) | manual checklist of section 9 | Result recorded; any clipping or contrast failure becomes a task, not a note |
| `TASK-348` | Announcements: the `accessible-live-region` on the jobs tray and the rate limiter of D-15 over an injected clock | `crates/reforgeon-app/src/a11y/announce.rs`, `ui/`, `tests/a11y_announce.rs` | `cargo test -p reforgeon-app --test a11y_announce` | A stage change is announced at once, a percentage at most every 2 seconds and only for the selected job, a failed or cancelled job with its code and word, nothing for log lines; the sanitised text only (`NFR-A11Y-001`) |

`TASK-349` is reserved: right-to-left and CJK support (needs a font decision and a layout mirror) and a third language are not scheduled; each is written as its own task in a later block when its condition is met.

Startable after EPIC-008 delivery 1 and EPIC-013 `TASK-255`: `TASK-330` to `TASK-343`, `TASK-345` and `TASK-348` (`TASK-332`, `TASK-333` need the section 6.4 additions; `TASK-335`, `TASK-341` and `TASK-348` use the testing backend and only claim what the EPIC-008 `TASK-217` spike showed it can query). Waiting: `TASK-344` (EPIC-021), `TASK-346` and `TASK-347` (a built GUI on Windows 11).

## 9. Test strategy

- **Pure Rust**: the contrast matrix, the state test, reduced-motion resolution, the announcement limiter, the `.po` reader and plural rules, the formatters, the pseudo-locale generator. Table-driven, with property tests for the `.po` reader. They carry `NFR-A11Y-002`, `NFR-A11Y-004` (sources) and the logic of `NFR-A11Y-005`.
- **Headless component tests** with the toolkit's testing backend (an approved dev-dependency of `reforgeon-app`): clipping at 200 percent, the names and roles enumeration, reduced-motion registry, theme and language switches, focus visibility, announcements. They run in CI on Linux and Windows without GUI automation. What the backend cannot query (EPIC-008 `TASK-217` spike) rests on `TASK-346` and `TASK-347`, and the hand-off says which proofs are weaker.
- **Pseudo-locale** doubles as test data for coverage and length (D-6).
- **Manual sessions** (`TASK-346`, `TASK-347`), Windows 11: a screen reader pass and real-window checks at 200 percent, high contrast, reduced motion and pt-BR, recorded as aggregates. No claim of conformance to a standard.
- Not covered: Linux and macOS screen readers, a screen reader other than those tried, right-to-left text, languages beyond en and pt-BR, the in-game menu's own rendering (EPIC-021), the quality of the pt-BR translation (human review, Q-4).
- Data: all synthetic; no game data, no screenshots of games in the repository.

## 10. Security

- Translation files are data read by the app: the `.po` reader is bounded (file size, entry count, string length) and never evaluates anything; a catalogue string is rendered as plain text, never as markup, and a placeholder mismatch between source and translation fails the catalogue test so a translation cannot reorder or drop a safety-relevant word silently (for example the Remove confirmation).
- `ui.language` and the catalogue folder are not joined into a path from user input: the tag is mapped to a fixed list of bundled catalogues.
- `REFORGEON_REDUCED_MOTION` is parsed strictly; a bad value is an error, not a default.
- Announcements carry only the sanitised text the GUI already shows (EPIC-008 section 10); no path, no disc content, no token.
- No telemetry, no network access added; the locale is read locally only.
- Tests: `TASK-337`, `TASK-333`, `TASK-341`.

## 11. Performance

- Switching language and changing text scale apply live and must not reload the window: measured as "no window recreation" by test, no time budget claimed.
- The pseudo-locale and lint tests render every screen once; they run in the normal test job and are expected to stay in seconds. If the job time grows by more than 30 seconds the dynamic test moves behind a feature of the test crate and the static scan stays in the default job (decision recorded in the hand-off).
- The `.po` catalogue is parsed once per language switch and cached; the cap on entries bounds memory.

## 12. Cross-platform

- Evidence platform: Windows 11 x86-64 (manual screen-reader and real-window sessions). Linux and macOS: the crate compiles and the pure and headless tests run in CI; screen-reader behaviour there (AT-SPI, VoiceOver) is not claimed.
- The system reduced-motion and system-locale reads differ per platform and are the open points of D-9 and D-5.
- Line endings: `.po` and `.pot` files are LF (committed with `.gitattributes` handling if needed); the reader accepts CRLF and the test covers it.

## 13. Acceptance criteria

| Id | Criterion | Command | Expected outcome |
| --- | --- | --- | --- |
| AC-1 | Formatting is clean | `cargo fmt --all --check` | Exit code 0, no output |
| AC-2 | No lint warnings | `cargo clippy --workspace --all-targets -- -D warnings` | Exit code 0 |
| AC-3 | Whole workspace passes | `cargo test --workspace` | Exit code 0, no failed or ignored test added by this epic |
| AC-4 | Contrast matrix | `cargo test -p reforgeon-app --test a11y_contrast -- --nocapture` | Passes; lowest ratios printed per mode (`NFR-A11Y-002`) |
| AC-5 | Text at 200 percent | `cargo test -p reforgeon-app --test a11y_scale` | Passes at both window sizes with the pseudo-locale (`NFR-A11Y-003`) |
| AC-6 | Reduced motion | `cargo test -p reforgeon-app --test a11y_motion --test a11y_motion_ui` | Passes (`NFR-A11Y-004`) |
| AC-7 | Names and roles | `cargo test -p reforgeon-app --test a11y_names` | Passes (`NFR-A11Y-001`) |
| AC-8 | Catalogue, switch and lint | `cargo test -p reforgeon-app --test i18n_catalog --test i18n_switch --test i18n_lint` | Passes (`NFR-A11Y-005`, `FR-SET-007`) |
| AC-9 | Keys match SDD-000 | `cargo test -p reforgeon-core --test settings_registry_drift` | Passes |
| AC-10 | No new dependency and no `gettext` | `cargo test -p reforgeon-app --test i18n_build` and `git diff --exit-code Cargo.lock` after `TASK-336` | `Cargo.lock` unchanged; `gettext` absent from the manifest and the tree |
| AC-11 | No `unsafe` in project code | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test -p reforgeon-app --test layering` | Exit code 0; the EPIC-008 layering test finds no `unsafe` in `reforgeon-app` |
| AC-12 | Announcements | `cargo test -p reforgeon-app --test a11y_announce` | Passes (`NFR-A11Y-001`) |
| AC-13 | Manual sessions (after a GUI build) | checklists of `TASK-346`, `TASK-347` | Recorded as aggregates; stated as not run when no session happened |

## 14. Required evidence

Command outputs with test counts before and after; the printed lowest contrast ratio per mode; the result of the `TASK-333` check (what the toolkit exposes for the system motion setting) and of the `TASK-345` check; the statement that the lock file and the dependency count are unchanged and `gettext` is off; the list of keys compared with SDD-000; the number of strings in the catalogue and the pt-BR completeness result; and for `TASK-346` and `TASK-347` aggregates from the Windows session (readers tried, pass or fail per screen). Metadata only.

## 15. Definition of done

- Every startable task committed separately, in order, each green on its own; the waiting tasks stated with the reason.
- AC-1 to AC-12 run again at the final commit and passing; AC-13 stated as not run when no manual session happened.
- No file outside the file scope changed; `Cargo.lock` unchanged.
- Public contracts of section 7 exist with exactly the listed names.
- Hand-off written, with the SDD-000 and CHANGELOG proposals; no background process left running.

## 16. Risks

| Id | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R-1 | The system reduced-motion setting cannot be read in safe Rust without a crate | High | `NFR-A11Y-004` stays partly open | Stated in D-9; flag, variable and setting work; Q-6 asks for a source |
| R-2 | The testing backend cannot query focus, scroll or text extents as the clipping and names tests need | Medium | Clipping and names proofs are weaker | The EPIC-008 `TASK-217` spike states the limit first; the manual sessions carry the rest; the hand-off says so |
| R-3 | The toolkit's live region does not produce a screen-reader announcement on Windows | Medium | Progress is silent | `TASK-346` records it; fallback is a focusable status text that updates on focus |
| R-4 | The pt-BR text has errors | Medium | Poor translation | Marked draft until reviewed (Q-4); placeholder checks are automatic, meaning is human |
| R-5 | The pseudo-locale test is slow or flaky | Low | CI time | Moves behind a feature if it exceeds the budget of section 11 |
| R-6 | Bundled translation of plural forms or contexts behaves differently from the Rust catalogue | Low | Inconsistent words | One `.po` source; a test compares the same message through both paths |
| R-7 | Two epics add `ui.*` keys at once | Medium | Merge conflict in `settings.rs` | The orchestrator integrates one key-adding epic at a time |
| R-8 | An accessibility claim is read as a conformance statement | Low | Over-claim | The plan and hand-off report measured criteria only (section 4.2) |

## 17. Stop conditions

The senior stops and reports (reason, what was tried, options, recommendation) when:

- A premise is false: the tokens, `Motion`, `Metrics`, `@tr` use or the router of EPIC-008 do not exist as described, or bundled translations do not work as verified in this plan.
- A change outside the file scope, a dependency outside the allow-list (including a crate for `.po` reading before Q-2 is answered, or the extraction tool before Q-3), own `unsafe` or an `allow(unsafe_code)` would be needed.
- A task still fails after three reasoned attempts at its cause.
- A test would have to be disabled, skipped or weakened.
- The real engine, game data or a network access would be needed.
- The section 6.4 additions are not yet in the shared definitions (`TASK-332` and later do not start).

## 18. Rollback

The branch is discarded before integration, or the integrated commits are reverted in reverse order. Unsafe after release: a user's `config.toml` containing `ui.text_scale`, `ui.reduce_motion` or `ui.focus_style` is rejected by an older version (unknown keys are `RF-CFG-001`). Mitigation: the keys are added in one release and not removed afterwards; catalogue files are data and can be replaced.

## 19. Parallelisation

- Pure tests and tools (`TASK-330`, `TASK-331`, `TASK-337`, `TASK-345`) are independent and can run first. `TASK-332` and any other task touching `settings.rs` conflict with EPIC-010, 011, 013 and 021 key additions; one key-adding epic is integrated at a time and the drift test rebased.
- Tasks in `crates/reforgeon-app/` are serial inside the crate and share it with EPIC-013 and EPIC-008 delivery 2; one senior in that crate at a time. This epic follows EPIC-013 `TASK-255` (focus report, prompts).
- The TV mode of EPIC-008 delivery 2 must be audited again by `TASK-330` and `TASK-335` when it lands (the token set A is in the matrix from the start).
- The orchestrator integrates first: the shared-definitions additions of section 6.4.

## 20. Hand-off for review

The reviewer receives this epic, its acceptance criteria, the public contracts, the diff against the branch point and the final commit. The hand-off lists the commits with the verification result of each, each acceptance criterion as pass or fail, deviations with reasons, the open questions below, and what was not verified (screen readers other than those tried, Linux and macOS, translation quality, the in-game menu).

Open questions for the owner:

- **Q-1 (closed, recommended answer)**: The division of labour of section 6.2 holds: EPIC-008 keeps the first pass and the reduced-motion flag and variable; this epic measures and configures.
- **Q-2 (open, new dependency)**: Hand-written `.po` reader for Rust-side strings (recommended: about 150 lines, bounded, property-tested, no new crate) or approve a crate such as `rspolib`?
- **Q-3 (open, new developer tool)**: Extraction with an existing tool installed outside the workspace and pinned, or one own script for both sides?
- **Q-4 (closed, recommended answer)**: The owner or a volunteer reviews pt-BR; until then the `.po` header says `Language-Team: draft` and the About screen says so.
- **Q-5 (closed, recommended answer)**: `ui.language` accepts `system` if `TASK-338` confirms that the toolkit detects the locale; otherwise only tags (D-5).
- **Q-6 (closed by the EPIC-008 decision)**: No crate and no own `unsafe` for the system reduced-motion setting; it is read only if the toolkit exposes it, otherwise `system` behaves as off and `NFR-A11Y-004` stays partly open (D-9).
- **Q-7 (closed, recommended answer)**: The overlay keys `overlay.reduced_motion`, `overlay.high_contrast` and `overlay.scale` of EPIC-021 stay as overrides; the overlay uses the stronger of the two (D-16).
- **Q-8 (closed)**: The testing backend is an approved dev-dependency (EPIC-008 Q-7).
- **Q-9 (closed, recommended answer)**: No third language soon; `TASK-349` stays reserved.
