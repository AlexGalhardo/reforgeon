# Downloads by system and architecture

Status of every download in one place. Only Windows x64 has been released and used. **The other five are experimental and untested on real hardware**: an automated runner of the same system and CPU builds and tests them, and builds the archive, but nobody has used them yet. Nothing here is a promise.

Two things are separate: whether the launcher (`reforgeon-app`) and the command line (`reforgeon`) run, and whether games can be built (`reforgeon build`, `run`). **A launcher that opens does not mean that games can be built.** A build copies `reforgeon-player`, which only the Windows x64 archive and installer include (ADR-0022).

| System and CPU | Asset | Oldest system | Signing | Status |
| --- | --- | --- | --- | --- |
| Windows x64 | `reforgeon-X.Y.Z-windows-x64-portable.zip` | Windows 10 | unsigned | released |
| Windows ARM64 | `reforgeon-X.Y.Z-windows-arm64-portable.zip` | Windows 11 on ARM64 (the build runner); an OpenGL driver is needed and not guaranteed | unsigned | experimental, untested on real hardware |
| Linux x64 | `reforgeon-X.Y.Z-linux-x64-portable.tar.gz` | glibc 2.35 | not signed | experimental, untested on real hardware |
| Linux ARM64 | `reforgeon-X.Y.Z-linux-arm64-portable.tar.gz` | glibc 2.35 | not signed | experimental, untested on real hardware |
| macOS Apple Silicon | `reforgeon-X.Y.Z-macos-arm64-portable.zip` | macOS 11 | ad hoc, not notarised | experimental, untested on real hardware |
| macOS Intel | `reforgeon-X.Y.Z-macos-x64-portable.zip` | macOS 11 | ad hoc, not notarised | experimental, untested on real hardware |

## Check any download

Compare the SHA-256 of the file with the `SHA256SUMS` file of the release: `sha256sum --check SHA256SUMS` (Linux), `shasum -a 256 <file>` (macOS), `certutil -hashfile <file> SHA256` (Windows). Then read the README inside the archive.

## System-specific pages

- macOS: `docs/release/macos.md` (opening a not-notarised app the way Apple documents, building from source, uninstalling) and the owner's session `docs/release/macos-test-checklist.md`.
- Linux: the archive is a folder you extract and run, with no root and nothing installed. It needs glibc 2.35 or newer, a graphical session with OpenGL for the launcher, and the data directory is `~/.local/share/reforgeon` (or `$XDG_DATA_HOME/reforgeon`).
- Windows ARM64: the same folder layout as Windows x64, without `reforgeon-player`, so no game can be built from it.

The plan with the evidence, the runner labels and the owner questions is `docs/plans/024-macos-support.md`.
