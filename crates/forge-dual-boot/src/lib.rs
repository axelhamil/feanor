#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod domain;
mod error;
mod settings;

pub use app::run::{SUBCOMMAND, run};
pub use error::{BesideWindowsError, Error, SyncError};
