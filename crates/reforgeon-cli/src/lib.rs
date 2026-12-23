//! The `reforgeon` command line as a library, so that integration tests can drive the dispatcher
//! with a [`core_backend::CoreBackend`] over a `Core` in a temporary data directory. The binary
//! in `main.rs` is a thin wrapper; only `reforgeon-core` is a workspace dependency (FR-CLI-007).

pub mod app;
pub mod args;
pub mod backend;
pub mod commands;
pub mod core_backend;
pub mod env;
pub mod exit;
pub mod handlers;
pub mod render;
