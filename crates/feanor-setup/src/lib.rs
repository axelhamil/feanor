#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod domain;
mod error;
mod infra;
mod settings;

pub use app::ports::{LiveCommands, MachineWriter, Ports, Screens, TargetInstaller, TargetLayout};
pub use app::setup::setup;
pub use domain::event::{Key, NameRefusal};
pub use domain::order::{CarriedHost, Disk};
pub use domain::view::View;
pub use error::{BoundFailure, Error};
pub use infra::live::LiveProcesses;
pub use infra::screen::FullScreen;
pub use settings::{CONFIG_VARIABLE, SetupConfig};
