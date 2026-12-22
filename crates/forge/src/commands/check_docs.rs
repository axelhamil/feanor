#![expect(clippy::print_stderr, clippy::print_stdout)]

use std::path::Path;
use std::process::ExitCode;

use forge_check_docs as check_docs;

pub fn check_docs_command(root: &Path) -> ExitCode {
    let outcome = match check_docs::run(root) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("check-docs: {error}");
            return ExitCode::FAILURE;
        }
    };

    if outcome.passed() {
        println!("{}", outcome.summary());
        return ExitCode::SUCCESS;
    }
    for problem in &outcome.problems {
        eprintln!("{problem}");
    }
    eprintln!("{}", outcome.summary());
    ExitCode::FAILURE
}
