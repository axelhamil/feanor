#![expect(clippy::disallowed_methods)]

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::Command;

use forge_contracts::plugin::CONTRACT;

use crate::app::describe::{CONTRACT_VARIABLE, DESCRIBE_TIMEOUT, describe};
use crate::app::find::Plugin;
use crate::error::Error;

#[must_use]
pub fn exec(plugin: &Plugin, args: &[OsString]) -> Error {
    if let Err(error) = describe(plugin, DESCRIBE_TIMEOUT) {
        return error;
    }
    let source = Command::new(&plugin.path)
        .args(args)
        .env(CONTRACT_VARIABLE, CONTRACT.to_string())
        .exec();
    Error::Spawn {
        path: plugin.path.clone(),
        source,
    }
}
