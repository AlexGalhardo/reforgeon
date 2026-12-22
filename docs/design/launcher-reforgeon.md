# REFORGEON launcher, version 2 of model B (Shelf)

Status: approved by the maintainer on 2026-11-28, reviewed set at commit `e26be56` (the decisions are in section 8.1 and in `README.md`); `TASK-601` then made "Start the game" the primary action of F14. The launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)): read the Slint specification in this file as historical. How closely the GPUI Kit screens follow this design has not been audited. All game names, identifiers and covers are generic placeholders. No game art, console logo or trademark appears in any file.

## Summary

- One design that evolves model B, the model the maintainer chose. It is not a new visual direction: the tokens, the type, the sidebar-and-content shell and 16 of the components stay.
- The flow a non-technical person completes without reading: choose or drop the disc image, choose the folder, Build, then open the folder or start the game. No setting sits in the flow.
- The console is detected and shown as a plain text badge. The build target is a quiet choice with "This computer" preselected and Android listed as not available yet.
- Everything technical (compatibility levels, evidence, engine reference, stage list, log, identifiers) sits behind one "Details" control.
- This file holds the audit of the current launcher (section 1), the 32 screens and where each state of the plan is drawn (2), navigation and input (3), the focus order for keyboard and gamepad (4), the 1280 by 720 check (5), the copy deck (6), the specification for Slint (7) and the decisions of the review and the points still open (8).
- Process and tools: `README.md` in this folder. Tokens: `design-system-b.md` and `tokens/b/`.

## 1. Audit of the current launcher (`TASK-590`)

Source: `crates/reforgeon-app/ui/` on `release/v0.7.0`, read only. The simple flow is the one of `docs/plans/025-simple-build-flow.md` (section 6.7) and the decisions of `docs/plans/025-decisions.md`. Verdicts:

- **Keep**: used as it is.
- **Change**: stays, with a different arrangement, text or content.
- **Move**: stays, but moves behind "Details" (decision D-8) and leaves the first path.
- **Remove**: leaves the launcher.
- **New**: does not exist today.

### 1.1 Screens

| Current screen | What it shows today | Verdict | Reason and new place |
| --- | --- | --- | --- |
| Sidebar (`screens/shell.slint`) | Drawn mark and text name, Library, Jobs, Engine, Settings, state, compatibility-group and region filters, theme toggle | Change | The approved logo replaces the drawn mark. Entries become Home, Library, Settings, Details. Filters leave the sidebar and the library toolbar takes a console filter. The theme toggle stays. Offline mode is a start option (`--offline`) and shows as a status line |
| Tray (`screens/shell.slint`) | Job text, progress, "Show job" | Keep | Stays on every screen while a build runs. Text uses the plain stage words and elapsed time, never a percentage that is not measured |
| Library (`screens/library.slint`) | Grid and list, search, sort, state and compatibility-group and region filters, "Add disc", level badge on each tile | Change | Console badge and a plain status word replace the level badge. Region and compatibility filters move to Details. A console filter is added. Empty and loading states are designed |
| Game detail (`screens/detail.slint`) | Title, level and state tags, Play, Stop, Analyse, Game settings, Remove, six section tabs, evidence ladder, last build, identity | Change | The main part keeps the title, console badge, status, "Start the game" (decision D-9: never "Play"), "Build again" and "Open folder". Tabs, evidence ladder, last build, identity, Analyse and the per-game settings link move behind "Details" |
| Jobs (`screens/jobs.slint`) | Job list, stages, log, copy, cancel | Move | Under "Details". The live build view of the flow replaces it for the job the user just started |
| Engine (`screens/engine.slint`) | Engine state, reference, tools, network, the download toggle and a notice that the consent dialog does not exist | Move | Under "Details". The toggle leaves (decision D-6): the consent dialog is the control |
| Settings (`screens/settings.slint`) | A generic form generated from the registry, scope switch, per-key reset, About | Change | Reduced to Appearance and Updates, plus About (plan section 6.8). The per-game settings screen is not touched (decision D-7) |
| Import dialog (`screens/dialogs.slint`) | Typed path, Check, Add to library | Remove | The drop zone and the file chooser replace it. A typed path stays inside the chooser |
| Remove dialog | Confirmation, safe action first | Keep | Same structure, plain text |
| Close dialog | Running jobs on close | Keep | Same structure, plain text |
| Banner and toast (`app.slint`) | Banner line, toast with the notice | Change | One Notice component (information, warning, error, success) carries text, a glyph and actions, so colour is never the only cue |
| Home | Does not exist | New | First screen: drop zone, folder, Build, status, Details |
| Choose-folder state, Finished, Failed, Cancelled, Stop confirmation | Do not exist | New | States of Home (plan section 6.7) |
| Download consent and engine preparation | Do not exist | New | Dialog and a preparation state (plan section 6.6) |
| Key-file prompt | Does not exist | New | ADR-0016: the project cannot provide the file |
| Target picker | Does not exist | New | ADR-0018: "This computer" and "Android" (not available yet) |
| Gallery (`gallery.slint`, example) | Every component and state | Change | Updated in delivery 2 for the new and changed components |

### 1.2 Components

| Current component | Verdict | Change |
| --- | --- | --- |
| Button | Keep | A large size is added for the one primary action of a screen |
| ButtonPrompt | Keep | None |
| Card | Keep | Used for Details content |
| CBadge (compatibility level) | Move | Used only behind "Details". It leaves the tile and the list row |
| Dialog | Keep | Content is a slot filled by the consent dialog, the stop confirmation and the key-file prompt |
| FactList | Keep | Used behind "Details" |
| FocusRing | Keep | None |
| GameTile | Change | Console badge and a plain status word instead of the level badge; the identifier leaves the tile |
| IconButton | Keep | None |
| ListRow | Change | Same as the tile; state and level columns become console and status |
| LogView | Move | Behind "Details" |
| NavItem | Keep | None |
| ProgressBar | Keep | An unmeasured wait uses the indeterminate kind and never shows a percentage |
| SearchField | Keep | None |
| StageList | Change | Six steps in plain words with the elapsed time of each; names are the ones of plan section 6.7 |
| Tab | Keep | Used for the sections behind "Details" |
| Tag | Keep | The label is the plain status word. The canonical state name stays in the accessible description and in Details |
| Toast | Keep | Notices of the flow use Notice instead |
| Toggle | Keep | Used by the Updates setting |
| Drop zone | New | Choose or drop the disc image: default, hover, focus, drag over, wrong type, disabled |
| Path field | New | The folder row: empty, filled, hover, focus, error, disabled |
| Console badge | New | Neutral text badge with a neutral glyph: the console is detected, never asked |
| Target option | New | One row of the target picker: selected, default, hover, focus, not available yet |
| Notice | New | Information, warning, error and success, with actions; the key-file prompt is a warning Notice |
| Disclosure | New | The one "Details" control: collapsed or expanded |
| Step row | New | One of the six build steps: done, running, waiting, failed |
| Slider and Select (design system only) | Keep | Not in the Slint application today and not used by any screen of this version |

### 1.3 What the audit decided

- The change is an arrangement and a vocabulary, not a new look: colours, type, spacing, radii and motion are those of design system B.
- The compatibility level, the evidence ladder, the engine reference, the stage list and the log are not removed. They are reachable from one "Details" control on the game page and from the Details entry of the sidebar.
- The brand asset is monochrome (see the tokens section), so no brand colour is invented.

## 2. Screens and exports

The screens are built by `docs/design/tools/build_launcher_v2.py` from design system B version 2 and exported to PNG in the local-only folder `development/launcher-ui/launcher-b2/`. The folders are `light` and `dark` (every screen at 1920 by 1080), `high-contrast` (three screens) and `small-1280x720` (every screen, light). A file is named `<id> <title> (<mode>).png`, and the small ones `<id> <title> (light, 1280x720).png`. The FigCraft file is `launcher-b2.figcraft` in the parent folder.

| Id | Screen | What it shows | Main components |
| --- | --- | --- | --- |
| F01 | First run | Welcome sentence, the three steps with everything empty, Build disabled with its reason | DropZone, PathField, ButtonLarge, Disclosure |
| F02 | Drag over | A file is above the window | DropZone (DragOver) |
| F03 | Checking the disc | The disc is being identified, with a Stop action | Card, ProgressBar (indeterminate), Button |
| F04 | Disc found, choose a folder | Console detected and shown, folder still empty | ConsoleBadge, PathField |
| F05 | Ready to build | Disc and folder chosen, Build focused | ButtonLarge (Focus) |
| F06 | File cannot be used | A file that is not a disc image was chosen | Notice (error) |
| F07 | Game cannot be built | The main program could not be read | Notice (error), Button |
| F08 | Not enough free space | The drive cannot hold the build | Notice (warning), Button |
| F09 | Building | The step in plain words, time so far, six steps | StepRow, ProgressBar (indeterminate) |
| F10 | Building, long | The same after more than an hour | StepRow |
| F11 | Stop the build | Confirmation dialog, focus on the safe action | Dialog panel |
| F12 | Stopped | The build was cancelled, nothing was added | Notice (information), ButtonLarge |
| F13 | Build failed | A plain sentence, two actions, Details open | Notice (error), Disclosure, StepRow |
| F14 | Build finished | Where it is, size, time, the limits; "Start the game" is the primary action, then Open folder and Build another | Notice (success), ButtonLarge |
| F15 | Offline | The build tools cannot be downloaded | Dialog panel, Tag |
| F16 | Target picker | "Build for" opened in place: This computer selected, Android not available yet | TargetOption |
| F17 | Not available on this computer | The system cannot build; the choose controls are disabled | Notice (information), DropZone (Disabled) |
| F18 | Saving to your folder | The last phase, with byte progress | ProgressBar (determinate) |
| L01 | Library grid | 18 placeholder games from two guests, a build running in the tray | GameTile, ConsoleBadge, Tag, Tab, SearchField |
| L02 | Library list | The same games as rows | ListRow |
| L03 | Library empty | No games yet | ButtonLarge |
| L04 | Library loading | Placeholder shapes and a sentence, no spinner | none new |
| L05 | Game page | Start the game, Build again, Open folder, one Details control | ButtonLarge, ConsoleBadge, Disclosure |
| L06 | Game page with Details | Sections, compatibility levels, identity, tools | Tab, CBadge, Card |
| E01 | Download needed | Consent, asked once, with size and origin | Dialog panel, Disclosure |
| E02 | Download needed, file list | The list of files, with name, size and host | Dialog panel |
| E03 | Getting ready | First-time preparation with byte progress | ProgressBar (determinate) |
| E04 | Key file needed | The prompt for a disc that needs a key file | Dialog panel |
| E05 | Key file not found yet | The same prompt after Check again found nothing | Notice (warning) |
| S01 | Settings | Appearance, Updates, About | Tab, Toggle, Card |
| S02 | Details, builds | The builds of this session with steps and log | StepRow, Tag |
| S03 | Details, build tools | The state of the build tools | Card |

The high-contrast check holds F05 (the focus ring and the primary action), F09 (progress and steps) and L01 (the densest screen).

### 2.1 Where each state of the plan is drawn

The states of `docs/plans/025-simple-build-flow.md` section 6.7 that reuse a component without needing their own screen:

| State of the plan | Where |
| --- | --- |
| Dragging over, wrong type | F02, and DropZone (WrongType) on the components page |
| Several files dropped | A Notice (information) in step 1, text in the copy deck |
| Disc recognised, already imported, moved image, same serial and other image | Step 1: the found panel of F04, or a Notice in the same place (F06 shows the position) |
| Invalid file, not a disc of a supported console, damaged image | F06, with the text of the plan |
| Unsupported disc | F07 |
| Folder refused (missing, not local, name taken, drive cannot hold, not writable, too long) | PathField (Error) with the sentence under the field; text in the copy deck |
| Folder synced online | A Notice (information) under the folder row |
| A picker is open | The drop zone and the folder button are disabled and the sentence "Choose in the window that opened." replaces the sub line |
| Low disk space | F08 |
| Download needed, downloads turned off, offline | E01, E02 and F15 |
| Build tools not recognised | A Notice (error) at the top of Home |
| Not available on this system | F17 |
| Preparing, reading, checking the game, building, saving | E03, the checking card of F03, F09 and F10, F18 |
| Stop confirmation, cancelled, failed, finished | F11, F12, F13, F14 |
| Details | The Disclosure on Home and on the game page; F13, L06, S02 and S03 show what is inside |

## 3. Navigation and input

```text
Home ──(Build)──▶ building ──▶ finished ──(Start the game / Open folder / Build another)
  │                  │  └─(Stop)─▶ stop dialog ─▶ stopped ──(Build again)
  │                  └────────────▶ failed ──(Try again / Details)
  ├─ drop zone ──▶ file chooser (native dialog, or the built-in browser)
  ├─ Change (Build for) ──▶ target list, in place
  ├─ first Build on a new computer ──▶ download needed ──▶ getting ready
  └─ a disc that needs a key file ──▶ key-file prompt

Sidebar: Home · Library ──▶ game page ──▶ Details (one control) · Settings · Details
```

- Four destinations: Home, Library, Settings, Details. Details holds the builds and the build tools (decision D-8). Back (Escape, gamepad B) goes up one level and never leaves the application. On a destination it does nothing.
- Layers are the download dialog, the stop confirmation, the key-file prompt and the file chooser. Back closes the top layer first and returns the focus to the control that opened it.
- The game console is detected from the disc. No screen asks for it. The "Build for" row is the only target choice.

### 3.1 Input

The actions are those of EPIC-013 (`crates/reforgeon-app/src/input/action.rs`). The gamepad column names the buttons by position.

| Action | Keyboard | Gamepad | Where it matters |
| --- | --- | --- | --- |
| Move | Arrow keys | D-pad, left stick | Everywhere |
| Next or previous control | Tab, Shift+Tab | not used (the D-pad does it) | Everywhere |
| Accept | Enter, Space | A (south) | Drop zone, buttons, Disclosure, rows |
| Back | Escape | B (east) | Closes the top layer, goes up one level |
| Build | F5 | X (west) | Home, when Build is enabled |
| Run (Start the game) | Ctrl+Enter | not used (Accept on the button) | Game page and the finished screen, when a build exists. It never starts a build |
| Search | `/`, Ctrl+F | Y (north) | Library |
| Grid or list | G | View button | Library |
| Next region | F6 | not used | Sidebar, content, tray |
| Next or previous section | Ctrl+Tab, Ctrl+Shift+Tab | LB, RB | Sidebar destinations |
| Page up or down | Page Up, Page Down | LT, RT | Library, lists |

A disabled Build stays focusable and its accessible description says why it is disabled (plan section 6.9).

## 4. Focus order (`TASK-597`)

Tab and the D-pad visit the controls in the order below. The order is the same at 1920 by 1080 and at 1280 by 720, because both layouts are one column; only the library grid changes its number of columns. The ring is the `Focus/ring` style (2 px ring, 2 px gap) in every mode, yellow in high contrast. "Initial" is the control that has the focus when the screen opens.

### 4.1 Home and the flow

| Screens | Initial | Order | Back | Notes |
| --- | --- | --- | --- | --- |
| F01, F02, F06 | The drop zone | Sidebar items, drop zone, Choose folder, Change, Build (disabled, still reachable), Details | Nothing | F02 is a drag, not a focus state |
| F17 | Details | Sidebar items, Change, Build (disabled, still reachable), Details | Nothing | The drop zone and Choose folder are disabled and skipped |
| F03 | Stop | Sidebar items, Stop, Choose folder, Change, Build, Details | Stops the check (same as Stop) | Choose folder and Change stay usable while the disc is checked |
| F04, F08 | Choose folder | Sidebar items, Choose another disc, Choose folder, the notice actions (F08: Choose another folder, Check again), Change, Build (disabled), Details | Nothing | |
| F05 | Build | Sidebar items, Choose another disc, Choose folder, Change, Build, Details | Nothing | |
| F16 | Change | Sidebar items, Choose another disc, Choose folder, Change, This computer, Build, Details | Closes the target list and returns to Change | Android is disabled, so Tab and the D-pad skip it and its reason is in its accessible description. The ring is drawn on Change, the control that opened the list |
| F07 | Choose another disc (in the notice) | Sidebar items, Choose another disc (disc panel), Choose another disc (notice), Choose folder, Change, Build, Details | Nothing | |
| F09, F10, F18 | Stop | Sidebar items, Stop | Opens the stop confirmation | The step list is read-only and is announced, not focused. Details is not shown while building |
| F11 | Keep building | Stop, Keep building (the dialog traps nothing: Back closes it) | Closes the dialog; focus returns to Stop | Initial focus is the safe action |
| F12 | Build again | Sidebar items, Choose another disc, Choose folder, Change, Build again, Details | Nothing | |
| F13 | Try again | Sidebar items, Try again, Copy details, the Details control (open) | Collapses Details if open | The log is read-only text inside Details and scrolls with the arrow keys once focused |
| F14 | Start the game | Sidebar items, Start the game, Open folder, Build another, the Details control | Nothing | Start the game is the primary button. Ctrl+Enter (Run) does the same; it never starts a build |
| F15 | OK | OK only | Closes (same as OK) | Layer; focus returns to Build |

### 4.2 Dialogs of the setup

| Screens | Initial | Order | Back | Notes |
| --- | --- | --- | --- | --- |
| E01 | Download and build | Not now, What will be downloaded, Download and build | Not now (no request is made) | Tab wraps inside the dialog and never leaves it. Focus returns to Build |
| E02 | Download and build | Not now, What will be downloaded (expanded), the file list (scrolls), Download and build | Not now | The file list takes the focus with Tab and scrolls with the arrow keys |
| E03 | Stop | Sidebar items, Stop | Stops after the confirmation of the plan (files already downloaded are kept) | |
| E04, E05 | Check again | Cancel, Open the keys folder, Check again | Cancel | Focus returns to Build or to Choose another disc, whichever opened it |

### 4.3 Library, game page, settings and Details

| Screens | Initial | Order | Back | Notes |
| --- | --- | --- | --- | --- |
| L01 | The last focused tile (the first when none) | Sidebar items, search, sort, grid, list, Build a game, console tabs, tiles in reading order, Show in the tray | Nothing | The arrows move over the tiles; Left at the first column goes to the sidebar. Page up and down move a screen. The tray is one tab stop |
| L02 | The last focused row | As L01, with rows instead of tiles | Nothing | Up and Down move over rows; View or G switches back to the grid and keeps the focused game |
| L03 | Build a game | Sidebar items, search (disabled, skipped), Build a game | Nothing | |
| L04 | The sidebar item Library | Sidebar items, Build a game | Nothing | The placeholder shapes are not focusable. The sentence is announced once |
| L05 | Start the game | Back to Library, Start the game, Build again, Open folder, Details, Remove from library | Back to Library | |
| L06 | Start the game | As L05, then the section tabs, the compatibility card (read-only, skipped), Analyse, Game settings | Collapses Details, then goes to the Library | Left and Right switch section tabs |
| S01 | The theme control | Sidebar items, theme control (one stop, Left and Right choose), automatic updates, Licences | Nothing | |
| S02, S03 | The section tab | Sidebar items, Builds, Build tools, then the list or the cards | Nothing | On Builds: the job list (Up and Down), Copy details, Stop |

The compatibility levels, evidence and identity inside Details are read-only and are not tab stops; screen readers read them as a list (plan section 6.9 for the live region rule).

## 5. The 1280 by 720 check (`TASK-597`)

Every screen was exported at 1280 by 720 in light mode and looked at (`small-1280x720/`). The sidebar keeps its 248 px, the reading column keeps `size/flow-width` (760 px) and fits in the 1032 px that remain. What changes:

| Screen | Change at 1280 by 720 |
| --- | --- |
| Home screens | The gaps between the steps shrink from `space/6` to `space/3`, the line under the title is hidden (the numbered steps say the same), the drop zone is 48 px lower than `size/drop-zone-height`, and the found panel puts the console badge on the line of the sentence. Every Home state then fits, including the two with a notice (F06, F08) and the one with the target list open (F16). The longest state (F13 with Details open) shows the error code and the last two log lines only; the step list stays reachable from Details of the sidebar |
| F09, F10, F11 | The game line under the title is hidden, because the step list needs the height |
| L01 | Four tiles per row instead of seven; the view scrolls, so the last visible row is cut by the viewport, not by a layout fault |
| L02 | Nine rows; the list scrolls |
| L06 | The "Last build" card is hidden, the cover is smaller and the gaps shrink, so the whole page fits; the compatibility card narrows and keeps one line per level |
| Toolbar | The search field narrows from 280 to 220 px |
| Text size | Unchanged. Type does not shrink. At 200 percent text the columns reflow instead (not tested, EPIC-018) |

## 6. Copy deck (`TASK-598`)

Every string of the flow, in plain English, one table per group of screens. The text comes from `docs/design/tools/copy_b2.py`, from which the screens are drawn and this deck is written (`python -I docs/design/tools/gen_copy_deck.py`; with `--check` it fails when this file differs from the source).

- The key is the stable name the localisation epic (EPIC-018) will use. Portuguese is left to that epic: it adds a column here and a catalogue in the application. Nothing here is translated.
- A word in braces is filled by the application.
- Rules the check enforces on the main path (every group except "Behind Details"): no error code, no compatibility level, no word about evidence, engine or stage, and no sentence that says a game plays. "Build tools" is the plain name of what the plan calls the engine and the toolchain.
- The failure catalogue of `docs/plans/025-simple-build-flow.md` section 6.7 (one plain sentence per error code) is unchanged and stays there. This deck covers what the screens draw and the states that reuse a drawn component.
- The folder `Documents\Built games` and the game names are samples of the drawn screens, not strings of the application.

<!-- copy-deck:start -->

### 6.1 Shell

Screens: every screen.

| Key | English text |
| --- | --- |
| `nav.home` | Home |
| `nav.library` | Library |
| `nav.settings` | Settings |
| `nav.details` | Details |
| `status.tools_ready` | Build tools ready |
| `status.tools_missing` | Build tools not downloaded yet |
| `status.offline` | Offline |

### 6.2 Home and the three steps

Screens: F01 to F18.

| Key | English text |
| --- | --- |
| `home.welcome` | Welcome to REFORGEON |
| `home.welcome_text` | Build a game from a disc you own, on this computer. REFORGEON never downloads games and never changes your disc image. |
| `home.title` | Build a game from your disc |
| `home.lead` | Three steps: choose your disc, choose a folder, press Build. |
| `step.disc` | Choose your game disc |
| `step.folder` | Choose where to save the game |
| `step.build` | Build |
| `folder.chosen` | Documents\Built games |
| `target.label` | Build for |
| `target.value` | This computer |
| `target.change` | Change |
| `build.button` | Build |
| `build.reason` | Choose a disc and a folder to continue. |
| `build.reason_folder` | Choose a folder to continue. |
| `build.reason_disc` | Choose a different disc to continue. |
| `build.reason_space` | Choose another folder to continue. |
| `build.reason_unavailable` | Building is not available on this computer. |
| `build.ready` | Ready to build. |

### 6.3 Drop zone

Screens: F01, F02, F06, F17.

| Key | English text |
| --- | --- |
| `zone.title` | Drop your disc image here |
| `zone.sub` | or click to choose one |
| `zone.hint` | A disc image is a file copy of a game disc, usually ending in .iso or .chd. Use only discs you own. |
| `zone.over` | Drop the file to use it. |
| `zone.wrong` | This is not a disc image. |
| `zone.wrong_sub` | Drop a .iso or .chd file. |

### 6.4 Checking and recognised

Screens: F03, F04, F05.

| Key | English text |
| --- | --- |
| `check.title` | Checking the disc... |
| `check.file` | game-disc.iso |
| `check.stop` | Stop |
| `found.title` | Found a {console} game. |
| `found.facts` | Size: 4.2 GB. |
| `found.name` | Game Title 04 |
| `found.change` | Choose another disc |
| `check.game` | Checking the game... |
| `read.title` | Reading your disc... |

### 6.5 Notices of the flow

Screens: F06, F07, F08, F17 and step 1 or 2.

| Key | English text |
| --- | --- |
| `unavailable.title` | Building is not available on this computer |
| `unavailable.text` | Building games has only been tested on Windows 11 with an Intel or AMD processor, and it is not available on this computer. |
| `invalid.title` | This file cannot be used |
| `invalid.text` | REFORGEON reads .iso and .chd disc images. Choose a different file. |
| `unsupported.title` | This game cannot be built |
| `unsupported.text` | REFORGEON could not read this game's main program. The disc image may be damaged, or this game is not supported yet. Nothing was changed. |
| `unsupported.action` | Choose another disc |
| `space.title` | Not enough free space |
| `space.text` | This needs at least 9.5 GB on drive C:, and 3.1 GB is free. Free some space or choose another folder. |
| `space.action_folder` | Choose another folder |
| `space.action_again` | Check again |
| `several.text` | Only one disc can be built at a time. The first file was used. |
| `already.title` | This disc is already in your library |
| `already.text` | Using it as it is. |
| `already.built` | You already built this game. Building again saves a new copy. |
| `relocated.text` | This disc was found in a new place. Your library now uses this file. |
| `samegame.title` | A different image of this game is already in your library |
| `samegame.text` | Choose that image, or remove the old one in the Library first. |
| `picker.open` | Choose in the window that opened. |
| `folder.notfound` | That folder does not exist. Choose another folder. |
| `folder.notlocal` | Choose a folder on a drive of this computer. Network and device paths are not supported. |
| `folder.synced_title` | This folder is synced online |
| `folder.synced_text` | The saved game would be uploaded to your OneDrive. You can choose another folder. |
| `folder.taken` | Another program created a folder with the same name at the same moment. Nothing was replaced. Try again. |
| `folder.drive` | This drive cannot hold files this large. Choose a drive formatted as NTFS or exFAT. Nothing was added. |
| `folder.notwritable` | REFORGEON cannot save in that folder. Choose a folder you can write to, such as Documents. |
| `folder.toolong` | That folder path is too long. Choose a shorter one, such as a folder near the top of a drive. |
| `tools.off` | Downloads are turned off in your settings. |
| `tools.unknown` | This version of REFORGEON does not know the build tools it is set to use. Update REFORGEON and try again. |

### 6.6 Building and saving

Screens: F09, F10, F11, F18.

| Key | English text |
| --- | --- |
| `saving.title` | Saving to your folder... |
| `saving.line` | Saving: {done} of {total} |
| `saving.note` | Do not remove the drive. |
| `building.title` | Building the game |
| `building.step` | Step {n} of 6: {name} |
| `building.elapsed` | Time so far: {time} |
| `building.note` | This can take a long time. Keep this window open. |
| `building.stop` | Stop |
| `step.1` | Reading the disc files |
| `step.2` | Finding the game's main program |
| `step.3` | Converting the game's program |
| `step.4` | Searching for more program parts |
| `step.5` | Converting more program parts |
| `step.6` | Building the program |
| `stop.title` | Stop the build? |
| `stop.text` | The work done so far is discarded. Downloaded build tools are kept. |
| `stop.keep` | Keep building |
| `stop.stop` | Stop |

### 6.7 How it ends

Screens: F12, F13, F14.

| Key | English text |
| --- | --- |
| `finished.nostart` | No start file was made, because the data folder of REFORGEON has a name this version cannot use safely. Start the game from REFORGEON. |
| `finished.leftover` | A temporary folder named {name} from an earlier stopped build is in this folder. It is safe to delete it. |
| `finished.run_failed` | The game stopped with an error. Open Details to see what was reported. |
| `cancelled.leftover` | A temporary folder named {name} could not be removed. It is safe to delete it. |
| `cancelled.title` | Stopped |
| `cancelled.text` | Nothing was added to your folder. |
| `cancelled.action` | Build again |
| `failed.title` | The build did not finish |
| `failed.text` | The build stopped with an error. This disc may not be supported yet. Open Details to see what the build tools reported. |
| `failed.retry` | Try again |
| `failed.copy` | Copy details |
| `finished.title` | The build finished |
| `finished.text` | The build tools reported no errors. Whether the game starts and plays correctly has not been checked. If it does not start, open Details. |
| `finished.saved` | Saved in |
| `finished.size` | Size |
| `finished.time` | Time |
| `finished.limits` | This folder works only on this computer, and only while REFORGEON and its data are still installed here. It is made from your own disc and is for your use only: please do not share it. Saves made from this folder are kept apart from the saves REFORGEON keeps. |
| `finished.start` | Start the game |
| `finished.start_note` | Start the game starts it from REFORGEON, with the saves REFORGEON keeps. |
| `finished.open` | Open folder |
| `finished.another` | Build another |

### 6.8 Behind Details

Screens: F13, L06, S02, S03.

| Key | English text |
| --- | --- |
| `details.label` | Details |
| `details.code` | Error code |
| `details.title` | Details |
| `details.tab.builds` | Builds |
| `details.tab.tools` | Build tools |
| `details.tools_state` | Ready |
| `details.tools_ref` | Reference 3f2a9c1 |

### 6.9 Offline, download and preparing

Screens: F15, E01, E02, E03.

| Key | English text |
| --- | --- |
| `consent.once` | Download this time and build |
| `offline.title` | Build tools cannot be downloaded |
| `offline.text` | REFORGEON was started in offline mode, so it cannot download its build tools. Start it again without the offline option. |
| `offline.ok` | OK |
| `consent.title` | Download needed |
| `consent.text` | REFORGEON needs to download its build tools before it can build a game. This happens once. |
| `consent.size` | Download size: 361 MB. Disk space used afterwards: about 2.2 GB. |
| `consent.hosts` | Files come from `github.com`, `www.python.org` and `frippery.org`; GitHub files come from GitHub's own download servers. Each file is checked before it is used. Those servers can see your internet address, like any download. Nothing about you or your games is sent. |
| `consent.list` | What will be downloaded |
| `consent.go` | Download and build |
| `consent.no` | Not now |
| `prepare.title` | Getting ready (first time only) |
| `prepare.line` | Downloading build tools: {done} of {total} files, {size_done} of {size_total} |
| `prepare.next` | Then: unpacking build tools, checking build tools |
| `prepare.note` | You can stop at any time. Files already downloaded are kept. |
| `prepare.stop` | Stop |

### 6.10 Target picker

Screens: F16.

| Key | English text |
| --- | --- |
| `target.title` | Build for |
| `target.computer` | This computer |
| `target.computer_detail` | Build here and play on this computer |
| `target.android` | Android |
| `target.android_detail` | Not available yet |

### 6.11 Key file

Screens: E04, E05.

| Key | English text |
| --- | --- |
| `key.ok_title` | Key file found |
| `key.title` | A key file is needed for this disc |
| `key.text` | PlayStation Portable discs are protected. To build this game, REFORGEON needs a key file that you provide. The project cannot provide this file and does not say where to get it. |
| `key.place` | Put the file in the REFORGEON keys folder, then press Check again. |
| `key.private` | Your key file stays on this computer. REFORGEON never uploads it and never writes it to a log. |
| `key.open` | Open the keys folder |
| `key.again` | Check again |
| `key.cancel` | Cancel |
| `key.missing_title` | The key file was not found yet |
| `key.missing_text` | Put the file in the keys folder, then press Check again. |

### 6.12 Library

Screens: L01 to L04.

| Key | English text |
| --- | --- |
| `library.title` | Library |
| `library.count` | {n} games |
| `library.search` | Search by name |
| `library.sort` | Sort: Name |
| `library.add` | Build a game |
| `library.all` | All consoles |
| `library.grid` | Grid |
| `library.list` | List |
| `library.empty_title` | Your library is empty |
| `library.empty_text` | Games you build appear here. |
| `library.loading` | Loading your library... |
| `library.col_title` | Title |
| `library.col_console` | Console |
| `library.col_status` | Status |
| `library.col_played` | Last played |
| `tray.text` | Building Game Title 04. Step 3 of 6: Converting the game's program. Time so far: 4:12 |
| `tray.show` | Show |
| `status.built` | Built |
| `status.imported` | Not built yet |
| `status.building` | Building |
| `status.failed` | Build failed |
| `status.checking` | Checking |
| `status.unsupported` | Not supported yet |
| `status.update` | Update available |
| `status.running` | Running |

### 6.13 Game page

Screens: L05, L06.

| Key | English text |
| --- | --- |
| `game.back` | Library |
| `game.start` | Start the game |
| `game.again` | Build again |
| `game.folder` | Open folder |
| `game.remove` | Remove from library |
| `game.note` | Start the game starts it from REFORGEON, with the saves REFORGEON keeps. Whether it plays correctly has not been checked. |
| `game.last` | Last build |
| `game.last_text` | Built on 2026-11-26. Size: 412 MB. Time: 6 min 12 s. |
| `game.tab.overview` | Overview |
| `game.tab.builds` | Builds |
| `game.tab.saves` | Saves |
| `game.tab.patches` | Patches |
| `game.tab.mods` | Mods |
| `game.tab.reports` | Reports |
| `game.analyse` | Analyse |
| `game.settings` | Game settings |

### 6.14 Settings

Screens: S01.

| Key | English text |
| --- | --- |
| `settings.title` | Settings |
| `settings.appearance` | Appearance |
| `settings.theme` | Theme |
| `settings.theme_text` | System follows the light or dark setting of this computer. |
| `settings.theme_system` | System |
| `settings.theme_light` | Light |
| `settings.theme_dark` | Dark |
| `settings.theme_contrast` | High contrast |
| `settings.updates` | Updates |
| `settings.auto` | Check for updates automatically |
| `settings.auto_text` | Off by default. REFORGEON never installs anything without asking. |
| `settings.about` | About |
| `settings.version` | REFORGEON 0.7.0 |
| `settings.licence` | REFORGEON is free software under the GNU General Public License version 3. |
| `settings.licences` | Licences |

<!-- copy-deck:end -->

## 7. Specification for Slint (`TASK-599`)

For the app tasks of EPIC-025 (`TASK-481` to `TASK-488`) and for delivery 2 of EPIC-030 (`TASK-602` to `TASK-604`). It is written so that those tasks can be done without opening the FigCraft files: the screens are in section 2, the focus order in section 4, the text in section 6, and everything else is below. Names follow the existing code of `crates/reforgeon-app/ui/` (kebab-case, the `Ui` global as the one seam, no logic in a screen). EPIC-025 owns the final names of the model (`flow.rs`, `types.slint`, `plain.slint`); the data and behaviour listed here are what a screen needs, and a different name is fine if the data and behaviour stay.

### 7.1 Ground rules

- Slint 1.19.1 under its GPLv3 option, no new dependency, no new font. Text is Inter and Liberation Mono, already embedded.
- No colour, size, radius, duration or text is a literal in a screen or a component: colours come from `Palette`, sizes from `Metrics`, type from `Type`, durations from `Motion`, text from `@tr` through `plain.slint`.
- The main path shows no compatibility level, evidence, engine name, error code, stage name or identifier. They are drawn only behind the `Details` control and in the Details entry of the sidebar.
- The console is detected. No control asks for it. No console logo exists: the badge is text with a neutral drawn shape.
- Colour is never the only cue: every state has a glyph or a word (the Notice has a glyph and a title; the drop zone changes its sentence; the target option that is not available says why).
- Reduced motion: the indeterminate progress is a static segment plus the elapsed time (`Motion.reduced`); nothing else moves.
- The launcher is a desktop application from 1280 by 720. No touch layout exists, and Android is only a build target.

### 7.2 Tokens, fonts and the logo

| Item | What to do | Task |
| --- | --- | --- |
| Colour values | None change. `Palette` is regenerated unchanged | `TASK-602` |
| Version 2 tokens | `crates/reforgeon-app/tools/gen_tokens.py` also reads `tokens/b/typography.v2.json` and `tokens/b/dimension.v2.json` (or the two files are merged into `typography.json` and `dimension.json` in the same change). New names: `Type.lead-*`, `Type.lead-strong-*`, `Metrics.size-control-height-lg` (48), `size-flow-width` (760), `size-drop-zone-height` (208), `size-dialog-width` (480), `size-dialog-width-lg` (600), `size-logo-width` (192), `size-logo-width-lg` (320). The token test compares them | `TASK-602` |
| Scrim | The design uses `scrim`. The `Dialog` component uses `overlay-scrim`, which differs by a few levels in dark mode. Use `scrim` for the dialogs of the flow | `TASK-603` |
| Logo | Embed `docs/assets/brand/logo-light.png` and `logo-dark.png` with `@image-url`, show `logo-light` when `Palette.mode == ThemeMode.light` and `logo-dark` otherwise, `image-fit: contain`, width `size-logo-width` in the sidebar, accessible label "REFORGEON". It replaces the drawn `BrandMark` and the text name. Never recoloured | `TASK-603` |
| Icons | The mock-up draws its glyphs with font characters, because FigCraft has no icon set. In Slint every glyph is a drawn shape of `icons.slint` on the 16 by 16 grid, so it follows the theme and does not depend on a fallback font. Add to `IconKind`: `home`, `details`, `console`, `download`, `check`, `cross`, `info`, `warning`, `running`, `waiting`, `radio-on`, `radio-off`, `chevron-right`, `chevron-down`, `chevron-left`. `library` and `settings` stay. `jobs` and `engine` leave the sidebar | `TASK-603` |

### 7.3 Shared types

All in `types.slint` unless said. The flow model of `TASK-481` sets them; the screens only read them.

```slint
export enum ConsoleKind { ps2, psp }
export enum ZoneState { idle, drag-over, wrong-type, disabled }
export enum FieldState { empty, filled, error, disabled }
export enum NoticeKind { info, success, warning, danger }
export enum TargetKind { this-computer, android }
export enum ButtonSize { md, lg }
// What the Home screen shows. `ready` is checking done, disc and folder valid, Build enabled.
export enum FlowPhase { empty, checking, found, ready, preparing, building, saving, cancelled, failed, finished, unavailable }

export struct NoticeData {
    kind: NoticeKind,
    title: string,
    text: string,
    // The text of the one action button, "" when there is none. The click calls `Ui.notice-action(id)`.
    action: string,
    id: string,
}
export struct DownloadItem { name: string, size: string, host: string }
```

`GameRow` (existing) gains `console: ConsoleKind` and `status: string` (the plain word of section 7.9). The tile and the row stop reading `level`, `serial` and `region`; the fields stay for Details. `StageRow` (existing) is reused for the six steps: `number`, `name` (plain), `tone` (0 waiting, 1 running, 2 done, 3 failed), `duration` (elapsed text or empty).

### 7.4 Components

A component keeps the properties it has today unless a row says otherwise. "Focus" means a stop in the order of section 4. States not listed are the ones every component has: default, hover, focus (the `FocusRing`), pressed, disabled.

| Component (file) | Kind | Properties (`in` unless said) | Callbacks | States and behaviour | Accessibility |
| --- | --- | --- | --- | --- | --- |
| `ConsoleBadge` (`console-badge.slint`) | New | `console: ConsoleKind`, `size: BadgeSize` | none | Neutral fill `surface/sunken`, text `text/secondary`, drawn `console` icon. Size md shows "PlayStation 2" or "PlayStation Portable", sm shows "PS2" or "PSP". Not focusable | role `text`, label is the full name in both sizes |
| `Button` (`button.slint`) | Changed | adds `size: ButtonSize` (md default) | `clicked()` as today | Size lg: height `size-control-height-lg`, horizontal padding `space-6`, text `Type.lead-strong`. Used only by Primary and Secondary variants of the one main action of a screen | as today |
| `DropZone` (`drop-zone.slint`) | New | `state: ZoneState`, `title`, `sub`, `hint` (plain text) | `clicked()` (click, Enter, Space) | idle: 2 px dashed `border/strong`, fill `surface/default`. hover: fill `surface/hover`, border `accent/default`. drag-over: fill `surface/selected`, border `accent/default`, the sentence "Drop the file to use it.", no sub line and no hint. wrong-type: border `status/danger`, cross icon, the two sentences of the deck. disabled: `text/disabled`, `border/subtle`, not focusable. The dashes are a `Path` with `stroke-dash-array`, a compile-time list (checked in the 1.19.1 sources, both renderers draw it); the path is a fixed rounded rectangle, so if it distorts at another width the solid 2 px border is the accepted fallback | role `button`, label "Choose a disc image", description is the hint; the drag-over and wrong-type sentences are announced as a live region (polite) |
| `PathField` (`path-field.slint`) | New | `in-out path: string`, `state: FieldState`, `message: string`, `placeholder: string` | `edited(string)`, `accepted(string)` (Enter), `choose-clicked()` | empty shows the placeholder in `text/secondary`; filled shows the path in `Type.lead`; error: border `status/danger` and the sentence under the field with the cross icon; disabled. A text input (the pattern of `SearchField`) followed by a `Button` "Choose folder" | The input has role `text-input`, label is the step title, description is `message`. Two focus stops: the input, then the button |
| `TargetOption` (`target-option.slint`) | New | `kind: TargetKind`, `label`, `detail`, `selected: bool`, `available: bool` | `picked()` | selected: fill `surface/selected`, 2 px `accent/default` border, radio-on icon. default: `surface/default`, 1 px `border/subtle`. not available: `text/disabled` label, `detail` ("Not available yet") in `text/secondary`, no focus and no click | role `radio-button`, `accessible-checkable: true`, `accessible-checked: selected`, label is `label`; when not available the description is `detail`. The list is a `radio-group` |
| `Notice` (`notice.slint`) | New | `kind: NoticeKind`, `title`, `text` | none (actions are `Button`s placed under it by the screen) | Fill `surface/default`, 1 px `border/subtle`, a 4 px bar and the icon in the status colour, the title in `body-strong`, the text in `text/secondary`. Grows with its text, which wraps. Never `kind` alone: the icon and the title are always there | role `text`, label is title and text, `accessible-live-region: polite` (assertive only for `danger`, as `Toast` does) |
| `Disclosure` (`disclosure.slint`) | New | `in-out expanded: bool`, `text: string` ("Details" or "What will be downloaded") | `toggled(bool)` | chevron-right when collapsed, chevron-down when expanded; hover fill `surface/hover` | role `button`, `accessible-expandable: true`, `accessible-expanded: expanded` |
| `StageList` (`stage-list.slint`) | Changed | `stages: [StageRow]` | none | Renders the six steps in plain words with the elapsed time of each. done: check icon in `status/success`; running: `running` icon, `Type.lead-strong`, fill `surface/selected`; waiting: `waiting` icon, `text/secondary`, the word "waiting"; failed: cross icon in `status/danger`, the word "stopped". The row is the old `StageRow` entry: no new data | role `list`, each row `list-item`, label "step n of 6, name, state, time". Announced by the live region of the screen, not on every tick |
| `GameTile` (`game-tile.slint`) | Changed | `game: GameRow` | `clicked()` | Cover, title, then a `ConsoleBadge` (sm) and a `Tag` with `game.status`. When the two do not fit on one line of the tile, the tag goes under the badge. No level badge and no serial | label "title, console, status", description is the canonical state name (section 7.9) |
| `ListRow` (`list-row.slint`) | Changed | `game: GameRow` | `clicked()` | Cover thumbnail, title (fills), console (176 px), status (152 px), last played (96 px): fixed columns so rows line up. The header row uses the same widths | as the tile |
| `Dialog` (`dialog.slint`) | Kept | `title`, `panel-width` | `dismissed()`, `tab(bool)`, `ready()` | The layer for the download consent, the stop confirmation, the offline notice and the key-file prompt. Panel width `size-dialog-width` (480) or `size-dialog-width-lg` (600). Scrim `scrim` | as today; the initial focus is given in `ready()` |
| `ProgressBar` (`progress-bar.slint`) | Kept | `value`, `indeterminate` | none | Determinate only when the value is measured in bytes (download, save). Otherwise indeterminate, never a percentage that is not measured | as today |

`CBadge`, `FactList`, `LogView`, `Tab`, `Card` and `Toggle` are kept and now appear only behind `Details` and in Settings. `Toast` is no longer used by the flow. The unused `Slider` and `Select` of the design system are not built.

### 7.5 The `Ui` global: what the screens need

Properties and callbacks of the `Ui` global (`ui.slint`) that the new screens read and call. Existing ones that stay are not repeated.

| Area | Properties | Callbacks |
| --- | --- | --- |
| Shell | `route` gains `home` and `details` (`jobs` and `engine` move under `details`); `tools-ready: bool` (the sidebar status line); `offline: bool` (shows the Offline tag) | `navigate(Route)` |
| Home, disc | `flow-phase: FlowPhase`; `zone-state: ZoneState`; `picker-open: bool` (a native dialog is showing: the zone and the buttons are disabled and the sub line is "Choose in the window that opened."); `disc-file: string`; `disc-console: ConsoleKind`; `disc-title: string`; `disc-facts: string` | `choose-disc()` (the drop zone), `disc-dropped(string)` (only from the winit drop, `TASK-487`), `change-disc()` |
| Home, folder and target | `output-folder: string` (in-out); `folder-state: FieldState`; `folder-message: string`; `target: TargetKind`; `target-open: bool` (in-out); `target-android-available: bool` (false in this version) | `choose-folder()`, `folder-edited(string)`, `folder-accepted(string)`, `target-picked(TargetKind)` |
| Home, Build | `can-build: bool`; `build-reason: string` (why it is disabled, also its accessible description); `build-label: string` ("Build" or "Build again") | `build()` (button, F5, pad X) |
| Notices | `notice-top`, `notice-disc`, `notice-folder`, `notice-build`: each a `NoticeData` whose `text` is empty when there is none | `notice-action(string)` |
| Progress | `step-line: string` ("Step 3 of 6: ..."); `elapsed: string`; `steps: [StageRow]`; `progress-known: bool`; `progress-value: float` (0 to 1); `progress-line: string` (bytes) | `stop()` (asks for confirmation during build and save), `stop-confirmed()`, `stop-kept()` |
| Result | `result-folder`, `result-size`, `result-time: string`; `result-has-start: bool` (a start file was made); `result-note: string` (the leftover-folder sentence or "") | `open-folder()`, `start-game()` (the primary button, the initial focus of the finished screen; also Ctrl+Enter), `build-another()`, `retry()`, `copy-details()` |
| Details control | `details-open: bool` (in-out); `details-code: string`; `details-log: [LogLine]` (at most 500) | `details-toggled(bool)` |
| Consent | `consent-open`, `consent-list-open: bool` (in-out); `consent-mode: int` (0 ready, 1 downloads off, 2 offline); `consent-items: [DownloadItem]`; `consent-size`, `consent-disk: string` | `consent-accepted()` ("Download and build", and "Download this time and build" in mode 1), `consent-declined()` |
| Key file | `key-open: bool`; `key-missing: bool` | `key-open-folder()`, `key-check-again()`, `key-cancelled()` |
| Library | `GameRow.console`, `GameRow.status`; `console-filter: int` (0 all, 1 PlayStation 2, 2 PlayStation Portable); `library-loading` (exists) | `console-filter-picked(int)`, plus the existing ones |
| Settings | `theme-name` (exists); `auto-update: bool` | `theme-toggled(string)` (exists), `auto-update-changed(bool)` |

### 7.6 Screens

Each row lists the components, the data, the states and the focus order (section 4). "Tasks" are the app tasks of EPIC-025 that build it.

| Screen (file) | Components | Data and callbacks | States | Tasks |
| --- | --- | --- | --- | --- |
| Shell (`screens/shell.slint`, `Sidebar`) | logo, `NavItem` x4 (Home, Library with a count, Settings, Details), `Tag` (Offline), status text | `route`, `navigate`, `tools-ready`, `offline`, `library-count` | selected item; offline tag shown only when offline | `TASK-482` |
| Home (`screens/home.slint`) | heading, three step groups (numbered heading, then `DropZone` or the found or checking card, `PathField` with the `target` row and `TargetOption`s, `Button` lg), `Notice`, `StageList`, `ProgressBar`, `Disclosure` | section 7.5 rows Home, Notices, Progress, Result, Details control | One column of `size-flow-width`, centred. `flow-phase` decides the body: `empty` and `unavailable` (zone idle or disabled, folder, Build disabled with `build-reason`), `checking` (card with the file name, indeterminate bar and Stop; folder and Build stay usable), `found` and `ready` (found panel with `ConsoleBadge`; Build enabled when `can-build`), `preparing` (bytes bar and Stop), `building` (step line, elapsed, `StageList`, note, Stop), `saving` (bytes bar, "Do not remove the drive.", Stop), `cancelled` (info `Notice` under the folder, Build again), `failed` (danger `Notice`, Try again, Copy details, Details open), `finished` (success `Notice`, result card, limits sentence, then Start the game as the primary `Button` lg with the initial focus, Open folder as the secondary one, Build another as a ghost `Button`) | `TASK-482`, `TASK-483`, `TASK-484` |
| Target list | `TargetOption` x2 in a `Card` under the "Build for" row, opened by Change | `target-open`, `target`, `target-picked`; Android is `available: false` | closed, open; Back closes it | `TASK-482` |
| Download consent | `Dialog` (lg), `Disclosure`, a scrolling list of `DownloadItem`, two `Button`s | consent rows of 7.5 | ready, downloads off (first line "Downloads are turned off in your settings." and the primary text "Download this time and build"), offline (replaced by the offline notice dialog with one OK); list collapsed or expanded | `TASK-483` |
| Stop confirmation | `Dialog` (md), two `Button`s | `stop-confirmed`, `stop-kept` | Initial focus "Keep building" | `TASK-483` |
| Key-file prompt | `Dialog` (lg), text, optional warning `Notice`, three `Button`s | key rows of 7.5 | first ask, not found yet (`key-missing`) | the console epic that needs it (EPIC-035); designed here |
| Library (`screens/library.slint`) | toolbar (title, `SearchField`, sort `Button`, view `Tab`s, "Build a game" `Button`), console filter `Tab`s with the count, `GameTile` grid or `ListRow` table, `Tray` | existing rows plus `console-filter` | grid, list, empty (card with "Your library is empty" and the main button), loading (grey placeholder shapes in `surface/hover` and the sentence, no spinner), tray visible while a build runs | `TASK-482` (empty state link), delivery 2 |
| Game page (`screens/detail.slint`) | cover, title, `ConsoleBadge`, `Tag`, `Button` lg "Start the game" and "Build again", `Button` "Open folder", note, last-build `Card`, `Disclosure`, "Remove from library" ghost `Button` | existing `game`, `build-game`, `play-game`, `open-folder`, `remove-requested` | Details collapsed or expanded. "Start the game" is shown on a built game, never labelled "Play" (decision D-9); the note under it says it starts from REFORGEON with its own saves and that playing was not checked | `TASK-484` |
| Game page, Details | section `Tab`s, compatibility card with `CBadge` per level, identity `FactList` (game state in its canonical name, disc ID, main program, disc image, build tools reference), Analyse and Game settings `Button`s | existing `ladder`, `identity-facts` | fits at 1280 by 720 without the last-build card | unchanged content, new place |
| Settings (`screens/settings.slint`) | `Card` x3 (Appearance with the theme `Tab`s, Updates with a `Toggle`, About with the licence `Button`) | `theme-name`, `theme-toggled`, `auto-update`, `auto-update-changed` | The `Toggle` is off by default. The generic form of the registry is not drawn at global scope | `TASK-486` |
| Details (`screens/jobs.slint`, `engine.slint`) | section `Tab`s (Builds, Build tools), the job list, `StageList`, `LogView`, `FactList` | existing job and engine rows; the download toggle is removed (decision D-6) | Builds shows the job list and the selected job; Build tools shows state, reference, used space | `TASK-483` (move), no new data |

### 7.7 Layers

Rows to add to `router::LAYERS` (EPIC-013), so the no-trap test covers them.

| Id (`Ui` property) | Opens from | Initial focus (accessible name) | Returns focus to | Back |
| --- | --- | --- | --- | --- |
| `consent-open` | Home, Build | Download and build | Build | Not now |
| `stop-open` | Home, Stop | Keep building | Stop | Keep building |
| `key-open` | Home, after the disc is found | Check again | Choose another disc | Cancel |
| `offline-open` | Home, Build in offline mode | OK | Build | OK |
| `browser-open` | the drop zone or Choose folder without a native dialog | the first list entry | the drop zone or Choose folder | closes |

`import-open` (the typed path dialog) is removed with the Import dialog. The target list and the Details control are not layers: they open in place and Back closes them before it does anything else.

The built-in file browser (`TASK-485`) is not drawn. It is a layer with a `PathField` for a typed path on top, a `ListRow`-style list of folders and `.iso` or `.chd` files below, and Choose and Cancel buttons, all from the components above.

### 7.8 States and text per control

The exact text of every state is in section 6. The rules that tests need:

- Build is disabled until a disc and a folder are valid. It stays focusable, and its accessible description is `build-reason`, which names only what is still missing and never contradicts the screen: "Choose a disc and a folder to continue.", "Choose a folder to continue.", "Choose a different disc to continue." (disc not supported), "Choose another folder to continue." (not enough space) or "Building is not available on this computer." (F17).
- The drop zone and Choose folder are disabled while a native picker is open and when `unavailable`.
- During `checking`, the zone is replaced by the checking card; the folder row and "Build for" stay usable.
- During `building` and `saving`, the step list and bar are read-only; only Stop is a control. Closing the window asks the existing "A job is still running" question.
- Elapsed time is shown from the start of the build. No remaining-time estimate and no percentage appear unless the progress is measured in bytes.
- `finished` states only what is known: where the folder is, its size, the time, that the build tools reported no errors, that playing has not been checked, and the limits sentence. It never says the game is playable.
- A text of the main path never holds an error code; the code is in `details-code` behind the Details control.

### 7.9 Plain status words

The tile and the row show a plain word. The canonical state of `docs/sdds/000-shared-definitions.md` section 3.1 stays in the accessible description of the tile and in Details (screen L06, "Game state").

| Canonical state | Word on the tile and the row | Tag tone |
| --- | --- | --- |
| `imported` | Not built yet | neutral |
| `analysis-pending`, `analyzing` | Checking | info |
| `building` | Building | info |
| `build-failed` | Build failed | danger |
| `built`, `playable`, `experimental` | Built | success |
| `unsupported` | Not supported yet | warning |
| `running` | Running | info |
| `update-available` (overlay) | Update available | info |

### 7.10 What to test

- Token test (`TASK-602`): the new names equal `typography.v2.json` and `dimension.v2.json`; the existing colour test passes unchanged.
- Component tests (`TASK-603`), headless: each state of the rows of 7.4 sets the expected accessible role, label and description; `DropZone` disabled and `TargetOption` not available take no focus; `Disclosure` toggles `accessible-expanded`.
- Screen tests (`TASK-482` to `TASK-484`): every `flow-phase` shows its text of section 6 and no text contains a banned word (`gen_copy_deck.py` holds the list); the focus order of section 4 is the order of `Tab` presses and of D-pad Down; Escape and pad B close the top layer first.
- Gallery (`TASK-604`): one entry per new component with all its states in the three themes.

### 7.11 Limits of Slint 1.19.1 found while writing this

| Item | Finding | Evidence | Consequence |
| --- | --- | --- | --- |
| Dashed border | `Rectangle` has no dashed border. `Path` has `stroke-dash-array`, a compile-time constant, drawn by the femtovg and Skia renderers | `i-slint-compiler-1.19.1/builtin_elements.rs` (`stroke-dash-array`), `i-slint-renderer-skia-1.19.1/itemrenderer.rs` (line 882), `i-slint-renderer-femtovg-1.19.1/itemrenderer.rs` (line 503) | The drop zone can have dashes. Not rendered or measured: the solid border is the fallback. Verify in `TASK-603` |
| Expanded state for a screen reader | `accessible-expandable` and `accessible-expanded` exist | `i-slint-compiler-1.19.1/typeregister.rs` (lines 371 and 372) | `Disclosure` can announce its state |
| Radio semantics | `AccessibleRole` has `radio-button` and `radio-group` | `i-slint-common-1.19.1/enums.rs` | `TargetOption` can be a radio group |
| Wrapping row of tiles | A layout does not wrap items. The library already computes rows in `TileRow`. The tile meta line must decide by width whether the tag sits beside or under the badge | existing `types.slint` | Computed in the component from the preferred widths |
| Font glyphs | A glyph outside Inter or Liberation Mono falls back to a system font | Slint text rendering | Use drawn icons (7.2) |

No limit blocks a screen of this design. Nothing in this section was run in Slint: it is a reading of the 1.19.1 sources.

## 8. Review of 2026-11-28 (`TASK-600`)

The maintainer approved the screens on 2026-11-28 and changed none of the six recommendations put to them. The approval, the reviewed set (commit `e26be56`) and the decisions are recorded in `README.md`. Delivery 2 starts after EPIC-028 is integrated.

### 8.1 Decisions

| Id | Decision | Where it shows | What follows |
| --- | --- | --- | --- |
| R-1 | The button says "Start the game" and never "Play" (plan decision D-9). Nothing says the game is playable | F14, L05, copy keys `finished.start` and `game.start` | None |
| R-2 | The library shows a game's state in plain words (section 7.9). The canonical name stays in Details and in the accessible description. This is an exception to `docs/sdds/000-shared-definitions.md` section 3.1 and `FR-LIB-002` | L01, L02, L06 | The orchestrator changes SDD-000 and `FR-LIB-002` after EPIC-028 |
| R-3 | "This folder works only on this computer" stays in the finished text | F14, copy key `finished.limits` | `TASK-481` will be changed to allow the word "works" |
| R-4 | On F14, "Start the game" is the primary action; "Open folder" is the secondary one | F14 | The initial focus, the focus order and the Slint specification say so (sections 4.1 and 7.6). Plan 025 sections 6.7 and 6.9 still name "Open folder" as the default and the initial focus; the orchestrator changes them with `TASK-484` |
| R-5 | The PlayStation Portable key-file screens (E04, E05) stay as design only. Nothing is implemented now | E04, E05 | EPIC-035 fixes the place and format of the key file |
| R-6 | The console badge is text with a neutral glyph, and no console logo | F04, L01 | None |

### 8.2 Points still open

The review recorded no decision on these. They stay as points to settle during delivery 2 or by the owners named.

1. **Plain words.** The check script forbids error codes, levels, evidence, engine and stage words; it cannot judge tone.
2. **The target.** F16: whether the "Build for" row is quiet enough and its place under the folder is right.
3. **Consent and key file.** The key-file text names the keys folder in words only. The location is fixed by EPIC-035 (ADR-0016), and the text may change then.
4. **Details.** Whether a player needs anything that sits behind the one Details control (L06, F13, S02).
5. **Brand.** The logo is monochrome, so there is no brand colour and the blue accent of version 1 stays.
6. **Contrast and 1280 by 720.** `design-system-b.md` lists 147 checked pairs, all passing (lowest text ratio 4.98 in light, 5.85 in dark, 7.00 in high contrast). Every state fits at 1280 by 720, and only L01 and L02 scroll. L01 also scrolls at 1920 by 1080: 18 games do not fit in two rows, and the third row is cut by the viewport above the tray.
7. **Names in the plan.** Plan 025 section 6.7 calls the native dialog "a picker is open", and this document calls the in-place list of build targets the "target list". The names differ and nothing conflicts. The Details drawer of the plan is drawn as an in-place disclosure on Home and on the game page, plus the Details entry of the sidebar (decision D-8).

### 8.3 Not drawn

- The built-in file browser (`TASK-485`): described in 7.7 with existing components.
- The Portuguese text (EPIC-018), 200 percent text scaling, and a screen reader pass.
- The future copy for Android once EPIC-034 delivers it. The row says only "Not available yet".
- The TV mode (model A), the in-game F1 menu and the website.

### 8.4 Not verified

- Nothing was rendered in Slint. The FigCraft exports use the built-in Inter and Liberation Mono; glyphs such as the console square, the navigation icons and the chevrons are font characters in the mock-up and must be drawn icons in Slint (7.2).
- The dashed drop-zone border, the wrapping tile meta line and the focus ring as spread shadows are untested in Slint.
- Gamepad order, screen reader output and reduced motion are designed, not tested.
- The sizes and the list of files in the consent screens are examples. The real list comes from the pin.
- No user test. The flow is a design judgement from `research.md` and the maintainer's instructions of 2026-11-28.
