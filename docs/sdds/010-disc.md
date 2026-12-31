# SDD-010: Disc image reading and identification (`reforgeon-disc`)

## Summary

- Status: Proposed. Nothing in this document is implemented; every interface is planned.
- `reforgeon-disc` is the only crate that opens a user's disc image. It reads ISO and CHD images, parses ISO9660 and `SYSTEM.CNF`, derives the `GameId`, and computes the streaming SHA-256 of the image file.
- The crate is `#![forbid(unsafe_code)]`, opens every image read-only, and treats every byte of an image as hostile: all sizes, offsets, counts and depths are bounded before use.
- It can also copy an image, byte for byte, into a private location (ISO) or decode it into a plain ISO (CHD). The removed engine adapter used this; since 2026-12-22 a build and a run only read the user's image.
- Shared names (`GameId`, `EngineRef`, error-code registry, exit codes) are defined in [SDD-000](000-shared-definitions.md); this document does not redefine them.
- Requirement areas covered: FR-IMPORT, FR-LIB (identity part), FR-COMPAT (levels C1), FR-CLI (`identify`), NFR-SEC, NFR-PERF, NFR-PRIV.

## 1. Purpose and scope

### 1.1 Purpose

Turn a file chosen by the user into a verified statement of fact: what format it is, which PlayStation 2 title it holds (serial, region, disc version, boot executable), and a content hash that identifies the exact dump. This is the evidence for compatibility level C1 (disc identified). Identity is derived from disc content, never from the file name.

### 1.2 In scope

- Image containers: plain ISO (2048-byte sectors) and CHD (through the `chd` crate).
- ISO9660 primary volume descriptor, directory records, file extents, lookups by path.
- `SYSTEM.CNF` parsing (`BOOT2`, `VER`, `VMODE`), boot executable location, serial and region derivation.
- Streaming SHA-256 of the image file with progress and cancellation.
- Reading small files from the disc into memory (`SYSTEM.CNF`, the boot executable, IOP module files) under size caps.
- Exporting the logical content as a plain ISO file (copy or CHD decode) with the same streaming hash.
- Limits and defences against malformed or malicious images; the read-only guarantee.

### 1.3 Out of scope

- Raw 2352-byte sector dumps (BIN/CUE), archives (ZIP, 7z), other container formats: reported as unsupported (see section 6). The engine's own scripts accept more formats; this project does not forward them (decision recorded in [SDD-030](030-engine-adapter.md)).
- UDF and Joliet. PlayStation 2 discs are ISO9660 with a UDF bridge; only the ISO9660 structures are read.
- Extracting the whole disc, listing the disc for display, or storing any file listing. The crate offers lookups and directory reads for the analysis stage only; nothing persists a listing.
- Writing, repairing or converting images in place. The crate never writes next to the source.
- Copy-protection or decryption handling: none is needed for the formats above.

## 2. Requirements covered

Areas are cited, not numbers; numbers are assigned in the requirements document.

| Area | Obligation placed on this crate |
| --- | --- |
| FR-IMPORT | Accept ISO and CHD; identify the title; reject non-PS2 discs and unsupported formats with stable codes and exit codes 10, 11, 12 |
| FR-LIB | Provide `GameId`, `disc_version`, region, image hash and size for the library entry |
| FR-COMPAT | Produce the C1 evidence record (`identity.json`) |
| FR-CLI | Back `reforgeon identify` (see [SDD-050](050-cli.md)) |
| NFR-SEC | Never modify the image; bounded parsing; no panics on hostile input; no `unsafe` |
| NFR-PRIV | No file listings, no disc content, and no paths outside the identity record leave the crate |
| NFR-PERF | Identification without hashing in milliseconds; hashing at storage speed |

## 3. Design overview

```text
path --> open (read-only) --> sniff magic --+--> IsoSource ----------+
                                            |                       +--> SectorSource (2048-byte logical sectors)
                                            +--> ChdSource (chd) ---+
SectorSource --> Iso9660 (PVD, directories, extents) --> SYSTEM.CNF --> DiscIdentity
image file bytes --> streaming SHA-256 --> Sha256Digest (independent pass, same open handle policy)
```

The format is chosen by content (magic bytes), never by extension. A file named `.iso` that holds a CHD is read as a CHD; the extension is only a hint for error messages.

Layering: `reforgeon-disc` depends on no other workspace crate. Cancellation and progress use standard-library primitives only (`&AtomicBool` and `&mut dyn FnMut(u64, u64)`), so no shared helper crate is needed.

Candidate dependencies (all from the project allow-list; each addition is subject to the project's dependency review): `sha2` (hashing), `chd` (CHD container, pure Rust per [rust-ecosystem.md](../research/rust-ecosystem.md)), `thiserror` (error type), `serde` and `serde_json` (identity record serialisation).

An own ISO9660 parser is used because the published ISO9660 crates are unmaintained (same research note).

## 4. Public interface (planned)

```rust
// planned: reforgeon-disc public API (names of shared types follow SDD-000)

pub enum ImageFormat { Iso, Chd }

pub struct DiscLimits {
    pub max_logical_bytes: u64,        // 16 GiB
    pub max_dir_depth: u8,             // 32
    pub max_dir_extent_bytes: u32,     // 4 MiB
    pub max_entries_per_dir: u32,      // 32_768
    pub max_entries_visited: u32,      // 250_000 per open image
    pub max_volume_descriptors: u8,    // 32
    pub max_system_cnf_bytes: u32,     // 16 KiB
    pub max_read_file_bytes: u64,      // 128 MiB default for read_file
    pub max_chd_hunk_bytes: u32,       // 8 MiB
    pub chd_cache_bytes: u64,          // 64 MiB
}

impl Default for DiscLimits { /* values above, "initial, to be tuned" */ }

pub struct DiscImage { /* opaque */ }

impl DiscImage {
    /// Opens read-only. Never creates, truncates, renames or locks for write.
    pub fn open(path: &Path, limits: &DiscLimits) -> Result<DiscImage, DiscError>;

    pub fn format(&self) -> ImageFormat;
    pub fn file_size(&self) -> u64;              // size of the image file on disk
    pub fn logical_sectors(&self) -> u64;        // 2048-byte sectors visible to ISO9660

    /// Parses SYSTEM.CNF and derives the identity. No hashing.
    pub fn identify(&self) -> Result<DiscIdentity, DiscError>;

    pub fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>, DiscError>;
    pub fn read_file(&self, path: &str, max_len: u64) -> Result<Vec<u8>, DiscError>;

    /// SHA-256 of the image file bytes (for CHD: of the CHD file).
    pub fn hash(
        &self,
        progress: &mut dyn FnMut(u64 /*done*/, u64 /*total*/),
        cancel: &AtomicBool,
    ) -> Result<Sha256Digest, DiscError>;

    /// Writes the logical disc as a plain ISO to `out`, hashing the written bytes.
    pub fn export_iso(
        &self,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64),
        cancel: &AtomicBool,
    ) -> Result<ExportReport, DiscError>;
}

pub struct DiscIdentity {
    pub game_id: Option<GameId>,     // None when the boot file name is not a recognisable serial
    pub serial_raw: String,          // as written on the disc, e.g. "SCUS_974.81"
    pub region: Region,              // NtscU, NtscJ, Pal, Korea, Asia, Unknown
    pub disc_version: Option<String>,// SYSTEM.CNF VER
    pub video_mode: Option<String>,  // SYSTEM.CNF VMODE
    pub boot_executable: BootExecutable, // name, size, extent (no path outside the disc)
    pub volume_id: String,           // <= 32 printable ASCII characters
    pub media: Media,                // Cd, Dvd, Unknown (heuristic on sector count)
}

pub struct ExportReport { pub bytes_written: u64, pub sha256: Sha256Digest }

pub fn parse_system_cnf(bytes: &[u8]) -> Result<SystemCnf, DiscError>;   // pure, fuzzable
pub fn serial_to_game_id(boot_name: &str) -> Option<GameId>;               // pure
```

`DiscImage` is `Send` but not `Sync`; one image object serves one job.

## 5. Data structures and file formats

### 5.1 Image detection

| Test (in order) | Result |
| --- | --- |
| First 8 bytes equal `MComprHD` | CHD; header parsed by the `chd` crate; versions and features outside what the crate supports map to RF-DISC-010 |
| Bytes at offset 0x8001 (sector 16, bytes 1 to 5) equal `CD001` | Plain ISO, 2048-byte sectors |
| Bytes at offset 16 x 2352 + 17 or + 25 equal `CD001` (sync pattern `00 FF x10 00` at offset 0) | Raw sector dump: RF-DISC-010 unsupported, with a message that names the format |
| Anything else | RF-DISC-002 (no ISO9660 structure) |

An ISO file whose size is not a multiple of 2048 is tolerated only if the missing tail does not hold any extent that is read; a read past the end yields RF-DISC-005 (truncated).

### 5.2 CHD

- Only CHD files with no parent are supported. A file that declares a parent is RF-DISC-010.
- DVD-style CHDs (hunks hold whole 2048-byte sectors) and CD-style CHDs (2352 bytes of sector data plus 96 bytes of subcode per frame, described by track metadata) are both planned. For CD frames the data area is cut out of each frame (offset 16 for mode 1, offset 24 for mode 2 form 1). Exact metadata handling is confirmed against the crate API and synthetic fixtures before implementation (open question O-1).
- Per-hunk checksums are verified when the crate exposes them.
- Hunk size is bounded by `max_chd_hunk_bytes`; total logical size by `max_logical_bytes`; both are checked against the header before any hunk is decoded.
- A small least-recently-used hunk cache bounded by `chd_cache_bytes` serves random sector reads.

### 5.3 ISO9660

Structures read (little-endian halves of both-endian fields are authoritative only if the big-endian half agrees; a mismatch is RF-DISC-003):

| Structure | Fields used |
| --- | --- |
| Volume descriptor sequence from sector 16 | Type byte, `CD001`, version 1; scan at most `max_volume_descriptors`; stop at type 255; type 1 is the primary descriptor |
| Primary volume descriptor | Volume identifier, volume space size, logical block size (shall be 2048), root directory record |
| Directory record | Length, extent location, data length, flags (directory bit), name length, name |

Rules: a record never crosses a sector boundary; a zero length byte pads to the next sector; names are compared case-insensitively after removing the `;version` suffix; names containing `/`, `\`, NUL or control characters, and the self and parent entries, are not returned as children.

### 5.4 `SYSTEM.CNF`

Real files look like this (shown with a fictional serial):

```text
BOOT2 = cdrom0:\SLUS_000.00;1
VER = 1.00
VMODE = NTSC
```

Parsing rules (the same tolerance as the engine's own reader, so that an image accepted here is not rejected midway by the engine):

- Line endings CRLF, LF or CR; optional UTF-8 byte-order mark; spaces and tabs around `=`; keys case-insensitive.
- `BOOT2` present: PlayStation 2 disc. Only `BOOT` present: PlayStation (1) disc, RF-DISC-021. Neither: RF-DISC-022.
- Boot name derivation: remove the `cdrom0:` prefix, leading `\` or `/`, and the `;1` suffix. A name that contains `*`, `?`, `[`, `/` or `\` after that is not a program in the disc's top folder: RF-DISC-022.
- Size cap `max_system_cnf_bytes`; at most 64 lines; lines over 1,024 bytes are rejected.

### 5.5 Identity derivation

- `serial_to_game_id`: uppercase the boot name; accept `^[A-Z]{4}[_-]?[0-9]{3}\.?[0-9]{2}$`; the canonical form is `PPPP-DDDDD` (for example `SLUS_216.72` becomes `SLUS-21672`). Anything else yields `None` (RF-DISC-024 where a `GameId` is mandatory).
- Region from the four-letter prefix, from a small static table (U.S. prefixes to NTSC-U, European to PAL, Japanese to NTSC-J, plus Korea and Asia); an unknown prefix yields `Unknown`. The table is data, not per-game logic, and is reviewed in the implementation task.
- `media`: `Cd` when the logical size is at most 360,000 sectors and the container is CD-style, otherwise `Dvd` for larger; `Unknown` when neither applies. Informational only.
- A human-readable title is not on the disc (the standard disc carries no title record). The library uses the serial as the default title; the user may rename it ([SDD-040](040-core.md)).

### 5.6 `identity.json` (written by core, content produced here)

Path: `games/<GameId>/identity.json`. Metadata only: no file listing, no disc hash other than the image hash, no host paths.

```json
{
  "schema_version": 1,
  "game_id": "SCUS-97481",
  "serial_raw": "SCUS_974.81",
  "region": "ntsc-u",
  "disc_version": "1.00",
  "video_mode": "NTSC",
  "volume_id": "EXAMPLE_VOLUME",
  "media": "dvd",
  "boot_executable": { "name": "SCUS_974.81", "size_bytes": 4194304 },
  "image": { "format": "iso", "size_bytes": 4700000000, "sha256": "<64 hex digits>" },
  "identified_at": "2026-11-28T12:00:00Z",
  "reforge_version": "0.1.0"
}
```

Values are illustrative. The image path is stored in the library entry, not here, so that identity records can be exported without leaking host paths.

## 6. Algorithms

### 6.1 Opening and identifying

1. Open the file with read-only options. On Windows, additionally request a sharing mode that denies concurrent writers for the lifetime of the object where the platform allows it (`share_mode` in the standard library's Windows extension); a failure to obtain it falls back to the default mode with a warning event.
2. Read the first sector and sector 16; detect the format (section 5.1); build the `SectorSource`.
3. Scan volume descriptors; parse the primary descriptor; validate block size, volume size against `max_logical_bytes`, and the root record.
4. Look up `SYSTEM.CNF` in the root directory only (no recursion), read it under the size cap, parse it.
5. Derive the boot name; look it up in the root directory; check that its extent lies inside the image.
6. Build `DiscIdentity`.

Typical cost: a few dozen sector reads (milliseconds), independent of image size.

### 6.2 Directory walking with bounds

Every directory read is checked against: extent inside the image, data length at most `max_dir_extent_bytes`, running entry count under `max_entries_per_dir` and the per-image `max_entries_visited`, depth under `max_dir_depth`. A set of visited extents rejects cycles (a directory whose extent equals one of its ancestors). Path lookups compare one component at a time and never build host paths from disc names.

### 6.3 Streaming hash

A 4 MiB buffer is filled by sequential reads and fed to `sha2`. Between buffers the loop checks the cancellation flag and calls the progress closure (at most every 100 ms). Planned refinement: one reader thread and one hashing thread connected by a bounded channel of two buffers, so that storage and CPU overlap. The expected bottleneck is storage; throughput is to be measured (open question O-4).

### 6.4 Export to a private ISO

For ISO inputs: copy bytes sequentially into `out`, hashing the written bytes; after the copy, compare the number of bytes written with the size recorded at open time and compare the source's size and modification time before and after; any difference is RF-DISC-006 (image changed while reading). For CHD inputs: decode hunks in order and write the logical 2048-byte sectors, so the engine receives a plain ISO. The caller (core) chooses the destination; the crate never picks paths.

## 7. Error handling

Stable codes and their exit codes are registered in SDD-000 section 8.1, which wins over the numbering this document used before implementation (EPIC-002 decision D-1). The crate raises them as follows; cancellation has no code.

| Code | Raised when |
| --- | --- |
| RF-DISC-001 | The file cannot be opened or read; image changed while being read; any I/O error that is not a hash read |
| RF-DISC-002 | Neither CHD magic nor `CD001` at sector 16; raw sector dump; archive; CHD with a parent, an unsupported version or an unsupported codec |
| RF-DISC-003 | `CD001` found but no primary volume descriptor; `SYSTEM.CNF` missing; only `BOOT` without `BOOT2`; boot executable not found in the root directory |
| RF-DISC-004 | Both-endian mismatch, block size other than 2048, record overflowing its sector, directory cycle, extent beyond the end of the image, truncated image |
| RF-DISC-005 | CHD decoding failed or the CHD header or map is impossible (checked before the `chd` crate allocates anything) |
| RF-DISC-006 | `SYSTEM.CNF` found but the boot name yields no valid serial, or the name has wildcard or path characters |
| RF-DISC-007 | Any `DiscLimits` bound exceeded (depth, entries, directory size, image or logical size, hunk size, file read cap, `SYSTEM.CNF` size) |
| RF-DISC-008 | A read error occurred while streaming the hash |

Directory records named `.`, `..`, or containing `:`, `/` or `\` are not returned as entries, and neither are Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `CLOCK$`, `COM` and `LPT` followed by `0` to `9`, `¹`, `²` or `³`; the same list as the engine's archive member check, kept in step by a parity test in each crate; compared case-insensitively on the stem before the first dot with trailing dots and spaces removed), on every platform. Such a file is also not reachable through `read_file` or as a boot executable, because lookup goes through the same listing (TD-017). `DirEntry` names are never safe as host path components.

As implemented (TD-017): `DiscImage::open` first lowers every byte-size field of `DiscLimits` to a hard ceiling (`reforgeon_disc::ceiling`: logical size 1 TiB, directory extent 64 MiB, `SYSTEM.CNF` 1 MiB, file read 4 GiB, CHD hunk 64 MiB, CHD cache 4 GiB) through `DiscLimits::clamped()`, so no caller-supplied limit reaches the CHD pre-parse or the `chd` crate unbounded; the defaults are below every ceiling and unchanged.

`DiscError` carries the code, a short message without host paths, and the byte offset of the failing structure when known. Panics are bugs: the crate is written without indexing that can panic on untrusted input (checked slicing helpers, `get(..)`), arithmetic uses checked or saturating operations, and release builds enable overflow checks ([security.md](../research/security.md), section 1).

## 8. Security considerations

- **Read-only guarantee.** The only way to obtain an image handle is `DiscImage::open`, which uses read-only open options. No function in the crate accepts a path for writing; `export_iso` writes to a caller-supplied `Write`. No temporary file is created next to the source. Tests assert that content, size and modification time of the source are unchanged after every public operation. Operating-system access-time updates are outside the crate's control.
- **Hostile structure.** All defences in section 6.2, plus: allocation sizes derive from validated, capped values only; a lookup that would read more than `max_read_file_bytes` fails before allocating; the number of directory sectors read per lookup is bounded.
- **Decompression bombs (CHD).** Hunk size, total logical size and cache size are capped before decoding; the decoder output per hunk equals the header's hunk size and is never larger.
- **Path traversal.** Disc names are data. They are never joined to host paths. Names with separators or control characters are not returned.
- **Information minimisation.** `identity.json` carries the boot file name and size, nothing else from the file system. The volume identifier is limited to 32 printable ASCII characters. No disassembly, no listing.
- **Concurrent modification.** Hash and export detect size or modification-time changes (best effort) and fail instead of producing a mixed result.

Fuzzing targets (coverage-guided fuzzing is a project tool decision, see [testing.md](../research/testing.md)): `parse_system_cnf`, the volume descriptor parser, the directory record parser, the CHD header path.

## 9. Performance considerations

- Identification is independent of image size. Hashing time is bounded by storage and SHA-256 throughput; an 8 GB image is expected to take tens of seconds on a fast SSD (to be measured, not promised).
- Memory: at most the 4 MiB hash buffers, the CHD cache (default 64 MiB), and files read into memory under the cap. The boot executable (2 to 9 MB in the local analyses cited in [reverse-engineering.md](../research/reverse-engineering.md)) is read whole.
- CHD random access cost is dominated by decompression; sequential export decodes each hunk once. CHD-to-ISO speed against the engine's own native unpacker is an open question (O-2).
- A hash cache keyed on (size, modification time) is kept by core ([SDD-040](040-core.md)) so that unchanged images are not re-hashed on every start.

## 10. Test strategy

All fixtures are synthetic and generated inside the tests (feature-gated `test-support` module exposing builders to other crates' tests); no retail data and no BIOS ever enter the repository or CI ([testing.md](../research/testing.md), section 6).

| Fixture builder | Produces |
| --- | --- |
| `IsoBuilder` | A valid ISO9660 image: primary descriptor, root directory, `SYSTEM.CNF`, a boot file of deterministic pseudo-random bytes or a synthetic ELF from [SDD-020](020-analysis.md); sizes from tens of kilobytes; sparse files for size-cap tests |
| `IsoBuilder::corrupt(kind)` | Mutations: both-endian mismatch, block size 4096, missing terminator, directory loop, extent beyond end, zero-length record storms, 10^6 entries, name with separators, truncated tail |
| `SystemCnfCases` | CRLF, LF, CR, BOM, tabs, lowercase keys, `BOOT` instead of `BOOT2`, wildcard in boot name, very long lines, binary garbage |
| `ChdWriter` (test only) | A minimal version 5 CHD with uncompressed hunks wrapping an `IsoBuilder` image, plus corrupt variants (bad hunk size, bad checksum, parent set) |

Test layers:

- Unit and property tests: `serial_to_game_id` over generated names; parser round trips (builder output parses back to its inputs); totality (no input panics).
- Differential check: the same synthetic image is parsed by this crate and by a trusted external tool run once by maintainers (`chdman`, `7z`) during fixture creation only; the resulting small compressed CHD fixtures are synthetic data and redistributable.
- Limits tests: each limit in `DiscLimits` has a test that sits exactly at the limit (passes) and one above (fails with RF-DISC-004).
- Read-only test: record size, modification time and content hash of the source before and after every public call, including failed calls.
- Cancellation test: cancel mid-hash and mid-export; the call returns RF-DISC-030 within one buffer.
- Fuzz smoke job in CI with a time budget; seeds from the builder output.
- Miri is not applicable here (no `unsafe`); it is reserved for crates that need it.

## 11. Open questions

| Id | Question | Why it matters |
| --- | --- | --- |
| O-1 | Exact CHD metadata handling for CD-style images through the `chd` crate API, and which codecs the crate supports at the pinned version | Determines which CHD files are accepted at M1 |
| O-2 | Is CHD-to-ISO export in Rust fast enough compared with the engine's native unpacker? | Decides whether the adapter converts or lets the engine unpack |
| O-3 | Should a boot name that does not match the serial pattern be accepted with a derived `GameId` (for example from the volume identifier), or stay `game_id: null`? | Homebrew and unusual discs; affects library admission |
| O-4 | Measured hashing throughput and whether the two-thread pipeline is worth its complexity | Performance budget for import |
| O-5 | Behaviour for dual-layer images whose ISO9660 volume size is smaller than the image (tolerated up to the file size in this draft) | Possible false acceptance of extents outside the declared volume |
| O-6 | Region table contents and source (public documentation) | Must be reviewed before implementation |
