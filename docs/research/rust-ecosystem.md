# Rust ecosystem survey for REFORGEON

Consulted 2026-11-28. Versions and dates were read from the crates.io API; maintenance = repository `pushed_at` from the GitHub API. Nothing was cloned, built or run. Rust stable at the time: 1.100.1 (2026-11-27).

Tags: **[verified]** = verified fact; **[dev claim]**; **[inference]**; **[hypothesis]**.

## Summary

1. R5900 decoding: `rabbitizer` (MIT) is the only crate with R5900 + MMI + COP2/VU0 tables; stable 1.16.2 is a Rust wrapper over a C library built by `cc`; 2.0.0-alpha.9 is pure Rust but a pre-release, excluded by the project dependency policy (stable releases only). [verified]
2. Recommendation [inference]: an own table-driven decoder in Rust, validated against `rabbitizer` 1.16.2 as a test oracle (dev-dependency) and against ps2tek tables. `rabbitizer` completeness for R5900 was not verified.
3. ELF/PE/Mach-O: `object` 0.41.0 (reads and writes; also needed to emit objects) is the best choice; `goblin` is a fallback. [verified]
4. Codegen: `cranelift-*` 0.138.0 (Apache-2.0 WITH LLVM-exception; monthly breaking 0.x releases, pin exact versions) and `inkwell` 0.11.0 + `llvm-sys` 231.0.3 (embedding LLVM means pinning and packaging LLVM per platform). Architecture in `compiler-architecture.md`; toolchain consequences in `cross-platform.md`.
5. SIMD: `std::simd` is still unstable; use `core::arch` or `wide` 1.7.1. [verified]
6. ISO/CHD: `chd` 0.4.0 (BSD-3-Clause, pure Rust, no C/C++ toolchain) is viable with single-maintainer risk; existing ISO9660 crates are unmaintained, so an own parser is preferable. [verified + inference]
7. Graphics/audio/input: `wgpu` 30.0.2, `winit` 0.30.13 (0.31 still beta, excluded), `sdl3` 0.22.1 / `sdl2` 0.39.0, `cpal` 0.18.2, `gilrs` 0.11.2. [verified]
8. GUI: the toolkit considered then was dropped. The launcher uses GPUI Kit ([ADR-0020](../adrs/0020-launcher-ui-in-gpui-kit.md)), which this survey did not cover.
9. Testing/instrumentation: `proptest`, `cargo-nextest`, `cargo-llvm-cov`, `cargo-mutants`, `criterion`; Miri only suits pure crates (decoder/IR), not the runtime/JIT. [verified]
10. No reusable Rust PS2 emulator crate exists (see `ps2-hardware.md`, summary item 9): reuse is C++ or a from-spec rewrite.

## Main table

"Rec." = recommendation [inference] unless noted.

### ELF, object formats and DWARF

| Crate | Version | Licence | Last release | Maintenance / fitness | Rec. |
|---|---|---|---|---|---|
| `object` | 0.41.0 | Apache-2.0 OR MIT | 2026-11-10 | gimli-rs; ELF/PE/Mach-O read and write; MSRV 1.85; 749M downloads. Best ELF reader here and needed to emit objects/executables | Adopt |
| `goblin` | 0.10.7 | MIT | 2026-05-28 | ELF/PE/Mach-O parsing; fine fallback | Fallback |
| `elf` | 0.8.0 | MIT/Apache-2.0 | 2025-05-14 | Pure ELF; no release in 18 months; ELF-only suffices for PS2 (ELF32 LE MIPS) but `object` is better | Avoid |
| `gimli` | 0.34.0 | MIT OR Apache-2.0 | 2026-06-25 | DWARF read/write. Retail PS2 ELFs rarely carry DWARF (some SDK-era games have `.mdebug`/STABS). Only relevant for emitting debug info of generated code or optional symbol import | Optional |

### MIPS / R5900 decoding and disassembly

| Crate | Version | Licence | Last release | Maintenance / fitness | Rec. |
|---|---|---|---|---|---|
| `rabbitizer` | **1.16.2** (2026-05-29); 2.0.0-alpha.9 pre-release (2026-05-20) | MIT | 2026-05-29 | **R5900 supported** (README: "R5900 (PS2's Emotion Engine processor) decoding support"; tables for MMI, COP2 (VU0 macro), COP1 FPU, regimm/special/normal; 18 R5900 table files). 1.x = Rust wrapper over C sources compiled by `cc` (`rust-version 1.66`); 2.0 alpha = pure Rust, `R5900EE` feature; **alpha excluded by dependency policy**. Also used by N64Recomp (C++ side). 102k downloads: small user base | Test oracle (or primary decoder if a C build-dependency is acceptable) |
| `capstone` | 0.14.0 | MIT | 2026-01-04 | Upstream Capstone 6.0.0-Alpha11 (2026-09-21); MIPS enum spans MIPS2 to MIPS32R6/nanoMIPS; **no R5900/MMI found**; needs a C library | Unfit |
| `yaxpeax-mips` | 0.1.0 | 0BSD | 2021-07-07 | Abandoned; no R5900 | Unfit |
| own decoder | n/a | n/a | n/a | PS2Recomp wrote its own `r5900_decoder.cpp`; ~300 opcodes is tractable [inference] | **Recommended**: own tables in Rust, validated against rabbitizer 1.16.2 (dev-dependency) and ps2tek |

Limits: completeness of `rabbitizer` 1.16.2 for all MMI/COP2 opcodes against ps2tek, and the Rust 1.x API surface for R5900 selection, were not verified; whether 2.0 goes stable is unknown.

### CFG, graphs and SIMD

| Crate | Version | Licence | Last release | Maintenance / fitness | Rec. |
|---|---|---|---|---|---|
| `petgraph` | 0.8.3 | MIT OR Apache-2.0 | 2025-09-30 | CFG/dominators/SCC; slow release cadence | Adopt |
| `wide` | 1.7.1 | Zlib OR Apache-2.0 OR MIT | 2026-09-14 | Portable SIMD types on stable; MSRV 1.89; for MMI/VU helpers | Adopt |
| `std::simd` | n/a | n/a | n/a | **Not stable**: tracking issue rust-lang/rust#86656 open. Use `core::arch` (SSE/AVX on x86_64, NEON on aarch64) or `wide` | Do not use |

### IR, AOT/JIT, codegen and executable memory

| Crate | Version | Licence | Last release | Maintenance / fitness | Rec. |
|---|---|---|---|---|---|
| `cranelift-*` (codegen/object/jit) | 0.138.0 | Apache-2.0 WITH LLVM-exception | 2026-11-20 | Monthly breaking 0.x releases, MSRV 1.97; pin exact versions. `cranelift-object` emits ELF/COFF/Mach-O; `cranelift-jit` is "extremely experimental" with no `MAP_JIT` in the stock memory provider | Main candidate for back-end D |
| `inkwell` | 0.11.0 | Apache-2.0 | 2026-10-20 | 3,054 stars; repo active (push 2026-11-27); features `llvm12-0`..`llvm23-1` | Candidate for back-end C |
| `llvm-sys` | 231.0.3 | MIT | 2026-11-27 | MSRV 1.65; version tracks LLVM major (231 = 23.1.x); link modes `prefer-dynamic/force-dynamic/prefer-static/force-static`; needs `llvm-config` and `LLVM_SYS_<ver>_PREFIX`; no stable ABI across majors | Same |
| `dynasmrt`/`dynasm` | 5.1.0 | **MPL-2.0** | 2026-07-22 | x64/x86 (except AVX-512) and aarch64 up to ARMv8.4 (no SVE); stable rustc >= 1.77 | Optional (manual JIT); note MPL-2.0 |
| `iced-x86` | 1.22.0 | MIT | 2026-10-31 | x86 disassembler/assembler; useful for diffing/tests, not aarch64 codegen | Testing |
| `memmap2` | 0.9.12 | MIT/Apache | 2026-10-21 | mmap; does not expose `MAP_JIT` | Optional |
| `region` | 4.0.2 | MIT | 2026-11-19 | Page protection and allocation; does not expose `MAP_JIT` | Optional |

Cranelift facts that affect the choice [verified from source/docs, wasmtime @ b738a89287bb78e51c06ac9624014bbda3c1429f]: ISAs x86-64, aarch64, s390x, riscv64; `i128` exists but "may not be supported by all instructions in all backends" (can crash codegen); SIMD vectors up to 256 lanes; no aggregate types or intrinsics; no mid-level optimiser to speak of (egraph optimisations exist, scope not verified); `cranelift-object` does not implement Mach-O `__eh_frame` (panics if enabled). Implication [inference]: model R5900 128-bit GPRs as two i64 halves or `i64x2`/`i8x16`, not native `i128`, and test per operation and ISA. Speed versus LLVM [dev claim / secondary]: about an order of magnitude faster compilation and ~14% slower code (wasm workloads, not representative of PS2 code); no benchmark on translated MIPS code exists. macOS W^X: see `cross-platform.md`.

### Disc images (ISO, CHD)

| Crate | Version | Licence | Last release | Maintenance / fitness | Rec. |
|---|---|---|---|---|---|
| `cdfs` | 0.2.3 | MIT/Apache | 2023-10-09 | ISO9660 reader; unmaintained for 3 years | Avoid |
| `iso9660` | 0.1.1 | MIT/Apache | 2023-04-02 | Unmaintained | Avoid |
| own ISO9660 parser | n/a | n/a | n/a | PS2 discs are plain ISO9660/UDF-bridge with `SYSTEM.CNF`; trivially small [inference] | **Recommended** |
| `chd` | 0.4.0 | BSD-3-Clause | 2026-10-16 | SnowflakePowered/chd-rs, push 2026-11-24, 43 stars. README: "pure Safe Rust, drop-in compatible with libchdr", "can be built with just a Rust compiler without need for a C/C++ toolchain"; codecs zlib (flate2), LZMA (lzma-rust2), FLAC (claxon), zstd (`zrip` default; `zstd-safe` with `fast_zstd`, encode side); slower than libchdr; stale MSRV 1.59 badge. Single-maintainer risk | Adopt (with care) |

### Instrumentation, profiling, fuzzing and testing

| Crate / tool | Version | Licence | Last release | Notes | Rec. |
|---|---|---|---|---|---|
| `tracing` | 0.1.44 | MIT | 2025-12-18 | Standard | Adopt |
| `tracy-client` | 0.19.1 | MIT/Apache-2.0 | 2026-11-27 | Needs the Tracy C++ client built by `cc` | Optional |
| `cargo-fuzz` / `libfuzzer-sys` | 0.13.2 (2026-06-09) / 0.4.13 | MIT/Apache | n/a | Needs nightly [background, not verified today] | Optional |
| `proptest` | 1.12.0 | MIT OR Apache-2.0 | 2026-10-10 | MSRV 1.88 | Adopt |
| `cargo-nextest` | 0.9.152 | MIT/Apache | 2026-11-13 | Very active | Adopt |
| `cargo-mutants` | 27.1.0 | MIT | 2026-06-02 | n/a | Optional |
| `cargo-llvm-cov` | 0.9.2 | Apache-2.0 OR MIT | 2026-11-20 | n/a | Adopt |
| Miri | rustup component | n/a | n/a | README: "no access to most platform-specific APIs or FFI"; "unsupported operation: can't call foreign function"; cannot run JIT/executable memory or inline asm: useful only for pure decoder/IR crates [verified excerpt] | Pure crates only |
| `criterion` | 0.8.2 | Apache-2.0 OR MIT | 2026-02-04 (repo push 2026-04-23) | Safer for CI regression tracking | Adopt |
| `divan` | 0.1.21 | n/a | 2025-04-10 (repo push 2026-07-19) | Alive, but no release in 19 months | Alternative |
| `cargo-deny` / `cargo-audit` / `cargo-vet` | 0.22.2 / 0.23.0 / 0.10.3 | n/a | 2026-11-27 / 2026-11-10 / 2026-10-22 | Supply chain | Adopt `deny` + `audit` |

See also `testing.md`.

### Graphics, windowing, audio, input and GUI

| Crate | Version | Licence | Last release | Notes | Rec. |
|---|---|---|---|---|---|
| `wgpu` | **30.0.2** | MIT OR Apache-2.0 | 2026-11-12 | Backends Vulkan, Metal, D3D12, OpenGL (+WebGL2/WebGPU on wasm); MSRV 1.87; used in Firefox/Servo/Deno (README) | Adopt |
| `winit` | **0.30.13** stable; 0.31.0-beta.4 (2026-10-24) | Apache-2.0 | n/a | Stable line is 0.30.x; 0.31 still beta (excluded by policy) | Use 0.30.13 |
| `sdl3` | 0.22.1 | MIT | 2026-11-09 | sdl3-rs bindings (334k downloads); needs the native SDL3 library | Optional |
| `sdl2` | 0.39.0 | MIT | 2026-11-18 | Mature, 5.9M downloads | Optional |
| `cpal` | 0.18.2 | Apache-2.0 | 2026-08-16 | Audio I/O | Adopt |
| `gilrs` | 0.11.2 | Apache-2.0/MIT | 2026-05-30 | Gamepad | Adopt |

### C interop and build helpers

See `cpp-interop.md`. Build helpers: `cc` 1.12.0 (MIT OR Apache-2.0, 2026-11-27), `cmake` 0.1.58 (MIT OR Apache-2.0, 2026-10-08).

## Sources

- crates.io API and GitHub API, consulted 2026-11-28; <https://doc.rust-lang.org/rustc/codegen-options/index.html> (default `codegen-units` 16 non-incremental / 256 incremental; `opt-level` 0 default).
- Cranelift: <https://cranelift.dev/>; docs at wasmtime @ b738a89287bb78e51c06ac9624014bbda3c1429f (v51.0.0, Cranelift 0.138.0).
- rabbitizer branch 1.x (1.16.2) and 2.0.0-alpha.9; inkwell 0.11.0; llvm-sys 231.0.3.

## Not verified

- `rabbitizer` 1.16.2 completeness for all R5900 MMI/COP2 opcodes and its Rust API surface for R5900; whether 2.0 goes stable.
- Cranelift: `i128` performance, coverage of the exact MMI/SIMD operations the R5900 needs, debug-info quality, performance against LLVM on emulator-style code, TPDE paper numbers (PDF unreadable).
- Size added to an app by embedded LLVM; first-run times and cache sizes of RPCS3.
- Current status of `-Zshare-generics` (nightly-only from memory); exact scope of Cranelift egraph optimisations; whether `cargo-fuzz` still requires nightly (background).
- Real compile time of a PS2-scale generated Rust crate: no primary data.

## Open inconsistencies

- The note that the stock `cranelift-jit` provider has no `MAP_JIT` rests on grep (medium confidence; `memory/system.rs` not fully read).
- Cranelift's `compare-llvm.md` still lists only f32/f64 while other documentation mentions more types (f16/f128 not relied on); the doc may be stale.
- The `chd` MSRV badge (1.59) is called stale in the notes; the real MSRV was not checked.
