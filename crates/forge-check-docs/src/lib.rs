mod app;
mod domain;
mod error;
mod infra;

pub use app::check::{Outcome, run};
pub use error::CheckDocsError;
