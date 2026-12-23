//! The error registry of SDD-000 section 8.1 with exit codes (section 6.3).

/// One registered error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorInfo {
	/// Stable code, `RF-<AREA>-NNN`.
	pub code: &'static str,
	/// What the code means.
	pub meaning: &'static str,
	/// Process exit code the command line reports for it.
	pub exit_code: i32,
}

const fn info(code: &'static str, meaning: &'static str, exit_code: i32) -> ErrorInfo {
	ErrorInfo {
		code,
		meaning,
		exit_code,
	}
}

/// Every code of SDD-000 section 8.1.
pub const ERROR_TABLE: &[ErrorInfo] = &[
	info("RF-DISC-001", "Image cannot be opened or read", 10),
	info(
		"RF-DISC-002",
		"Image format not supported (neither ISO nor CHD, or an unsupported CHD codec)",
		11,
	),
	info(
		"RF-DISC-003",
		"Image has no ISO 9660 volume or no SYSTEM.CNF: not a PS2 disc",
		12,
	),
	info(
		"RF-DISC-004",
		"ISO 9660 structure malformed (bad descriptor, extent out of range, directory loop)",
		10,
	),
	info(
		"RF-DISC-005",
		"CHD decoding failed (corrupt hunk, parent file missing, checksum mismatch)",
		10,
	),
	info(
		"RF-DISC-006",
		"SYSTEM.CNF found but the boot entry does not yield a valid serial",
		12,
	),
	info(
		"RF-DISC-007",
		"Image exceeds the configured size or hunk limits (resource-exhaustion guard)",
		10,
	),
	info(
		"RF-DISC-008",
		"Image hash could not be computed (read error during streaming)",
		10,
	),
	info("RF-ELF-001", "Boot executable is not a valid ELF", 10),
	info(
		"RF-ELF-002",
		"ELF class, endianness or machine is not MIPS R5900 little-endian",
		10,
	),
	info(
		"RF-ELF-003",
		"ELF header or program header table is truncated",
		10,
	),
	info(
		"RF-ELF-004",
		"A segment or section lies outside the file or overlaps illegally",
		10,
	),
	info(
		"RF-ELF-005",
		"IOP module list could not be read (module directory missing or malformed)",
		10,
	),
	info("RF-ENGINE-004", "The game build failed", 21),
	info(
		"RF-ENGINE-005",
		"The build output could not be read (build manifest missing or malformed)",
		21,
	),
	info(
		"RF-ENGINE-006",
		"The built game exited abnormally or could not be started",
		22,
	),
	info(
		"RF-ENGINE-010",
		"The game player (reforgeon-player) is missing",
		20,
	),
	info("RF-LIB-001", "Game not found in the library", 1),
	info(
		"RF-LIB-002",
		"Game already in the library (same GameId and image hash)",
		1,
	),
	info(
		"RF-LIB-003",
		"A stored file has a schema_version newer than this application supports, or is corrupt",
		1,
	),
	info(
		"RF-LIB-004",
		"Build not found, or no successful build to run",
		22,
	),
	info("RF-LIB-005", "Job not found", 1),
	info(
		"RF-LIB-006",
		"Invalid state transition or a conflicting job already runs for the game",
		1,
	),
	info(
		"RF-LIB-007",
		"Image hash differs from the one recorded for the game (image changed on disk)",
		1,
	),
	info(
		"RF-LIB-008",
		"The library entry has no recorded image (for example after an index rebuild); add the image again",
		10,
	),
	info(
		"RF-SAVE-001",
		"Save file or backup not found (no card to back up, unknown name, unknown backup identifier)",
		1,
	),
	info(
		"RF-SAVE-002",
		"Export destination exists and overwriting was not confirmed",
		1,
	),
	info(
		"RF-SAVE-003",
		"A backup does not match its manifest (a listed file is missing, or its size or SHA-256 differs)",
		1,
	),
	info("RF-CFG-001", "Unknown configuration key", 2),
	info("RF-CFG-002", "Invalid value for a configuration key", 2),
	info(
		"RF-CFG-003",
		"config.toml or settings.toml cannot be parsed",
		1,
	),
	info(
		"RF-CFG-004",
		"Invalid command-line usage (conflicting or missing flags or arguments)",
		2,
	),
	info("RF-IO-001", "Generic I/O error", 30),
	info("RF-IO-002", "Permission denied", 30),
	info("RF-IO-003", "No space left on device", 30),
	info(
		"RF-IO-004",
		"A path escapes the data directory (path traversal or symlink out of the tree)",
		30,
	),
	info("RF-IO-005", "Atomic write of a data file failed", 30),
	info(
		"RF-IO-006",
		"Data directory missing and cannot be created, or not writable",
		30,
	),
	info(
		"RF-IO-007",
		"A save or memory-card file failed validation (not a regular file, a link or special file, over the size cap, empty on import, or a size the card policy does not accept)",
		30,
	),
	info(
		"RF-NET-001",
		"The operation needs the network but it is disabled (--offline, REFORGEON_OFFLINE or configuration)",
		50,
	),
	info(
		"RF-NET-002",
		"Network request failed (DNS, connection, timeout, HTTP error)",
		1,
	),
	info(
		"RF-NET-003",
		"Server certificate or TLS validation failed",
		1,
	),
	info(
		"RF-PATCH-001",
		"A patch file was rejected by validation (size, line count, line length, encoding, control character, empty file); the detail names the file and the first offending line",
		1,
	),
	info(
		"RF-PATCH-002",
		"Patch not found in the game's patch store",
		1,
	),
	info(
		"RF-PATCH-003",
		"A patch with that name already exists in the index or as a file in the patch directory (registered or not), or its name collides with either when case is ignored, or a per-game limit is reached",
		1,
	),
	info(
		"RF-PATCH-004",
		"No patch provider is available in this build",
		1,
	),
	info(
		"RF-PATCH-005",
		"The export destination already exists or cannot be created without overwriting",
		1,
	),
	info(
		"RF-PATCH-006",
		"The patch cannot be enabled because it is incompatible with the game, changed on disk, or missing",
		1,
	),
];

/// Exit code for a cancelled job (SDD-000 section 6.3).
pub const EXIT_CANCELLED: i32 = 40;

/// Looks up a code in [`ERROR_TABLE`].
#[must_use]
pub fn lookup(code: &str) -> Option<&'static ErrorInfo> {
	ERROR_TABLE.iter().find(|e| e.code == code)
}

/// The exit code registered for `code`, or `None` when the code is unknown.
#[must_use]
pub fn exit_code_for(code: &str) -> Option<i32> {
	lookup(code).map(|e| e.exit_code)
}
