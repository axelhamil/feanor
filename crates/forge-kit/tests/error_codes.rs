#![allow(clippy::unwrap_used)]

use std::io;
use std::path::PathBuf;

use forge_kit::interrupt::{Interrupted, SIGTERM};
use forge_kit::{Coded, ConfigError, Pattern, ProviderFailure, RunError};

static BROKEN: Pattern = Pattern::new("(");

fn failure() -> io::Error {
    io::ErrorKind::Other.into()
}

#[test]
fn error_codes() {
    let errors: [Box<dyn Coded>; 9] = [
        Box::new(RunError::Spawn {
            program: "nvd".to_owned(),
            source: failure(),
        }),
        Box::new(RunError::TimedOut),
        Box::new(RunError::Overflowed { limit: 1 }),
        Box::new(Interrupted(SIGTERM)),
        Box::new(ProviderFailure {
            action: "write",
            path: PathBuf::from("/state"),
            source: failure(),
        }),
        Box::new(ConfigError::Unset {
            variable: "CONFIG",
            hint: "set it",
        }),
        Box::new(ConfigError::Read {
            path: PathBuf::from("/config"),
            source: failure(),
        }),
        Box::new(ConfigError::Invalid {
            path: PathBuf::from("/config"),
            source: serde_json::from_str::<u8>("").unwrap_err(),
        }),
        Box::new(BROKEN.is_match("").unwrap_err()),
    ];

    let table: Vec<String> = errors
        .iter()
        .map(|error| format!("{} -> {}", error.code(), error.exit().code()))
        .collect();

    insta::assert_snapshot!("error_codes", table.join("\n"));
}
