use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

use feanor_kit::{Answer, Coded, Commands, Exit, Git, Invocation, Machine};

use crate::jobs::{self, EVALUATION_TIMEOUT};

const USAGE: &str = "usage: drv-unchanged <base rev or branch> [--commits <range>]";
const PINNED: &str = r#"host: (host.extendModules { modules = [ ({ lib, ... }: { system.configurationRevision = lib.mkForce "pinned"; }) ]; }).config.system.build.toplevel.drvPath"#;
const TRAILERS: &str = "--format=%(trailers:key=Drv-change,valueonly)";
const BLOCKED: &str = "A host derivation changed and no commit declares it. If the change is intended, add a `Drv-change: <reason>` trailer to a commit of this branch.";
const REPORTED: &str = "A host derivation changed. Only a `refactor` PR must keep every derivation, so this change is reported, not blocked.";
const UNEVALUATED: &str = "A host did not evaluate: the job log has the error.";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("drv-unchanged: {0} is not a commit")]
    Base(String),
    #[error("drv-unchanged: {0} failed")]
    Failed(String),
    #[error("drv-unchanged: {0}")]
    Hosts(#[from] jobs::JobsError),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_DRV_UNCHANGED_USAGE",
            Self::Base(_) => "CI_DRV_UNCHANGED_BASE_NOT_FOUND",
            Self::Failed(_) => "CI_DRV_UNCHANGED_COMMAND_PROVIDER_FAILURE",
            Self::Hosts(error) => error.code(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Unchanged,
    Changed,
    NewHost,
    EvaluationFailed,
}

impl Verdict {
    fn label(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Changed => "changed",
            Self::NewHost => "new host",
            Self::EvaluationFailed => "evaluation failed",
        }
    }

    fn is_change(self) -> bool {
        matches!(self, Self::Changed | Self::NewHost)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    Block,
    Report,
}

impl Policy {
    fn of(title: Option<&str>) -> Self {
        match title {
            Some(title) if !is_refactor(title) => Self::Report,
            _ => Self::Block,
        }
    }
}

fn is_refactor(title: &str) -> bool {
    let Some(rest) = title.strip_prefix("refactor") else {
        return false;
    };
    let rest = match rest.strip_prefix('(') {
        Some(scoped) => match scoped.split_once(')') {
            Some((_, after)) => after,
            None => return false,
        },
        None => rest,
    };
    let rest = rest.strip_prefix('!').unwrap_or(rest);
    rest.starts_with(':')
}

struct Request {
    base: String,
    commits: Option<String>,
}

impl Request {
    fn parse(args: &[OsString]) -> Option<Self> {
        let args: Vec<&str> = args.iter().map(|arg| arg.to_str()).collect::<Option<_>>()?;
        match args.as_slice() {
            [base] if !base.starts_with('-') => Some(Self {
                base: (*base).to_owned(),
                commits: None,
            }),
            [base, "--commits", range] if !base.starts_with('-') => Some(Self {
                base: (*base).to_owned(),
                commits: Some((*range).to_owned()),
            }),
            _ => None,
        }
    }

    fn range(&self) -> String {
        self.commits
            .clone()
            .unwrap_or_else(|| format!("{}..HEAD", self.base))
    }
}

struct Compared {
    host: String,
    verdict: Verdict,
}

struct Outcome {
    markdown: String,
    passed: bool,
}

struct Guard<'a> {
    commands: &'a dyn Commands,
    git: Git<'a>,
}

impl<'a> Guard<'a> {
    fn new(commands: &'a dyn Commands) -> Self {
        Self {
            commands,
            git: Git::new(commands, "."),
        }
    }

    fn stdout(&self, invocation: &Invocation) -> Option<String> {
        self.commands
            .run(invocation)
            .ok()
            .filter(Answer::succeeded)
            .map(|answer| answer.stdout)
    }

    fn git(&self, args: &[&str]) -> Result<String, Error> {
        self.git
            .loud(args)
            .ok()
            .filter(Answer::succeeded)
            .map(|answer| answer.line().to_owned())
            .ok_or_else(|| Error::Failed(format!("git {}", args.join(" "))))
    }

    fn nix(&self, args: &[&str]) -> Option<String> {
        self.stdout(
            &Invocation::new("nix", args)
                .timeout(EVALUATION_TIMEOUT)
                .loud(),
        )
    }

    fn base_flake(&self, base: &str) -> Result<String, Error> {
        let commit = format!("{base}^{{commit}}");
        let rev = self
            .git(&["rev-parse", "--verify", "--quiet", &commit])
            .map_err(|_| Error::Base(base.to_owned()))?;
        let top = self.git(&["rev-parse", "--show-toplevel"])?;
        Ok(format!("git+file://{}?rev={rev}", escaped(Path::new(&top))))
    }

    fn system(&self) -> Result<String, Error> {
        let args = [
            "eval",
            "--impure",
            "--raw",
            "--expr",
            "builtins.currentSystem",
        ];
        self.nix(&args)
            .ok_or_else(|| Error::Failed(format!("nix {}", args.join(" "))))
    }

    fn base_hosts(&self, flake: &str) -> Option<Vec<String>> {
        let installable = format!("{flake}#nixosConfigurations");
        let names = self.nix(&[
            "eval",
            "--json",
            &installable,
            "--apply",
            "builtins.attrNames",
        ])?;
        serde_json::from_str(&names).ok()
    }

    fn drv(&self, flake: &str, host: &str) -> Option<String> {
        let installable = format!("{flake}#nixosConfigurations.{host}");
        self.nix(&["eval", "--raw", &installable, "--apply", PINNED])
    }

    fn verdict(&self, base: &str, base_hosts: Option<&[String]>, host: &str) -> Verdict {
        let Some(after) = self.drv(".", host) else {
            return Verdict::EvaluationFailed;
        };
        let Some(base_hosts) = base_hosts else {
            return Verdict::EvaluationFailed;
        };
        if !base_hosts.iter().any(|name| name == host) {
            return Verdict::NewHost;
        }
        match self.drv(base, host) {
            None => Verdict::EvaluationFailed,
            Some(before) if before == after => Verdict::Unchanged,
            Some(_) => Verdict::Changed,
        }
    }

    fn reason(&self, range: &str) -> Result<Option<String>, Error> {
        let trailers = self.git(&["log", TRAILERS, range])?;
        Ok(trailers
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_owned))
    }

    fn compare(&self, base: &str, system: &str) -> Result<Vec<Compared>, Error> {
        let hosts: Vec<String> = jobs::ci(self.commands, &format!("hosts.{system}"))?;
        let base_hosts = self.base_hosts(base);
        Ok(hosts
            .into_iter()
            .map(|host| Compared {
                verdict: self.verdict(base, base_hosts.as_deref(), &host),
                host,
            })
            .collect())
    }

    fn check(&self, request: &Request, policy: Policy) -> Result<Outcome, Error> {
        let base = self.base_flake(&request.base)?;
        let system = self.system()?;
        let compared = self.compare(&base, &system)?;

        let unevaluated = compared
            .iter()
            .any(|host| host.verdict == Verdict::EvaluationFailed);
        let mut markdown = table(&system, &compared);
        if unevaluated {
            let _ = write!(markdown, "\n{UNEVALUATED}\n");
        }

        let changed = compared.iter().any(|host| host.verdict.is_change());
        if !changed {
            return Ok(Outcome {
                markdown,
                passed: !unevaluated,
            });
        }

        let declared = self.reason(&request.range())?;
        let _ = write!(markdown, "\n{}\n", closing(declared.as_deref(), policy));
        let blocked = declared.is_none() && policy == Policy::Block;
        Ok(Outcome {
            markdown,
            passed: !unevaluated && !blocked,
        })
    }
}

fn table(system: &str, compared: &[Compared]) -> String {
    let mut markdown = format!("### Derivations ({system})\n\n");
    for Compared { host, verdict } in compared {
        let _ = writeln!(markdown, "- {host}: {}", verdict.label());
    }
    markdown
}

fn closing(declared: Option<&str>, policy: Policy) -> String {
    match (declared, policy) {
        (Some(reason), _) => format!("Declared: {reason}"),
        (None, Policy::Block) => BLOCKED.to_owned(),
        (None, Policy::Report) => REPORTED.to_owned(),
    }
}

fn escaped(path: &Path) -> String {
    path.to_string_lossy()
        .bytes()
        .fold(String::new(), |mut url, byte| {
            if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
                url.push(char::from(byte));
            } else {
                let _ = write!(url, "%{byte:02X}");
            }
            url
        })
}

pub fn run(
    args: &[OsString],
    title: Option<&str>,
    machine: &Machine,
    out: &mut dyn Write,
) -> Result<Exit, Error> {
    if matches!(
        args.first().and_then(|arg| arg.to_str()),
        Some("-h" | "--help")
    ) {
        let _ = writeln!(out, "{USAGE}");
        return Ok(Exit::Success);
    }

    let request = Request::parse(args).ok_or(Error::Usage)?;
    let guard = Guard::new(machine);
    let outcome = guard.check(&request, Policy::of(title))?;

    let _ = out.write_all(outcome.markdown.as_bytes());
    if outcome.passed {
        return Ok(Exit::Success);
    }
    Ok(Exit::Failure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_refactor_title_blocks() {
        for title in [
            "refactor: move the host files",
            "refactor(hosts): move the host files",
            "refactor!: drop the registry",
            "refactor(hosts)!: drop the registry",
        ] {
            assert_eq!(Policy::of(Some(title)), Policy::Block, "{title}");
        }
        for title in [
            "feat: add a feature",
            "chore: lock flake inputs",
            "refactoring: not a type",
            "refactor(unclosed: scope",
            "fix(refactor): a refactor scope",
        ] {
            assert_eq!(Policy::of(Some(title)), Policy::Report, "{title}");
        }
        assert_eq!(Policy::of(None), Policy::Block);
    }
}
