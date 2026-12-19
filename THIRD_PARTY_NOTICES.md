# Third-party notices

This file lists third-party material that is **distributed with** this project, and the notices its licences require.

Credits for the open source projects that this project used, studied or built on, with who wrote each one and how it was used, are in [`CREDITS.md`](https://github.com/AlexGalhardo/reforgeon/blob/main/CREDITS.md). The credits add to this file. They do not replace any notice or licence text in it.

## Distributed third-party code

No third-party source code is copied into the crates. Third-party material that does sit in the repository is the two bundled fonts (section "Bundled fonts") and four test fixtures that carry lines copied from the engine fork (section "Test fixtures copied from the engine fork"). The Rust crates below are dependencies resolved from crates.io and compiled into the project's binaries. The list is the normal (non-development) dependency graph of the workspace as of the last integration, produced with `cargo tree --workspace -e normal`; licences are enforced by `cargo deny` (`deny.toml`). The release check `tools/release/check_notices.py` fails when a crate of the release dependency graph is missing from this table or its licence expression differs from `cargo metadata`; the SBOM of a release lists every component.

| Crate | Version | Licence | Used by |
| --- | --- | --- | --- |
| `encoding_rs` | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | workspace release binaries |
| `libfuzzer-sys` | 0.4.13 | (MIT OR Apache-2.0) AND NCSA | workspace release binaries |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | workspace release binaries |
| `enum-iterator`, `enum-iterator-derive` | 2.3.0, 1.5.0 | 0BSD | workspace release binaries |
| `adler2` | 2.0.1 | 0BSD OR Apache-2.0 OR MIT | workspace release binaries |
| `borsh-derive`, `claxon`, `codespan-reporting`, `gethostname`, `glutin_wgl_sys`, `gpui`, `gpui-base`, `gpui-component`, `gpui-component-macros`, `gpui-fast`, `gpui-fast-apple`, `gpui-fast-d3d11` | 1.8.1, 0.4.3, 0.13.1, 1.1.0, 0.6.1, 0.3.0, 1.0.0, 1.0.0, 1.0.0, 0.1.23, 0.1.23, 0.1.23 | Apache-2.0 | workspace release binaries |
| `gpui-fast-ios`, `gpui-fast-linux`, `gpui-fast-macos`, `gpui-fast-macros`, `gpui-fast-platform`, `gpui-fast-scheduler`, `gpui-fast-web`, `gpui-fast-wgpu`, `gpui-fast-windows`, `gpui-kit`, `gpui-kit-assets`, `gpui-macros` | 0.1.23, 0.1.23, 0.1.23, 0.1.23, 0.1.23, 0.1.23, 0.1.23, 0.1.23, 0.1.23, 1.0.0, 1.0.0, 0.3.0 | Apache-2.0 | workspace release binaries |
| `gpui-pre-macros`, `gpui_derive_refineable`, `gpui_http_client`, `gpui_platform`, `gpui_platform_apple`, `gpui_platform_ios`, `gpui_platform_linux`, `gpui_platform_macos`, `gpui_platform_web`, `gpui_platform_windows`, `gpui_refineable`, `gpui_renderer_d3d11` | 0.3.16, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0 | Apache-2.0 | workspace release binaries |
| `gpui_renderer_wgpu`, `gpui_scheduler`, `gpui_shared_string`, `gpui_sum_tree`, `gpui_util`, `lzma-rust2`, `similar`, `spirv`, `sync_wrapper`, `unicode-linebreak` | 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.3.0, 0.22.0, 2.7.0, 0.4.0+sdk-1.4.341.0, 1.0.3, 0.1.5 | Apache-2.0 | workspace release binaries |
| `ring` | 0.17.14 | Apache-2.0 AND ISC | workspace release binaries |
| `linux-raw-sys`, `rustix`, `wasi`, `wasip2`, `wit-bindgen` | 0.12.1, 1.1.6, 0.11.1+wasi-snapshot-preview1, 1.0.4+wasi-0.2.12, 0.57.1 | Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT | workspace release binaries |
| `mach2`, `mach2`, `zerocopy`, `zerocopy-derive` | 0.6.0, 0.8.1, 0.8.66, 0.8.66 | Apache-2.0 OR BSD-2-Clause OR MIT | workspace release binaries |
| `moxcms`, `pxfm` | 0.8.1, 0.1.30 | Apache-2.0 OR BSD-3-Clause | workspace release binaries |
| `ryu` | 1.0.23 | Apache-2.0 OR BSL-1.0 | workspace release binaries |
| `imgref` | 1.12.3 | Apache-2.0 OR CC0-1.0 | workspace release binaries |
| `dunce` | 1.0.5 | Apache-2.0 OR CC0-1.0 OR MIT-0 | workspace release binaries |
| `self_cell` | 1.3.0 | Apache-2.0 OR GPL-2.0-only | workspace release binaries |
| `hyper-rustls`, `rustls`, `rustls-native-certs` | 0.27.11, 0.23.49, 0.8.5 | Apache-2.0 OR ISC OR MIT | workspace release binaries |
| `r-efi`, `r-efi` | 5.3.0, 6.0.0 | Apache-2.0 OR LGPL-2.1-or-later OR MIT | workspace release binaries |
| `accesskit`, `accesskit`, `accesskit_atspi_common`, `accesskit_atspi_common`, `accesskit_consumer`, `accesskit_consumer`, `accesskit_macos`, `accesskit_macos`, `accesskit_unix`, `accesskit_unix`, `accesskit_windows`, `accesskit_windows` | 0.24.1, 0.25.2, 0.19.1, 0.21.1, 0.38.0, 0.39.3, 0.26.3, 0.27.3, 0.22.1, 0.24.1, 0.34.0, 0.35.2 | Apache-2.0 OR MIT | workspace release binaries |
| `addr2line`, `aes`, `ahash`, `aligned`, `allocator-api2`, `android_system_properties`, `annotate-snippets`, `anstyle`, `anyhow`, `arbitrary`, `arc-swap`, `arraydeque` | 0.27.1, 0.9.4, 0.8.15, 0.4.3, 0.2.22, 0.1.6, 0.12.18, 1.0.14, 1.0.105, 1.5.0, 1.9.5, 0.5.1 | Apache-2.0 OR MIT | workspace release binaries |
| `arrayvec`, `as-raw-xcb-connection`, `as-slice`, `ash`, `async-broadcast`, `async-channel`, `async-executor`, `async-fs`, `async-io`, `async-lock`, `async-net`, `async-process` | 0.7.8, 1.0.1, 0.2.1, 0.38.0+1.3.281, 0.7.2, 2.5.0, 1.14.1, 2.3.0, 2.6.0, 3.5.0, 2.0.0, 2.6.0 | Apache-2.0 OR MIT | workspace release binaries |
| `async-recursion`, `async-signal`, `async-task`, `async-trait`, `atomic-waker`, `atspi`, `atspi-common`, `atspi-proxies`, `backtrace`, `base64`, `base64`, `bit-set` | 1.2.0, 0.2.14, 4.8.0, 0.1.92, 1.1.2, 0.29.0, 0.13.0, 0.13.0, 0.3.77, 0.22.1, 0.23.1, 0.11.1 | Apache-2.0 OR MIT | workspace release binaries |
| `bit-vec`, `bit_field`, `bitflags`, `bitflags`, `bitreader`, `bitstream-io`, `block-buffer`, `block-padding`, `blocking`, `borsh`, `bstr`, `bumpalo` | 0.10.2, 0.10.4, 1.3.2, 2.13.2, 0.3.11, 4.10.0, 0.12.1, 0.4.2, 1.7.0, 1.8.1, 1.14.0, 3.20.4 | Apache-2.0 OR MIT | workspace release binaries |
| `cbc`, `cfg-if`, `chacha20`, `cipher`, `cmov`, `concurrent-queue`, `console_error_panic_hook`, `const-oid`, `const-random`, `const-random-macro`, `core-foundation`, `core-foundation-sys` | 0.2.1, 1.0.5, 0.10.2, 0.5.2, 0.5.4, 2.5.0, 0.1.7, 0.10.3, 0.1.20, 0.1.18, 0.10.1, 0.8.7 | Apache-2.0 OR MIT | workspace release binaries |
| `core-graphics`, `core-graphics-types`, `core-text`, `core_detect`, `cosmic-text`, `cpubits`, `cpufeatures`, `crc`, `crc-catalog`, `crc32fast`, `crossbeam-deque`, `crossbeam-epoch` | 0.24.0, 0.2.0, 21.0.0, 1.0.0, 0.19.0, 0.1.1, 0.3.1, 3.4.0, 2.5.0, 1.5.6, 0.8.8, 0.9.21 | Apache-2.0 OR MIT | workspace release binaries |
| `crossbeam-utils`, `crypto-common`, `ctor`, `ctutils`, `data-url`, `deranged`, `digest`, `dirs`, `dirs`, `dirs-sys`, `dirs-sys`, `displaydoc` | 0.8.23, 0.2.2, 1.0.15, 0.4.9, 0.3.2, 0.5.9, 0.11.3, 5.0.1, 6.0.0, 0.4.1, 0.5.0, 0.2.7 | Apache-2.0 OR MIT | workspace release binaries |
| `document-features`, `downcast-rs`, `dyn-clone`, `either`, `encoding_rs_io`, `enumflags2`, `enumflags2_derive`, `enumn`, `equivalent`, `errno`, `etagere`, `etagere` | 0.2.12, 1.2.1, 1.0.20, 1.19.0, 0.1.8, 0.7.12, 0.7.12, 0.1.14, 1.0.3, 0.3.15, 0.2.15, 0.3.1 | Apache-2.0 OR MIT | workspace release binaries |
| `euclid`, `event-listener`, `event-listener-strategy`, `fastrand`, `fdeflate`, `fearless_simd`, `flate2`, `float-ord`, `flume`, `fnv`, `font-types`, `font-types` | 0.22.14, 5.4.2, 0.5.4, 2.5.0, 0.3.7, 1.3.0, 1.1.11, 0.3.2, 0.12.0, 1.0.7, 0.11.3, 0.12.7 | Apache-2.0 OR MIT | workspace release binaries |
| `foreign-types`, `foreign-types-macros`, `foreign-types-shared`, `form_urlencoded`, `fs4`, `futf`, `futures`, `futures-channel`, `futures-core`, `futures-executor`, `futures-io`, `futures-lite` | 0.5.0, 0.2.4, 0.3.1, 1.2.3, 1.1.0, 0.1.5, 0.3.34, 0.3.34, 0.3.34, 0.3.34, 0.3.34, 2.6.1 | Apache-2.0 OR MIT | workspace release binaries |
| `futures-macro`, `futures-sink`, `futures-task`, `futures-util`, `getrandom`, `getrandom`, `getrandom`, `gif`, `gimli`, `glob`, `gpu-allocator`, `granit-parser` | 0.3.34, 0.3.34, 0.3.34, 0.3.34, 0.2.17, 0.3.4, 0.4.3, 0.14.2, 0.34.1, 0.3.4, 0.28.0, 1.3.0 | Apache-2.0 OR MIT | workspace release binaries |
| `half`, `hash32`, `hashbrown`, `hashbrown`, `hashbrown`, `heapless`, `heck`, `hermit-abi`, `hex`, `hkdf`, `hmac`, `html5ever` | 2.7.1, 0.3.1, 0.14.5, 0.16.1, 0.17.2, 0.9.4, 0.5.0, 0.5.3, 0.4.3, 0.13.0, 0.13.0, 0.27.0 | Apache-2.0 OR MIT | workspace release binaries |
| `http`, `httparse`, `hybrid-array`, `idna`, `idna_adapter`, `image`, `image-webp`, `indexmap`, `inout`, `inventory`, `ipnet`, `itertools` | 1.6.0, 1.10.1, 0.4.15, 1.1.0, 1.2.2, 0.25.10, 0.2.4, 2.14.2, 0.2.6, 0.3.27, 2.12.3, 0.11.0 | Apache-2.0 OR MIT | workspace release binaries |
| `itertools`, `itoa`, `jni-sys`, `jni-sys`, `jni-sys-macros`, `js-sys`, `khronos-egl`, `kurbo`, `lazy_static`, `libc`, `linebender_resource_handle`, `link-section` | 0.14.0, 1.0.19, 0.3.1, 0.4.1, 0.4.1, 0.3.107, 6.0.0, 0.13.1, 1.5.1, 0.2.191, 0.1.1, 0.19.5 | Apache-2.0 OR MIT | workspace release binaries |
| `linktime-proc-macro`, `litrs`, `lock_api`, `log`, `lyon_geom`, `lyon_path`, `mac`, `mac-notification-sys`, `markup5ever`, `markup5ever_rcdom`, `md-5`, `memmap2` | 0.2.3, 1.1.0, 0.4.14, 0.4.35, 1.0.20, 1.0.19, 0.1.1, 0.6.16, 0.12.1, 0.3.0, 0.11.0, 0.9.12 | Apache-2.0 OR MIT | workspace release binaries |
| `mime`, `multiversion`, `multiversion-macros`, `multiversion_no_op`, `naga`, `naga-types`, `ndk-sys`, `no_std_io2`, `nohash-hasher`, `normpath`, `notify-rust`, `notify-types` | 0.3.18, 0.8.1, 0.8.1, 1.0.0, 31.0.1, 31.0.1, 0.6.0+11769913, 0.9.4, 0.2.0, 1.5.2, 4.19.0, 2.3.1 | Apache-2.0 OR MIT | workspace release binaries |
| `ntapi`, `num`, `num-bigint`, `num-bigint-dig`, `num-complex`, `num-conv`, `num-derive`, `num-integer`, `num-iter`, `num-rational`, `num-traits`, `num_cpus` | 0.4.3, 0.4.3, 0.4.8, 0.9.1, 0.4.6, 0.2.2, 0.4.2, 0.1.47, 0.1.46, 0.4.2, 0.2.19, 1.17.0 | Apache-2.0 OR MIT | workspace release binaries |
| `object`, `once_cell`, `openssl-probe`, `ordered-stream`, `parking`, `parking_lot`, `parking_lot_core`, `paste`, `pastey`, `pastey`, `pathfinder_geometry`, `pathfinder_simd` | 0.40.0, 1.21.4, 0.2.2, 0.2.0, 2.2.1, 0.12.5, 0.9.12, 1.0.15, 0.1.1, 0.2.3, 0.5.1, 0.5.7 | Apache-2.0 OR MIT | workspace release binaries |
| `pbkdf2`, `percent-encoding`, `pin-project`, `pin-project-internal`, `pin-project-lite`, `piper`, `png`, `polling`, `pollster`, `pollster`, `polycool`, `portable-atomic` | 0.13.0, 2.3.2, 1.2.0, 1.2.0, 0.2.18, 0.2.5, 0.18.1, 3.11.0, 0.4.0, 1.0.3, 0.4.0, 1.15.0 | Apache-2.0 OR MIT | workspace release binaries |
| `portable-atomic-util`, `powerfmt`, `ppv-lite86`, `presser`, `proc-macro-crate`, `proc-macro2`, `profiling`, `profiling-procmacros`, `qoi`, `quick-error`, `quinn`, `quinn-proto` | 0.2.8, 0.2.1, 0.2.21, 0.3.1, 3.5.0, 1.0.107, 1.0.18, 1.0.18, 0.4.1, 2.0.1, 0.11.12, 0.11.19 | Apache-2.0 OR MIT | workspace release binaries |
| `quinn-udp`, `quote`, `rand`, `rand`, `rand`, `rand_chacha`, `rand_chacha`, `rand_core`, `rand_core`, `rand_core`, `rand_pcg`, `range-alloc` | 0.5.16, 1.0.47, 0.10.4, 0.8.8, 0.9.5, 0.3.1, 0.9.0, 0.10.1, 0.6.4, 0.9.5, 0.10.3, 0.1.5 | Apache-2.0 OR MIT | workspace release binaries |
| `rangemap`, `raw-window-metal`, `rayon`, `rayon-core`, `read-fonts`, `read-fonts`, `ref-cast`, `ref-cast-impl`, `regex`, `regex-automata`, `regex-syntax`, `renderdoc-sys` | 1.9.0, 1.1.0, 1.12.0, 1.13.0, 0.37.0, 0.41.0, 1.0.27, 1.0.27, 1.13.2, 0.4.19, 0.8.12, 1.1.0 | Apache-2.0 OR MIT | workspace release binaries |
| `reqwest`, `resvg`, `ropey`, `roxmltree`, `rustc-demangle`, `rustc-hash`, `rustc-hash`, `rustls-pki-types`, `rustversion`, `scoped-tls`, `scopeguard`, `security-framework` | 0.12.28, 0.49.0, 2.0.0-beta.1, 0.21.2, 0.1.28, 1.1.0, 2.1.3, 1.16.0, 1.0.23, 1.0.1, 1.2.0, 3.7.0 | Apache-2.0 OR MIT | workspace release binaries |
| `security-framework-sys`, `semver`, `serde`, `serde-saphyr`, `serde_bytes`, `serde_core`, `serde_derive`, `serde_derive_internals`, `serde_json`, `serde_repr`, `serde_spanned`, `serde_spanned` | 2.17.0, 1.0.28, 1.0.230, 1.3.0, 0.11.19, 1.0.230, 1.0.230, 0.30.0, 1.0.157, 0.1.21, 0.6.9, 1.1.3 | Apache-2.0 OR MIT | workspace release binaries |
| `serde_urlencoded`, `sha2`, `shellexpand`, `signal-hook-registry`, `simdutf8`, `simplecss`, `siphasher`, `skrifa`, `skrifa`, `smallvec`, `smol`, `smol_str` | 0.7.1, 0.11.3, 3.1.2, 1.4.8, 0.1.5, 0.2.2, 1.0.4, 0.40.0, 0.44.0, 1.16.6, 2.0.2, 0.3.7 | Apache-2.0 OR MIT | workspace release binaries |
| `socket2`, `stable_deref_trait`, `static_assertions`, `str_indices`, `string_cache`, `svg_fmt`, `svgtypes`, `swash`, `syn`, `syn`, `sys-locale`, `system-configuration` | 0.6.7, 1.2.1, 1.1.0, 0.4.4, 0.8.9, 0.4.5, 0.16.2, 0.2.10, 2.0.119, 3.0.10, 0.3.2, 0.8.0 | Apache-2.0 OR MIT | workspace release binaries |
| `system-configuration-sys`, `target-features`, `tauri-winrt-notification`, `tempfile`, `tendril`, `text_io`, `thiserror`, `thiserror`, `thiserror-impl`, `thiserror-impl`, `time`, `time-core` | 0.6.0, 0.1.6, 0.8.1, 3.27.0, 0.4.3, 0.1.13, 1.0.69, 2.0.18, 1.0.69, 2.0.18, 0.3.55, 0.1.9 | Apache-2.0 OR MIT | workspace release binaries |
| `tokio-rustls`, `toml`, `toml`, `toml_datetime`, `toml_datetime`, `toml_edit`, `toml_edit`, `toml_parser`, `toml_write`, `toml_writer`, `triomphe`, `ttf-parser` | 0.26.6, 0.8.23, 1.2.3+spec-1.1.0, 0.6.11, 1.1.3+spec-1.1.0, 0.22.27, 0.25.21+spec-1.1.0, 1.1.7+spec-1.1.0, 0.1.2, 1.2.0+spec-1.1.0, 0.1.17, 0.25.1 | Apache-2.0 OR MIT | workspace release binaries |
| `typenum`, `unicase`, `unicode-bidi`, `unicode-id`, `unicode-properties`, `unicode-script`, `unicode-segmentation`, `unicode-vo`, `unicode-width`, `url`, `usvg`, `utf-8` | 1.20.1, 2.10.0, 0.3.18, 0.3.7, 0.1.3, 0.5.9, 1.13.3, 0.1.0, 0.2.3, 2.5.9, 0.49.0, 0.7.6 | Apache-2.0 OR MIT | workspace release binaries |
| `utf8_iter`, `utf_types`, `uuid`, `waker-fn`, `wasm-bindgen`, `wasm-bindgen-futures`, `wasm-bindgen-macro`, `wasm-bindgen-macro-support`, `wasm-bindgen-shared`, `wasm-streams`, `wasm_thread`, `web-sys` | 1.1.0, 1.0.0, 1.29.3, 1.2.0, 0.2.130, 0.4.80, 0.2.130, 0.2.130, 0.2.130, 0.4.2, 0.3.3, 0.3.107 | Apache-2.0 OR MIT | workspace release binaries |
| `web-time`, `weezl`, `wgpu`, `wgpu-core`, `wgpu-core-deps-apple`, `wgpu-core-deps-emscripten`, `wgpu-core-deps-linux-android-bsd`, `wgpu-core-deps-wasm`, `wgpu-core-deps-windows`, `wgpu-hal`, `wgpu-naga-bridge`, `wgpu-sync` | 1.1.0, 0.1.12, 31.0.1, 31.0.1, 31.0.1, 31.0.1, 31.0.1, 31.0.1, 31.0.1, 31.0.1, 31.0.1, 31.0.1 | Apache-2.0 OR MIT | workspace release binaries |
| `wgpu-types`, `winapi`, `winapi-i686-pc-windows-gnu`, `winapi-x86_64-pc-windows-gnu`, `windows`, `windows`, `windows`, `windows-collections`, `windows-collections`, `windows-core`, `windows-core`, `windows-core` | 31.0.1, 0.3.9, 0.4.0, 0.4.0, 0.57.0, 0.61.3, 0.62.2, 0.2.0, 0.3.2, 0.57.0, 0.61.2, 0.62.2 | Apache-2.0 OR MIT | workspace release binaries |
| `windows-future`, `windows-future`, `windows-implement`, `windows-implement`, `windows-interface`, `windows-interface`, `windows-link`, `windows-link`, `windows-link`, `windows-numerics`, `windows-numerics`, `windows-registry` | 0.2.1, 0.3.2, 0.57.0, 0.60.2, 0.57.0, 0.59.3, 0.1.3, 0.101.0, 0.2.1, 0.2.0, 0.3.1, 0.101.0 | Apache-2.0 OR MIT | workspace release binaries |
| `windows-registry`, `windows-result`, `windows-result`, `windows-result`, `windows-result`, `windows-strings`, `windows-strings`, `windows-strings`, `windows-sys`, `windows-sys`, `windows-sys`, `windows-targets` | 0.6.1, 0.1.2, 0.101.0, 0.3.4, 0.4.1, 0.101.0, 0.4.2, 0.5.1, 0.48.0, 0.52.0, 0.61.2, 0.48.5 | Apache-2.0 OR MIT | workspace release binaries |
| `windows-targets`, `windows-threading`, `windows-threading`, `windows-version`, `windows_aarch64_gnullvm`, `windows_aarch64_gnullvm`, `windows_aarch64_msvc`, `windows_aarch64_msvc`, `windows_i686_gnu`, `windows_i686_gnu`, `windows_i686_gnullvm`, `windows_i686_msvc` | 0.52.6, 0.1.0, 0.2.1, 0.1.7, 0.48.5, 0.52.6, 0.48.5, 0.52.6, 0.48.5, 0.52.6, 0.52.6, 0.48.5 | Apache-2.0 OR MIT | workspace release binaries |
| `windows_i686_msvc`, `windows_x86_64_gnu`, `windows_x86_64_gnu`, `windows_x86_64_gnullvm`, `windows_x86_64_gnullvm`, `windows_x86_64_msvc`, `windows_x86_64_msvc`, `wio`, `x11rb`, `x11rb-protocol`, `xml5ever`, `yazi` | 0.52.6, 0.48.5, 0.52.6, 0.48.5, 0.52.6, 0.48.5, 0.52.6, 0.2.2, 0.13.2, 0.13.2, 0.18.1, 0.2.2 | Apache-2.0 OR MIT | workspace release binaries |
| `zed-font-kit`, `zed-font-kit`, `zeno`, `zeroize`, `zeroize_derive` | 0.14.1-zed, 0.3.0, 0.3.3, 1.9.2, 1.5.0 | Apache-2.0 OR MIT | workspace release binaries |
| `bytemuck`, `bytemuck_derive`, `dispatch2`, `glow`, `lru-slab`, `macro_rules_attribute`, `macro_rules_attribute-proc_macro`, `miniz_oxide`, `miniz_oxide`, `objc2-app-kit`, `objc2-cloud-kit`, `objc2-core-data` | 1.25.2, 1.12.1, 0.3.1, 0.18.0, 0.1.3, 0.2.3, 0.2.3, 0.8.9, 0.9.1, 0.3.2, 0.3.2, 0.3.2 | Apache-2.0 OR MIT OR Zlib | workspace release binaries |
| `objc2-core-foundation`, `objc2-core-graphics`, `objc2-core-image`, `objc2-core-services`, `objc2-core-text`, `objc2-core-video`, `objc2-io-surface`, `objc2-metal`, `objc2-quartz-core`, `objc2-security`, `objc2-ui-kit`, `objc2-uniform-type-identifiers` | 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2, 0.3.2 | Apache-2.0 OR MIT OR Zlib | workspace release binaries |
| `objc2-user-notifications`, `raw-window-handle`, `tinyvec`, `xkeysym`, `zune-core`, `zune-inflate`, `zune-jpeg` | 0.3.2, 0.6.2, 1.13.3, 0.2.1, 0.5.3, 0.2.55, 0.5.15 | Apache-2.0 OR MIT OR Zlib | workspace release binaries |
| `arrayref`, `av1-grain`, `rav1e`, `v_frame` | 0.3.9, 0.2.5, 0.8.1, 0.3.9 | BSD-2-Clause | workspace release binaries |
| `avif-serialize`, `chd`, `exr`, `lebe`, `ravif`, `sha1_smol`, `subtle`, `tiny-skia`, `tiny-skia-path` | 0.8.9, 0.4.0, 1.74.3, 0.5.3, 0.13.0, 1.0.1, 2.6.1, 0.12.0, 0.12.0 | BSD-3-Clause | workspace release binaries |
| `xxhash-rust` | 0.8.21 | BSL-1.0 | workspace release binaries |
| `notify`, `tiny-keccak` | 9.0.0, 2.0.2 | CC0-1.0 | workspace release binaries |
| `inotify`, `inotify-sys`, `libloading`, `rustls-webpki`, `untrusted` | 0.11.5, 0.1.8, 0.8.9, 0.103.17, 0.9.0 | ISC | workspace release binaries |
| `aligned-vec`, `arg_enum_proc_macro`, `ashpd`, `ashpd`, `av-scenechange`, `base62`, `block2`, `block2`, `bytes`, `calloop`, `calloop-wayland-source`, `color_quant` | 0.6.4, 0.3.4, 0.13.13, 0.14.3, 0.14.1, 2.2.6, 0.5.1, 0.6.2, 1.12.2, 0.14.5, 0.4.1, 1.1.0 | MIT | workspace release binaries |
| `convert_case`, `core_maths`, `crunchy`, `derive_more`, `derive_more-impl`, `dlib`, `endi`, `equator`, `equator-macro`, `fax`, `filedescriptor`, `float-cmp` | 0.10.0, 0.1.1, 0.2.4, 2.1.1, 2.1.1, 0.5.3, 1.1.1, 0.4.2, 0.4.2, 0.2.7, 0.8.3, 0.9.0 | MIT | workspace release binaries |
| `fluent-uri`, `fontconfig-parser`, `fontdb`, `fontdb`, `freetype-sys`, `globwalk`, `h2`, `harfrust`, `harfrust`, `http-body`, `http-body-util`, `hyper` | 0.1.4, 0.5.9, 0.23.0, 0.24.0, 0.20.1, 0.8.1, 0.4.21, 0.12.0, 0.5.2, 1.1.0, 0.1.5, 1.13.1 | MIT | workspace release binaries |
| `hyper-util`, `imagesize`, `interpolate_name`, `is-docker`, `is-wsl`, `kqueue`, `kqueue-sys`, `libm`, `libredox`, `loop9`, `lsp-types`, `markdown` | 0.1.22, 0.15.0, 0.2.4, 0.2.0, 0.4.0, 1.2.1, 1.1.2, 0.2.16, 0.1.25, 0.1.5, 0.97.0, 1.0.0 | MIT | workspace release binaries |
| `maybe-rayon`, `memoffset`, `mime_guess`, `mio`, `new_debug_unreachable`, `nom`, `noop_proc_macro`, `objc-sys`, `objc2`, `objc2`, `objc2-app-kit`, `objc2-core-data` | 0.1.1, 0.9.1, 2.0.5, 1.2.6, 1.0.6, 8.0.0, 0.3.0, 0.3.5, 0.5.3, 0.6.5, 0.2.2, 0.2.2 | MIT | workspace release binaries |
| `objc2-core-image`, `objc2-encode`, `objc2-foundation`, `objc2-foundation`, `objc2-metal`, `objc2-quartz-core`, `oo7`, `open`, `ordered-float`, `phf`, `phf`, `phf` | 0.2.2, 4.1.0, 0.2.2, 0.3.2, 0.2.2, 0.2.2, 0.7.3, 5.4.5, 5.5.1, 0.11.3, 0.13.1, 0.14.0 | MIT | workspace release binaries |
| `phf_generator`, `phf_generator`, `phf_macros`, `phf_macros`, `phf_shared`, `phf_shared`, `phf_shared`, `pico-args`, `precomputed-hash`, `quick-xml`, `redox_syscall`, `redox_users` | 0.13.1, 0.14.0, 0.13.1, 0.14.0, 0.11.3, 0.13.1, 0.14.0, 0.5.0, 0.1.1, 0.41.0, 0.5.18, 0.4.6 | MIT | workspace release binaries |
| `redox_users`, `rgb`, `rust-embed`, `rust-embed-impl`, `rust-embed-utils`, `rust-i18n`, `rust-i18n-macro`, `rust-i18n-support`, `schannel`, `schemars`, `schemars_derive`, `seahash` | 0.5.3, 0.8.53, 8.14.0, 8.14.0, 8.14.0, 4.2.4, 4.2.4, 4.2.4, 0.1.31, 1.2.3, 1.2.3, 4.1.0 | MIT | workspace release binaries |
| `simd-adler32`, `simd_helpers`, `slab`, `spin`, `spin`, `strict-num`, `strum`, `strum_macros`, `synstructure`, `sysinfo`, `taffy`, `tiff` | 0.3.10, 0.1.1, 0.4.12, 0.10.1, 0.9.9, 0.1.1, 0.28.0, 0.28.0, 0.14.0, 0.31.4, 0.16.1, 0.11.3 | MIT | workspace release binaries |
| `tokio`, `tokio-util`, `tower`, `tower-http`, `tower-layer`, `tower-service`, `tracing`, `tracing-attributes`, `tracing-core`, `try-lock`, `uds_windows`, `ulid` | 1.54.1, 0.7.20, 0.5.3, 0.6.11, 0.3.3, 0.3.3, 0.1.44, 0.1.31, 0.1.36, 0.2.5, 1.2.1, 3.0.0 | MIT | workspace release binaries |
| `want`, `wayland-backend`, `wayland-client`, `wayland-cursor`, `wayland-protocols`, `wayland-protocols-plasma`, `wayland-protocols-wlr`, `wayland-scanner`, `wayland-sys`, `which`, `windows-capture`, `winnow` | 0.3.2, 0.3.17, 0.31.15, 0.31.14, 0.32.13, 0.3.12, 0.3.12, 0.31.11, 0.31.11, 8.0.7, 1.5.0, 0.7.15 | MIT | workspace release binaries |
| `winnow`, `x11`, `xcb`, `xcursor`, `xim-ctext`, `xim-parser`, `xkbcommon`, `xkbcommon`, `xmlwriter`, `y4m`, `yeslogic-fontconfig-sys`, `zbus` | 1.0.5, 2.21.0, 1.7.1, 0.3.11, 0.3.0, 0.2.2, 0.8.0, 0.9.0, 0.1.0, 0.8.0, 6.0.2, 5.19.0 | MIT | workspace release binaries |
| `zbus`, `zbus-lockstep`, `zbus-lockstep-macros`, `zbus_macros`, `zbus_macros`, `zbus_names`, `zbus_utils`, `zbus_xml`, `zcheapstr`, `zed-scap`, `zed-xim`, `zed-xim` | 6.7.0, 0.5.2, 0.5.2, 5.19.0, 6.7.0, 4.3.5, 6.2.0, 5.2.1, 1.4.0, 0.3.0, 0.3.0, 0.4.0-zed | MIT | workspace release binaries |
| `zed-xim-ctext`, `zed-xim-parser`, `zgvariant`, `zgvariant_derive`, `zmij`, `zocket`, `zrip`, `zrip-core`, `zrip-decode`, `zrip-encode`, `zruntime`, `zvariant` | 0.3.0, 0.3.0, 2.0.0, 2.0.0, 1.0.23, 0.2.1, 0.8.30, 0.14.5, 0.8.23, 0.10.7, 0.2.5, 5.15.1 | MIT | workspace release binaries |
| `zvariant_derive`, `zvariant_utils` | 5.15.1, 4.2.0 | MIT | workspace release binaries |
| `aho-corasick`, `byteorder`, `byteorder-lite`, `globset`, `ignore`, `jiff`, `jiff`, `jiff-core`, `jiff-core`, `jiff-static`, `jiff-static`, `jiff-tzdb` | 1.1.5, 1.5.0, 0.1.0, 0.4.22, 0.4.35, 0.2.46, 1.1.1, 0.1.8, 1.1.1, 0.2.46, 1.1.1, 0.1.10 | MIT OR Unlicense | workspace release binaries |
| `jiff-tzdb`, `jiff-tzdb-platform`, `jiff-tzdb-platform`, `memchr`, `same-file`, `termcolor`, `walkdir`, `winapi-util` | 1.0.0, 0.1.3, 1.0.0, 2.8.3, 1.0.6, 1.4.1, 2.5.1, 0.1.11 | MIT OR Unlicense | workspace release binaries |
| `dwrote`, `option-ext` | 0.11.5, 0.2.0 | MPL-2.0 | workspace release binaries |
| `icu_collections`, `icu_locale_core`, `icu_locale_fallback`, `icu_locale_fallback_data`, `icu_normalizer`, `icu_normalizer_data`, `icu_properties`, `icu_properties_data`, `icu_provider`, `icu_segmenter`, `icu_segmenter_data`, `litemap` | 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 2.4.0, 0.8.3 | Unicode-3.0 | workspace release binaries |
| `potential_utf`, `tinystr`, `writeable`, `yoke`, `yoke-derive`, `zerofrom`, `zerofrom-derive`, `zerotrie`, `zerovec`, `zerovec-derive` | 0.1.6, 0.8.5, 0.6.4, 0.8.4, 0.8.4, 0.1.8, 0.1.8, 0.2.5, 0.11.9, 0.11.7 | Unicode-3.0 | workspace release binaries |
| `foldhash`, `slotmap`, `zlib-rs` | 0.2.0, 1.1.1, 0.6.9 | Zlib | workspace release binaries |

New dependencies are added to this table in the commit that integrates them.

## Slint (desktop application)

The desktop application `reforgeon-app` uses Slint under its **GPL-3.0-only** option, not the royalty-free or the commercial one (ADR-0001). The application is therefore distributed under GPL-3.0; the full text is [`LICENSE-GPL-3.0`](LICENSE-GPL-3.0) and is part of every archive. The versions, the licence choice and the licence families of the Slint stack are in the section "Distributed with the desktop application" below; the release check `check_notices.py` fails while a crate of the release graph is missing from the table above. The own crates stay `MIT OR Apache-2.0`.

## Distributed with the desktop application (`reforgeon-app`, EPIC-008)

The desktop application `reforgeon-app` is distributed as a whole under `GPL-3.0-only` (ADR-0001 rule 2, ADR-0010). The command-line crates and the library crates stay `MIT OR Apache-2.0` and do not depend on it.

| Component | Version | Licence | Notes |
| --- | --- | --- | --- |
| Slint (`slint`, `slint-build`, `slint-macros`, `i-slint-*`) | 1.19.1 (exact pin) | Used under the **GPL-3.0-only** option of `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` | The Royalty-free and commercial options are not used. Corresponding source: this repository. The application shows this notice and the source link in its About view. |
| Inter (Regular, Medium, SemiBold) | 4.1 | SIL Open Font License 1.1 | Copyright (c) 2016 The Inter Project Authors. Files in `crates/reforgeon-app/ui/fonts/`, licence text in `Inter-LICENSE.txt` there. Source: `https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip` (SHA-256 of the archive `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`); files `extras/ttf/Inter-Regular.ttf` (`40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82`), `Inter-Medium.ttf` (`97ad806f526e41546d46365bb3a393145f75b7b1568913db74549ad8b8dba872`), `Inter-SemiBold.ttf` (`78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3`). |
| Liberation Mono (Regular) | 2.1.5 | SIL Open Font License 1.1 | Copyright (c) 2010 Google Corporation with Reserved Font Arimo, Tinos and Cousine; Copyright (c) 2012 Red Hat, Inc. with Reserved Font Name Liberation. File `LiberationMono-Regular.ttf` (`f2b83c763e8afd21709333370bed4774337fae82267937e2b5aea7e2fbd922c1`), licence text in `Liberation-LICENSE.txt`. Source: `https://github.com/liberationfonts/liberation-fonts/files/7261482/liberation-fonts-ttf-2.1.5.tar.gz`, the archive linked from the 2.1.5 release page (SHA-256 `7191c669bf38899f73a2094ed00f7b800553364f90e2637010a69c0e268f25d0`). |

The fonts are data bundled into the binary, not linked code. They are not modified and are not sold on their own.

Licence families that the Slint window, font, rendering and accessibility stack adds to the normal dependency graph of `reforgeon-app` (355 crates other than the workspace's own, Windows target, `cargo tree -p reforgeon-app -e normal --prefix none | sort -u`): `MIT`, `Apache-2.0` and their combinations (the large majority), `Unicode-3.0` (25), `Zlib` and `Zlib OR ...` combinations, `BSD-3-Clause` and `BSD-2-Clause` (alone or in `OR` expressions), `BSL-1.0` (`clipboard-win`, `error-code`; Windows clipboard), `ISC` (`libloading`), `Unlicense OR MIT`, `CC0-1.0 OR Apache-2.0` (`imgref`) and `0BSD OR MIT OR Apache-2.0` (`adler2`). `deny.toml` allows `GPL-3.0-only` for `reforgeon-app` and the Slint crates only, and carries a reviewed ignore list for six "unmaintained" advisories of crates that only Slint's stack pulls in.

## Bundled fonts

The desktop application embeds two fonts in its binary (EPIC-008 `TASK-213`), so they have no separate file in the archive. Both are under the SIL Open Font License 1.1. The texts below are the licence files of the upstream projects, read on 2026-11-28; tabs and trailing spaces were removed so the file passes the markdown lint, and nothing else was changed.

### Inter

Source: <https://github.com/rsms/inter> (licence file `LICENSE.txt`, release 4.1).

```text
Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION AND CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

### Liberation Mono

Source: <https://github.com/liberationfonts/liberation-fonts> (licence file `LICENSE`, release 2.1.5).

```text
Digitized data copyright (c) 2010 Google Corporation
    with Reserved Font Arimo, Tinos and Cousine.
Copyright (c) 2012 Red Hat, Inc.
    with Reserved Font Name Liberation.

This Font Software is licensed under the SIL Open Font License,
Version 1.1.

This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007

PREAMBLE The goals of the Open Font License (OFL) are to stimulate
worldwide development of collaborative font projects, to support the font
creation efforts of academic and linguistic communities, and to provide
a free and open framework in which fonts may be shared and improved in
partnership with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves.
The fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works.  The fonts and derivatives,
however, cannot be released under any other type of license.  The
requirement for fonts to remain under this license does not apply to
any document created using the fonts or their derivatives.



DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such.
This may include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components
as distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting ? in part or in whole ?
any of the components of the Original Version, by changing formats or
by porting the Font Software to a new environment.

"Author" refers to any designer, engineer, programmer, technical writer
or other person who contributed to the Font Software.


PERMISSION & CONDITIONS

Permission is hereby granted, free of charge, to any person obtaining a
copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,in
   Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
   redistributed and/or sold with any software, provided that each copy
   contains the above copyright notice and this license. These can be
   included either as stand-alone text files, human-readable headers or
   in the appropriate machine-readable metadata fields within text or
   binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
   Name(s) unless explicit written permission is granted by the
   corresponding Copyright Holder. This restriction only applies to the
   primary font name as presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
   Software shall not be used to promote, endorse or advertise any
   Modified Version, except to acknowledge the contribution(s) of the
   Copyright Holder(s) and the Author(s) or with their explicit written
   permission.

5) The Font Software, modified or unmodified, in part or in whole, must
   be distributed entirely under this license, and must not be distributed
   under any other license. The requirement for fonts to remain under
   this license does not apply to any document created using the Font
   Software.



TERMINATION
This license becomes null and void if any of the above conditions are not met.



DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT.  IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER
DEALINGS IN THE FONT SOFTWARE.
```

## Test fixtures copied from the engine fork

Four text files in `crates/reforgeon-engine/tests/fixtures/fork-pins/` hold data lines (versions, URLs and SHA-256 values) copied verbatim from the scripts `scripts/portable.ps1`, `scripts/fetch_wgpu.sh`, `scripts/fetch_sdl2.sh` and `scripts/fetch_dxc.sh` of the engine fork at commit `955a125621343c5dfbb08d3e9724fea4d6bfb299`. The drift test of `reforgeon-engine` compares the built-in engine pin with them. Each file says in its header that the fork is MIT licensed, and names the copyright holders. The fork's MIT licence is reproduced here in full, so that its permission notice travels with the copied lines. The fixtures are test data, are not compiled into any binary and are not part of a release archive; this section is in the archive with the rest of this file.

```text
MIT License

Copyright (c) 2026 Samir Nuri
Copyright (c) 2026 exoteric33

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Downloaded, not distributed

The engine snapshot and its toolchain are downloaded on the user's machine when `reforgeon engine prepare` runs, and every archive is verified by SHA-256 before use (ADR-0005). They are **not** part of any release archive of this project and nothing of them is redistributed: the engine snapshot (the maintained fork of the MIT-licensed C++ recompiler) and nine toolchain archives: llvm-mingw, CMake, Ninja, Python, MinGit, BusyBox, wgpu-native, SDL2 and DXC. Because nothing GPL-2.0 (MinGit, BusyBox) is distributed, no source offer for it is made; the release content check refuses these names by design.

### The engine fork

The engine snapshot is a fork of the native recompiler of the PS2 recompilation tooling, MIT licence, Copyright (c) 2026 Samir Nuri and exoteric33, which is itself built on `ps2-web-recomp` by Samir Nuri (MIT). The fork keeps the original notices and its changes are under the same MIT licence. Third-party material carried in its source tree, as listed in the fork's own `THIRD_PARTY_NOTICES.md` (one section per licence text, to be shipped unchanged with any copy of the fork):

- Play! (BSD 2-clause, Copyright (c) 2006-2026 Jean-Philip Desjardins): the MPEG-2 variable-length code, DCT coefficient and scan tables, and, conservatively, the memory swizzle block tables.
- `puff.c` of zlib contrib (zlib-style licence, Copyright (C) 2002-2013 Mark Adler): the inflate decoder and its tables, an altered version.
- ps2sdk (Academic Free License 2.0): behaviour, export numbers and structure layouts of IOP modules, reimplemented from the public source.
- mymc by Ross Ridge: the memory-card ECC and layout rules; the licence of its repository is to be confirmed.
- MAME and libchdr (BSD 3-clause, Aaron Giles, MAMEdev and contributors): the CHD v5 layout and LZMA dictionary alignment; the maxcso (ISC) and CISO header formats are cited as format provenance. The BSD 3-clause licence file of libchdr itself reads "Copyright Romain Tisserand" (checked in the libchdr repository on 2026-11-28); the fork's own notice names the MAME holders and does not yet name that holder.
- Specifications used without copying code: ISO/IEC 13818-2, RFC 1951, RFC 8878, RFC 9639, the LZMA specification, ECMA-119 and ECMA-130.

No GPL code is in the fork. The pinned snapshot is commit `955a125621343c5dfbb08d3e9724fea4d6bfb299` (tag `reforge-base-955a125`); the attribution of the fork is added after that commit and enters the pin with the next pin entry. This project does not distribute the fork either: it is downloaded and verified on the user's machine.

### The nine toolchain archives

Pinned versions, exactly as in `docs/engine/pin-record.md`; licences are the maintainers' reading and are checked in `docs/engine/redistribution-review.md` before anything is packaged.

- llvm-mingw 20260908 (LLVM licence with exceptions; some bundled parts are LGPL or GPL).
- CMake 4.4.4 (BSD 3-clause).
- Ninja 1.13.2 (Apache-2.0).
- Python 3.13.16, embeddable package (Python Software Foundation licence).
- MinGit 2.56.0.2 (GPL-2.0).
- BusyBox for Windows FRP-6075 (GPL-2.0).
- wgpu-native v29.0.1.1 (MIT or Apache-2.0).
- SDL2 2.32.10 (zlib licence).
- DirectX Shader Compiler v1.9.2609 (the `LICENSE.TXT` of its repository is the LLVM Release License of the University of Illinois/NCSA; the release package is said to carry Microsoft's own terms in `LICENSE-MS.txt`, which is not confirmed here).

## Installer runtime (Inno Setup)

The per-user installer `reforgeon-X.Y.Z-windows-x64-setup.exe` is compiled with Inno Setup 7.1.1, and the compiled installer contains Inno Setup's own setup and uninstall code. The portable archive does not contain it. This notice is shipped in every archive and installed by the installer so that it travels with the installer's runtime. The compiler is downloaded on the build runner only, pinned by size and SHA-256 (`tools/release/installer/inno-pin.toml`), and is not redistributed. The installer is unmodified Inno Setup runtime plus this project's script; it is not an Inno Setup product.

The licence text below is `license.txt` of the tag `is-7_1_1` of `https://github.com/jrsoftware/issrc`, copied verbatim (line ends normalised to LF), observed on 2026-11-28. SHA-256 of the original file: `2e5346868c2a18434489824e11d65c3031620f792fefc415d05f19cd441abf5c`, the same value recorded in ADR-0011 for the text on the vendor download page.

```text
Inno Setup License
==================

Except where otherwise noted, all of the documentation and software included in the Inno
Setup package is copyrighted by Jordan Russell.

Copyright (C) 1997-2026 Jordan Russell. All rights reserved.
Portions Copyright (C) 2000-2026 Martijn Laan. All rights reserved.

This software is provided "as-is," without any express or implied warranty. In no event shall
the author be held liable for any damages arising from the use of this software.

Permission is granted to anyone to use this software for any purpose, including commercial
applications, and to alter and redistribute it, provided that the following conditions are met:

1. All redistributions of source code files must retain all copyright notices that are currently
   in place, and this list of conditions without modification.

2. All redistributions in binary form must retain all occurrences of the above copyright notice
   and web site addresses that are currently in place (for example, in the About boxes).

3. The origin of this software must not be misrepresented; you must not claim that you wrote
   the original software. If you use this software to distribute a product, an acknowledgment
   in the product documentation would be appreciated but is not required.

4. Modified versions in source or binary form must be plainly marked as such, and must not
   be misrepresented as being the original software.


Jordan Russell
jr-2020 AT jrsoftware.org
https://jrsoftware.org/
```

## Source

The corresponding source of every binary in a release archive is the repository at the tag the archive was built from, `https://github.com/AlexGalhardo/reforgeon`. `README-PORTABLE.txt` in the archive names the tag and the commit. The tag of a published release is never moved or deleted.

## Not distributed

The following are used or studied during development and are **not** part of this repository or of any release:

- Reference projects read for design and behaviour. See [`docs/references.md`](docs/references.md) for the inventory, licences and the integration decision for each.
- Development tools installed locally by contributors (for example Ghidra and its Emotion Engine extension, both Apache-2.0).
- An emulator run as a separate program to serve as a test oracle.

## Never distributed

Disc images, BIOS dumps, firmware, encryption keys, game assets and recompiled game binaries are never part of this repository or of any release. Users supply their own legally obtained copies, and recompilation happens on their own machine.

## Trademarks

PlayStation and PS2 are trademarks of Sony Interactive Entertainment. Game titles are trademarks of their respective owners. This project is not affiliated with or endorsed by Sony or any game publisher.
