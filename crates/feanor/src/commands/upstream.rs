#![expect(clippy::disallowed_methods, clippy::print_stdout)]

use std::env;
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use feanor_kit::{Console, Exit, Machine, find_in_path};
use feanor_upstream::{self as upstream, Context, Error, Parsed, Ports};

use super::finish;

pub(crate) fn upstream_command(args: &[OsString]) -> ExitCode {
    finish("feanor upstream", run(args))
}

fn run(args: &[OsString]) -> Result<Exit, Error> {
    let options = match upstream::parse(args)? {
        Parsed::Run(options) => options,
        Parsed::Help => {
            print!("{}", upstream::USAGE);
            return Ok(Exit::Success);
        }
    };

    let context = Context {
        ci: env::var("GITHUB_ACTIONS").is_ok_and(|value| value == "true"),
        gh: find_in_path("gh", env::var("PATH").unwrap_or_default())
            .map(|path| path.display().to_string()),
    };
    let machine = Machine::new(None);
    let mut ports = Ports {
        commands: &machine,
        storage: &machine,
        terminal: &mut Console::stdio(None),
        out: &mut io::stdout(),
    };
    upstream::sync(&options, &context, &mut ports)?;
    Ok(Exit::Success)
}
