# REFORGEON on macOS

Status: **experimental, untested on real hardware.** A GitHub-hosted Apple Silicon runner builds and checks these programs. Nobody has used them on a real Mac yet, so nothing here is a promise. macOS is not listed as a supported platform until the owner's session on an M1 Mac passes (`docs/release/macos-test-checklist.md`).

Two things are separate and must not be confused. This page is about the **project's own programs**: the command line `reforgeon` and the desktop launcher `reforgeon-app`. **Building games** is not available on macOS: the archive does not include `reforgeon-player`, the program a build copies. A launcher that opens does not mean that games can be built.

## 1. What you get

The archive `reforgeon-X.Y.Z-macos-arm64-portable.zip` (Apple Silicon) contains one folder with `REFORGEON.app` (the launcher), the `reforgeon` command line, the licences, the third-party notices and licence texts, a software bill of materials (`SBOM.cdx.json`), a `MANIFEST.json` with the SHA-256 of every file, and a `README-MACOS.txt`. The programs need macOS 11 Big Sur or newer (the file `tools/release/macos-deployment-target.txt` holds the number; it is what the programs are built for, not what has been tested). An Intel Mac archive (`reforgeon-X.Y.Z-macos-x64-portable.zip`) is built the same way; every system is listed in `docs/release/platforms.md`.

## 2. Signed ad hoc, not notarised

The programs carry an **ad-hoc** code signature. The Rust linker adds it on Apple Silicon and the packaging step seals the app bundle with it. An ad-hoc signature protects against accidental damage; it names no developer. Apple has **not notarised** the software, because that needs a paid Apple Developer account that the project does not have (owner decision `Q-1` of the plan). The consequence: **macOS Gatekeeper blocks the first start** of a downloaded copy.

## 3. Opening it the way Apple documents

Apple's page "Safely open apps on your Mac" (`https://support.apple.com/en-us/102445`, dated 2026-05-27, read 2026-11-28) describes the supported way to open an app that is not notarised. In short:

1. Try to open `REFORGEON.app` (double-click). macOS shows a warning and does not open it. Close the warning.
2. Open Apple menu, System Settings, Privacy & Security.
3. Scroll down to the message about the app and click **Open Anyway**.
4. Confirm with Open (and your password or Touch ID if macOS asks).

The app is then saved as an exception for that copy. The same applies once to `reforgeon` if you start it from the terminal and macOS blocks it. Do not turn Gatekeeper off, do not change the "Allow apps from" setting for the whole Mac, and do not run commands that disable system protections: none of that is needed. An administrator or a managed Mac may not offer the button at all.

If you build the programs yourself on your Mac (section 5), nothing is downloaded, nothing is quarantined and none of this applies.

## 4. Check what you downloaded

Compare the SHA-256 of the zip with the `SHA256SUMS` file of the release:

```text
shasum -a 256 reforgeon-X.Y.Z-macos-arm64-portable.zip
```

The two numbers must be identical. If they are not, delete the file and download it again. The release also carries a provenance attestation of the build; that is not a signature and does not replace the check above.

## 5. Build from source on the Mac

You need the Xcode Command Line Tools (`xcode-select --install`), `git`, and `rustup` from `https://rustup.rs`. The exact compiler is chosen by the repository's `rust-toolchain.toml`.

```text
git clone https://github.com/AlexGalhardo/reforgeon.git
cd reforgeon
git checkout vX.Y.Z
export MACOSX_DEPLOYMENT_TARGET="$(cat tools/release/macos-deployment-target.txt)"
cargo build --release --locked -p reforgeon-cli -p reforgeon-app
./target/release/reforgeon --version
./target/release/reforgeon-app --version
```

The first `cargo` command installs the pinned toolchain. To run the tests: `cargo test --workspace --locked`. To make the same bundle archive as the release you need Python 3.12 or newer (the one from the Command Line Tools is older), then `python3 -I tools/release/gen_sbom.py --out dist/SBOM.cdx.json`, `python3 -I tools/release/gen_licenses.py --out dist/THIRD_PARTY_LICENSES.txt` and `python3 -I tools/release/package_macos.py --version X.Y.Z --target-dir target/release --out dist --adhoc-sign`.

## 6. Where your data lives

Settings, library, saves and caches are in `~/Library/Application Support/reforgeon`. Change it with `--data-dir` or the `REFORGEON_DATA_DIR` environment variable. The programs never write outside that folder and the folder you extracted them to.

## 7. Uninstall

Quit the app, drag the extracted folder to the Bin, then, if you also want your data gone, delete `~/Library/Application Support/reforgeon` (check the folder name in Finder first; it holds your library and saves). The programs install nothing else.

## 8. What this build does not do

It does not recompile games on macOS. It contains no game, disc image, BIOS or key, and never will. It is not an official Sony product: REFORGEON is not affiliated with, endorsed by or sponsored by Sony Interactive Entertainment, any game publisher, or the owner of any console, game or emulator, and it uses no product name or mark as its own.
