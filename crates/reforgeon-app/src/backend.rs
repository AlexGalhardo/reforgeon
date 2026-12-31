//! The application's own seam over `reforgeon_core::Core`. Every method is a one-line delegate to
//! the call the command line also makes; nothing here decides anything.

use std::path::Path;

use reforgeon_core::{
	BuildManifest, Core, CoreError, GameId, GameRef, IdentityRecord, JobHandle, KeyInfo,
	LibraryEntry, OpenReport, RemoveReport, RemoveScope, ResolvedValue, Subscription, registry,
};

/// What the application asks of the core.
pub trait Backend: Send + Sync {
	fn subscribe(&self) -> Subscription;
	fn open_report(&self) -> OpenReport;
	/// # Errors
	/// As `LibraryStore::list`.
	fn library_list(&self) -> Result<Vec<LibraryEntry>, CoreError>;
	/// # Errors
	/// As `LibraryStore::get`.
	fn library_get(&self, id: &GameId) -> Result<LibraryEntry, CoreError>;
	/// # Errors
	/// As `LibraryStore::remove`.
	fn library_remove(&self, id: &GameId, scope: RemoveScope) -> Result<RemoveReport, CoreError>;
	/// # Errors
	/// As `Core::identify`.
	fn identify(&self, image: &Path) -> Result<JobHandle, CoreError>;
	/// # Errors
	/// As `Core::library_add`.
	fn library_add(&self, image: &Path) -> Result<JobHandle, CoreError>;
	/// # Errors
	/// As `Core::analyze`.
	fn analyze(&self, id: &GameId) -> Result<JobHandle, CoreError>;
	/// # Errors
	/// As `Core::build` with the default options of the settings.
	fn build(&self, id: &GameId) -> Result<JobHandle, CoreError>;
	/// # Errors
	/// As `Core::run` for the latest successful build.
	fn run(&self, id: &GameId) -> Result<JobHandle, CoreError>;
	/// # Errors
	/// As `Core::scan_library`.
	fn scan_library(&self) -> Result<JobHandle, CoreError>;
	/// True when `--offline` or `REFORGEON_OFFLINE` forces the network off.
	fn is_offline(&self) -> bool;
	fn settings_registry(&self) -> Vec<KeyInfo>;
	/// # Errors
	/// As `SettingsStore::list`.
	fn settings_list(&self, game: Option<&GameId>) -> Result<Vec<ResolvedValue>, CoreError>;
	/// # Errors
	/// As `SettingsStore::set`.
	fn settings_set(
		&self,
		key: &str,
		raw: &str,
		game: Option<&GameId>,
	) -> Result<ResolvedValue, CoreError>;
	/// # Errors
	/// As `SettingsStore::unset`.
	fn settings_unset(&self, key: &str, game: Option<&GameId>) -> Result<ResolvedValue, CoreError>;
	/// The manifest of the latest build, if there is one and it can be read.
	fn last_build(&self, entry: &LibraryEntry) -> Option<BuildManifest>;
	/// The identity record of a game, if it can be read.
	fn identity(&self, id: &GameId) -> Option<IdentityRecord>;
	/// Candidate for a core accessor (EPIC-008 D-7): the CLI makes the same one-line check.
	fn image_present(&self, entry: &LibraryEntry) -> bool;
}

/// The production backend: the same `Core` the command line opens.
pub struct CoreBackend {
	core: Core,
}

// `Core` must be shareable across the UI and bridge threads (EPIC-008 D-9, R-4).
const _: fn() = || {
	fn assert_send_sync<T: Send + Sync>() {}
	fn assert_send<T: Send>() {}
	assert_send_sync::<Core>();
	assert_send::<Subscription>();
	assert_send::<JobHandle>();
};

impl CoreBackend {
	#[must_use]
	pub fn new(core: Core) -> Self {
		Self { core }
	}

	#[must_use]
	pub fn core(&self) -> &Core {
		&self.core
	}

	/// A second subscription, for tests that watch the events the application sees.
	#[must_use]
	pub fn subscribe_for_test(&self) -> Subscription {
		self.core.subscribe()
	}
}

impl Backend for CoreBackend {
	fn subscribe(&self) -> Subscription {
		self.core.subscribe()
	}

	fn open_report(&self) -> OpenReport {
		self.core.open_report().clone()
	}

	fn library_list(&self) -> Result<Vec<LibraryEntry>, CoreError> {
		self.core.library().list()
	}

	fn library_get(&self, id: &GameId) -> Result<LibraryEntry, CoreError> {
		self.core.library().get(id)
	}

	fn library_remove(&self, id: &GameId, scope: RemoveScope) -> Result<RemoveReport, CoreError> {
		self.core.library().remove(id, scope)
	}

	fn identify(&self, image: &Path) -> Result<JobHandle, CoreError> {
		self.core.identify(image)
	}

	fn library_add(&self, image: &Path) -> Result<JobHandle, CoreError> {
		self.core.library_add(image)
	}

	fn analyze(&self, id: &GameId) -> Result<JobHandle, CoreError> {
		self.core.analyze(&GameRef::Id(id.clone()))
	}

	fn build(&self, id: &GameId) -> Result<JobHandle, CoreError> {
		self.core.build(&GameRef::Id(id.clone()), None)
	}

	fn run(&self, id: &GameId) -> Result<JobHandle, CoreError> {
		self.core.run(&GameRef::Id(id.clone()), None)
	}

	fn scan_library(&self) -> Result<JobHandle, CoreError> {
		self.core.scan_library()
	}

	fn is_offline(&self) -> bool {
		self.core.settings().is_offline()
	}

	fn settings_registry(&self) -> Vec<KeyInfo> {
		registry()
	}

	fn settings_list(&self, game: Option<&GameId>) -> Result<Vec<ResolvedValue>, CoreError> {
		self.core.settings().list(game)
	}

	fn settings_set(
		&self,
		key: &str,
		raw: &str,
		game: Option<&GameId>,
	) -> Result<ResolvedValue, CoreError> {
		self.core.settings().set(key, raw, game)
	}

	fn settings_unset(&self, key: &str, game: Option<&GameId>) -> Result<ResolvedValue, CoreError> {
		self.core.settings().unset(key, game)
	}

	fn last_build(&self, entry: &LibraryEntry) -> Option<BuildManifest> {
		let id = GameId::new(&entry.game_id).ok()?;
		let build = entry.latest_build_id.as_deref()?;
		let path = self
			.core
			.layout()
			.builds_dir(&id)
			.join(build)
			.join("build-manifest.json");
		BuildManifest::read(&path).ok()
	}

	fn identity(&self, id: &GameId) -> Option<IdentityRecord> {
		let bytes = std::fs::read(self.core.layout().identity_path(id)).ok()?;
		serde_json::from_slice(&bytes).ok()
	}

	fn image_present(&self, entry: &LibraryEntry) -> bool {
		Path::new(&entry.image_path).is_file()
	}
}
