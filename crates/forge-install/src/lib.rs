mod app;
mod domain;
mod error;
mod settings;

pub use app::run::{SUBCOMMAND, run};
pub use error::Error;
pub use settings::CONFIG_VARIABLE;
