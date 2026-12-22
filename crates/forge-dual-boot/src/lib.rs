#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod domain;
mod error;
mod settings;

pub use app::{beside_windows, sync};
pub use error::{BesideWindowsError, Error, SyncError};
pub use settings::{BESIDE_WINDOWS_VARIABLE, BesideWindowsSettings, SYNC_VARIABLE, SyncSettings};
