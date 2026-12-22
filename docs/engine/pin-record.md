# Engine pin record

> Record of the C++ engine fork. It is not the PlayStation 2 runtime since 2026-12-22 ([ADR-0015, amendment](../adrs/0015-universal-platform-direction.md#amendment-of-2026-12-22-playstation-2-runtime)); it applies only while the external adapter is in the code.

Record of what the built-in engine pin names, how each value was produced and how anyone can recompute it. Commands are for a POSIX shell (Git Bash on Windows). `<out>` is any empty directory outside both repositories.

## 1. The pinned fork commit

| Field | Value |
| --- | --- |
| Fork | `https://github.com/AlexGalhardo/ps2-reforge-engine` |
| Branch | `reforgeon/base` |
| Commit | `955a125621343c5dfbb08d3e9724fea4d6bfb299` |
| Short forms | 7 digits `955a125` (tag), 12 digits `955a12562134` (engine directory and asset file name) |
| Tag | `reforge-base-955a125` (annotated, never moved or re-created; a correction is a new tag) |
| Upstream seen, not merged | `5ebcc59` (one commit ahead; see `docs/engine/upstream-sync.md`) |

## 2. Snapshot archive

The pin names the SHA-256 of an uploaded release asset, not of a hosting-generated archive, because hosting archives are not guaranteed byte-stable.

### 2.1 Build (twice, compare)

Run in a clean clone of the fork. The commit is addressed by its full hash, so the working tree and attributes of the clone do not matter.

```sh
COMMIT=955a125621343c5dfbb08d3e9724fea4d6bfb299
OUT=<out>
git cat-file -t "$COMMIT"                       # must print: commit
for n in 1 2; do
  git archive --format=tar --prefix=ps2-reforge-engine-955a125/ "$COMMIT" | gzip -n -9 > "$OUT/build$n.tar.gz"
done
sha256sum "$OUT/build1.tar.gz" "$OUT/build2.tar.gz"   # both lines must be identical
cp "$OUT/build1.tar.gz" "$OUT/ps2-reforge-engine-955a12562134.tar.gz"
```

`git archive` stamps entries with the commit time and `gzip -n` omits the file name and timestamp, so the output is a pure function of the commit, the prefix, the gzip implementation and the compression level. Tool versions used for the first build: git 2.56.1 (Windows), gzip 1.15.

Result of both builds on the first run:

| Item | Value |
| --- | --- |
| File | `ps2-reforge-engine-955a12562134.tar.gz` |
| Size | 1576484 bytes |
| SHA-256 (build 1) | `09c55b930f2e4913d13588c30be1201c35857322e62d5c12b618a30e1c99caa6` |
| SHA-256 (build 2) | `09c55b930f2e4913d13588c30be1201c35857322e62d5c12b618a30e1c99caa6` |

For information only: the hosting service's generated gzip archive of the commit is 1,582,490 bytes (SHA-256 `5920dc3b1b75dcc3b97309e6f1c6ab46b7dc2cb5ab5cb7e664cfbddf38edebfa`); the uncompressed `git archive --format=tar` is 5,806,080 bytes (SHA-256 `52e36b699a28b110aa2a0d4444ad09f7cb64a9e0e2a5488982b291bdc28ed432`). Neither is pinned.

A different gzip build can produce different bytes from the same tar. If a later machine gets another hash, the published asset stays the reference; never rebuild and replace it.

### 2.2 Tag, release and upload (orchestrator only)

Nothing here is run by a senior.

```sh
COMMIT=955a125621343c5dfbb08d3e9724fea4d6bfb299
git tag -a reforge-base-955a125 -m "Pinned base of the engine fork (955a125)" "$COMMIT"
git push origin refs/tags/reforge-base-955a125
gh release create reforge-base-955a125 --repo AlexGalhardo/ps2-reforge-engine \
  --verify-tag \
  --title "reforge-base-955a125" \
  --notes "Deterministic source snapshot of commit 955a125621343c5dfbb08d3e9724fea4d6bfb299. SHA-256 recorded in the project pin record." \
  "$OUT/ps2-reforge-engine-955a12562134.tar.gz"
```

### 2.3 Anonymous re-download check

Run without any credential, then compare with section 2.1.

```sh
URL=https://github.com/AlexGalhardo/ps2-reforge-engine/releases/download/reforge-base-955a125/ps2-reforge-engine-955a12562134.tar.gz
curl -fsSL "$URL" -o "$OUT/redownload.tar.gz"
stat -c %s "$OUT/redownload.tar.gz"             # expect 1576484
sha256sum "$OUT/redownload.tar.gz"              # expect the hash of 2.1
git rev-parse 'reforge-base-955a125^{commit}'   # expect 955a125621343c5dfbb08d3e9724fea4d6bfb299
```

Only after both numbers match are the URL, size and hash copied into `crates/reforgeon-engine/src/builtin_pin.toml` and this record. Published values:

| Item | Value |
| --- | --- |
| URL | `https://github.com/AlexGalhardo/ps2-reforge-engine/releases/download/reforge-base-955a125/ps2-reforge-engine-955a12562134.tar.gz` |
| Size | 1576484 bytes |
| SHA-256 | `09c55b930f2e4913d13588c30be1201c35857322e62d5c12b618a30e1c99caa6` |
| Published | 2026-11-28; annotated tag `reforge-base-955a125` on `955a125621343c5dfbb08d3e9724fea4d6bfb299`; anonymous re-download matched size and hash |
| Tar check | the gunzipped asset equals `git archive --format=tar --prefix=ps2-reforge-engine-955a125/ 955a125...` byte for byte (tar SHA-256 `e723da215a4bb7a420cc081ed17d7e49f97ad32afb7ebf8cfac6b3818092bdc3`) |

## 3. Backup bundle

An offline copy of the pinned history, so that the snapshot can be re-published if the fork or upstream disappears.

```sh
git bundle create "$OUT/ps2-reforge-engine-955a125.bundle" reforgeon/base
git bundle verify "$OUT/ps2-reforge-engine-955a125.bundle"   # must report: is okay
sha256sum "$OUT/ps2-reforge-engine-955a125.bundle"
```

First bundle: 3271785 bytes, SHA-256 `03cd70b9c4527caac3d6c9b64ba10b9dfdc23a32b80c1759fa83cf477cfc4c14`, `git bundle verify` reported a complete history. The bundle bytes depend on the repository state at creation time; its hash is a record of that copy, not a pin. It was taken from the `reforgeon/base` branch before the tag existed (the same commit). The bundle is kept by the maintainers and is not published.

Recovery: clone from the bundle, run section 2.1 on commit `955a125...`, and check that the SHA-256 equals the pin. If it differs, replace the pin through the update procedure of `docs/engine/upstream-sync.md`; never edit a pin in place.

## 4. Toolchain archives (nine)

Order matters: it is the order of the toolchain manifest hash. Stage `portable` archives are consumed by the engine's `scripts/portable.ps1`; stage `setup` archives by the fetch scripts that `scripts/setup.sh` runs. The adapter downloads and verifies all nine and seeds them under `engine/<commit12>/downloads/`, and checks the copies again right before each script that can use them starts (a plain file with the pinned size and SHA-256, otherwise the script is not started) and after the scripts (the hash, not only the size). A script that finds its copy missing or wrong downloads the archive from the URL of this table, which is why the check exists. **Passing the check does not prove that a script downloads nothing:** at the pinned commit a fetch script also downloads when it cannot hash its seeded copy or cannot copy it (a full disk, for example; `scripts/fetch_lib.sh`), and `portable.ps1` downloads when the copy it made in its own folder has the wrong hash. What the tools they start do on the network is not examined, and a change of a copy between the check and the script is not prevented.

| Order | Name | Stage | File | Size (bytes) | SHA-256 | URL |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `llvm-mingw` | portable | `llvm-mingw-20260908-ucrt-x86_64.zip` | 190677197 | `1bcf74d06b724aeecaa6412ca85f5b26fb1da770e7cdcefa9263c9c5c3ad34b6` | `https://github.com/mstorsjo/llvm-mingw/releases/download/20260908/llvm-mingw-20260908-ucrt-x86_64.zip` |
| 2 | `cmake` | portable | `cmake-4.4.4-windows-x86_64.zip` | 54400562 | `bace36e94b31c68ab6fa295f26dfa11219e0701cf7c94b0284a7d1cb13dac536` | `https://github.com/Kitware/CMake/releases/download/v4.4.4/cmake-4.4.4-windows-x86_64.zip` |
| 3 | `ninja` | portable | `ninja-win.zip` | 291570 | `07fc8261b42b20e71d1720b39068c2e14ffcee6396b76fb7a795fb460b78dc65` | `https://github.com/ninja-build/ninja/releases/download/v1.13.2/ninja-win.zip` |
| 4 | `python` | portable | `python-3.13.16-embed-amd64.zip` | 11439094 | `97dae5274cc54867065e8d5a3226e48c35017ed332a0fdb0e27d5b5821961297` | `https://www.python.org/ftp/python/3.13.16/python-3.13.16-embed-amd64.zip` |
| 5 | `mingit` | portable | `MinGit-2.56.0.2-64-bit.zip` | 39806486 | `da35e72aa21c005a5a0d298cfbae110bc1609a815730ea0dde84b01a1b3cd3be` | `https://github.com/git-for-windows/git/releases/download/v2.56.0.windows.2/MinGit-2.56.0.2-64-bit.zip` |
| 6 | `busybox` | portable | `busybox-w64u-FRP-6075-g169694ebd.exe` | 675840 | `6e263d154d8548d1eb936f65d1d8312c80df31c45974e48d6335e4dcc0f4f34c` | `https://frippery.org/files/busybox/busybox-w64u-FRP-6075-g169694ebd.exe` |
| 7 | `wgpu-native` | setup | `wgpu-windows-x86_64-gnu-release.zip` | 15532029 | `d471e3614733c1d4ddd61bfd19868356477d0d37bf531bf8c6cb64a7f579bd2a` | `https://github.com/gfx-rs/wgpu-native/releases/download/v29.0.1.1/wgpu-windows-x86_64-gnu-release.zip` |
| 8 | `sdl2` | setup | `SDL2-devel-2.32.10-mingw.zip` | 14260563 | `f15cff5fca62ec9381a016ef1d42a95c638cd72d2f226ba5781c76fe43dbd1ac` | `https://github.com/libsdl-org/SDL/releases/download/release-2.32.10/SDL2-devel-2.32.10-mingw.zip` |
| 9 | `dxc` | setup | `dxc_2026_09_29.zip` | 32287592 | `ad31b1fc8443175d204f77a611fdb3ef2ec42759bdc2f1167368de24a4a7e7f1` | `https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.9.2609/dxc_2026_09_29.zip` |

The values of rows 1 to 6 are the data lines of `scripts/portable.ps1` at the pinned commit; rows 7 to 9 are the pins in `scripts/fetch_wgpu.sh`, `scripts/fetch_sdl2.sh` and `scripts/fetch_dxc.sh` (the sizes and the archive file names come from the first build). The drift test (`TASK-294`) compares them with copies of those data lines.

### 4.1 Vendor cross-checks

Recorded during the first real build (2026-11-28):

| Archives | Check | Result |
| --- | --- | --- |
| All nine | SHA-256 recomputed locally against the script pin | match |
| 1, 2, 3, 5, 7, 8, 9 | digest published by the hosting service for the release asset | match |
| 2 (CMake) | publisher's checksum file | match |
| 4 (Python), 6 (BusyBox) | no vendor-published SHA-256 exists | only the project pin vouches for them (residual risk, reviewed in `TASK-305`) |
| 4 (Python) | publisher's detached signature or provenance file | not checked in this task; to be checked and recorded by whoever repeats the cross-check |

A reader repeating the check downloads each URL to a scratch directory, runs `sha256sum`, and compares with the table and with the vendor page. Any difference is a stop condition, not something to patch.

## 5. Toolchain manifest hash

`EnginePin::toolchain_manifest_sha256()` is the SHA-256 of the canonical JSON of the archive list: one object `{"windows":[...]}`, each archive written as `{"file":...,"name":...,"sha256":...,"size_bytes":N}` (keys sorted, no whitespace, strings JSON-escaped), archives in the order of section 4. The `stage` and `url` fields are not part of it.

| Archives | Manifest SHA-256 |
| --- | --- |
| First six only (reference) | `41c9ad02c0a3aa96f6707839ba908fc162b2fa3031cec1279c32d9fbe5f85670` |
| All nine (the pin value) | `7b39ec1dc6b19b1d6b1ac801cfbe5e20ac26232bcafa91b84b055855c5161f8e` |

Both values were recomputed on 2026-11-28 with the shell procedure below (independent of the Rust implementation).

### 5.1 Recomputation procedure

Write the nine rows to `tc.txt` as `name|file|sha256|size` lines in the order of section 4 (the first line is `llvm-mingw|llvm-mingw-20260908-ucrt-x86_64.zip|1bcf74d0...34b6|190677197`, and so on), then:

```sh
head -n 9 tc.txt | awk -F'|' 'BEGIN{printf "{\"windows\":["} {if(NR>1)printf ","; printf "{\"file\":\"%s\",\"name\":\"%s\",\"sha256\":\"%s\",\"size_bytes\":%s}",$2,$1,$3,$4} END{printf "]}"}' | sha256sum
```

Expected output starts with `7b39ec1dc6b19b1d`. With `head -n 6` it starts with `41c9ad02c0a3aa96`. The Rust test of `TASK-293` performs the same computation with its own writer and compares it with the pin.

## 6. Local smoke aggregates

Real `prepare`, `verify` and an offline repeat (`TASK-306`), and the synthetic build (`TASK-307`, `docs/engine/smoke-without-disc.md`). Aggregates only: durations, byte counts, exit codes. Run on 2026-11-28 on Windows 11 x86-64 with the debug build of `reforgeon`, a fresh data directory 116 characters long (a path of that length worked; the engine tree has deep paths), the network enabled for the first run only. Durations vary by machine.

| Step | Exit code | Duration | Result |
| --- | --- | --- | --- |
| `reforgeon config set engine.commit 955a125621343c5dfbb08d3e9724fea4d6bfb299` | 0 | 7 s | Needed once at the time of this run; since EPIC-025 TASK-471 the default of `engine.commit` is this commit |
| `reforgeon engine status` before | 0 | under 1 s | `not-prepared` |
| `reforgeon engine prepare` | 0 | 379 s | `prepared`, `tools_ok true`; 10 verified downloads (snapshot 1,576,484 bytes and the nine archives); the portable script log is 2,898 bytes and the set-up script log 3,778 bytes |
| `reforgeon --json engine verify` | 0 | 19 s of job time (36 s with start-up) | 336 items, 0 mismatches; 9 `archive:` and 9 `marker:` items among them, each `ok` |
| `reforgeon engine status` after | 0 | under 1 s | `prepared`, `tools_ok true`, toolchain manifest hash `7b39ec1dc6b19b1d6b1ac801cfbe5e20ac26232bcafa91b84b055855c5161f8e` |
| `reforgeon --offline engine prepare` | 0 | 15 s | Already prepared and verified; no network access was needed |

Disk after the first run: the engine folder holds about 1.75 GB and the download cache about 0.4 GB. Besides the data directory only the `reforgeon` binary's own build outputs were written. One folder, `Microsoft/Windows/PowerShell/ModuleAnalysisCache`, appears in the engine root: Windows PowerShell writes it there because the child environment has no profile folder. It is inside the engine folder and is not part of the verified tree.

Synthetic build (`TASK-307`): translate 1 s, configure 6 s, build 30 s (88 steps), run 120 frames 10 s, all exit 0; the run ended with `[ee] halted: frame limit reached`.
