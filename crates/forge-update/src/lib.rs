mod domain;
mod infra;

pub use domain::plan::{FLAKE_VARIABLE, Plan, arguments, arguments_after, plan};
pub use infra::exec::switch;
