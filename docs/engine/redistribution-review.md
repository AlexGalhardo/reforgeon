# Engine redistribution review

> **Note of 2026-12-22:** the external engine was removed (ADR-0021). `reforgeon engine prepare` no longer exists and nothing of the engine or its toolchain is downloaded. This is a record of the earlier design.


Gate that stands in front of any packaging of the engine fork or of its toolchain. Today the repository ships none of these components: `reforgeon engine prepare` downloads each one, verified against the built-in pin, onto the user's own machine (ADR-0003, ADR-0005). This document records, per component, what would have to be true before the project could package, mirror or ship it. Nothing here is legal advice; the licence column is the maintainers' reading of the publisher's terms and is checked by counsel before any row moves to `allowed` (open question O-6 of EPIC-016).

## 1. Gate

EPIC-017 shall not package, mirror or ship any component whose status is not `allowed`. A component moves from `not reviewed` to `allowed` or `blocked` only by an entry in this file with the reviewer's name and the date. Status values: `not reviewed`, `allowed`, `blocked`.

## 2. Components

| Component | Version | Licence | Source of the licence text | Distribution form considered | Obligations | Review status | Reviewer and date |
| --- | --- | --- | --- | --- | --- | --- | --- |
| The engine fork (this project's own) | commit `955a125` (`reforge-base-955a125`) | MIT, with third-party material under BSD 2-clause, BSD 3-clause, zlib-style and Academic Free License 2.0 | `LICENSE` and `THIRD_PARTY_NOTICES.md` of the fork | Source only (the pinned snapshot archive); built binaries as a later question | Keep `LICENSE` and `THIRD_PARTY_NOTICES.md` with every copy; carry the notice texts of the third-party sections; confirm the memory-card ECC source (mymc) licence | not reviewed | none yet |
| llvm-mingw (including the trimmed copy that the engine's player-folder script would make) | 20260908 | LLVM licence with exceptions plus the licences of the bundled components; some bundled parts are LGPL or GPL | The `LICENSE` and notice files inside the release archive, and the publisher's repository | As is (the unmodified archive); trimmed (a reduced copy); source only (a link) | Ship the licence texts that the archive carries; for any LGPL or GPL piece, the corresponding source or a written offer valid for three years that names the exact source archive and its hash | not reviewed | none yet |
| CMake | 4.4.4 | BSD 3-clause | The `Copyright.txt` inside the release archive | As is | Retain the copyright notice, the conditions and the disclaimer in the copy | not reviewed | none yet |
| Ninja | 1.13.2 | Apache 2.0 | The publisher's repository and the notices in the release | As is | Include the licence text and the notices; state changes if the binary is modified | not reviewed | none yet |
| Python (embeddable package) | 3.13.16 | Python Software Foundation licence | `LICENSE.txt` inside the archive and the publisher's licence page | As is | Include the licence text and the copyright notice | not reviewed | none yet |
| MinGit (Git for Windows) | 2.56.0.2 | GPL 2.0 for Git, plus the licences of the bundled tools | The licence files inside the archive and the Git for Windows repository | As is; source only (a link) | GPL 2.0 source offer: the corresponding source, or a written offer valid for three years that names the exact source archive and its hash, and the full GPL 2.0 text | not reviewed | none yet |
| BusyBox for Windows | FRP-6075 (`busybox-w64u-FRP-6075-g169694ebd`) | GPL 2.0 | The publisher's site and the source repository it names | As is; source only (a link) | GPL 2.0 source offer as above; the publisher publishes no SHA-256 for the binary, so the project's pin is the only check | not reviewed | none yet |
| wgpu-native | v29.0.1.1 | MIT or Apache 2.0 | The publisher's repository | As is | Include the licence text of the chosen licence and the notices | not reviewed | none yet |
| SDL2 | 2.32.10 | zlib licence | `LICENSE.txt` inside the development package | As is | Keep the notice in source copies; an acknowledgement is appreciated, not required | not reviewed | none yet |
| DirectX Shader Compiler | v1.9.2609 (`dxc_2026_09_29`) | Microsoft's own terms (`LICENSE-MS.txt` in the package) and the LLVM licence | The licence files inside the package | As is; installed on the user's machine only | Passing the DLLs on to others has conditions in Microsoft's terms; the fork's own documentation says it downloads them on each PC instead of shipping them | not reviewed | none yet |

## 3. How a row is reviewed

1. Read the licence text at its source, at the pinned version.
2. Decide the distribution form: as is, trimmed, or source only.
3. Write the obligations that form creates, and where the project would satisfy each (notice file, source offer, written offer).
4. Record the result, the reviewer and the date, and change the status.
5. Counsel confirms the row before the public phase of ADR-0005 uses it.

A new pin that adds or replaces a component adds or updates its row before the pin is distributed (`docs/engine/upstream-sync.md`).
