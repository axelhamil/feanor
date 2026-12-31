use feanor_kit::{Invocation, Revision};

use crate::settings::Config;

const CACHE_MISSES: [&str; 2] = ["local builds are disabled", "Unable to start any build"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    CacheLacksVersion,
    Failed,
}

pub(crate) fn target(repo: &str, to: &Revision) -> String {
    format!("git+file://{repo}?rev={to}")
}

#[must_use]
pub(crate) fn rebuild(
    config: &Config,
    repo: &str,
    to: &Revision,
    variant: Option<&str>,
) -> Invocation {
    let flake = format!("{}#{}", target(repo, to), config.host);
    let mut invocation = Invocation::new(
        &config.rebuild_command,
        &[config.operation.as_str(), "--flake", &flake],
    );
    if !config.allow_local_build {
        invocation.args.extend(
            [
                "--option",
                "max-jobs",
                "0",
                "--option",
                "always-allow-substitutes",
                "true",
            ]
            .map(str::to_owned),
        );
    }
    if let Some(variant) = variant {
        invocation
            .args
            .extend(["--specialisation".to_owned(), variant.to_owned()]);
    }
    invocation
}

#[must_use]
pub(crate) fn classify(log: &str) -> Failure {
    if CACHE_MISSES.iter().any(|miss| log.contains(miss)) {
        return Failure::CacheLacksVersion;
    }
    Failure::Failed
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::settings::Operation;

    fn config(operation: Operation, allow_local_build: bool) -> Config {
        Config {
            host: "machine".to_owned(),
            state_dir: PathBuf::from("/state"),
            checkout: None,
            sources: Vec::new(),
            operation,
            rebuild_command: "/bin/nixos-rebuild".to_owned(),
            allow_local_build,
            allowed_signers: None,
        }
    }

    #[test]
    fn without_local_builds_the_rebuild_only_substitutes() {
        let invocation = rebuild(
            &config(Operation::Boot, false),
            "/repo",
            &"abc".parse().unwrap(),
            None,
        );

        assert_eq!(
            invocation.command_line(),
            "/bin/nixos-rebuild boot --flake git+file:///repo?rev=abc#machine --option max-jobs 0 --option always-allow-substitutes true"
        );
    }

    #[test]
    fn a_missing_cache_entry_waits_and_anything_else_fails() {
        assert_eq!(
            classify("error: you're trying to build, but local builds are disabled\n"),
            Failure::CacheLacksVersion
        );
        assert_eq!(
            classify("error: Unable to start any build; either increase '--max-jobs'\n"),
            Failure::CacheLacksVersion
        );
        assert_eq!(
            classify("error: attribute 'machine' missing\n"),
            Failure::Failed
        );
    }
}
