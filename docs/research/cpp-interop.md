# Rust and C++ interoperability

Consulted 2026-11-28. Versions, licences and dates were read from crates.io and the GitHub API. Nothing was built or run.

Tags: **[verified]** = verified fact; **[dev claim]**; **[inference]**; **[hypothesis]**.

## Summary

1. Six crates cover interop: `cxx` 1.0.205, `bindgen` 0.73.2, `cbindgen` 0.29.4, `autocxx` 0.31.0, `cc` 1.12.0 and `cmake` 0.1.58; all have recent releases. [verified]
2. Pick per case [inference]: `cxx` for a small curated C++ surface; `bindgen` for C headers; `cbindgen` to expose a Rust runtime to C/C++ consumers; `autocxx` only for large C++ APIs (still 0.x, heavier); `cc`/`cmake` to compile a few sources or a CMake project from `build.rs`.
3. Cost of C++ in a Cargo workspace [inference]: every developer and CI machine needs a C++ toolchain per platform (MSVC/clang-cl on Windows, g++/clang++ on Linux, Xcode CLT on macOS); MSVC, Windows SDK, libc++/libstdc++ ABI and `libclang` (bindgen) become pinned inputs.
4. `bindgen` needs `libclang` at build time, on developer/CI machines only, not on end-user machines. [verified]
5. Mixed C++ blocks `cargo-fuzz`/Miri on the affected crates and complicates `cargo-vet`/supply chain: vendored C++ sources are not covered by `cargo-audit`. [inference]
6. A Rust-only stack (Cranelift, `chd`, own decoder, wgpu) avoids all of this; C++ is forced only when reusing PS2Recomp's runtime (option F, C++20, GPL-3.0) or PCSX2 code (option G, C++, GPL-3.0). [inference]
7. [inference] C++ interop in the product build does not by itself put a C++ toolchain on the end user's machine when the C++ is compiled at distribution time; it does when the user-side code generator emits C++ (options A/F/G). See `cross-platform.md`.
8. Confidence: versions, licences and dates high (API-read); "when each fits" is inference.

## Crates

| Crate | Version | Licence | Last release / repo push | Fits when |
|---|---|---|---|---|
| `cxx` (+`cxx-build`) | 1.0.205 | MIT OR Apache-2.0 | 2026-10-11; repo 2026-11-16; MSRV 1.88 | Safe declarative bridge for a small, curated C++ surface; built from `build.rs` using `cc`; Bazel/Buck path also exists |
| `bindgen` | 0.73.2 | BSD-3-Clause | 2026-11-12 | C (and simple C++) headers to raw FFI; needs `libclang` at build time (dev/CI only) |
| `cbindgen` | 0.29.4 | MPL-2.0 | 2026-06-09 | Rust to C headers (expose a Rust runtime to a C++ consumer) |
| `autocxx` | 0.31.0 | MIT OR Apache-2.0 | 2026-11-15; repo 2026-09-15 | Generates `cxx` bridges from C++ headers (uses bindgen); still 0.x and heavier; only to wrap large C++ APIs |
| `cc` | 1.12.0 | MIT OR Apache-2.0 | 2026-11-27 | Compiles a few `.c/.cpp` files from `build.rs`; picks MSVC `cl` on windows-msvc, `cc`/`clang` elsewhere; `CC`/`CXX` override (clang-cl possible) |
| `cmake` | 0.1.58 | MIT OR Apache-2.0 | 2026-10-08 | Drives a CMake project from `build.rs` |

Class: [verified] (crates.io + GitHub API) for versions, licences and dates; the "Fits when" column is [inference].

## Cost of C++ inside a Cargo workspace [inference]

The evidence is what existing recompilation projects do (see `recompilers.md`).

| Item | Consequence |
|---|---|
| Toolchain on dev/CI | Windows: VS Build Tools (MSVC `cl` via `cc`; `clang-cl` if `CXX` is overridden, the path recomp projects document); Linux: g++/clang++; macOS: Xcode CLT |
| CMake | The `cmake` crate adds CMake plus a generator (Ninja/VS) |
| Reproducibility | MSVC version, Windows SDK version, libc++/libstdc++ ABI and `libclang` (bindgen) become pinned inputs: containerised Linux CI with fixed tags, Windows runners with a pinned VS image, macOS runner with a pinned Xcode |
| Rust tooling | `cargo-fuzz` and Miri do not cover crates with C++; `cargo-vet`/`cargo-audit` do not cover vendored C++ sources |

## When interop is forced

- Reusing PS2Recomp's runtime (option F: C++20, GPL-3.0) or PCSX2 code (option G: C++, GPL-3.0). Licence implication: any reuse makes the product GPL-3.0-compatible only (see `licensing.md`).
- Reusing paraLLEl-GS (C++/Vulkan, LGPL-3.0) through FFI; see `ps2-hardware.md`, GS section.
- Build dependencies in C that already appear: `rabbitizer` 1.16.2 compiles C sources via `cc`; `tracy-client` needs the Tracy C++ client built by `cc` (see `rust-ecosystem.md`).

Rust-only alternatives avoid all of this for the user-facing product (Cranelift, `chd`, own decoder, wgpu) [inference].

## Not verified

- No real mixed Rust/C++ workspace was built; the reproducibility and tooling consequences are inference from what recomp projects document.
- Why recomp projects choose `clang-cl` over `cl.exe`: no reason found in the sources.
- Practical maturity and limits of `autocxx` 0.31.0 on large C++ APIs: not tested.
- Redistribution licensing of any specific C++ library (PCSX2 and PS2Recomp appear as GPL-3.0 from spdx and file headers; this is not legal advice).

## Open inconsistencies

- None beyond the unverified items above.
