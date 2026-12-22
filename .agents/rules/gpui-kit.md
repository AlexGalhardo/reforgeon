# GPUI Kit

`reforgeon-app` is built with GPUI Kit (`gpui-kit` 1.0.0, Apache-2.0; ADR-0020).

## Structure

- Only `reforgeon-app` depends on GPUI Kit, and no crate depends on `reforgeon-app`. Among workspace crates the app depends on `reforgeon-core` only (dev-dependencies for test data aside). `tests/layering.rs` enforces this.
- No `unsafe` in the crate; the same test scans `src/`.
- `app.rs` holds one view, `ReforgeonApp`, which implements `Render`; each screen is a `render_*` method. `run_launcher` calls `gpui_kit::init` and wraps the view in `gpui_kit::component::Root`.

## Rules

- The UI renders state and calls `reforgeon_core`; it holds no business logic. The CLI must be able to do everything the GUI does.
- Colours come from `ForgePalette` in `theme.rs`, which has a dark and a light mode. No colour literal in a screen. Add a new colour to the palette in both modes.
- The approved screens, copy, focus order and tokens in `docs/design/` are the design reference. Their component and file names for an earlier toolkit are historical.
- Long work runs off the UI thread (a thread or the background executor). The view reads a snapshot, shows progress and offers cancel.
- Every interactive element is to be reachable by keyboard and gamepad with a visible focus state; define empty, error, loading and disabled states.
- Game and job states use the canonical names from `docs/sdds/000-shared-definitions.md`, with the one exception its section 3.1 defines.
- Verify with a real run and a screenshot or a test; a mock is not evidence.

## Known gaps (read from the code on 2026-12-22)

Do not report these as done, and do not copy them into new screens without saying so.

- No focus handle or key binding is defined, and controllers are listed but do not navigate the launcher.
- User text is written as English literals; there is no localisation mechanism.
- Spacing, radii and sizes are `px` literals in `app.rs`; there are no dimension tokens.
- `--reduced-motion` is parsed but not passed to the window.
- The launcher keeps its own game list and settings (`forge.rs`), and the `Backend` seam of `backend.rs` is not used by the view.
