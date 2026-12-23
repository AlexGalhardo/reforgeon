---
title: Install
description: How to install REFORGEON on Windows x64 via the Inno Setup installer, portable archive, or source build.
updated: 2026-12-22
---

You can install REFORGEON with the Windows x64 Inno Setup installer (`.exe`), unpack the portable archive (`.zip`), or build from source.

## Windows x64 installer (recommended)

1. Open the [releases page](https://github.com/AlexGalhardo/reforgeon/releases) (or click the **Windows x64** download button on the home page) and download `reforgeon-X.Y.Z-windows-x64-setup.exe`, together with `SHA256SUMS`.
2. Optionally verify the checksum in PowerShell: `Get-FileHash <file>.exe -Algorithm SHA256`.
3. Run the installer. It installs per user under `%LOCALAPPDATA%\Programs\reforgeon` without administrator rights, creates a Start menu entry (and optional Desktop shortcut), and never modifies or deletes your data directory.

## Portable archive (Windows x64)

1. Download `reforgeon-X.Y.Z-windows-x64-portable.zip` and `SHA256SUMS` from the [releases page](https://github.com/AlexGalhardo/reforgeon/releases).
2. Compare the checksum in PowerShell: `Get-FileHash <file>.zip -Algorithm SHA256`.
3. Extract the archive to a new folder. It holds `reforgeon-app.exe` (the GPUI Kit launcher), `reforgeon.exe` (the command line), `reforgeon-player.exe` (the game player that a build copies) and the licence texts.

The files are **not signed**, so Windows may show a SmartScreen warning. No game, BIOS or keys are ever included.

## Build from source

You need [rustup](https://rustup.rs/) and Git. The pinned toolchain is installed on first use.

```bash
git clone https://github.com/AlexGalhardo/reforgeon.git
cd reforgeon
cargo build --release -p reforgeon-cli
cargo build --release -p reforgeon-app
cargo build --release -p reforgeon-player
```

The first command builds the command line, `target/release/reforgeon`. The second builds the launcher, `target/release/reforgeon-app`, and the third the game player, which both look for in their own folder (on Windows all end in `.exe`). Check that the command line works:

```bash
target/release/reforgeon --version
target/release/reforgeon doctor
```

`doctor` checks your data directory and reports problems with a clear message.

## Where your data lives

The data directory holds your library, builds, reports and logs. The default depends on your system:

| System | Default data directory |
| --- | --- |
| Windows | `%LOCALAPPDATA%\reforgeon` |
| Linux | `$XDG_DATA_HOME/reforgeon` |
| macOS | `~/Library/Application Support/reforgeon` |

Change it with `--data-dir <path>` or the `REFORGEON_DATA_DIR` environment variable. To remove everything the program stored, delete that folder. Your disc images are never inside it.

## Platforms

No platform is declared supported yet. A platform is supported only when a real test on it has passed.

## Next step

Follow [Getting started](../getting-started/).
