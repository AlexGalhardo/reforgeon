# Dependencies

Every dependency is pinned to an exact stable version and recorded in `Cargo.lock`. Never use pre-release versions (`alpha`, `beta`, `rc`, `nightly`, `canary`) or open ranges.

## Allow-list (no further approval needed)

| Crate | Use |
| --- | --- |
| `serde` | Serialisation derives |
| `serde_json` | JSON files and JSON Lines output |
| `toml` | Configuration files |
| `clap` | Command-line parsing |
| `sha2` | SHA-256 hashing and verification |
| `thiserror` | Typed errors |
| `ulid` | Job identifiers |
| `chd` | CHD disc image reading |

Dev-only: `proptest`, `tempfile`.

## Approved for one crate only

| Crate | Pin | Allowed in | Use |
| --- | --- | --- | --- |
| `gpui-kit` | `=1.0.0` | `reforgeon-app` | Desktop launcher UI (ADR-0020); Apache-2.0 |
| `minisign-verify` | `=0.3.0` | `reforgeon-core` | Verify signed launcher updates (EPIC-023); MIT, no dependencies |
| `fs4` | `=1.1.0` | `reforgeon-core` | Free disk space of a volume (`available_space`) for `FR-RECOMP-014` (EPIC-025, D-5); `MIT OR Apache-2.0`; `default-features = false, features = ["sync"]`. Not in the build since 2026-12-22: the check was part of the removed external-engine build |
| `gilrs` | `=0.11.2` | `reforgeon-player` | Read live controllers (ADR-0017, amendment of 2026-12-27); Apache-2.0 or MIT; default features (Windows.Gaming.Input on Windows) |
| `cpal` | `=0.18.2` | `reforgeon-player` | Sound output (ADR-0017, amendment of 2026-12-27); Apache-2.0; default features |

No other crate may depend on `gpui-kit`. Some of its transitive crates have licences outside the general list; `deny.toml` grants each one per crate, never globally.

## Approved in principle, not yet added

An ADR accepted the direction; the epic that adds the dependency still records the exact version, hash, licence, build flags and review before the first use.

| Component | Decided by | Allowed in | Use |
| --- | --- | --- | --- |
| SDL3 (C library, Zlib) | ADR-0017 | One FFI crate of the new console runtime | Android life cycle, window, controllers and audio device there; the desktop player uses `gilrs` and `cpal` (amendment of 2026-12-27) |
| FFmpeg (C library, LGPL configuration only) | ADR-0017 | One FFI crate of the new console runtime | Audio and video codecs |
| `wgpu` | ADR-0016 | The new console runtime's graphics crate | Renderer on Direct3D 12, Vulkan and Metal |
| Android NDK (toolchain download) | ADR-0018 | Engine preparation for the Android target | Cross-compilation |

Nothing else in ADR-0015 to ADR-0019 approves a crate. A crate for decryption, bindings, fuzzing or packaging is requested in its epic under the rule below.

## Everything else

- Any other crate, build tool, system library or toolchain component is a blocker that needs maintainer approval before it is added. Record the request with: purpose, alternatives, licence, maintenance status, size, and `unsafe`/build-script use.
- Licences must be compatible with the project licence (`AGPL-3.0-or-later`, ADR-0021); no third-party GPL, LGPL or AGPL code linked. `cargo-deny` enforces the allow-list of `deny.toml`.
- Do not enable features beyond what is needed; prefer `default-features = false` where practical.
- Dependency updates are separate commits with a reviewed changelog and a green test run.
- Docker images and tool downloads are also pinned (fixed tag or digest, SHA-256 verified); never `latest`.
- Third-party components shipped with the app are listed in `THIRD_PARTY_NOTICES.md`.
