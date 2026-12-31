mod domain;
mod error;
mod infra;

pub use domain::plan::{FLAKE_VARIABLE, Plan, arguments, plan};
pub use error::Error;
pub use infra::exec::switch;
