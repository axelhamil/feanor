#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod error;
mod infra;
mod settings;

pub use app::run::{Method, config_for};
pub use app::{fido2, tpm2};
pub use error::Error;
pub use infra::tpm_host::TpmDevice;
pub use settings::{CONFIG_VARIABLE, Config, RUNTIME_DIRECTORY_VARIABLE};
