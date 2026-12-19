//! Application logic shared by the command-line and graphical front ends.

mod adapters;
mod analyze;
mod atomic;
mod build;
mod bus;
mod compat;
mod core;
mod core_patches;
mod core_report;
mod core_scan;
pub mod data_dir;
mod doctor;
mod engine_service;
pub mod env_fallback;
mod error;
mod events;
mod identify;
mod ids;
mod layout;
mod library;
mod locks;
// Public only for the tests of `tests/output_*.rs`; the contract is what is re-exported below.
#[doc(hidden)]
pub mod output;
pub mod overlay_events;
mod patches;
mod process;
mod records;
mod recovery;
mod report;
mod run;
pub mod runtime_settings;
mod saves;
mod scan;
mod scheduler;
mod schema;
mod settings;
mod simple;
mod state;
mod table;
mod time;
mod user_path;

#[cfg(test)]
#[path = "../tests/support/links.rs"]
#[allow(dead_code, reason = "shared with the integration tests")]
mod test_links;

pub use adapters::{from_disc, from_elf, from_engine};
pub use analyze::GameRef;
pub use atomic::{
	FileOps, RealFileOps, STALE_TEMP_AGE, cleanup_stale_temps, write_atomic, write_atomic_with,
};
pub use build::{BuildManifest, ManifestEngine, ManifestStage};
#[cfg(feature = "test-support")]
pub use build::{ChdHook, ChdStage};
pub use bus::{DEFAULT_BLOCK_TIMEOUT, DEFAULT_CAPACITY, EventBus, PROGRESS_INTERVAL, Subscription};
pub use compat::{CompatLevel, CompatLevelError};
pub use core::{Core, CoreDeps, CoreOptions, OpenReport};
pub use core_report::{ReportPaths, ReportSummary};
// `ScanLimits` and `Core::scan_library_with` are a test seam to lower the scan caps; the
// listing helpers of `scan` stay crate-private (not part of the EPIC-009 public contract).
pub use core_scan::ScanLimits;
pub use doctor::{CheckStatus, DoctorCheck, DoctorReport};
pub use engine_service::status_json;
pub use error::{CoreError, ErrorBody, ErrorCode, HasErrorCode};
pub use events::{
	EVENT_SCHEMA_VERSION, Event, EventBody, FinishState, LogLevel, LogSource, StageStatus,
};
pub use ids::JobId;
pub use layout::DataDirLayout;
pub use library::{AddOutcome, LibraryStore, RemoveReport, RemoveScope};
pub use locks::{DEFAULT_LOCK_TIMEOUT, LockGuard, LockManager, LockName};
pub use output::{SpaceProbe, SpaceReport};
pub use patches::{
	Candidate, EnabledFile, EnabledSet, LookupDisclosure, LookupLimits, LookupOutcome,
	LookupRequest, MAX_CANDIDATES, MAX_INDEX_BYTES, MAX_LINE_BYTES, MAX_LOOKUP_BYTES,
	MAX_PATCH_BYTES, MAX_PATCH_LINES, MAX_PATCHES_PER_GAME, MAX_STORED_BYTES, NewPatch,
	PatchListing, PatchProvider, PatchRejection, PatchStatus, PatchView, PatchesApi, ProviderError,
	RejectReason, RejectedCandidate, validate_patch_bytes, validate_patch_name,
	validate_patch_text,
};
pub use process::{ProcessOps, SystemProcessOps};
pub use records::{BootExecutable, IdentityRecord, ImageInfo, LibraryEntry, LibraryFile};
pub use recovery::{InterruptedJob, RecoveryOutcome};
pub use reforgeon_analysis as analysis;
pub use reforgeon_disc::{GameId, GameIdError, SystemCnf, SystemCnfError};
pub use reforgeon_engine as engine;
pub use reforgeon_input as input;
pub use reforgeon_ps2 as ps2;
pub use report::{
	AnalysisFacts, AnalysisSummary, BuildSummary, CompatReport, DiscInfo, Environment,
	EvidenceKind, EvidenceRead, EvidenceRecord, EvidenceStore, FirstFailing, FrameTime, KnownIssue,
	LevelEvaluation, LevelRecord, MAX_EVIDENCE_LINE, MAX_EVIDENCE_RECORDS, MAX_RUN_SUMMARIES,
	Method, NewEvidence, REPORT_SCHEMA_VERSION, ReportInput, ReportMeta, RunSummary,
	WordCountProblem, build_report, evaluate_levels, render_json, render_markdown,
};
#[cfg(feature = "test-support")]
pub use saves::SavesFaults;
pub use saves::{
	BackupFile, BackupId, BackupInfo, BackupReason, BackupSummary, CARD_FILE, CardCheck,
	CardPolicy, DeleteSummary, ExportSummary, ImportSummary, MAX_BACKUP_BYTES, MAX_BACKUP_FILES,
	MAX_MANIFEST_BYTES, MAX_SAVE_FILE_BYTES, MAX_SCANNED_ENTRIES, RestoreSummary, SaveEntry,
	SaveKind, SavesApi, SavesListing,
};
pub use scheduler::{JobCtx, JobHandle, JobResult, Scheduler};
pub use schema::{Extra, Migration, SchemaPolicy, read_version, read_versioned, write_versioned};
pub use settings::{KeyInfo, Platform, ResolvedValue, SettingsStore, Source, registry};
#[cfg(feature = "test-support")]
pub use simple::support_for;
pub use simple::{DownloadBlock, DownloadItem, EngineNeed, SimplePlan, Support};
pub use state::{
	GameEvent, GameState, JobKind, JobState, ParseStateError, derive_state, job_transition,
	next_state,
};
pub use table::{ERROR_TABLE, EXIT_CANCELLED, ErrorInfo, exit_code_for, lookup};
pub use time::{utc_from_unix, utc_from_unix_millis, utc_now, utc_now_millis};
pub use user_path::{PathRefusal, PathUse, is_reserved_device_name, screen_user_path};
