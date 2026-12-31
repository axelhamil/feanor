use std::io::Write;

use feanor_kit::{Coded, Commands, Exit, Invocation};
use serde::Deserialize;

use crate::jobs::{self, EVALUATION_TIMEOUT};

const KEPT_REVISIONS: &str = "3";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "CACHIX_AUTH_TOKEN is empty: set the CACHIX_AUTH_TOKEN secret to a token that can write to {0}"
    )]
    NoToken(String),
    #[error("ci-pin-kernels: .#ci.kernelPins is not a list of pins: {0}")]
    Pins(#[source] serde_json::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::NoToken(_) => "CI_PIN_KERNELS_TOKEN_CONFIG_INVALID",
            Self::Pins(_) => "CI_PIN_KERNELS_PINS_INVALID",
        }
    }
}

pub struct Environment {
    pub has_token: bool,
}

#[derive(Deserialize)]
struct Pin {
    name: String,
    path: String,
}

struct Pinner<'a> {
    cache: &'a str,
    commands: &'a dyn Commands,
    err: &'a mut dyn Write,
}

impl Pinner<'_> {
    fn holds(&self, pin: &Pin) -> bool {
        let store = format!("https://{}.cachix.org", self.cache);
        let path_info = Invocation::new("nix", &["path-info", "--store", &store, &pin.path])
            .timeout(EVALUATION_TIMEOUT)
            .discard_output();
        self.commands
            .run(&path_info)
            .is_ok_and(|answer| answer.succeeded())
    }

    fn pin(&mut self, pin: &Pin) -> bool {
        let fetch = Invocation::new("nix", &["build", "--no-link", &pin.path]);
        let keep = Invocation::new(
            "cachix",
            &[
                "pin",
                self.cache,
                &pin.name,
                &pin.path,
                "--keep-revisions",
                KEPT_REVISIONS,
            ],
        );
        self.succeeds(fetch) && self.succeeds(keep)
    }

    fn succeeds(&mut self, invocation: Invocation) -> bool {
        match self.commands.run(&invocation.attached()) {
            Ok(answer) => answer.succeeded(),
            Err(error) => {
                let _ = writeln!(self.err, "ci-pin-kernels: {error}");
                false
            }
        }
    }
}

pub fn run(
    cache: &str,
    environment: &Environment,
    commands: &dyn Commands,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    if !environment.has_token {
        return Err(Error::NoToken(cache.to_owned()));
    }

    let json = match jobs::eval(commands, &["--json", ".#ci.kernelPins"]) {
        Ok(json) => json,
        Err(failed) => return Ok(failed),
    };
    let pins: Vec<Pin> = serde_json::from_str(&json).map_err(Error::Pins)?;

    let mut pinner = Pinner {
        cache,
        commands,
        err,
    };
    let mut exit = Exit::Success;
    for pin in &pins {
        let Pin { name, path } = pin;
        if !pinner.holds(pin) {
            let _ = writeln!(out, "not in {cache}, not pinned: {name} {path}");
            continue;
        }

        if pinner.pin(pin) {
            let _ = writeln!(out, "pinned {name} {path}");
        } else {
            let _ = writeln!(pinner.err, "failed to pin {name} {path}");
            exit = Exit::Failure;
        }
    }
    Ok(exit)
}
