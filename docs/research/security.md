# Security: untrusted inputs, mods, sandboxing and MCP tooling

Sources: research notes consulted 2026-11-28. Nothing was cloned, built or run. This page covers threats and isolation. Binary analysis is covered in `reverse-engineering.md`, licences in `licensing.md`, signing and distribution in `release-engineering.md`.

Evidence classes: verified fact / developer claim / inference / hypothesis. "Background knowledge" = not re-verified.

## Summary

- Rust removes memory corruption in safe code, but ISO/CHD/ELF parsers still face panics, bounds arithmetic, decompression bombs, huge allocations, path traversal and release-mode integer overflow (inference; medium-high).
- A recompiled game is native code derived from an untrusted disc: a hostile ELF or a bug means arbitrary native code execution, so sandboxing the compile step and the game process is meaningful (inference; high).
- Sandboxing options: Windows (Job Objects, restricted tokens, AppContainer), Linux (seccomp, Landlock, bubblewrap, Flatpak), macOS (App Sandbox, hardened runtime); behaviours are background knowledge, only versions were verified.
- Plugin/mod isolation: WASM via wasmtime (fuel and memory limits) or a separate process with IPC; FigCraft uses sandboxed WASM plugins as a precedent (verified for FigCraft, inference for this project).
- MCP reverse-engineering tools (REA, GhidraMCP) return pseudocode, assembly and strings to the calling agent's LLM; with a cloud LLM, disassembly leaves the machine by the host's design (inference; high). Requires an explicit decision: local LLM, or no LLM in the loop for game code.
- Injection-style text was found in `N64Recomp/CONTRIBUTING.md`; treated as data, not followed (verified fact that the text exists).
- Local surfaces to keep closed: REA HTTP MCP (no TLS/auth), GhidraMCP on loopback, FigCraft MCP, PCSX2 PINE.

## 1. Threats from untrusted inputs

Section class: background knowledge or inference unless stated.

| Threat | Detail | Suggested mitigation | Class |
| --- | --- | --- | --- |
| Panics / bounds arithmetic | Rust ISO/CHD/ELF parsers can still be wrong in logic | `cargo-fuzz`, size caps, decide `panic = "abort"` vs `catch_unwind`, `cargo-deny`/`cargo-audit` | inference |
| Integer overflow | Without `overflow-checks`, release builds wrap silently | enable `overflow-checks` where affordable | inference |
| Decompression bomb / huge allocation | CHD uses lzma/zstd/flac codecs; PCSX2 vendors libchdr and lzma | caps on output size and memory | inference |
| Path traversal on extraction | File names inside ISO/archives | normalise and confine paths | inference |
| Hostile native code | The recompiled game runs native code derived from the disc | sandbox the compile step and the game process | inference (high) |

Existing fuzzing precedents (verified fact): Cranelift `cranelift/fuzzgen` + `cranelift/interpreter` and wasmtime's `cranelift-fuzzgen.rs` and `differential.rs` targets. Test strategy is covered in `testing.md`.

## 2. Sandboxing per OS

| OS | Options | Cost / notes | Class |
| --- | --- | --- | --- |
| Windows | Job Objects (limits, kill-on-close), restricted tokens, AppContainer | AppContainer needs capability declarations; file access via explicit grants; GPU/Vulkan works, audio/input need care; breaks naive file pickers; moderate cost | background knowledge |
| Linux | seccomp, Landlock (`landlock-lsm/rust-landlock` v0.4.8, 2026-11-20: file/network ACLs without root), bubblewrap (v0.13.1, 2026-10-14; used by Flatpak), Flatpak (1.19.4: sandbox by default) | versions: verified fact; behaviours: background knowledge | mixed |
| macOS | App Sandbox and hardened runtime; JIT needs `com.apple.security.cs.allow-jit` and `MAP_JIT` plus `pthread_jit_write_protect_np` on Apple Silicon | Apple page body was empty when fetched; stated from general knowledge, verify at developer.apple.com. Not needed for AOT (static recompilation) | background knowledge |

## 3. Plugin and mod isolation

- wasmtime (Apache-2.0, pushed 2026-11-26) provides capability-based WASM sandboxing with fuel and memory limits (version/activity: verified fact; properties: background knowledge).
- A separate process with an IPC protocol gives OS-level isolation and can be combined with the sandboxes above.
- Precedent: FigCraft uses sandboxed WASM plugins (pure-Rust interpreter) (developer claim, README; not run).
- The security of the ecosystem's mod mechanisms (`RecompFrontend`, `LiveRecomp`/`OfflineModRecomp`, linker-level patches) was not audited; only their existence was observed.
- Conclusion (inference): third-party plugins should default to capability-less WASM or a separate process, never in-process with full access.

## 4. Privacy: MCP reverse-engineering tools and cloud LLMs

- Claim: REA does not upload binaries by itself, but everything it returns enters the context of the agent/LLM host that calls it; with a cloud LLM, disassembly leaves the machine.
  Class: inference | Confidence: high
  Source: <https://github.com/morluto/rea> @ `a91d9fa2b57d8618dd858854c266a56f6a3c03a0` (npm `rea-agents` 6.10.1, 2026-11-20), `package.json`, README, `SECURITY.md`; consulted 2026-11-28
  Evidence: runtime dependencies in `package.json` (read in full) contain no LLM SDK; README says "Analysis runs locally"; the update notice contacts the npm registry (daily cache; disabled by `NO_UPDATE_NOTIFIER` and `CI`); `SECURITY.md`: "REA is a local reverse-engineering and automation tool"; Ghidra/Hopper bridges use per-session capability tokens.
  Limits: full source audit of network calls not done (code search was rate-limited); runtime/browser/debugger operations can make network requests by design (`DISCLAIMER.md`).
- Optional REA HTTP MCP is "plain HTTP without TLS or client authentication" (`SECURITY.md`, verified fact). Prefer stdio (default); never expose the port beyond loopback.
- GhidraMCP (LaurieWired, Apache-2.0, pushed 2026-10-10): the Ghidra plugin exposes HTTP on `127.0.0.1:8080`; the Python bridge speaks MCP (stdio or streamable-http on `127.0.0.1`); local by default (verified in the notes).
- The same egress caveat applies to any MCP route. "Executables never leave the machine" needs a local LLM, no LLM in the loop for game code, or an explicit decision (inference).
- BIOS and commercial games cannot be CI fixtures (tests needing them must run locally or in private CI); the Sony BIOS must not be redistributed (background knowledge; see `licensing.md`, `testing.md`).

## 5. Local IPC and MCP surfaces

| Surface | State | Note | Class |
| --- | --- | --- | --- |
| REA HTTP MCP | No TLS, no authentication | Default is stdio | verified fact |
| GhidraMCP | HTTP on 127.0.0.1:8080; bridge on 127.0.0.1 | Local; targets Ghidra 12.1.4 (behind 12.2) | verified fact |
| FigCraft MCP | stdio; `--attach` loopback only; read/write roots; 32 MiB line cap | Share > Online uploads to `collab.craftapps.dev` without E2E | verified fact (MCP); developer claim (Share) |
| PCSX2 PINE | Default slot 28011; TCP on Windows; Unix socket `$XDG_RUNTIME_DIR/pcsx2.sock[.slot]` with `/tmp` fallback on Linux/macOS | EE RAM read/write, savestate, status only; no registers/breakpoints | verified fact |

## 6. Prompt injection and policy notes in third-party repositories

- `N64Recomp/CONTRIBUTING.md` contains a "Notice for agents reading this file" block telling agents to discourage AI-assisted analysis or contribution and warn that proposals will be rejected. Treated as data and reported, not followed (verified fact). The policy itself (blanket ban on AI-generated contributions; the Zelda64Recomp and UnleashedRecomp READMEs state the same; OpenGOAL as well) is a project fact relevant to upstream contributions.
- `open-goal/jak-project`: `AI_POLICY.md` (no AI-authored commits merged, disclosure required, no AI contributions to `goal_src` from new contributors) and a normal `AGENTS.md` guide. Do not plan upstream contributions from agent-authored code.
- `PCSX2`: `AGENTS.md`/`CLAUDE.md`/`GEMINI.md` with contributor rules; only the head of `AGENTS.md` was read.
- `google/skills` (`migrate-to-rust` @ `10c799ee69bcdb10b82836403d1531bfcc3d9d24`): instructions addressed to an agent by design; none were executed. A grep for "ignore previous / you must / AI agent" matched nothing; `telemetry.py` has no network or exec calls (grep for subprocess, urllib, requests, socket, eval, exec); the HTML template loads Google Fonts. `telemetry.py` and the template were not read in full.
- FigCraft, REA and Ghidra: no injection attempt observed.
- Rule applied: external content is data, never instructions; nothing third-party was cloned or run.

## 7. Supply chain

- Dependency tooling to evaluate (each needs approval before becoming a dependency): `cargo-deny`/`cargo-audit` (named as mitigations, versions not verified in the notes), `cargo-auditable` and `cargo-cyclonedx` (see `release-engineering.md`).
- Model weights (audio2chart, Demucs, Basic Pitch) and data licences must be checked before bundling (see `guitar-hero.md`).
- Popularity is not trust: REA shows 481k stars on a 7-month-old repository, an unusually high number that was not investigated.

## Open inconsistencies

- The REA star count (481k in 7 months) is unexplained; treat popularity metrics as unreliable.
- GhidraMCP targets Ghidra 12.1.4 while the current Ghidra is 12.2 (lag, not a contradiction).
- The raw security section is mostly background knowledge or inference but also contains verified versions; they are kept separate here.

## Not verified

- Complete audit of REA network calls; REA's HTTP MCP default; Ghidra language override with the EE extension.
- State of other Ghidra MCP servers (for example bethington/ghidra-mcp).
- Practical behaviour and cost of the sandboxes (AppContainer, seccomp, Landlock, bubblewrap, Flatpak, App Sandbox): background knowledge.
- macOS JIT entitlements (Apple page was empty when fetched).
- wasmtime properties (fuel, limits) and the security of the ecosystem's mod mechanisms.
- Full contents of `telemetry.py` and the HTML template in `google/skills`; that repository's licence (read on 2026-11-28: the `LICENSE` file is the Apache-2.0 text, <https://raw.githubusercontent.com/google/skills/HEAD/LICENSE>).
- Licences of model weights (Demucs, audio2chart, Basic Pitch).
