<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brand/logo-dark.png">
    <img src="docs/assets/brand/logo-light.png" alt="REFORGEON" width="480">
  </picture>
</p>

<p align="center"><b>Universal game recompilation platform: your own console discs, rebuilt as native programs.</b></p>

<p align="center">
  <a href="https://github.com/AlexGalhardo/reforgeon/actions/workflows/ci.yml"><img src="https://github.com/AlexGalhardo/reforgeon/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/status-experimental-orange" alt="Status: experimental">
  <a href="https://github.com/AlexGalhardo/reforgeon/releases/tag/v0.8.0"><img src="https://img.shields.io/badge/release-v0.8.0-blue" alt="Release: v0.8.0"></a>
  <img src="https://img.shields.io/badge/target-Windows%2010%2F11%20x64-informational" alt="Target platform: Windows 10/11 x64">
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green" alt="License: MIT OR Apache-2.0"></a>
  <img src="https://img.shields.io/badge/rust-1.100.1-b7410e" alt="Rust toolchain 1.100.1">
</p>

<p align="center"><a href="https://alexgalhardo.github.io/reforgeon/">Website and documentation</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/launcher/launcher-home-dark.png">
    <img src="docs/assets/launcher/launcher-home-light.png" alt="REFORGEON desktop launcher built with GPUI Kit" width="880">
  </picture>
</p>

---

REFORGEON is a desktop platform, written in Rust, that turns a console disc image you legitimately own into a native program on your own machine, and manages those programs: a library, settings, saves, patches and compatibility reports. The recompilation itself runs in an engine process behind a contract owned by this project.

PlayStation 2 is the first console and the only one with any code today. The planned order is PlayStation 2 on Windows, then on Linux and macOS, then PlayStation 2 as an Android build made on your desktop, then PlayStation Portable; see the [roadmap](docs/plans/00-roadmap.md) and [ADR-0015](docs/adrs/0015-universal-platform-direction.md). "Universal" describes the architecture, not a compatibility promise.

<!-- markdownlint-disable MD028 -->
> [!WARNING]
> **Still experimental.** The launcher and the command line can identify a disc, analyse its main executable and drive the build and run steps. The real engine can now be downloaded, verified and built, but no game has been tested with it through this project and **nothing is playable yet**. The few results so far come from a spike with a third-party engine and are listed in the [compatibility matrix](docs/compatibility/matrix.md). No platform is declared supported until a real test on it passes.

> [!IMPORTANT]
> **No game data is included.** You need your own disc and must make the image yourself. The project does not distribute, and will never distribute, disc images, BIOS, firmware, keys, game assets or recompiled game binaries. REFORGEON is not affiliated with, endorsed by or sponsored by Sony Interactive Entertainment, any game publisher, or the owner of any console, game or emulator, and it uses no product name or mark as its own.
<!-- markdownlint-enable MD028 -->

## Install

For Windows x64, download the per-user Inno Setup installer (`reforgeon-X.Y.Z-windows-x64-setup.exe`) or the portable archive (`reforgeon-X.Y.Z-windows-x64-portable.zip`) from the [releases page](https://github.com/AlexGalhardo/reforgeon/releases). Binaries are unsigned; you can also build from source. See the [installation guide](https://alexgalhardo.github.io/reforgeon/docs/install/) and the [command line reference](https://alexgalhardo.github.io/reforgeon/docs/cli/).

New here? Start with the [introduction](https://alexgalhardo.github.io/reforgeon/docs/introduction/) and the [getting started guide](https://alexgalhardo.github.io/reforgeon/docs/getting-started/).

## Stability

Versions follow SemVer. REFORGEON is in `0.x`: a minor release may break the command line, the data directory layout or the settings files. See the [changelog](CHANGELOG.md).

## Contributing

To build from source you need [rustup](https://rustup.rs/); the pinned toolchain in `rust-toolchain.toml` is installed on first use. The task runner is [Task](https://taskfile.dev/): `task check` runs formatting, lint and tests, then the unit tests of the smoke script and the old-names check (these two need Python 3). Read the [contribution guide](CONTRIBUTING.md) to get started, [`REVIEW.md`](REVIEW.md) for how changes are reviewed and [`AGENTS.md`](AGENTS.md) for how the team of agents works. The planning documents (requirements, decisions, specifications and epics) are in [docs/](docs/README.md).

## Code of conduct

To keep the community welcoming to everyone, please review and follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security vulnerabilities

If you discover a security vulnerability, please follow the [security policy](SECURITY.md) instead of opening a public issue.

## License

The crates are open-source software licensed under `MIT OR Apache-2.0`; the desktop launcher is distributed under GPL-3.0 because it links Slint. See [`LICENSE.md`](LICENSE.md) and [ADR-0001](docs/adrs/0001-project-license.md). The maintainers decided to move the project's own code to GPL-3.0-or-later ([ADR-0013](docs/adrs/0013-gpl-licence-and-native-engine.md)); that switch has not happened yet, and the licences above apply until it does. Product names are trademarks of their owners.

The projects this one was built with or learned from are credited in [`CREDITS.md`](CREDITS.md).
