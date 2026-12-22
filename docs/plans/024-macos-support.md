# EPIC-024: A download for every system and architecture (macOS Apple Silicon first)

## Summary

- Note of 2026-11-28: the maintainer renamed the project to REFORGEON (it was called PS2-REFORGE). The app bundle was never published, so it is now `REFORGEON.app` and its displayed names say REFORGEON. Technical identifiers keep the old spelling for now: the archive names and the `reforgeon-X.Y.Z` root folder (all platforms) and the bundle identifier `io.github.alexgalhardo.reforgeon`. For the identifier the recommendation is `io.github.alexgalhardo.reforgeon`; it is not decided (question Q-3).
- Written on 2026-11-28 against `v0.5.0` (commit `ad5dc25`) and extended the same day by the maintainer. Tasks `TASK-450` to `TASK-469`, twenty identifiers, all used. EPIC-024 takes over `TASK-329` of EPIC-017 completely (Linux and macOS packages).
- Goal: the two project binaries, `reforgeon` (command line) and `reforgeon-app` (the launcher), are built, tested natively and packaged for six targets: Windows x64 (exists), Windows ARM64, Linux x64, Linux ARM64, macOS Apple Silicon and macOS Intel. Apple Silicon keeps priority because the owner tests it first on an M1 Mac after `v0.6.0`. The macOS archive carries an app bundle that is ad-hoc signed and is **not notarised**. Nothing in this repository declares any new target "supported": the only wording allowed is **experimental, untested on real hardware** until a person has tested that target on real hardware and the owner records it.
- Two scopes are kept apart on purpose. (a) The project binaries are in scope: delivery 1 (`TASK-450` to `TASK-464`) is done on this branch. (b) The recompilation engine (`engine prepare`, `build`, `run`) is Windows-only today, and only on x64; this epic assesses it for every target (sections 5.3 and 7), and specifies a crate patch that makes it refuse clearly everywhere it is not pinned (`TASK-466`, for the owner of `reforgeon-engine`). It does not implement the engine anywhere and promises no game build on any platform. **A launcher that opens is not the ability to build games.**
- Delivered here: this plan, the deployment target in one file, a Mach-O reader, PE and ELF readers, three packagers (macOS bundle, portable Windows ARM64 and Linux archives) with deterministic archives, three content checks with allow-lists, a `targets.toml` that holds the six targets, native CI jobs for every target that has a confirmed GitHub-hosted runner (all five that are not Windows x64, which already has its jobs), and the user documents with the owner's M1 checklist. Phase 2 (`TASK-465` and `TASK-466`) is wiring that depends on files other agents own (`release.yml`, `release-check.yml`, `check_content.py`, the crates) and is specified exactly in section 9.
- No crate, `Cargo.toml`, `Cargo.lock` or `deny.toml` change. No new dependency. Standard-library Python only.

## 1. Metadata

| Field | Value |
| --- | --- |
| Epic | `EPIC-024` |
| Name | A download for every system and architecture (macOS Apple Silicon first) |
| Phase | 9 Public Platform (packaging) with a CI part that runs earlier |
| Priority | P2 (the owner tests on an M1 Mac after `v0.6.0`) |
| Size | M for delivery 1 (this branch); phase 2 is S to M and waits for other agents |
| Owner role | Platform and infrastructure (`senior-e`); crate patches are routed to `senior-c` (`reforgeon-core`, `reforgeon-engine`, `reforgeon-cli`) and `senior-d` (`reforgeon-app`); release wiring to `senior-b` |
| Status | `IN PROGRESS (senior-e, 2026-11-28)`, delivery 1 (macOS first, then the other five targets); phase 2 waits |
| Depends on | EPIC-017 (`tools/release`, `release.yml`, integrated in `v0.5.0`), EPIC-008 (the app, integrated), ADR-0005, ADR-0011 |
| Crates touched | none in delivery 1 (findings and one patch in sections 5.2 and 8.1) |
| Other paths | `.github/workflows/ci.yml` (new jobs), new files in `tools/release/`, `docs/release/`, `docs/plans/` |
| Branch | `epic/024-macos` from `ad5dc25` (the `v0.5.0` release commit) |
| Target release | `v0.6.0` |
| Task identifier block | `TASK-450` to `TASK-469` |

## 2. Objective and value

After delivery 1: `ci.yml` has a job `macos (arm64)` on the fixed image `macos-15` that installs the toolchain from `rust-toolchain.toml`, runs `cargo fetch --locked`, clippy with `-D warnings`, the workspace tests, a release build of both binaries, their `--version`, and checks the Mach-O architecture, the minimum macOS version and the ad-hoc signature of both with Apple's own tools and with the project's reader. `tools/release/package_macos.py` builds `reforgeon-X.Y.Z-macos-arm64-portable.zip` with a launcher bundle, the CLI, the licences, notices, SBOM and manifest, and `tools/release/check_content_macos.py` checks it with an allow-list, at least as strictly as the Windows check. The owner has an exact checklist for the M1 session. The value: the owner can test the project on the Mac the day after `v0.6.0`, and a failure shows up as a red job with a precise cause instead of a surprise on the machine.

The maintainer's extension: the same for every target. `ci.yml` also has native jobs for Linux x64 and ARM64 (`ubuntu-22.04`, `ubuntu-22.04-arm`, with a measured glibc floor), Windows ARM64 (`windows-11-arm`) and macOS Intel (`macos-15-intel`); `tools/release/package_portable.py` and `check_content_portable.py` package and check Windows ARM64 and Linux; `targets.toml` lists the six assets. Section 5.3 states, per target, what builds, what the launcher needs and what the engine can and cannot do, and which of these facts are proven, expected or unknown.

## 3. Scope

### 3.1 In scope

- The deployment target of macOS, in one file (`TASK-452`), and a Mach-O reader and checker used by the CI jobs, the packager and the content check (`TASK-453`).
- The macOS archive: templates, an `.icns` writer from the brand PNG, the packager, the content check and their tests (`TASK-455` to `TASK-458`), for Apple Silicon and Intel.
- PE and ELF readers and a program-header checker (`TASK-460`), the packager of the flat archives of Windows ARM64 and Linux x64 and ARM64 (`TASK-461`), their content check and `targets.toml` (`TASK-462`).
- CI jobs on fixed native runners for macOS arm64 (`TASK-454`) and for Linux x64, Linux ARM64, Windows ARM64 and macOS Intel (`TASK-463`).
- User documentation: how to open the app that Apple's Gatekeeper blocks, and the M1 checklist (`TASK-459`).
- The assessment of every target and of the engine on each (sections 5.3 and 7, `TASK-451` and `TASK-464`).

### 3.2 Out of scope

- The engine on any platform other than Windows x64: no Windows archive or script is ever tried elsewhere; the work is a separate epic (owner question Q-7).
- Developer ID signing, notarisation, stapling, a `.dmg`, the Mac App Store, Windows code signing, AppImage, `.deb` and `.rpm` (owner questions Q-1, Q-9).
- Universal macOS binaries: Apple Silicon and Intel are two archives.
- Any edit of `release.yml`, `release-check.yml`, `check_content.py`, `allowlist.toml` or the other existing files in `tools/release/` (owned by `senior-b`, and the installer branch `epic/017-installer-update-manifest` is in review), and of any crate.
- Declaring any target supported, anywhere.

### 3.3 File scope

New files only (`tools/release/`, `docs/release/`, `docs/plans/024-macos-support.md`), plus new jobs in `.github/workflows/ci.yml` (the existing jobs are untouched), rows in `docs/plans/00-roadmap.md` and one note in `docs/plans/017-distribution-and-installer.md`.

## 4. Decisions

| Id | Question | Decision and reason |
| --- | --- | --- |
| D-1 | Which runner images? | The other targets use `windows-11-arm`, `ubuntu-22.04`, `ubuntu-22.04-arm` and `macos-15-intel` (section 5.3). For macOS Apple Silicon: `macos-15`, arm64. It is a fixed label (never `macos-latest`, which now means macOS 26 and will move again). Source: `actions/runner-images` README, table of images, row "macOS 15 Arm64": architecture arm64, labels `macos-15` or `macos-15-xlarge`; image readme `images/macos/macos-15-arm64-Readme.md`: macOS 15.8.2 (24H232), kernel Darwin 24.6.0, image version `20261123.0558.1`, Xcode 16.4 default, Rust 1.100.0 preinstalled (the job still installs the pinned toolchain), Python 3.15.2. Both read on 2026-11-28 from the `main` branch of that repository. The same README says only the two newest OS versions are supported, so `macos-15` is supported until a macOS 27 image arrives; the upstream engine fork's CI already uses `macos-15` and notes that `macos-14` was retired on 2026-11-02. Re-check this decision at every release. |
| D-2 | Deployment target | **11.0**, stored in `tools/release/macos-deployment-target.txt`, the only place. Reasons: macOS 11 Big Sur is the first macOS that runs on Apple Silicon, so no arm64 binary can need less; Rust's documented minimum for `aarch64-apple-darwin` is macOS 11.0 and `rustc 1.100.1 --print deployment-target` for that target prints `MACOSX_DEPLOYMENT_TARGET=11.0` (observed 2026-11-28); winit 0.30.13 documents macOS 10.11 or higher (`src/platform/macos.rs`), which is below 11.0; the launcher toolkit of that time stated no minimum in the crates used then, so the effective floor is the highest of the three, 11.0. The file feeds CI (exported as `MACOSX_DEPLOYMENT_TARGET`), `Info.plist` (`LSMinimumSystemVersion`) and the content check, and CI verifies the result in the binaries with `otool -l` and with the project's reader. "Built for 11.0" is not "tested on 11.0": the only operating system versions tested are the runner's 15.x and the owner's. |
| D-3 | Archive formats and names | Every asset is `reforgeon-X.Y.Z-<os>-<cpu>-portable.<ext>` (section 5.3); zip for Windows and macOS, tar.gz for Linux. The macOS archive is a deterministic **zip** (`reforgeon-X.Y.Z-macos-arm64-portable.zip`), like the Windows archive, so that the same checks and the same attestation apply. Executable bits are kept through the zip's Unix mode and are checked. No `.dmg` (`hdiutil` is not deterministic and is macOS-only), no `.pkg`. |
| D-4 | Layout | One top-level folder `reforgeon-X.Y.Z/` holding `REFORGEON.app` (bundle with `reforgeon-app`), the `reforgeon` CLI at the top, and the documents. No symbolic link anywhere (the Windows check forbids them and Apple's `ditto` and Archive Utility handle plain trees without surprises). |
| D-5 | Signing | **Ad hoc only.** On arm64 the Rust linker signs every executable ad hoc (`linker-signed`); the packager re-signs the bundle ad hoc with `codesign --force --sign - --timestamp=none` on the macOS runner (in the CI dry run of delivery 1; in the release workflow only in phase 2) so that the bundle has a resource seal. Ad hoc means "no identity": it gives integrity, not trust. The archive and the README say so, in these words: signed ad hoc, not notarised, Gatekeeper blocks the first start. |
| D-6 | How a user opens it | Apple's documented way, "Safely open apps on your Mac" (`support.apple.com/en-us/102445`, page dated 2026-05-27, read 2026-11-28): try to open the app, then System Settings, Privacy & Security, scroll down, "Open Anyway", confirm. The documents never tell anybody to turn Gatekeeper off, to change "Allow apps from" globally, or to run `spctl --master-disable`. Building from source on the Mac (documented in the checklist) avoids the download quarantine altogether. |
| D-7 | Bundle identity | Bundle id `io.github.alexgalhardo.reforgeon` (owner question Q-3: it cannot change later without losing the Mac's per-app permissions), executable `reforgeon-app`, name `REFORGEON`, category `public.app-category.utilities`, `NSHighResolutionCapable` true, `LSMinimumSystemVersion` from D-2, version from the workspace `Cargo.toml`. |
| D-8 | Icon | `AppIcon.icns` written by the packager itself with the standard library: an `icns` container with one `ic09` chunk (512 by 512 PNG) taken from `docs/assets/brand/icon-512.png`. No `iconutil`, no new tool. A 1024 pixel source for Retina sharpness is owner question Q-4. |
| D-9 | Content check | A new `check_content_macos.py` with its own `allowlist_macos.toml`, reusing the pure functions of `check_content.py` (names, canonical form, deny rules, magic numbers, limits) by import, plus the macOS rules of section 6.3. `check_content.py` itself is not changed: its allow-list is flat and PE-only. Folding the checkers together is a later refactor (section 9, step 8). |
| D-10 | Engine commands on macOS | Until an engine for macOS exists, `engine prepare` on macOS fails before any download with the registered code `RF-ENGINE-001` ("Engine is not prepared", exit 20), with a message that says the toolchain is pinned for Windows only. No new code is needed. This is a crate patch for `senior-c` (`TASK-466`, section 8.1). |
| D-11 | What the CI job proves | That the code compiles, passes its tests and links into signed arm64 binaries that report their version. It cannot prove that a window opens: the runner has no display session for a user. That, and everything a person sees, is the owner's M1 session. |

## 5. Evidence: the project binaries

### 5.1 Checked from this Windows machine (2026-11-28, rustc 1.100.1)

`rustup target add aarch64-apple-darwin` was done. No Apple SDK was installed or needed: these checks compile and lint but do not link.

| Command (with `CARGO_BUILD_JOBS=4`) | Crates | Result |
| --- | --- | --- |
| `cargo check --locked --target aarch64-apple-darwin -p <crate>` | `reforgeon-disc`, `reforgeon-analysis`, `reforgeon-engine`, `reforgeon-core`, `reforgeon-cli`, `reforgeon-app` | all finish without a warning |
| `cargo clippy --locked --target aarch64-apple-darwin -p <crate> --all-targets -- -D warnings` | the same six | all pass |
| `cargo clippy --locked --workspace --all-targets --target aarch64-apple-darwin -- -D warnings` | the whole workspace (seven crates, `reforgeon-oracle` included) | passes, no warning |

Not possible here: linking, running any test, `codesign`, `otool`, anything that needs macOS.

### 5.2 Things to watch, found by reading the code (not failures)

| Item | File and reason | Who can prove it |
| --- | --- | --- |
| Data directory is `~/Library/Application Support/reforgeon` | `crates/reforgeon-app/src/args.rs` (macOS branch) and `crates/reforgeon-cli/src/env.rs`; already implemented | the runner (unit tests), then the M1 |
| Temporary directories are under `/var/folders`, a symbolic link to `/private/var` | tests that compare a raw temporary path with a canonical one, or reject a link on the way, could fail on macOS only (`crates/reforgeon-core/src/layout.rs`, `confine`) | the runner |
| The default file system is case-insensitive and normalisation-insensitive (APFS) | tests that create names differing only in case or in Unicode form (`crates/reforgeon-core/src/scan.rs` test `odd_names_are_returned_as_plain_names` uses NFC names) | the runner |
| Crash recovery does nothing on macOS | `crates/reforgeon-core/src/process.rs`: `start_token` and `terminate` are Linux-only and return `None` and `false` elsewhere; documented in the file; it compiles and is safe | by design |
| Graphics: the app selects `renderer-femtovg`, which draws through OpenGL | `crates/reforgeon-app/Cargo.toml`; Apple deprecated OpenGL in macOS 10.14 and it still works on Apple Silicon today, but it is the first suspect if a window is blank | the M1 |
| Process groups and `/bin/kill -s TERM -- -<pgid>` in the engine supervisor | `crates/reforgeon-engine/src/process.rs` (Unix branch); `/bin/kill` exists on macOS | the runner (engine tests) |

### 5.3 The six targets (`TASK-464`)

Sources, all read on 2026-11-28: GitHub Docs, "GitHub-hosted runners reference" (`github/docs`, `main`, `content/actions/reference/runners/github-hosted-runners.md` and the table in `data/reusables/actions/supported-github-runners.md`, which says that standard runners are free and unlimited on public repositories); `actions/runner-images` (`README.md` and the image readmes under `images/`); the Rust "Platform Support" pages (`doc.rust-lang.org/rustc/platform-support.html`). Rust lists `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`, `aarch64-pc-windows-msvc`, `aarch64-unknown-linux-gnu` and `aarch64-apple-darwin` under "Tier 1 with Host Tools" and `x86_64-apple-darwin` under "Tier 2 with Host Tools".

#### Builds and native tests

| Target | Rust triple | Native runner label for a public repository | What the image readme says | Not confirmed |
| --- | --- | --- | --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` | `windows-2025` (release), `windows-latest` (CI tests) | exists, in use | nothing new |
| Windows ARM64 | `aarch64-pc-windows-msvc` | `windows-11-arm` (also `windows-11-vs2026-arm`) | image `Windows11-VS2026-Arm64`: Windows 11 build 26200, image 20261123.225.2, Rust 1.100.0, rustup 1.29.3, Visual Studio Enterprise 2026 with ARM64 components, Python 3.13.17 | that rustup picks the ARM64 host (the job asserts `host: aarch64-pc-windows-msvc`); that the workspace tests pass; an announced move of the Actions workspace to the D: drive on 2026-11-30 (no command here depends on a drive) |
| Linux x64 | `x86_64-unknown-linux-gnu` | `ubuntu-22.04` (fixed; `ubuntu-latest` now points to 26.04) | Ubuntu 22.04.5, image 20261122.372.1, glibc 2.35 (`libc6-dev 2.35-0ubuntu3.18`), Rust 1.100.0 | that the dev packages of `ci.yml` are all available on 22.04 (the existing jobs use `ubuntu-latest`) |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` (also 24.04 and 26.04) | Ubuntu 22.04.5 arm64, image 20261122.201.1, Rust 1.100.0, Python 3.12.16 and 3.14.10 in the tool cache | the same package question on arm64 |
| macOS Apple Silicon | `aarch64-apple-darwin` | `macos-15` (also `macos-26`; `macos-latest` is macOS 26) | macOS 15.8.2, image 20261123.0558.1, Xcode 16.4 default | nothing beyond D-1 |
| macOS Intel | `x86_64-apple-darwin` | `macos-15-intel` (also `macos-26-intel`) | image `macos-15`: macOS 15.7.9, image 20260824.0482.1, Rust 1.98.0 preinstalled, Python 3.14.7 | the end-of-life date of Intel runners (not found); start-up latency (the docs carry a note that macOS runner capacity is limited) |

A target that has a label in this table has a CI job that builds and tests natively: `ci.yml` jobs `windows`/`test` (existing), `windows-arm64`, `linux` (matrix of `ubuntu-22.04` and `ubuntu-22.04-arm`), `macos` and `macos-intel`. No target is built by cross compilation, so no target is built without its tests running on the same CPU. What a job cannot prove is that a window opens: the runners have no display session for a user.

#### What the launcher needs, and the oldest system it supports

**Note of 2026-12-22:** the launcher is now built with GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)). The graphics requirements in the table below were worked out for the earlier toolkit and were not re-checked.

| Target | Needed to build | Needed to run | Oldest system |
| --- | --- | --- | --- |
| Windows x64 | MSVC build tools and the Windows SDK | Windows with an OpenGL driver (WGL through glutin) | Windows 10 (Rust's platform page) |
| Windows ARM64 | the same, with the ARM64 components | Windows on ARM64 and an OpenGL driver; whether ARM64 PCs provide one (Microsoft's compatibility pack or a vendor driver) is **unknown** and is the first suspect if the launcher shows nothing | not stated by Rust's page for this triple; the CI image is Windows 11 build 26200 |
| Linux x64 and ARM64 | the dev packages of `ci.yml` (fontconfig, xkbcommon, Wayland, X11, XCB, Xcursor, Xrandr, Xi, EGL, GL) | a graphical session (X11 or Wayland, loaded at run time through `x11-dl` and `wayland-sys`, both in `Cargo.lock`), OpenGL (Mesa or a vendor driver), fontconfig, libxkbcommon; the exact `NEEDED` list is printed by the CI job and is to be read from its first run | **glibc 2.35** (Ubuntu 22.04, Debian 12, Fedora 36 and newer): the job takes the highest `GLIBC_` version from `objdump -T` and fails when it exceeds `tools/release/linux-glibc-minimum.txt`; Red Hat 9 (glibc 2.34) is therefore out. Kernel 3.2 (x64) or 4.1 (ARM64) per Rust |
| macOS Apple Silicon and Intel | Xcode Command Line Tools | macOS with Apple's OpenGL framework (deprecated, present) | **11.0** (`tools/release/macos-deployment-target.txt`, D-2); on Intel this is higher than Rust's own 10.12 because the project keeps one number |

#### Packages and asset names

| Target | Format | Asset (the pattern of `reforgeon-X.Y.Z-windows-x64-portable.zip`) | Packager | Signing |
| --- | --- | --- | --- | --- |
| Windows x64 | zip | `reforgeon-X.Y.Z-windows-x64-portable.zip` | `package_windows.py` (exists) | unsigned |
| Windows ARM64 | zip | `reforgeon-X.Y.Z-windows-arm64-portable.zip` | `package_portable.py` | unsigned |
| Linux x64 | tar.gz | `reforgeon-X.Y.Z-linux-x64-portable.tar.gz` | `package_portable.py` | not signed |
| Linux ARM64 | tar.gz | `reforgeon-X.Y.Z-linux-arm64-portable.tar.gz` | `package_portable.py` | not signed |
| macOS Apple Silicon | zip with an app bundle | `reforgeon-X.Y.Z-macos-arm64-portable.zip` | `package_macos.py` | ad hoc, not notarised |
| macOS Intel | zip with an app bundle | `reforgeon-X.Y.Z-macos-x64-portable.zip` | `package_macos.py --arch x86_64` | ad hoc (applied by the packager: the Intel linker does not sign), not notarised |

Linux gets a `.tar.gz` because the format carries modes and owners by itself and is what Linux users expect; AppImage, `.deb` and `.rpm` are not offered (Q-9). `tools/release/targets.toml` holds this table, and `tests/test_targets.py` compares it with `ci.yml`.

#### The engine, separately

The engine (`engine prepare`, `build`, `run`) is a different question from the launcher. Today: the built-in pin has one toolchain table, `windows`, of nine **x64 Windows** archives, and `engine_for` runs the engine's PowerShell and bash scripts only when the program is built for Windows.

| Target | Engine can prepare | Engine can build games | Evidence |
| --- | --- | --- | --- |
| Windows x64 | proven | unknown until `TASK-308` | `docs/engine/pin-record.md` section 6 (real prepare, verify and synthetic build, 2026-11-28); no game was built |
| Windows ARM64 | unknown | unknown | the pinned tools are x64 programs (`x86_64` llvm-mingw, `amd64` Python, 64-bit MinGit, x64 BusyBox, `x86_64-gnu` wgpu, mingw x86_64 SDL2); the fork has no Windows ARM64 mention or CI; running them under Windows' x64 emulation was never tried |
| Linux x64 | not offered | unknown | no `linux` table in the pin; `prepare` today downloads the snapshot and records zero tools (7.5); the fork's own CI builds and tests on `ubuntu-24.04` without a disc |
| Linux ARM64 | not offered | unknown | no table; `fetch_wgpu.sh` pins `linux-aarch64` but the fork's CI has no ARM64 Linux job |
| macOS Apple Silicon | not offered | unknown | section 7; the fork's CI builds and tests on `macos-15` arm64 without a disc |
| macOS Intel | not offered | unknown | `fetch_wgpu.sh` pins `macos-x86_64`; no fork CI job |

Every cell of "not offered" and "unknown" stands until an owner session proves otherwise. The patch of section 8.1 makes the refusal explicit.

## 6. Design of the delivery

### 6.1 The CI job

`ci.yml` gets a new job `macos` named `macos (arm64)` that is independent of the others (no `needs`, no matrix change, the Ubuntu and Windows jobs are untouched). `runs-on: macos-15`, `timeout-minutes: 60`, `permissions: contents: read`, the same pinned `actions/checkout` and `Swatinem/rust-cache` as the other jobs, `persist-credentials: false`. Steps, in order: print `uname -m`, `sw_vers`, `xcodebuild -version` and `rustup --version` (evidence in the log) and fail unless `uname -m` is `arm64`; read the deployment target from its file into `MACOSX_DEPLOYMENT_TARGET`; install the toolchain from `rust-toolchain.toml`; `cargo fetch --locked`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --locked`; `cargo build --release --locked -p reforgeon-cli -p reforgeon-app`; `target/release/reforgeon --version` and `reforgeon-app --version`; `file` on both (must say `Mach-O 64-bit executable arm64`); `codesign --verify --strict` on both and `codesign -dv` (must say `Signature=adhoc`); `otool -l` (must show `minos` equal to the file); the project's own `check_macho.py` on both (independent reader of the same facts); the new Python tests; and, last, a packaging dry run that builds the SBOM and licence file, runs `package_macos.py --adhoc-sign`, checks the archive with `check_content_macos.py`, opens the unpacked bundle with `codesign --verify --deep --strict`, and uploads nothing.

### 6.2 The packager

`tools/release/package_macos.py --version X.Y.Z --target-dir target/release --out dist/ [--sbom] [--licenses] [--commit] [--icon] [--adhoc-sign]`. It reads the version from the workspace `Cargo.toml` and refuses a different `--version`. It stages the tree in a private temporary directory, refuses any Mach-O that is not 64-bit arm64, not an executable, not built for the deployment target, or not ad-hoc signed (and refuses a binary that carries a certificate, because this epic claims nothing beyond ad hoc), builds `Info.plist` from the template with `plistlib`, writes the `.icns`, writes `README-MACOS.txt`, `MANIFEST.json` and the licence files, runs the optional ad-hoc signing through `/usr/bin/codesign` only when asked and only on macOS, writes the zip deterministically (sorted entries, fixed times from `SOURCE_DATE_EPOCH`, fixed modes 0755 for directories and executables and 0644 for the rest, fixed compression level) and runs the content check on the staged tree and on the zip. Exit codes follow `package_windows.py` (0, 1, 2).

### 6.3 The content check (`check_content_macos.py`)

Allow-list first, fail closed, nothing extracted. Rules: one top-level folder `reforgeon-X.Y.Z`; every entry on the allow-list of `allowlist_macos.toml`, with its kind (file or directory) and exact mode; no symbolic link, no setuid or setgid or sticky bit, no encrypted entry, no duplicate after case and Unicode folding, no Windows-reserved or path-traversal name (the functions of `check_content.py`); the Windows deny rules for game, disc, BIOS and toolchain names apply; the limits of `allowlist.toml` apply; the two executables are Mach-O 64-bit arm64 executables with the pinned minimum macOS, an ad-hoc code signature and no certificate; no other file starts with a Mach-O, ELF or PE magic number, and no nested archive magic number appears in any file; `Info.plist` parses and holds exactly the allowed keys with the allowed values (executable name, identifier, version equal to the folder, `LSMinimumSystemVersion` equal to the file, high-resolution flag, no environment overrides, no network exceptions, no document types); `AppIcon.icns` is a well-formed `icns` container; the SBOM and the manifest are valid JSON; the manifest lists every file with its SHA-256 and each hash matches. Compared with `check_content.py` it adds: modes, Mach-O facts, the plist, the icon and the manifest hashes. Anything `check_content.py` checks is checked here too.

### 6.4 The documents

`docs/release/macos.md` (what the archive is, what "ad hoc" and "not notarised" mean, Apple's supported way to open it with its source and date, how to build from source, where the data lives, how to uninstall) and `docs/release/macos-test-checklist.md` (the exact M1 session). `README-MACOS.txt` in the archive repeats the user part from a template. The wording everywhere: experimental, untested on real hardware, not notarised, ad-hoc signed.

### 6.5 The other targets' packaging

`tools/release/package_portable.py --target windows-arm64|linux-x64|linux-arm64` stages a flat folder `reforgeon-X.Y.Z/` (the two programs, five licence files, `THIRD_PARTY_LICENSES.txt`, `SBOM.cdx.json`, a README from a template, `MANIFEST.json`), refuses any program that is not a 64-bit PE (Windows) or ELF (Linux) image of the target's CPU (readers in `exe_formats.py`), and writes the archive named in `targets.toml`: a zip for Windows ARM64 with the modes of the Windows archive, a tar.gz for Linux with owner 0:0 and no names, fixed times and modes (0755 for the two programs, 0644 for the rest), no gzip name or time. `check_content_portable.py` checks the staged folder and the archive: the file list and exact modes per target, no link of any kind, the CPU and kind of both programs, the manifest hashes and modes, the SBOM, the README words (experimental, untested on real hardware, what the engine does, the non-affiliation statement, the tag) and the limits and deny rules of `allowlist.toml`. The README templates are `tools/release/portable/README-PORTABLE.txt.template` (Windows ARM64: says that the engine is not tested on ARM64) and `README-LINUX.txt.template` (says glibc 2.35, no root, the data directory, and that the engine is not available on Linux).

## 7. Evidence: the engine on macOS (scope b, assessed, not implemented)

Source: the tracked files of the fork at the pinned commit `955a125` (read with `git show reforgeon/base:<path>` and `git grep`; nothing was built or run), and the nine archives of `docs/engine/pin-record.md`.

### 7.1 What the fork already supports

| Fact | Where in the fork |
| --- | --- |
| The upstream fork's own CI builds and tests on `macos-15` (arm64) next to Linux: it installs bash, ninja, SDL2 and ccache with Homebrew, runs `scripts/setup.sh --native-only`, builds the runtime and about ten test programs, and runs the tests that need no disc and no GPU, plus one free test program | `.github/workflows/ci.yml` (matrix lines for `macos-arm64`, steps "Tools", "Runtime and test programs", "Tests without a disc") |
| The README names an upstream macOS maintainer who "builds and tests it on an Apple Silicon Mac" and says "macOS since my changes" is not checked yet (by the fork's author) | `README.md` lines about the macOS maintainer and "Not checked yet" |
| The CMake build links Metal, QuartzCore, Foundation, CoreFoundation, IOKit and IOSurface on Apple | `CMakeLists.txt` (`if(APPLE)` blocks) |
| The window code creates a Metal view through SDL2 | `host/window.cpp` (`SDL_Metal_CreateView`, `SDL_WINDOW_METAL`) |
| The crash handler and memory statistics have Apple branches, including arm64 registers | `host/crash.cpp` (`__APPLE__` and `__aarch64__`), README note on Mach statistics |
| wgpu-native for `macos-aarch64` is pinned in the fork's own script with a SHA-256 | `scripts/fetch_wgpu.sh` (`macos-aarch64` case) |
| The compiler probe accepts Apple's clang | `scripts/cxx.sh`, `CMakeLists.txt` (message "Clang, AppleClang, llvm-mingw") |
| Vector code has non-x86 paths in the places that use `__x86_64__` or `_mm_` (about 70 hits, mostly `runtime/include/ps2/vu_ops.hpp` and `runtime/src/vif.cpp`) | not read in full: whether every one has an arm64 path is **not verified** |

### 7.2 What does not support macOS

| Fact | Where |
| --- | --- |
| The toolchain installer is a PowerShell script for Windows | `scripts/portable.ps1` (all six tools are Windows builds) |
| `setup.sh` fetches SDL2 and DXC only on MinGW or MSYS; on macOS it expects SDL2 from the system | `scripts/setup.sh`, `scripts/fetch_sdl2.sh` (mingw development package), `scripts/fetch_dxc.sh` (Windows only) |
| `port.sh` and `setup.sh` stop with an error under the bash 3.2 that macOS ships; bash 4 or newer is required | first lines of both scripts |
| This project's `prepare` knows only the `windows` toolchain table and runs the Windows scripts | `crates/reforgeon-engine/src/builtin_pin.toml`, `src/native.rs` (`engine_for`), `src/prepare_engine.rs` |

### 7.3 The nine pinned archives on macOS

| Archive | Verdict on macOS |
| --- | --- |
| `llvm-mingw` | Not applicable (it cross-compiles to Windows). The replacement is Apple's clang with the macOS SDK, installed by the user with the Command Line Tools or Xcode; it cannot be downloaded or pinned by this project (Apple's licence) |
| `cmake` | A macOS build is published by its vendor (universal); a pin is possible after its file name and hash are checked |
| `ninja` | A macOS build is published by its vendor; a pin is possible after the same check |
| `python` | The embeddable package is Windows-only. macOS ships a `python3` with the Command Line Tools; a pinned replacement would be a new decision |
| `mingit` | Not applicable. The need it served is bash 4 or newer, which macOS does not ship (Homebrew or a source build; GPL-3.0 source if ever redistributed) |
| `busybox` | Not applicable (the BSD tools of macOS; `fetch_lib.sh` already falls back to `shasum`) |
| `wgpu-native` | The macOS arm64 build is already pinned in the fork's script; a pin here needs its size and a vendor cross-check |
| `sdl2` | The pinned archive is the mingw development package. macOS needs SDL2 built from the vendor's source archive or installed by the user |
| `dxc` | Not applicable (Direct3D 12 only) |

### 7.4 What it would cost

A separate epic, size M to L. Work: a `[pins.toolchain.macos]` table and a `macos` stage model in the pin; a macOS preparation path that verifies pinned downloads (cmake, ninja, wgpu-native, SDL2 source) and checks the system prerequisites that cannot be pinned (Command Line Tools, a bash 4 or newer) with clear messages; fork changes on a branch (a portable shell script in place of `portable.ps1`, SDL2 fetch for macOS), new drift fixtures, new tests with a fake engine, a redistribution review row for each new component, and an owner session on the M1 with the synthetic program of `docs/engine/smoke-without-disc.md`. Open risks: the arm64 paths of the vector code (7.1, last row) and the fact that the user must install Apple's developer tools. Games would still be unproven: no game build on macOS is promised by this epic or by that one until the owner records a pass.

### 7.5 What the code does today on macOS, and the missing test

`engine_for` takes the non-Windows branch: `NativeRecompEngine::new` with a launcher that runs `/bin/bash` (`trusted_program` looks in `/usr/bin`, `/bin`, `/usr/local/bin`). `prepare_locked` then chooses the toolchain table with `std::env::consts::OS`, which is `macos`; the built-in pin has no such table, so the slice is empty, the snapshot alone is downloaded and unpacked, and the record is written with zero toolchain archives and zero tools: `engine status` reports `prepared` with `tools_ok false`. A later `build` runs `scripts/port.sh` under macOS's bash 3.2, which the script refuses, and the user sees a build failure (`RF-ENGINE-004`) instead of a clear "not available on this platform". No Windows archive or script is tried (the scripts are only attached on Windows), which is good; but the behaviour is accidental. **Missing test:** no test builds a pin that has toolchain tables only for other operating systems and checks that `prepare` refuses before downloading. The patch is in section 8.1.

## 8. Tasks

Task rules: one objective, one commit, `Refs: EPIC-024, TASK-4NN`. "Delivered" means done on this branch.

| Task | Objective | Files | Verify | State |
| --- | --- | --- | --- | --- |
| `TASK-450` | This plan, the roadmap rows, the note in EPIC-017 | `docs/plans/024-macos-support.md`, `docs/plans/00-roadmap.md`, `docs/plans/017-distribution-and-installer.md` | markdownlint | delivered |
| `TASK-451` | Assessment of the engine on macOS (section 7) | this file | review | delivered |
| `TASK-452` | The deployment target file | `tools/release/macos-deployment-target.txt` | tests of `TASK-453` | delivered |
| `TASK-453` | Mach-O reader and `check_macho.py` (CPU, minimum version, signature kind) with tests | `tools/release/macho.py`, `check_macho.py`, `tests/test_macho.py`, `tests/macos_fixtures.py` | unit tests on Python 3.12 and 3.14 | delivered |
| `TASK-454` | The `macos` job (Apple Silicon) in `ci.yml` | `.github/workflows/ci.yml` | the job on the runner | delivered, runner result pending |
| `TASK-455` | Templates and the `.icns` writer | `tools/release/macos/*.template`, `package_macos.py` | tests of `TASK-458` | delivered |
| `TASK-456` | `package_macos.py` (Apple Silicon and Intel) | `tools/release/package_macos.py` | tests of `TASK-458` | delivered |
| `TASK-457` | `check_content_macos.py` and its allow-list | `tools/release/check_content_macos.py`, `allowlist_macos.toml` | tests of `TASK-458` | delivered |
| `TASK-458` | Tests of the macOS packager and content check (determinism, every negative case) | `tests/test_package_macos.py`, `tests/test_check_content_macos.py` | `python -I -m unittest discover -s tools/release/tests` on 3.12 and 3.14 | delivered |
| `TASK-459` | User document and the M1 checklist | `docs/release/macos.md`, `docs/release/macos-test-checklist.md` | markdownlint | delivered |
| `TASK-460` | PE and ELF readers and `check_exe.py` | `tools/release/exe_formats.py`, `check_exe.py`, `tests/test_exe_formats.py`, `tests/test_check_exe.py`, `tests/exe_fixtures.py` | unit tests | delivered |
| `TASK-461` | `package_portable.py` for Windows ARM64 and Linux x64 and ARM64, the README templates, the glibc floor file | `tools/release/package_portable.py`, `portable/*.template`, `linux-glibc-minimum.txt`, `tests/test_package_portable.py` | unit tests | delivered |
| `TASK-462` | `check_content_portable.py` and `targets.toml` | `tools/release/check_content_portable.py`, `targets.toml` | tests of `TASK-461` | delivered |
| `TASK-463` | CI jobs for Linux x64, Linux ARM64, Windows ARM64 and macOS Intel, and the test that compares them with `targets.toml` | `.github/workflows/ci.yml`, `tests/test_targets.py` | the jobs on the runners; `test_targets.py` | delivered, runner results pending |
| `TASK-464` | The six-target assessment (section 5.3) and the platform document | this file, `docs/release/platforms.md` | markdownlint | delivered |
| `TASK-465` | Phase 2, wiring (section 9): `release.yml`, `release-check.yml`, `notes.py`, `verify_draft.py`, README and website statements | files owned by `senior-b` and the orchestrator | `check_workflows.py`; a rehearsal tag | waits for the installer branch |
| `TASK-466` | Phase 2, crate patches (section 8.1) and the fixes that the runners show (section 10.2) | `crates/reforgeon-engine`, then whichever crates the failures name | `cargo test`; the jobs green | `senior-c`, `senior-d` |
| `TASK-467` | MANUAL (owner): the M1 session of `docs/release/macos-test-checklist.md`; later one session per other target on real hardware | none | the checklist | owner |
| `TASK-468` | BLOCKED (owner decision Q-1): Developer ID signing and notarisation | `release.yml`, secrets | `spctl --assess`, `stapler validate` | blocked |
| `TASK-469` | Reserved: the engine on other platforms as its own epic (Q-7) | none | none | reserved |

### 8.1 The patch of `TASK-466` (for `senior-c`; not applied here)

In `crates/reforgeon-engine/src/prepare_engine.rs`, in `prepare_locked`, right after `let toolchain` is computed and before the first `obtain`:

```rust
if self.scripts.is_none() && toolchain.is_empty() && !self.pin.toolchain.is_empty() {
    return Err(EngineError::NotPrepared(format!(
        "the engine toolchain is pinned for other operating systems only, not for {os}; \
         the engine can be prepared on Windows x86-64 only"
    )));
}
```

`NotPrepared` maps to the registered `RF-ENGINE-001` (exit 20). A pin with no toolchain tables at all keeps working, and every fake-engine test keeps its host-operating-system table. Test (new file `tests/prepare_platform.rs`, using a minimal pin): a pin whose only table is for an operating system other than the host makes `prepare` return `RF-ENGINE-001`, the source is never asked for any file (use a counting source), and the engine directory does not exist afterwards. On Windows the foreign table is `linux`.

For Windows ARM64, in `crates/reforgeon-engine/src/native.rs`, in the `cfg!(windows)` branch of `engine_for`, before the scripts are created:

```rust
if !cfg!(target_arch = "x86_64") {
    return Err(EngineError::NotPrepared(
        "the engine toolchain is pinned as x86-64 Windows programs; it is not tested on ARM64".into(),
    ));
}
```

This keeps every operation (`status`, `prepare`, `verify`, `build`, `run`) from trying x64 tools on ARM64 until an owner session proves them. It is a `cfg` choice, so it cannot be tested on the x64 runners; the `windows-arm64` job runs the existing tests there. If the owner prefers to try the emulation, the guard is the one line to remove.

## 9. Phase 2: the exact wiring, after the installer branch lands

The installer branch (`epic/017-installer-update-manifest`) is in review and touches `release.yml`. Nothing below was edited by this epic. Everything the steps call exists and is tested.

1. **Version, deployment target and asset names.** `tools/release/targets.toml` is the list of the six assets (`asset` with `{version}`), runner labels and packagers. `tools/release/macos-deployment-target.txt` is exported as `MACOSX_DEPLOYMENT_TARGET` in the macOS build jobs.
2. **`release.yml`, build jobs** (`senior-b`). Keep `build` (windows-2025) as it is. Add five jobs with literal `runs-on:` labels (no matrix expression: `check_workflows.py` requires fixed literal labels): `build-windows-arm64` (`windows-11-arm`), `build-linux-x64` (`ubuntu-22.04`), `build-linux-arm64` (`ubuntu-22.04-arm`), `build-macos-arm64` (`macos-15`), `build-macos-x64` (`macos-15-intel`). Each: `permissions: contents: read`, `timeout-minutes`, checkout with `fetch-depth: 0` and `persist-credentials: false`, the tag and changelog check of `build` unchanged, toolchain install, the Linux window-stack packages, `cargo build --release --locked -p reforgeon-cli -p reforgeon-app`, `check_version.py --tag "$TAG" --bin <reforgeon> --app <reforgeon-app>` (the paths are `.exe` on Windows), the statement, notice and tree checks, `gen_sbom.py`, `gen_licenses.py`, then the packager and checker of the target:

   | Job | Package | Check |
   | --- | --- | --- |
   | `build-windows-arm64` | `package_portable.py --target windows-arm64 --version "$VERSION" --target-dir target/release --out dist/` | `check_content_portable.py dist/<asset> --target windows-arm64` |
   | `build-linux-x64`, `build-linux-arm64` | `package_portable.py --target linux-x64` or `linux-arm64` | `check_content_portable.py dist/<asset> --target <target>` |
   | `build-macos-arm64` | `package_macos.py --version "$VERSION" --target-dir target/release --out dist/ --adhoc-sign` | `check_content_macos.py dist/<asset> --require-seal` |
   | `build-macos-x64` | `package_macos.py --arch x86_64 ... --adhoc-sign` | `check_content_macos.py dist/<asset> --arch x86_64 --require-seal` |

   The release build also runs the `check_exe.py`, `check_macho.py` and glibc-floor steps of the CI jobs, copied from `ci.yml`. Then `write_checksums.py dist/<asset> --out dist/build.sha256`, `verify_checksums.py`, and `upload-artifact` with a **different artefact name per job** (`release-build-<target>`), the existing retention of 7 days. The README statement check runs once per README: `check_statements.py --portable README-LINUX.txt`, then `README-MACOS.txt`, then `README-PORTABLE.txt`.
3. **`release.yml`, `attest`.** `download-artifact` with `pattern: release-build-*` and `merge-multiple: true`; `subject-path` becomes the multi-line list of the six archives (`dist/reforgeon-*-portable.zip` and `dist/reforgeon-*-portable.tar.gz`). The attestation is provenance, not a signature, as now.
4. **`release.yml`, `publish`.** Re-run on the downloaded files: `verify_checksums.py` for every `build.sha256`, the matching content check per archive (`check_content.py` for windows-x64 as now, the two new checkers for the others), `notes.py` with all six assets, `write_checksums.py` over the six archives, the SBOM of the Windows job and the notes into `SHA256SUMS`, `gh release create --draft` with the six archives plus the existing assets, and `verify_draft.py` with one `--asset` per file. Still draft-only; the owner publishes.
5. **`check_workflows.py`.** Add `build-*` jobs to the jobs that may exist, with `contents: read` only; nothing else in its rules changes (the actions used are the same).
6. **`notes.py` and `verify_draft.py`.** Learn the six archives and print, for the five new ones, the words "experimental, untested on real hardware"; for macOS also "ad hoc signed, not notarised"; for Linux and Windows ARM64 "not signed". Never "supported".
7. **`release-check.yml`.** No change is required: `python -I -m unittest discover -s tools/release/tests` already runs the new tests, and the packaging dry runs run in `ci.yml` on every change. If the owner wants them also on release-check runs, copy the "Packaging dry run" steps of the five new CI jobs.
8. **`check_content.py` and `allowlist.toml`.** No change. The three checkers sit side by side, selected by the asset name; folding them into one tool is a later refactor.
9. **Updater (EPIC-023).** `update-manifest-<platform>.json` must stay Windows-only: no other asset may be offered to the updater until its platform has a recorded session.
10. **Statements.** `README.md`, the website and the release notes say "experimental, untested on real hardware" for the five new targets, never "supported". A change of that wording is an owner decision after `TASK-467`.

## 10. Test strategy, risks and what only a real machine proves

### 10.1 Test strategy

Python tests run on any platform with the standard library only: the Mach-O reader against synthetic headers (valid arm64, wrong CPU, fat binary, wrong minimum, no signature, a signature with a certificate), the packager (determinism by building twice, the exact entry list, modes, the plist, the icon, the manifest hashes, refusal of each bad input), and the content check (one negative test for every rule of section 6.3). The existing suite must stay green. Rust is not changed.

### 10.2 What fails first on a runner (to read in the first results)

The temporary-directory link (`/var` to `/private/var`), case-insensitive file names in tests, the graphics context of the launcher tests if any opens a window, and `kill` usage in the engine supervisor tests. On Linux: a missing dev package on the 22.04 images, and Linux tests that assume a newer distribution. On Windows ARM64: the first real use of the `aarch64-pc-windows-msvc` host in this repository (build scripts, `windows` crate features, the OpenGL feature) and any test that assumes x64 paths. Each is a crate fix routed by the orchestrator.

### 10.3 What only the runner proves, and what only the M1 proves

| Only the runner | Only the M1 |
| --- | --- |
| The workspace compiles, links and its tests pass on macOS 15 arm64 | The window opens, draws and responds; the theme, keyboard shortcuts and scaling look right |
| The linker's ad-hoc signature, `codesign --verify`, `minos`, `file` output, the dry-run bundle | The first start with Gatekeeper, "Open Anyway", the exact words macOS shows |
| `--version` of both binaries | `reforgeon doctor` and a library with the owner's own disc image; the data directory; uninstall |
| The CPU of every executable, the glibc floor of the Linux binaries, the `NEEDED` libraries (printed), the packaging dry runs of five targets | Everything a person sees, on each of the five new targets: whether a window opens (Windows ARM64: whether an OpenGL driver exists), the first start, the data directory |

### 10.4 Risks

| Risk | Mitigation |
| --- | --- |
| `macos-15` is retired when macOS 27 arrives | The README of the images announces it; re-check at each release (D-1) |
| `codesign -dv` wording differs from what the job greps for | The job also runs the project's reader; the first run shows the real text and the pattern is fixed |
| The femtovg (OpenGL) renderer shows nothing on a Mac | M1 session; switching the renderer is a `Cargo.toml` change and an owner question |
| Someone reads "ad hoc" as "safe" | Every document says "not notarised, Gatekeeper blocks the first start" and "experimental, untested on real hardware" |
| The 11.0 floor is wrong for a dependency | `otool` shows the binary's floor; a dependency that needs more raises the file and the plist together |
| `ubuntu-22.04` leaves the supported images (its standard support ends in 2027) | The README of the images announces it; the glibc floor then rises with the image and `linux-glibc-minimum.txt` with it (a test pins the pair) |
| An ARM64 Windows PC has no OpenGL driver for the launcher | Documented as unknown; the owner session on that hardware decides whether the renderer must change (a `Cargo.toml` question for `senior-d`) |
| Intel macOS runners are retired | Drop `macos-intel` and the `macos-x64` asset together: both are listed in `targets.toml` and `test_targets.py` keeps them in step |
| A reader takes "a launcher that opens" for "can build games" | Section 5.3 keeps the engine rows apart; every README and the user pages say the engine is not available or not tested on the platform |

## 11. Security

The archive never contains game data, BIOS, keys, credentials or the engine. No secret is used: ad-hoc signing needs no identity. The job and the packager read only repository files and the build directory. Documents never advise disabling Gatekeeper. A downloaded archive is checked by SHA-256 against the release's `SHA256SUMS` before it is opened (checklist step 2). Provenance attestation (phase 2) is not a signature and is not described as one.

## 12. Acceptance criteria (delivery 1)

| Id | Criterion | Command | Expected |
| --- | --- | --- | --- |
| AC-1 | Documents lint | `bunx markdownlint-cli2@0.24.2 --config .markdownlint.jsonc <changed files>` | 0 issues |
| AC-2 | New Python tests pass on 3.12 and 3.14 | `py -3.12 -I -m unittest discover -s tools/release/tests` and the same with 3.14 | pass |
| AC-3 | Existing release tools unchanged and green | same command, the existing modules | pass; `git diff` shows only new files in `tools/release/` |
| AC-4 | Tree check | `python -I tools/release/check_content.py . --kind tree` | pass |
| AC-5 | Formatting | `cargo fmt --all --check` | pass |
| AC-6 | No crate or manifest change | `git diff --exit-code ad5dc25 HEAD -- crates Cargo.toml Cargo.lock deny.toml` | exit 0 |
| AC-7 | The workflow keeps the other jobs | `git diff ad5dc25 HEAD -- .github/workflows/ci.yml` | additions only: the new jobs `macos`, `linux`, `windows-arm64`, `macos-intel` |
| AC-8 | The five native jobs | the first run on the runners | green, or a precise failure to fix |
| AC-9 | M1 session | `TASK-467` | the owner's pass or fail record |

## 13. Stop conditions

Stop and report when: a new dependency or a `Cargo.toml` change seems necessary; an Apple SDK would have to be installed; a claim of support, notarisation or signing by identity would be needed to make something pass; a crate or an existing release tool must change (route it); a test would have to be disabled or weakened; a secret or credential would be needed.

## 14. Rollback

The branch is discarded before integration, or the commits are reverted in reverse order. The new CI job is one block in `ci.yml`; removing it restores the previous workflow. All other deliverables are new files.

## Owner questions

| Id | Question | Recommendation |
| --- | --- | --- |
| Q-1 | Join the Apple Developer Program (paid, yearly) for Developer ID signing and notarisation? | Not yet. Ship ad hoc and "experimental" for `v0.6.0`, let the M1 session decide whether macOS is worth a public build, then join and notarise (hardened runtime, `notarytool`, stapling) in one piece of work (`TASK-468`) with the credentials kept as repository secrets in a dedicated job. |
| Q-2 | Intel Macs: a separate archive (decided by the maintainer's extension), or also a universal binary? | Separate archives only, as built here. Rust lists Intel as Tier 2 and the Intel runner's end-of-life date was not found, so keep the Intel job and archive but expect to drop them when GitHub retires Intel runners. A universal binary needs `lipo` and doubles the checks. |
| Q-3 | Approve the bundle identifier `io.github.alexgalhardo.reforgeon`? | Decide before the first archive is published: it cannot change later without macOS treating the app as a new one. The project was renamed on 2026-11-28; the identifier in the code still carries the old name. Recommendation (not a decision): `io.github.alexgalhardo.reforgeon`. The maintainer must choose; the code keeps the old identifier until then. |
| Q-4 | Supply a 1024 by 1024 pixel icon source for a sharp Retina icon? | Optional, later. The 512 pixel icon works today. |
| Q-5 | Archive format: zip now, `.dmg` later with notarisation? | Yes. |
| Q-6 | Floor of macOS 11.0? | Yes. Raise it only if a dependency or the M1 session demands it. |
| Q-7 | Start the engine-on-macOS epic (section 7)? | Not before the launcher passes on the M1 and the Windows engine path has had its real-disc smoke check. Then start with the refusal (`TASK-466`), the synthetic smoke check on the M1 and a written decision on bash 4 and the Command Line Tools. |
| Q-8 | Windows ARM64: refuse the engine until a session proves the x64 tools under emulation, or let it try? | Refuse (the one-line `cfg` guard of section 8.1). A silent attempt would download 400 MB of x64 tools and fail late. Remove the guard after a session on real ARM64 hardware. |
| Q-9 | Linux packages beyond the tar.gz (AppImage, `.deb`, `.rpm`, Flatpak)? | Not now. The tar.gz runs on glibc 2.35 and newer without root. Revisit after a person has used it on real hardware and asks for desktop integration. |
