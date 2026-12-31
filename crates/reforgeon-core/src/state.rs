use std::fmt;
use std::str::FromStr;

/// Error returned when a state name is not recognised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseStateError {
	kind: &'static str,
	input: String,
}

impl fmt::Display for ParseStateError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "unknown {} state: {:?}", self.kind, self.input)
	}
}

impl std::error::Error for ParseStateError {}

macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        $name:ident, $kind:literal, {
            $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $name {
            /// Every variant, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The stable external name.
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = ParseStateError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(ParseStateError { kind: $kind, input: s.to_owned() }),
                }
            }
        }
    };
}

string_enum! {
	/// Lifecycle state of a game in the library.
	GameState, "game", {
		/// Disc imported, nothing else done.
		Imported => "imported",
		/// Waiting for analysis.
		AnalysisPending => "analysis-pending",
		/// Analysis in progress.
		Analyzing => "analyzing",
		/// Build in progress.
		Building => "building",
		/// The last build failed.
		BuildFailed => "build-failed",
		/// Built successfully.
		Built => "built",
		/// Reaches gameplay reliably.
		Playable => "playable",
		/// Runs with known problems.
		Experimental => "experimental",
		/// Cannot be supported.
		Unsupported => "unsupported",
		/// Currently running.
		Running => "running",
		/// A newer engine build is available.
		UpdateAvailable => "update-available",
	}
}

string_enum! {
	/// State of a job.
	JobState, "job", {
		/// Waiting to start.
		Queued => "queued",
		/// In progress.
		Running => "running",
		/// Finished successfully.
		Succeeded => "succeeded",
		/// Finished with an error.
		Failed => "failed",
		/// Stopped by the user.
		Cancelled => "cancelled",
	}
}

use crate::compat::CompatLevel;
use crate::error::{CoreError, ErrorCode};

string_enum! {
	/// Kind of a job (SDD-000 section 4).
	JobKind, "job kind", {
		/// Reads a disc image.
		Identify => "identify",
		/// Analyses a game.
		Analyze => "analyze",
		/// Builds a game.
		Build => "build",
		/// Runs a built game.
		Run => "run",
		/// Writes a compatibility report.
		Report => "report",
		/// Scans the library directories for disc images.
		Scan => "scan",
	}
}

impl JobState {
	/// True for `succeeded`, `failed` and `cancelled`; a terminal job never reopens.
	#[must_use]
	pub fn is_terminal(self) -> bool {
		matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
	}
}

/// Checks one job state change of SDD-000 section 3.3; `from` is `None` for a new job.
///
/// # Errors
/// `RF-LIB-006` when the pair is not in the table.
pub fn job_transition(from: Option<JobState>, to: JobState) -> Result<JobState, CoreError> {
	let allowed = matches!(
		(from, to),
		(None, JobState::Queued)
			| (
				Some(JobState::Queued),
				JobState::Running | JobState::Cancelled
			)
			| (
				Some(JobState::Running),
				JobState::Succeeded | JobState::Failed | JobState::Cancelled
			)
	);
	if allowed {
		Ok(to)
	} else {
		Err(invalid_transition(
			from.map_or("(none)", JobState::as_str),
			to.as_str(),
		))
	}
}

fn invalid_transition(from: &str, what: &str) -> CoreError {
	CoreError::library(ErrorCode::LIB_CONFLICT, "invalid state transition")
		.with_detail(format!("{from} -> {what}"))
}

/// An event that moves a game between states (rows of SDD-000 section 3.2).
///
/// The `previous` fields carry the state the game had before `building` or `running`,
/// because those states are computed and never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameEvent {
	AnalyzeQueued,
	AnalyzeStarted,
	AnalyzeSucceeded,
	AnalyzeFailed,
	AnalyzeCancelled,
	BuildStarted,
	BuildSucceeded,
	BuildFailed {
		had_successful_build: bool,
		previous: GameState,
	},
	BuildCancelled {
		had_successful_build: bool,
		previous: GameState,
	},
	RunStarted,
	RunEnded {
		previous: GameState,
	},
	/// A report with this compatibility level was written.
	ReportLevel(CompatLevel),
	/// A report records that the game cannot work on this engine.
	ReportUnsupported,
	/// The configured engine pin differs from the engine of the latest build.
	EngineDrift,
}

/// States from which a build or a run may start.
pub(crate) const BUILD_FROM: &[GameState] = &[
	GameState::Imported,
	GameState::BuildFailed,
	GameState::Built,
	GameState::Playable,
	GameState::Experimental,
	GameState::Unsupported,
	GameState::UpdateAvailable,
];
pub(crate) const RUN_FROM: &[GameState] = &[
	GameState::Built,
	GameState::Playable,
	GameState::Experimental,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	AnalyzeQueued,
	AnalyzeStarted,
	AnalyzeSucceeded,
	AnalyzeFailed,
	AnalyzeCancelled,
	BuildStarted,
	BuildSucceeded,
	RunStarted,
	ReportUnsupported,
	EngineDrift,
}

/// The fixed rows of section 3.2: (from states, event, resulting state).
const TRANSITIONS: &[(&[GameState], Kind, GameState)] = &[
	(
		&[GameState::Imported],
		Kind::AnalyzeQueued,
		GameState::AnalysisPending,
	),
	(
		&[GameState::AnalysisPending],
		Kind::AnalyzeStarted,
		GameState::Analyzing,
	),
	(
		&[GameState::AnalysisPending, GameState::Analyzing],
		Kind::AnalyzeCancelled,
		GameState::Imported,
	),
	(
		&[GameState::Analyzing],
		Kind::AnalyzeSucceeded,
		GameState::Imported,
	),
	(
		&[GameState::Analyzing],
		Kind::AnalyzeFailed,
		GameState::Imported,
	),
	(BUILD_FROM, Kind::BuildStarted, GameState::Building),
	(
		&[GameState::Building],
		Kind::BuildSucceeded,
		GameState::Built,
	),
	(RUN_FROM, Kind::RunStarted, GameState::Running),
	(
		&[GameState::Built, GameState::Experimental],
		Kind::ReportUnsupported,
		GameState::Unsupported,
	),
	(
		&[
			GameState::Built,
			GameState::Playable,
			GameState::Experimental,
			GameState::Unsupported,
		],
		Kind::EngineDrift,
		GameState::UpdateAvailable,
	),
];

fn lookup_row(from: GameState, kind: Kind) -> Option<GameState> {
	TRANSITIONS
		.iter()
		.find(|(froms, k, _)| *k == kind && froms.contains(&from))
		.map(|(_, _, to)| *to)
}

/// Applies `event` to a game in state `from`.
///
/// # Errors
/// `RF-LIB-006` for any pair that SDD-000 section 3.2 does not list.
pub fn next_state(from: GameState, event: GameEvent) -> Result<GameState, CoreError> {
	let fixed = match event {
		GameEvent::AnalyzeQueued => lookup_row(from, Kind::AnalyzeQueued),
		GameEvent::AnalyzeStarted => lookup_row(from, Kind::AnalyzeStarted),
		GameEvent::AnalyzeSucceeded => lookup_row(from, Kind::AnalyzeSucceeded),
		GameEvent::AnalyzeFailed => lookup_row(from, Kind::AnalyzeFailed),
		GameEvent::AnalyzeCancelled => lookup_row(from, Kind::AnalyzeCancelled),
		GameEvent::BuildStarted => lookup_row(from, Kind::BuildStarted),
		GameEvent::BuildSucceeded => lookup_row(from, Kind::BuildSucceeded),
		GameEvent::RunStarted => lookup_row(from, Kind::RunStarted),
		GameEvent::ReportUnsupported => lookup_row(from, Kind::ReportUnsupported),
		GameEvent::EngineDrift => lookup_row(from, Kind::EngineDrift),
		GameEvent::BuildFailed {
			had_successful_build,
			previous,
		}
		| GameEvent::BuildCancelled {
			had_successful_build,
			previous,
		} => (from == GameState::Building && BUILD_FROM.contains(&previous)).then_some(
			if had_successful_build {
				previous
			} else {
				GameState::BuildFailed
			},
		),
		GameEvent::RunEnded { previous } => {
			(from == GameState::Running && RUN_FROM.contains(&previous)).then_some(previous)
		}
		GameEvent::ReportLevel(level) => match (from, level.number()) {
			(GameState::Built, 6..) => Some(GameState::Playable),
			(GameState::Built, 4 | 5) | (GameState::Playable, ..=5) => {
				Some(GameState::Experimental)
			}
			_ => None,
		},
	};
	fixed.ok_or_else(|| invalid_transition(from.as_str(), &format!("{event:?}")))
}

/// Computes the state to show from the stored one, the active jobs and engine drift.
///
/// Returns the state and, for the `running` and `update-available` overlays, the
/// underlying state (`base_state`).
#[must_use]
pub fn derive_state(
	stored: GameState,
	active: &[JobKind],
	engine_drift: bool,
) -> (GameState, Option<GameState>) {
	if active.contains(&JobKind::Run) {
		return (GameState::Running, Some(stored));
	}
	if active.contains(&JobKind::Build) {
		return (GameState::Building, None);
	}
	if active.contains(&JobKind::Analyze)
		&& matches!(stored, GameState::Imported | GameState::AnalysisPending)
	{
		return (GameState::Analyzing, None);
	}
	let overlay_base = matches!(
		stored,
		GameState::Built | GameState::Playable | GameState::Experimental | GameState::Unsupported
	);
	if engine_drift && overlay_base {
		return (GameState::UpdateAvailable, Some(stored));
	}
	(stored, None)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn game_state_roundtrip() {
		assert_eq!(GameState::ALL.len(), 11);
		for s in GameState::ALL {
			assert_eq!(s.to_string().parse::<GameState>().unwrap(), *s);
		}
		assert_eq!(GameState::AnalysisPending.to_string(), "analysis-pending");
	}

	#[test]
	fn job_state_roundtrip() {
		assert_eq!(JobState::ALL.len(), 5);
		for s in JobState::ALL {
			assert_eq!(s.to_string().parse::<JobState>().unwrap(), *s);
		}
	}

	#[test]
	fn rejects_unknown_and_wrong_case() {
		assert!("Running".parse::<JobState>().is_err());
		assert!("done".parse::<JobState>().is_err());
		assert!("".parse::<GameState>().is_err());
		assert!("queued".parse::<GameState>().is_err());
	}
}

#[cfg(test)]
mod transition_tests {
	use super::*;
	use crate::HasErrorCode;
	use GameState::{
		AnalysisPending, Analyzing, BuildFailed as BuildFailedState, Building, Built, Experimental,
		Imported, Playable, Running, Unsupported, UpdateAvailable,
	};

	fn level(n: u8) -> CompatLevel {
		CompatLevel::new(n).expect("level")
	}

	/// Section 3.2 written out row by row, independent of the table in the code.
	fn oracle() -> Vec<(GameState, GameEvent, GameState)> {
		let mut rows = vec![
			(Imported, GameEvent::AnalyzeQueued, AnalysisPending),
			(AnalysisPending, GameEvent::AnalyzeStarted, Analyzing),
			(AnalysisPending, GameEvent::AnalyzeCancelled, Imported),
			(Analyzing, GameEvent::AnalyzeSucceeded, Imported),
			(Analyzing, GameEvent::AnalyzeFailed, Imported),
			(Analyzing, GameEvent::AnalyzeCancelled, Imported),
			(Building, GameEvent::BuildSucceeded, Built),
			(Built, GameEvent::ReportUnsupported, Unsupported),
			(Experimental, GameEvent::ReportUnsupported, Unsupported),
		];
		for from in [
			Imported,
			BuildFailedState,
			Built,
			Playable,
			Experimental,
			Unsupported,
			UpdateAvailable,
		] {
			rows.push((from, GameEvent::BuildStarted, Building));
			rows.push((
				Building,
				GameEvent::BuildFailed {
					had_successful_build: false,
					previous: from,
				},
				BuildFailedState,
			));
			rows.push((
				Building,
				GameEvent::BuildCancelled {
					had_successful_build: false,
					previous: from,
				},
				BuildFailedState,
			));
			rows.push((
				Building,
				GameEvent::BuildFailed {
					had_successful_build: true,
					previous: from,
				},
				from,
			));
			rows.push((
				Building,
				GameEvent::BuildCancelled {
					had_successful_build: true,
					previous: from,
				},
				from,
			));
		}
		for from in [Built, Playable, Experimental] {
			rows.push((from, GameEvent::RunStarted, Running));
			rows.push((Running, GameEvent::RunEnded { previous: from }, from));
		}
		for n in 6..=9 {
			rows.push((Built, GameEvent::ReportLevel(level(n)), Playable));
		}
		for n in [4, 5] {
			rows.push((Built, GameEvent::ReportLevel(level(n)), Experimental));
		}
		for n in 0..=5 {
			rows.push((Playable, GameEvent::ReportLevel(level(n)), Experimental));
		}
		for from in [Built, Playable, Experimental, Unsupported] {
			rows.push((from, GameEvent::EngineDrift, UpdateAvailable));
		}
		rows
	}

	fn all_events() -> Vec<GameEvent> {
		let mut events = vec![
			GameEvent::AnalyzeQueued,
			GameEvent::AnalyzeStarted,
			GameEvent::AnalyzeSucceeded,
			GameEvent::AnalyzeFailed,
			GameEvent::AnalyzeCancelled,
			GameEvent::BuildStarted,
			GameEvent::BuildSucceeded,
			GameEvent::RunStarted,
			GameEvent::ReportUnsupported,
			GameEvent::EngineDrift,
		];
		for &previous in GameState::ALL {
			events.push(GameEvent::RunEnded { previous });
			for had_successful_build in [false, true] {
				events.push(GameEvent::BuildFailed {
					had_successful_build,
					previous,
				});
				events.push(GameEvent::BuildCancelled {
					had_successful_build,
					previous,
				});
			}
		}
		events.extend((0..=9).map(|n| GameEvent::ReportLevel(level(n))));
		events
	}

	#[test]
	fn every_row_of_section_3_2_is_accepted() {
		for (from, event, to) in oracle() {
			assert_eq!(next_state(from, event), Ok(to), "{from} {event:?}");
		}
	}

	#[test]
	fn every_pair_outside_the_table_is_rejected_with_rf_lib_006() {
		let rows = oracle();
		let mut rejected = 0;
		for &from in GameState::ALL {
			for event in all_events() {
				if rows.iter().any(|(f, e, _)| *f == from && *e == event) {
					continue;
				}
				let err = next_state(from, event).expect_err("not in the table");
				assert_eq!(err.code(), Some("RF-LIB-006"), "{from} {event:?}");
				rejected += 1;
			}
		}
		assert!(rejected > 500, "{rejected}");
	}

	#[test]
	fn derive_state_overlays_and_transients() {
		assert_eq!(derive_state(Built, &[], false), (Built, None));
		assert_eq!(
			derive_state(Built, &[], true),
			(UpdateAvailable, Some(Built))
		);
		assert_eq!(
			derive_state(Playable, &[], true),
			(UpdateAvailable, Some(Playable))
		);
		assert_eq!(derive_state(Imported, &[], true), (Imported, None));
		assert_eq!(
			derive_state(BuildFailedState, &[], true),
			(BuildFailedState, None)
		);
		assert_eq!(
			derive_state(Built, &[JobKind::Run], true),
			(Running, Some(Built))
		);
		assert_eq!(
			derive_state(Imported, &[JobKind::Build], false),
			(Building, None)
		);
		assert_eq!(
			derive_state(Imported, &[JobKind::Analyze], false),
			(Analyzing, None)
		);
		assert_eq!(
			derive_state(AnalysisPending, &[JobKind::Analyze], false),
			(Analyzing, None)
		);
		assert_eq!(
			derive_state(AnalysisPending, &[], false),
			(AnalysisPending, None)
		);
		assert_eq!(
			derive_state(Built, &[JobKind::Identify, JobKind::Report], false),
			(Built, None)
		);
	}

	#[test]
	fn transient_states_are_never_a_derive_input_result_without_a_job() {
		for &stored in GameState::ALL {
			let (state, _) = derive_state(stored, &[], false);
			assert_eq!(state, stored);
		}
	}

	#[test]
	fn job_kinds_have_stable_names() {
		let names: Vec<&str> = JobKind::ALL.iter().map(|k| k.as_str()).collect();
		assert_eq!(
			names,
			["identify", "analyze", "build", "run", "report", "scan"]
		);
	}

	#[test]
	fn job_state_transitions_follow_section_3_3() {
		use JobState::{Cancelled, Failed, Queued, Running as JobRunning, Succeeded};
		let allowed = [
			(None, Queued),
			(Some(Queued), JobRunning),
			(Some(Queued), Cancelled),
			(Some(JobRunning), Succeeded),
			(Some(JobRunning), Failed),
			(Some(JobRunning), Cancelled),
		];
		let mut froms: Vec<Option<JobState>> = vec![None];
		froms.extend(JobState::ALL.iter().copied().map(Some));
		for from in froms {
			for &to in JobState::ALL {
				let result = job_transition(from, to);
				if allowed.contains(&(from, to)) {
					assert_eq!(result, Ok(to));
				} else {
					assert_eq!(
						result.err().and_then(|e| e.code()),
						Some("RF-LIB-006"),
						"{from:?} {to}"
					);
				}
			}
		}
		assert!(Succeeded.is_terminal() && Failed.is_terminal() && Cancelled.is_terminal());
		assert!(!Queued.is_terminal() && !JobRunning.is_terminal());
	}
}
