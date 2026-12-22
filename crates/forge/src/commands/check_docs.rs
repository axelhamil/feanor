#![expect(clippy::print_stderr, clippy::print_stdout)]

use std::path::Path;
use std::process::ExitCode;

use forge_check_docs::{self as check_docs, CheckDocsError};
use forge_kit::Exit;

use super::finish;

pub fn check_docs_command(root: &Path) -> ExitCode {
    finish("check-docs", run(root))
}

fn run(root: &Path) -> Result<Exit, CheckDocsError> {
    let outcome = check_docs::run(root)?;
    if outcome.passed() {
        println!("{}", outcome.summary());
        return Ok(Exit::Success);
    }

    for problem in &outcome.problems {
        eprintln!("{problem}");
    }
    eprintln!("{}", outcome.summary());
    Ok(Exit::Failure)
}
