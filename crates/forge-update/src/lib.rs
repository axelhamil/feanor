mod domain;
mod error;
mod infra;

pub use domain::plan::{FLAKE_VARIABLE, Plan, arguments, arguments_after, plan};
pub use error::Error;
pub use infra::exec::switch;
