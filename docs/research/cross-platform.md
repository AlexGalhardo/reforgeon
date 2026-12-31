# Cross-platform: Windows, Linux and macOS

Consulted 2026-11-28. Nothing was cloned, built or run. Rust stable at the time: 1.100.1; LLVM 23.1.6 (2026-11-17); Cranelift 0.138.0 (2026-11-20).

Tags: **[verified]** = verified fact; **[dev claim]**; **[inference]**; **[hypothesis]**.

Back-end options (defined in `compiler-architecture.md`; summarised here): A = ELF to C/C++ to clang/MSVC; B = ELF to Rust to rustc; C = own IR to embedded LLVM; D = own IR to Cranelift; E = AOT plus interpreter/JIT fallback; F = reuse an existing PS2 recompiler and runtime; G = PCSX2 core with AOT replacing the dynarecs.

## Summary

1. The end user needs a C++/LLVM toolchain for options A, B (Rust plus linker), F and G with C++ AOT. They do not for options C and D with in-process execution (JIT or an AOT cache loaded by an own loader); an interpreter-only path needs no toolchain. [inference from verified facts]
2. Cranelift removes the need for a C++ compiler but not for a linker: it emits relocatable objects only, so a standalone executable still needs a linker (MSVC link.exe, `cc`/`ld`, Xcode `ld`) or in-process loading. [verified]
3. The `wild` linker supports Linux and wasm32; Windows and Mach-O are future work, so it is unusable on two of three target platforms. [verified, README]
4. RPCS3's model (embedded LLVM, AOT at first run, object cache keyed by hash, no system compiler or linker) is the verified precedent for the user-side model of options C/E. [verified]
5. Existing recomp projects (Zelda64Recomp, UnleashedRecomp) ship prebuilt binaries, so end users never compile. A product that accepts arbitrary discs cannot do that. [verified]
6. macOS ARM64: JIT or an AOT cache that maps generated code needs `MAP_JIT`, `pthread_jit_write_protect_np` and a hardened-runtime entitlement, or an ad-hoc codesign of every emitted file. [hypothesis/inference from general knowledge, medium confidence; Apple documentation was not readable]
7. `cranelift-jit` uses `memmap2`/mprotect without `MAP_JIT`; on macOS a custom `JITMemoryProvider` would be needed. [verified by grep, medium confidence]
8. Windows CFG/ACG and Defender/SmartScreen behaviour are general-knowledge hypotheses, not verified. [hypothesis]
9. Redistribution licensing of the Microsoft CRT/SDK (via `xwin`) and of the Apple SDK was not verified.
10. Overall confidence: medium; project facts high, OS security-policy facts low.

## 1. Supporting facts

- Claim: existing recompilers emit C/C++ at scale: N64Recomp (one function per `.c` file by default), XenonRecomp (256 functions per `.cpp`; Unleashed lists `ppc_recomp.0..260.cpp`, 261 files), ps2-web-recomp (16 KiB guest-code units), BT3-Recomp for PS2 (~7,800 C++ sources).
  Class: verified | Confidence: high
  Source: <https://github.com/N64Recomp/N64Recomp> @ 598ce2080004a5672d604dceadbda436045307b7 (MIT); <https://github.com/hedge-dev/XenonRecomp> @ ddd128bcca99fe8bfbb99bea583c972351fa6ace; <https://github.com/hedge-dev/UnleashedRecomp>; 2026-11-28
  Evidence: "Every output function created by the recompiler is currently emitted into its own file"; `if ((i % 256) == 0) SaveCurrentOutData()`; `foreach(i RANGE 0 260)`
  Limits: Unleashed's function count (<= 66,816) is inferred from the file count; no compile times in the READMEs.
- Claim: on Windows, builders of both families install Visual Studio plus "C++ Clang Compiler for Windows"; MSVC `cl` is not the documented path for the heavy output.
  Class: verified (docs/CMake) | Confidence: high
  Source: UnleashedRecomp `docs/BUILDING.md` and `CMakePresets.json` (`CMAKE_CXX_COMPILER: clang-cl.exe`); Zelda64Recomp `BUILDING.md` (VS 2022 + Clang component + CMake tools; Linux: `cmake ninja lld llvm clang`); Unleashed macOS: Xcode 16.3+ or CLT; 2026-11-28
  Limits: the reason for preferring clang-cl was not found; do not claim MSVC "fails". [hypothesis]: clang-cl chosen for compile speed/codegen and for the weak-alias patch mechanism.
- Claim: build-cost figures exist only as catalogue entries or README prose.
  Class: dev claim | Confidence: low-medium
  Source: <https://recompendium.com/en/recomps/> (first 100k of 411k characters); <https://raw.githubusercontent.com/z3xox/BT3-Recomp/HEAD/README.md>; 2026-11-28
  Evidence: GTA Vice City Stories (PS2) "20 to 60 minutes for the first build", ~6 GB of MS C++ tools; God of War: Ascension (X360) "20 to 40 minutes", 16 GB RAM, "Visual Studio 2022 (clang-cl)"; BT3-Recomp (PS2) ~7,800 C++ sources, ~16 GB RAM and ~10 GB disk, VS Build Tools 2022 with Clang, macOS "experimental", jobs auto-sized by CPU/RAM with `-j3` fallback; ps2-web-recomp: whole ISO to web build "3.5 minutes on an 8-core laptop" (GoW2).
  Limits: no hardware spec or -O level, no primary measurement. A "~17 min with clang -O2" (TotK) figure and "2.1 CPU-hours" could not be traced to a primary page and were discarded.
- Claim: in the Zelda64Recomp and UnleashedRecomp user model, the end user installs no compiler.
  Class: verified | Confidence: high
  Source: READMEs, 2026-11-28
  Evidence: Zelda64Recomp: "Building is not required to play this project, as prebuilt binaries ... can be found in the Releases"; ROM supplied at runtime. Unleashed: an installation wizard validates user files; game code is already compiled into the release exe.
  Limits: this works because developers compile a known game version (single SHA). A product that accepts arbitrary discs must compile on the user's machine (code generator plus linker) or interpret/JIT. The legal reason for prebuilt-only distribution is not stated in any README [hypothesis, low confidence: generated C++ is a translation of copyrighted code; how Unleashed squares this with "no game assets" was not verified; flag for legal review, not a technical fact].
- Claim: Kirikae (Rust, Cranelift, Switch ARM64 to x64 static recompiler) is the closest analogue to D+E; its Rust backend is "reference, small programs".
  Class: verified for the README statement; "no recompiler emitting Rust at scale" is a negative search | Confidence: medium
  Source: <https://github.com/Cor3Duo/kirikae> README and ARCHITECTURE.md @ 304a1093114f9ddbe268897e2ddb5576676d9b11 (v0.1.2, 2026-10-24, 108 stars), 2026-11-28
  Evidence: "clif (default): Cranelift -> .obj in parallel, 1024 functions per .obj"; default backend "compiles a whole game in parallel, in well under a minute on a desktop CPU" [dev claim]; `cargo build` links the `.obj` files with `kirikae-rt`; the user needs Rust (rustup) plus the MSVC linker (VS Build Tools, Desktop C++); Linux needs "Rust, a C toolchain and ALSA/udev headers"; "On Windows point `CARGO_TARGET_DIR` at a short folder: the MSVC linker fails on paths over 260 characters".
  Limits: early preview, few games tested; why the Rust backend is limited is not stated ([hypothesis]: rustc/LLVM compile time).
- Claim: rustc/LLVM have known pathological behaviour on huge single functions and giant macro expansions.
  Class: verified (issues exist) | Confidence: medium
  Source: <https://github.com/rust-lang/rust/issues/122944> (30 minutes and 32 GB+ RAM; open, I-slow, I-compilemem, created 2024-03-23); <https://users.rust-lang.org/t/5-hours-to-compile-macro-what-can-i-do/36508>; <https://github.com/rust-lang/rust/issues/91128>
  Limits: anecdotal single reports; no controlled measurement for a 1M-instruction crate; "known quadratic passes in rustc" not verified. Default `codegen-units` is 16 (non-incremental) / 256 (incremental) and `opt-level` defaults to 0 [verified, rustc docs]. [inference] Option B is dominated by A on compile speed and by D on time to first run.
- Claim: LLVM is Apache-2.0 WITH LLVM-exception; toolchain sizes (llvmorg-23.1.6, GitHub API, 2026-11-17): `clang+llvm-23.1.6-x86_64-pc-windows-msvc.tar.zst` 263 MB (.xz 859 MB); `LLVM-23.1.6-win64.msi` 610 MB; `LLVM-23.1.6-Linux-X64.tar.zst` 1,142 MB (.xz 1,921 MB); Windows aarch64 zst 239 MB.
  Class: verified | Confidence: high
  Limits: full toolchains, not a minimal subset; the cost of statically linking LLVM codegen libraries into an app was not measured. Pinning LLVM per platform is needed (`llvm-sys` has no stable ABI across majors) [inference]; official Windows packages lack `llvm-config`/dev parts and community packages exist [dev claim, low confidence].
- Claim: RPCS3 uses embedded LLVM, AOT at first run, an object cache keyed by hash, and no system compiler or linker.
  Class: verified | Confidence: high
  Source: RPCS3 master @ 0ca5eb0efe50ec4e8aa07892ab86d57842246eb4, `PPUThread.cpp`: `ppu_initialize2(jit_compiler&, ...)`, objects named `ppu-<sha1>-<name>/v9-kusa-<hash>-<settings>-<cpu>.obj`, `jit_compiler::load_object`, `jit->add(obj)`; `3rdparty/llvm/llvm` is a submodule of `llvm/llvm-project` built statically
  Limits: first-run time and cache size not found; LLVM-PPU parity on macOS ARM64 not verified. The `llvm_cpu` setting is part of the object name (host-CPU-specific cache).

## 2. How the end user obtains executable code

Assumption: the product generates native code on the user's machine from the user's disc.

| Approach | Windows 11 x64 | Linux x64 | macOS ARM64 |
|---|---|---|---|
| (i) System toolchain | VS Build Tools "Desktop development with C++" (+ "C++ Clang Compiler for Windows" for A); ~6 GB | `gcc`/`clang` + `lld` (apt/pacman line in Unleashed docs) | Xcode >= 16.3 or CLT |
| (ii) Bundle clang+lld | Possible (Apache-2.0 WITH LLVM-exception; zst 263 MB; a stripped clang+lld is tens to hundreds of MB, not measured). Hard part: the **MSVC CRT / Windows SDK import libs and headers** are not in LLVM; only from VS/Build Tools or `xwin` (Microsoft licence). Generated C++ with freestanding headers only might avoid the CRT headers [inference], but the final link still needs `kernel32.lib` etc. | Feasible: bundle clang+lld and link against the system libc (needs `libc6-dev`), or `-nostdlib` with a thin own runtime [inference] | Bundling clang requires the macOS SDK (`xcrun --show-sdk-path`); SDK redistribution is restricted by Apple's licence (not verified) |
| (iii) No external toolchain (Cranelift or embedded LLVM, in process) | Works with JIT/AOT cache; a standalone exe still needs a linker | Same | Needs `MAP_JIT` plus entitlement or ad-hoc signing (section 4) |

Ways to turn Cranelift output into running code (all [inference] unless marked):

| Option | Status |
|---|---|
| (a) rustc/cargo link step | Kirikae: `cargo build` links the `.obj` files with `kirikae-rt`; needs rustup plus the MSVC linker on Windows [verified for Kirikae] |
| (b) Bundle `rust-lld`/`lld` | Flavours `lld-link`, `ld.lld`, `ld64.lld` and `-C link-self-contained` ("use only libraries/objects shipped with Rust"; granular `linker` only stabilised for x86_64-unknown-linux-gnu) [verified, rustc book]; on Windows MSVC the CRT/import libs still come only from VS/Build Tools or `xwin` (Apache-2.0/MIT; downloads the Microsoft CRT+SDK after a `--accept-license` prompt; redistribution terms not verified) |
| (c) `wild` linker | Linux (x86-64, AArch64, riscv64, LoongArch64, ppc64le) and wasm32; **Windows and Mach-O are future work** [verified, README] |
| (d) Never link | Load Cranelift/LLVM output in process (JIT, or an AOT object loaded by an own mini-loader using `object` plus manual relocation like RPCS3's `load_object`); no linker or SDK on the user machine; macOS needs W^X handling |
| (e) Emit PE/ELF/Mach-O directly with the `object` crate plus a prebuilt host stub that mmaps a code blob | Feasible; no evidence of anyone doing it with Cranelift |

## 3. Platform matrix

Legend: DEV = project developers; COMPILE = user machine compiling a game; RUN = running the result; OS = provided by the system; USER = user must install; OPT = optional.

### DEV (all options)

| Platform | Required | Optional |
|---|---|---|
| Windows 11 x64 | rustup (MSVC target) + VS Build Tools 2022/2026 "Desktop development with C++" (link.exe + Windows SDK); for A/F/G also "C++ Clang Compiler for Windows" + CMake + Ninja; for C an LLVM 23.x build with `llvm-config` (community package or own build) + `LLVM_SYS_231_PREFIX`; for rabbitizer 1.16.2 a C compiler (`cc` crate) | cargo-nextest, cargo-llvm-cov, cargo-deny/audit/vet, Tracy, `rust-lld` |
| Linux x64 | rustup, `cc`/clang (linker driver); for A/F/G clang, cmake, ninja; for C the LLVM 23 dev package (apt.llvm.org); the GUI and wgpu need X11/Wayland/Vulkan dev headers; `libasound2-dev`/`libudev-dev` (Kirikae lists ALSA and udev) | lld |
| macOS ARM64 | rustup, Xcode CLT (ld64, codesign), Xcode 16.3+ for the C++ recomp projects; Homebrew cmake/ninja/pkg-config; for C Homebrew `llvm@23` or an own build | n/a |

### COMPILE: does the user need a C++/LLVM toolchain?

| Option | Windows 11 x64 | Linux x64 | macOS ARM64 | User needs C++/LLVM toolchain? |
|---|---|---|---|---|
| A: ELF to C/C++ to clang/MSVC | VS Build Tools (C++) + Clang component (or bundled clang plus CRT/SDK libs via xwin, licence unclear); 16 GB-class builds reported for X360/PS2 recomps; 20-60 min first build (catalogue claims) | clang/gcc + lld + libc-dev | Xcode CLT | **YES** (or bundle clang+lld: 263 MB zst Windows upper bound, plus the SDK/CRT problem) |
| B: ELF to Rust to rustc | rustup + MSVC linker (VS Build Tools C++) | rustup + cc | rustup + Xcode CLT | **YES**: a Rust toolchain (hundreds of MB via rustup) plus a system linker; strictly heavier than A with no benefit seen; Kirikae treats it as reference-only |
| C: own IR to embedded LLVM | None for in-process JIT/AOT cache (RPCS3 model, verified); linker only to emit an exe | None (in process) | None, plus `MAP_JIT`/entitlement/ad-hoc signing | **NO** compiler install (LLVM is inside the app); the app binary grows by the embedded LLVM (size not measured) |
| D: own IR to Cranelift | In process: none. Emitting .obj and linking (Kirikae model): rustup + MSVC linker | In process: none; obj+link: `cc` | In process: none (plus `MAP_JIT` work; stock Cranelift JIT lacks it); obj+link: Xcode CLT `ld` | **NO C++/LLVM toolchain**; a **linker is still needed** unless code is loaded in process, by an own loader, or by emitting PE with an own stub; `wild` cannot yet link on Windows/macOS |
| E: AOT + interpreter/JIT fallback | AOT part as C/D; the interpreter needs nothing; precedents: ps2-web-recomp (interpreter for missing code, iterative profile feedback), Kirikae (interpreter fallback plus `--profile` rebuild) | Same | Same (JIT part needs `MAP_JIT`) | Depends on the AOT back end; **an interpreter-only path needs no toolchain** (cold-start fallback) |
| F: reuse existing PS2 recompiler and runtime | As A (C++); PS2Recomp is GPL-3.0, "tested mainly with MSVC", experimental | clang/gcc | Not tested | **YES** (C++) |
| G: PCSX2 core + AOT replacing dynarecs | PCSX2 is C++ (GPL-3.0; not examined in this part of the research); build on the user machine only if the AOT is generated there | n/a | n/a | If the AOT emits C++: YES; if it uses Cranelift in process: NO |

Class for the table: [inference] from verified facts in section 1 (build documents, Kirikae, RPCS3); option G was not examined.

### RUN

| Platform | Requirements |
|---|---|
| Windows 11 | GPU with D3D12 or Vulkan 1.x (wgpu); VC++ redistributable only if the exe links the MSVC CRT dynamically (use static CRT, `-C target-feature=+crt-static`, general knowledge); SSE4.1/AVX baseline as in the N64/Unleashed projects |
| Linux | Vulkan driver, X11/Wayland, ALSA/PulseAudio/PipeWire; glibc >= 2.35 (Kirikae); Steam Deck builds exist for Unleashed and Zelda |
| macOS ARM64 | Metal (via wgpu); hardened runtime plus entitlements if JIT; notarisation for distribution |

### Installer, OS, user, optional

| Category | Content |
|---|---|
| Ships in the installer | GUI + core (Rust), runtime libraries (wgpu is a crate; SDL3 DLL/dylib if used), the code-generation engine (Cranelift/LLVM compiled into the exe), optionally a bundled `lld`/linker (Linux/Windows-gnu only until a Windows-capable linker exists), the VC++ runtime if dynamic |
| OS provides | Windows: DirectX 12, WASAPI, `kernel32` etc.; Linux: kernel, libc, GPU driver; macOS: Metal, CoreAudio, `codesign`; `ld` only with CLT |
| User installs (option dependent) | A/F/G (C++ AOT) = C++ toolchain; B = Rust toolchain + linker; C/D in process = nothing (D with obj+link = a linker; macOS nothing extra only if in process) |
| Optional | Vulkan SDK (dev only), Tracy, RenderDoc |

## 4. macOS ARM64: W^X and JIT

Class: hypothesis/inference from general knowledge | Confidence: medium. **Not verified at a primary source**: Apple documentation pages returned no body to the fetch tool (JavaScript-only). Verify against Apple's documentation before the architecture is frozen.

General-knowledge consensus:

- JIT executable memory needs `mmap(..., MAP_JIT)`, per-thread toggling with `pthread_jit_write_protect_np(0/1)` and `sys_icache_invalidate`.
- Under the Hardened Runtime, the entitlement `com.apple.security.cs.allow-jit` (or `allow-unsigned-executable-memory`) is needed.
- Every executable page on Apple Silicon must come from signed code (ad-hoc `codesign -s -` suffices locally).
- Loading a freshly generated dylib/object from disk requires it to be signed and, under library validation, the same Team ID or `disable-library-validation`; notarisation requires the hardened runtime.

Consequences for "generate on the user's machine" [inference]:

1. A JIT works for an unsandboxed app that we sign with the allow-jit entitlement.
2. An AOT cache stored as dylibs needs an ad-hoc codesign step on every emitted file (the CLT `codesign` ships with macOS; inference) and probably `disable-library-validation`.
3. The safest macOS model is an in-process JIT with `MAP_JIT` plus the entitlement.

Code facts [verified]: the stock `cranelift-jit` memory provider uses `memmap2::MmapMut::map_anon` and `region` page helpers plus an icache flush through `wasmtime_jit_icache_coherence`; **no `MAP_JIT`/`pthread_jit_write_protect_np` was found in `memory/system.rs`** (medium confidence: grep, file not fully read); a `JITMemoryProvider` trait exists to plug in an own allocator. `region` and `memmap2` do not expose `MAP_JIT`. `cranelift-object` does not implement Mach-O `__eh_frame` (panics if enabled).

## 5. Windows: CFG, ACG and antivirus

Class: hypothesis (general knowledge, not verified).

- CFG (Control Flow Guard) and ACG (Arbitrary Code Guard) are not enabled for ordinary desktop executables unless the app opts in; a JIT/AOT-cache game that allocates executable memory with VirtualAlloc works under the default policy.
- CFG call-target registration (`SetProcessValidCallTargets`) is needed only if the host exe is built with `/guard:cf` and indirect calls target JIT memory; under ACG (`ProhibitDynamicCode`) dynamic code is blocked entirely.
- Windows Defender and SmartScreen may flag unsigned, self-modifying executables.
- Unwinding: Cranelift can emit Windows x64 unwind info [verified]; `RtlAddFunctionTable` is needed when JIT frames must be unwound by SEH, and unnecessary if no exception crosses generated code [inference].

## Not verified

1. Primary measurements of compile time and RAM for UnleashedRecomp (~261 files), for a PS2 recomp of 500k-2M instructions with clang/MSVC, or for rustc on equivalent generated Rust (catalogue and forum claims only).
2. Why Windows projects choose clang-cl over cl.exe.
3. Cranelift: `i128` performance, MMI/SIMD operation coverage for the R5900, debug info, runtime against LLVM on emulator-style code, TPDE paper numbers.
4. Apple's wording on W^X, hardened runtime and library validation; Windows CFG/ACG policy specifics; Microsoft licence terms for redistributing CRT/SDK; Apple SDK redistribution.
5. Size an embedded LLVM adds to an app; RPCS3 cache sizes and first-run times.
6. The legal reasoning behind prebuilt-only distribution (hypothesis).
7. Option G (PCSX2 plus AOT): PCSX2 internals were out of scope here; nothing verified.

## Open inconsistencies

- LLVM sizes: the `.tar.zst` archives are much smaller than the `.tar.xz` of the same content (263 MB vs 859 MB; 1,142 MB vs 1,921 MB), the opposite of the usual expectation (xz typically compresses better). Values kept as read; may be an artefact of how the API listed the assets.
- Kirikae's licence is recorded as "Apache-2.0 per API" and also as a "MIT OR Apache-2.0" badge; not reconciled. Update 2026-11-28: the repository has both `LICENSE-MIT` ("Copyright (c) 2026 The Kirikae authors") and `LICENSE-APACHE` (<https://raw.githubusercontent.com/Cor3Duo/kirikae/HEAD/LICENSE-MIT>, <https://raw.githubusercontent.com/Cor3Duo/kirikae/HEAD/LICENSE-APACHE>), so the licence is MIT OR Apache-2.0. The record above is kept as written.
- Unleashed's minimum RAM for playing (8 GB) and the absence of a compile-time RAM figure for Unleashed are different things that are easy to confuse.
- ps2-web-recomp's "3.5 minutes" for a whole ISO to web build and the 20-60 minutes cited for another PS2 port are different workloads and hardware, not comparable.
