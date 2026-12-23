//! `Core`: the object the command line and the graphical front end both call.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::process::{ProcessOps, SystemProcessOps};
use crate::recovery::{InterruptedJob, recover_jobs};

use crate::atomic::cleanup_stale_temps;
use crate::bus::{EventBus, Subscription};
use crate::error::{CoreError, ErrorCode, HasErrorCode};
use crate::layout::DataDirLayout;
use crate::library::LibraryStore;
use crate::locks::{DEFAULT_LOCK_TIMEOUT, LockManager};
use crate::recovery::RecoveryOutcome;
use crate::scheduler::Scheduler;
use crate::settings::SettingsStore;

/// Name of the file `Core::open` and `doctor` create and remove to test writing.
const PROBE_NAME: &str = ".reforgeon-write-probe";

/// How to open a data directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreOptions {
	pub data_dir: PathBuf,
	/// `--offline`: forces every network setting to false.
	pub offline: bool,
}

/// What [`Core::open`] did while opening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenReport {
	/// Temporary files of interrupted writes that were removed.
	pub stale_temps_removed: usize,
	/// What happened to `library.json`.
	pub index: RecoveryOutcome,
	/// Set when the index cannot be used and was left untouched, for example because a newer
	/// version wrote it. `Core::open` still succeeds so that `doctor` can explain it.
	pub index_error: Option<CoreError>,
	/// Jobs whose process was gone: marked failed with `RF-LIB-006` (detail `interrupted`).
	pub interrupted_jobs: Vec<InterruptedJob>,
}

/// What the jobs of a [`Core`] share; jobs hold it through an `Arc` because they outlive the call.
pub(crate) struct Services {
	pub(crate) layout: DataDirLayout,
	pub(crate) library: LibraryStore,
	pub(crate) settings: SettingsStore,
	/// How long a job waits for a lock another job or process holds.
	pub(crate) lock_timeout: Duration,
	/// The size rules for a memory card (D-7).
	pub(crate) card_policy: crate::saves::CardPolicy,
	/// Test seam of the saves operations.
	#[cfg(feature = "test-support")]
	pub(crate) saves_faults: Option<crate::saves::HookedOps>,
}

impl Services {
	pub(crate) fn lock_manager(&self) -> LockManager {
		LockManager::new(&self.layout).with_timeout(self.lock_timeout)
	}
}

/// What a caller may replace when it opens a [`Core`]; the default is the real behaviour.
#[derive(Default)]
pub struct CoreDeps {
	/// Lock wait of jobs; the default is [`crate::DEFAULT_LOCK_TIMEOUT`].
	pub lock_timeout: Option<Duration>,
	/// The memory-card size rules; the default checks only the structure and a 64 MiB cap.
	pub card_policy: Option<crate::saves::CardPolicy>,
	/// The operating-system process calls of crash recovery; the default is the real ones.
	pub processes: Option<Arc<dyn ProcessOps>>,
	/// Test seam: faults injected into the saves operations, see [`crate::SavesFaults`].
	#[cfg(feature = "test-support")]
	pub saves_faults: Option<std::sync::Arc<dyn crate::SavesFaults>>,
}

impl CoreDeps {
	/// Uses `processes` for the start-up recovery of orphaned jobs.
	#[must_use]
	pub fn with_processes(mut self, processes: Arc<dyn ProcessOps>) -> Self {
		self.processes = Some(processes);
		self
	}

	/// Injects `faults` into the saves operations.
	#[cfg(feature = "test-support")]
	#[must_use]
	pub fn with_saves_faults(mut self, faults: std::sync::Arc<dyn crate::SavesFaults>) -> Self {
		self.saves_faults = Some(faults);
		self
	}

	/// Uses `policy` for the card checks of the saves operations and of the run job.
	#[must_use]
	pub fn with_card_policy(mut self, policy: crate::saves::CardPolicy) -> Self {
		self.card_policy = Some(policy);
		self
	}

	/// Makes jobs wait at most `timeout` for a lock.
	#[must_use]
	pub fn with_lock_timeout(mut self, timeout: Duration) -> Self {
		self.lock_timeout = Some(timeout);
		self
	}
}

/// One opened data directory.
pub struct Core {
	pub(crate) services: Arc<Services>,
	bus: EventBus,
	scheduler: Scheduler,
	report: OpenReport,
	pub(crate) offline: bool,
}

pub(crate) fn data_dir_error(detail: impl Into<String>) -> CoreError {
	CoreError::storage(
		ErrorCode::IO_DATA_DIR,
		"data directory cannot be created or is not writable",
	)
	.with_detail(detail)
}

/// How often the write probe is tried while Windows refuses its name, and the pause in between.
const PROBE_ATTEMPTS: u32 = 50;
const PROBE_PAUSE: Duration = Duration::from_millis(10);

/// Creates and removes a small file in `root`.
///
/// Programs that open the directory together share the name. A file that another one already
/// removed was still written. On Windows a name that is being deleted refuses access for a
/// moment, so a refusal there counts only when it lasts.
pub(crate) fn probe_writable(root: &Path) -> Result<(), CoreError> {
	let probe = root.join(PROBE_NAME);
	let attempt = || {
		OpenOptions::new()
			.write(true)
			.create(true)
			.truncate(true)
			.open(&probe)?;
		match fs::remove_file(&probe) {
			Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
			other => other,
		}
	};
	let mut result = attempt();
	for _ in 1..PROBE_ATTEMPTS {
		match &result {
			Err(e) if cfg!(windows) && e.kind() == ErrorKind::PermissionDenied => {
				std::thread::sleep(PROBE_PAUSE);
				result = attempt();
			}
			_ => break,
		}
	}
	result.map_err(|e| data_dir_error(format!("write probe: {}", e.kind())))
}

impl Core {
	/// Opens `options.data_dir`: creates the layout, checks that it can be written, removes
	/// stale temporary files, and repairs a corrupt library index.
	///
	/// An index written by a newer version is left alone and reported in
	/// [`OpenReport::index_error`]; library calls then fail with `RF-LIB-003`.
	///
	/// # Errors
	/// `RF-IO-006` when the directory cannot be created or written; `RF-CFG-002` when
	/// `REFORGEON_OFFLINE` is invalid; `RF-IO-*` when the index cannot be repaired.
	pub fn open(options: CoreOptions) -> Result<Self, CoreError> {
		Self::open_with(options, CoreDeps::default())
	}

	/// Like [`Core::open`] with some collaborators replaced.
	///
	/// # Errors
	/// As [`Core::open`].
	pub fn open_with(options: CoreOptions, deps: CoreDeps) -> Result<Self, CoreError> {
		let layout = DataDirLayout::new(options.data_dir);
		// A permission failure while creating the fixed directories of an existing root means
		// the data directory is not writable, which SDD-000 registers as `RF-IO-006`; links and
		// other layout errors keep their own codes.
		layout.ensure_dirs().map_err(|e| {
			if e.code() == Some(ErrorCode::IO_PERMISSION.as_str()) && layout.root().is_dir() {
				data_dir_error("fixed directory: permission denied")
			} else {
				e
			}
		})?;
		probe_writable(layout.root())?;
		let stale_temps_removed = cleanup_stale_temps(layout.root())?;
		let processes: Arc<dyn ProcessOps> = deps
			.processes
			.clone()
			.unwrap_or_else(|| Arc::new(SystemProcessOps));

		let settings = SettingsStore::new(&layout, options.offline)?;
		let lock_timeout = deps.lock_timeout.unwrap_or(DEFAULT_LOCK_TIMEOUT);
		let library = LibraryStore::unchecked(&layout).with_lock_timeout(lock_timeout);
		let (index, index_error) = match library.recover_index() {
			Ok(outcome) => (outcome, None),
			Err(e) if e.code() == Some(ErrorCode::LIB_STORED_FILE.as_str()) => {
				(RecoveryOutcome::NotNeeded, Some(e))
			}
			Err(e) => return Err(e),
		};
		let interrupted_jobs = recover_jobs(&layout, processes.as_ref(), &library);
		Ok(Self::assemble(
			layout,
			settings,
			deps,
			OpenReport {
				stale_temps_removed,
				index,
				index_error,
				interrupted_jobs,
			},
			options.offline,
		))
	}

	/// Opens a data directory for `doctor` only. Not for any other command: write commands
	/// (`set`, `build`, `run`, `identify`, `analyze`, ...) on a `Core` returned in the
	/// diagnostic mode fail, because the directory cannot be written.
	///
	/// The layout is created first and every error from that step is returned unchanged:
	/// a file where a fixed directory belongs, or a link planted in its place (`RF-IO-004`),
	/// is a failure of `open_for_doctor`, never a diagnostic `Core`. Only when the directory
	/// exists and cannot be written (the write probe fails with `RF-IO-006`, or the missing
	/// fixed directories cannot be created for lack of permission, `RF-IO-002`) does it return
	/// a `Core` that changes nothing: no probe, no stale-temporary clean-up, no recovery. Its
	/// reads (`SettingsStore::list`, `LibraryStore::list`, `read_version`) never write, so
	/// `doctor` can report the failed `data-dir-writable` check (SDD-050 section 6.9).
	///
	/// # Errors
	/// As [`Core::open`], except that an unwritable existing directory is not an error.
	pub fn open_for_doctor(options: CoreOptions) -> Result<Self, CoreError> {
		let layout = DataDirLayout::new(options.data_dir.clone());
		match layout.ensure_dirs() {
			Ok(()) => {}
			Err(e)
				if e.code() == Some(ErrorCode::IO_PERMISSION.as_str())
					&& layout.root().is_dir() =>
			{
				return Self::diagnostic(layout, options.offline);
			}
			Err(e) => return Err(e),
		}
		match probe_writable(layout.root()) {
			Ok(()) => Self::open(options),
			Err(e) if e.code() == Some(ErrorCode::IO_DATA_DIR.as_str()) => {
				Self::diagnostic(layout, options.offline)
			}
			Err(e) => Err(e),
		}
	}

	fn diagnostic(layout: DataDirLayout, offline: bool) -> Result<Self, CoreError> {
		let settings = SettingsStore::new(&layout, offline)?;
		Ok(Self::assemble(
			layout,
			settings,
			CoreDeps::default(),
			OpenReport {
				stale_temps_removed: 0,
				index: RecoveryOutcome::NotNeeded,
				index_error: None,
				interrupted_jobs: Vec::new(),
			},
			offline,
		))
	}

	fn assemble(
		layout: DataDirLayout,
		settings: SettingsStore,
		deps: CoreDeps,
		report: OpenReport,
		offline: bool,
	) -> Self {
		let processes: Arc<dyn ProcessOps> =
			deps.processes.unwrap_or_else(|| Arc::new(SystemProcessOps));
		let lock_timeout = deps.lock_timeout.unwrap_or(DEFAULT_LOCK_TIMEOUT);
		let library = LibraryStore::unchecked(&layout).with_lock_timeout(lock_timeout);
		let bus = EventBus::new();
		let scheduler = Scheduler::with_processes(&layout, &bus, processes);
		Self {
			services: Arc::new(Services {
				layout,
				library,
				settings,
				lock_timeout,
				card_policy: deps.card_policy.unwrap_or_default(),
				#[cfg(feature = "test-support")]
				saves_faults: deps.saves_faults.map(crate::saves::HookedOps),
			}),
			bus,
			scheduler,
			report,
			offline,
		}
	}

	#[must_use]
	pub fn data_dir(&self) -> &Path {
		self.services.layout.root()
	}

	#[must_use]
	pub fn layout(&self) -> &DataDirLayout {
		&self.services.layout
	}

	/// A new subscription to every job event of this `Core`.
	#[must_use]
	pub fn subscribe(&self) -> Subscription {
		self.bus.subscribe()
	}

	#[must_use]
	pub fn library(&self) -> &LibraryStore {
		&self.services.library
	}

	#[must_use]
	pub fn settings(&self) -> &SettingsStore {
		&self.services.settings
	}

	#[must_use]
	pub fn scheduler(&self) -> &Scheduler {
		&self.scheduler
	}

	#[must_use]
	pub fn open_report(&self) -> &OpenReport {
		&self.report
	}
}
