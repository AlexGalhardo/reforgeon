# Engine smoke check without a disc

> A check of the C++ engine, which is not the PlayStation 2 runtime since 2026-12-22.

A build and run of the prepared engine that needs no disc image, no BIOS and no game content. It proves that the pinned toolchain builds the runner and that the runner starts, runs frames and stops. It does not prove that any game works: that is the owner's manual step with a real disc (ADR-0004, `.agents/rules/game-data.md`).

The program is four instructions long and is written by the commands below. Nothing in it comes from a game.

## 1. Prerequisites

- `reforgeon engine prepare` finished for the pinned commit (`docs/engine/pin-record.md` section 6), so that `<engine>` below, the folder `engine/955a12562134` of the data directory, holds the engine tree and its portable toolchain.
- A graphics device: the runner opens a window-less Direct3D 12 or Vulkan device even when it draws nothing.
- `<work>` is any empty folder. Nothing is written outside `<engine>` and `<work>`.

## 2. The program

An ELF32 little-endian MIPS executable of 100 bytes: header, one loadable segment of 16 bytes at address `0x00100000`, entry point `0x00100000`. The four instructions are, as little-endian words:

| Address | Word | Meaning |
| --- | --- | --- |
| `0x00100000` | `0x1000ffff` | branch to itself (`beq zero, zero, -1`) |
| `0x00100004` | `0x00000000` | nop (delay slot) |
| `0x00100008` | `0x1000ffff` | branch to itself |
| `0x0010000c` | `0x00000000` | nop (delay slot) |

The bytes, in hexadecimal:

```text
7f454c460101010000000000000000000200080001000000000010003400000000000000000000003400200001000000
000000000100000054000000000010000000100010000000100000000500000000100000ffff001000000000ffff001000000000
```

Write them with the shell (the two lines above joined into one string, `hex`):

```sh
for ((i=0; i<${#hex}; i+=2)); do printf "\\x${hex:i:2}"; done > synth.elf
```

The file is 100 bytes.

## 3. Steps

Run in a shell whose `PATH` holds only the portable toolchain directories of the engine, in this order: `<engine>/tools/portable/llvm-mingw/bin`, `cmake/bin`, `ninja`, `python`, `mingit/cmd`, `mingit/usr/bin`, `busybox`, then the operating system's `System32`. `E` is `<engine>` and `W` is `<work>`.

```sh
cd "$W"
# 1. translate the program (the translator was built by `prepare`)
"$E/build/tools/eerecomp.exe" synth.elf --out "$W/gen"
# 2. configure the runner with the generated code
cmake -S "$E" -B "$W/native" -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_CXX_COMPILER="$E/tools/portable/llvm-mingw/bin/clang++.exe" \
  -DPS2_GENERATED="$W/gen" -DPS2_RUNTIME_LIB=
# 3. build it
ninja -C "$W/native" ps2run
# 4. run 120 frames
"$W/native/ps2run.exe" synth.elf --frames 120
```

## 4. Expected result

- Step 1 prints `code 4 instructions (0 KiB), functions 1, entries 2, rejected seeds 0` and writes one unit.
- Step 2 ends with `Generating done`, step 3 builds 88 steps and links `ps2run.exe`.
- Step 4 prints `[run] started with: ps2run.exe synth.elf --frames 120` and `[ee] halted: frame limit reached`, and exits with code 0.

The build adds `-mavx2 -ffp-contract=off` when the machine has AVX2, so the built runner is machine-specific. Its bytes are never compared across machines.

## 5. Recorded aggregates

First run on the maintainers' machine (Windows 11 x86-64, 2026-11-28), against the engine prepared in `docs/engine/pin-record.md` section 6. Durations vary by machine.

| Step | Exit code | Duration |
| --- | --- | --- |
| Write the 100-byte program | 0 | under 1 s |
| Translate (`eerecomp`) | 0 | 1 s |
| Configure (`cmake`) | 0 | 6 s |
| Build (`ninja ps2run`, 88 steps) | 0 | 30 s |
| Run 120 frames (`ps2run`) | 0 | 10 s |

Result line of step 4: `[ee] halted: frame limit reached`.
