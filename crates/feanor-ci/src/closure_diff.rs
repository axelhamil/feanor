use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

use feanor_kit::{Coded, Commands, Exit, Git, Invocation, Revision, RunError};

use crate::jobs::{self, EVALUATION_OUTPUT_LIMIT};

const NOT_BUILT: &str = "Not built: it needs a kernel that is not in the binary cache yet, and PRs never compile one. The push to `develop` after the merge builds and caches it.";
const NEW_HOST: &str = "new host";
const FENCE: &str = "```";
const NO_BUILD: &str = "false";
const BUILD_TIMEOUT: Duration = Duration::from_hours(24);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("closure-diff: .#ci.hosts is not a list of hosts: {0}")]
    Hosts(#[source] serde_json::Error),
    #[error("closure-diff: {0}")]
    Nvd(#[source] RunError),
    #[error("closure-diff: cannot write the report: {0}")]
    Print(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Hosts(_) => "CI_CLOSURE_DIFF_HOSTS_INVALID",
            Self::Nvd(_) => "CI_CLOSURE_DIFF_NVD_PROVIDER_FAILURE",
            Self::Print(_) => "CI_CLOSURE_DIFF_OUTPUT_PROVIDER_FAILURE",
        }
    }
}

pub struct Environment {
    pub build: String,
    pub flake_dir: PathBuf,
}

enum Stop {
    Child(Exit),
    Failed(Error),
}

impl From<Exit> for Stop {
    fn from(exit: Exit) -> Self {
        Self::Child(exit)
    }
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

struct Differ<'a> {
    commands: &'a dyn Commands,
    out: &'a mut dyn Write,
}

impl Differ<'_> {
    fn say(&mut self, line: &str) -> Result<(), Error> {
        writeln!(self.out, "{line}").map_err(Error::Print)
    }

    fn compare(&mut self, base: &Revision, no_build: bool, dir: &str) -> Result<(), Stop> {
        let base = format!("git+file://{dir}?rev={}", self.commit(base)?);
        let system = jobs::eval(
            self.commands,
            &["--impure", "--raw", "--expr", "builtins.currentSystem"],
        )?;
        self.say(&format!("### Closure diff ({system})"))?;
        if no_build {
            self.say("")?;
            self.say(NOT_BUILT)?;
            return Ok(());
        }

        for host in self.hosts(&system)? {
            self.compare_host(&base, &host)?;
        }
        Ok(())
    }

    fn compare_host(&mut self, base: &str, host: &str) -> Result<(), Stop> {
        let after = self.toplevel(".", host)?;
        self.say("")?;
        self.say(&format!("#### {host}"))?;
        self.say(FENCE)?;

        if self.has_host(base, host) {
            let before = self.toplevel(base, host)?;
            self.nvd_diff(&before, &after)?;
        } else {
            self.say(NEW_HOST)?;
        }

        self.say(FENCE)?;
        Ok(())
    }

    fn commit(&self, base: &Revision) -> Result<String, Exit> {
        let resolved = Git::new(self.commands, ".")
            .loud(&["rev-parse", base.as_str()])
            .unwrap_or_default();
        if !resolved.succeeded() {
            return Err(Exit::Child(resolved.exit_code()));
        }
        Ok(resolved.line().to_owned())
    }

    fn hosts(&self, system: &str) -> Result<Vec<String>, Stop> {
        let installable = format!(".#ci.hosts.{system}");
        let json = jobs::eval(self.commands, &["--json", &installable])?;
        Ok(serde_json::from_str(&json).map_err(Error::Hosts)?)
    }

    fn has_host(&self, flake: &str, host: &str) -> bool {
        let installable = format!("{flake}#nixosConfigurations");
        let has_it = format!("hosts: hosts ? \"{host}\"");
        jobs::eval(self.commands, &["--json", &installable, "--apply", &has_it])
            .is_ok_and(|answer| answer.trim_end() == "true")
    }

    fn toplevel(&self, flake: &str, host: &str) -> Result<String, Exit> {
        let installable =
            format!("{flake}#nixosConfigurations.{host}.config.system.build.toplevel");
        let nix_build = Invocation::new(
            "nix",
            &["build", "--no-link", "--print-out-paths", &installable],
        )
        .timeout(BUILD_TIMEOUT)
        .output_limit(EVALUATION_OUTPUT_LIMIT)
        .loud();
        let built = self.commands.run(&nix_build).unwrap_or_default();
        if !built.succeeded() {
            return Err(Exit::Child(built.exit_code()));
        }
        Ok(built.line().to_owned())
    }

    fn nvd_diff(&mut self, before: &str, after: &str) -> Result<(), Stop> {
        self.out.flush().map_err(Error::Print)?;
        let nvd = Invocation::new("nvd", &["diff", before, after]).attached();
        let compared = self.commands.run(&nvd).map_err(Error::Nvd)?;
        if !compared.succeeded() {
            return Err(Exit::Child(compared.exit_code()).into());
        }
        Ok(())
    }
}

pub fn run(
    base: &Revision,
    no_build: bool,
    environment: &Environment,
    commands: &dyn Commands,
    out: &mut dyn Write,
) -> Result<Exit, Error> {
    let no_build = no_build || environment.build == NO_BUILD;
    let dir = environment.flake_dir.display().to_string();
    match (Differ { commands, out }).compare(base, no_build, &dir) {
        Ok(()) => Ok(Exit::Success),
        Err(Stop::Child(exit)) => Ok(exit),
        Err(Stop::Failed(error)) => Err(error),
    }
}
