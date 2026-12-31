mod infra;
pub(crate) mod scan;

use std::io::Write;
use std::path::Path;

use feanor_kit::{Coded, Exit, PatternInvalid, ProviderFailure};

const HEADER: &str = "A VM started without testMachineScript (lib/testing) gets QEMU's default network card, which OVMF boots over PXE before the disk:";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("vm-launchers: {0}")]
    Read(#[from] ProviderFailure),
    #[error("vm-launchers: {0}")]
    Pattern(#[from] PatternInvalid),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Read(_) => "CI_VM_LAUNCHERS_READ_PROVIDER_FAILURE",
            Self::Pattern(error) => error.code(),
        }
    }
}

pub fn run(flake: &Path, run_scripts: &[String], err: &mut dyn Write) -> Result<Exit, Error> {
    let scripts = infra::scripts(flake)?;
    let problems = scan::problems(&scripts, run_scripts)?;
    if problems.is_empty() {
        return Ok(Exit::Success);
    }

    let _ = writeln!(err, "{HEADER}");
    for problem in &problems {
        let _ = writeln!(err, "{problem}");
    }
    Ok(Exit::Failure)
}
