mod app;
mod domain;
#[cfg(test)]
mod patterns;

pub use app::run::{SUBCOMMAND, run};
