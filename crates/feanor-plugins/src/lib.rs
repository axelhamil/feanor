#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod domain;
mod error;
mod infra;

pub use app::doctor_run::{DoctorForks, DoctorRun, FORK_TIMEOUT};
pub use app::overview::overview;
pub use error::{Error, ForkProblem};
pub use infra::exec::exec;
pub use infra::find::{COMMANDS_PATH_VARIABLE, Plugin, find, search_dirs};
