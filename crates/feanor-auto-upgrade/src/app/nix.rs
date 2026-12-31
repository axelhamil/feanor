use std::path::Path;
use std::time::Duration;

use feanor_kit::{Answer, Commands, Files, Invocation, Revision};

use crate::domain::apply;
use crate::settings::{Config, Operation};

const EVAL_TIMEOUT: Duration = Duration::from_mins(30);
const DIFF_TIMEOUT: Duration = Duration::from_mins(10);

#[must_use]
pub(crate) fn kept_variant(
    commands: &dyn Commands,
    files: &dyn Files,
    config: &Config,
    repo: &str,
    to: &Revision,
    running_variant: &Path,
) -> Option<String> {
    if config.operation == Operation::Boot {
        return None;
    }
    let text = String::from_utf8(files.read(running_variant).ok()?).ok()?;
    if text.is_empty() {
        return None;
    }
    let variant = text.trim_end_matches('\n');

    let attribute = format!(
        "{}#nixosConfigurations.{}.config.specialisation",
        apply::target(repo, to),
        config.host
    );
    let answer = commands
        .run(
            &Invocation::new(
                "nix",
                &[
                    "eval",
                    "--json",
                    &attribute,
                    "--apply",
                    "builtins.attrNames",
                ],
            )
            .timeout(EVAL_TIMEOUT)
            .loud(),
        )
        .ok()
        .filter(Answer::succeeded)?;
    let variants: Vec<String> = serde_json::from_str(&answer.stdout).ok()?;
    variants
        .iter()
        .any(|name| name == variant)
        .then(|| variant.to_owned())
}

#[must_use]
pub(crate) fn closure_changes(commands: &dyn Commands, old: &Path, new: &Path) -> Option<String> {
    let old = old.display().to_string();
    let new = new.display().to_string();
    let answer = commands
        .run(&Invocation::new("nvd", &["diff", &old, &new]).timeout(DIFF_TIMEOUT))
        .unwrap_or_default();
    let changes = answer
        .stdout
        .lines()
        .filter(|line| line.starts_with("Closure size:"))
        .collect::<Vec<_>>()
        .join("\n");
    Some(changes).filter(|changes| !changes.is_empty())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use feanor_kit::{Machine, RunError};

    use super::*;
    use crate::domain::apply::rebuild;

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

    struct Eval(&'static str);

    impl Commands for Eval {
        fn run(&self, invocation: &Invocation) -> Result<Answer, RunError> {
            assert_eq!(
                invocation.command_line(),
                "nix eval --json git+file:///repo?rev=to#nixosConfigurations.machine.config.specialisation --apply builtins.attrNames"
            );
            Ok(Answer::ok(self.0))
        }
    }

    fn running_variant(name: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specialisation");
        fs::write(&path, name).unwrap();
        (dir, path)
    }

    #[test]
    fn a_switch_keeps_the_running_variant_when_the_new_version_still_has_it() {
        let (_dir, path) = running_variant("gaming\n");
        let to: Revision = "to".parse().unwrap();
        let switch = config(Operation::Switch, true);

        let kept = kept_variant(
            &Eval(r#"["gaming","work"]"#),
            &Machine::new(None),
            &switch,
            "/repo",
            &to,
            &path,
        );
        assert_eq!(kept.as_deref(), Some("gaming"));
        assert_eq!(
            rebuild(&switch, "/repo", &to, kept.as_deref()).command_line(),
            "/bin/nixos-rebuild switch --flake git+file:///repo?rev=to#machine --specialisation gaming"
        );
        assert_eq!(
            kept_variant(
                &Eval(r#"["work"]"#),
                &Machine::new(None),
                &switch,
                "/repo",
                &to,
                &path
            ),
            None
        );
        assert_eq!(
            kept_variant(
                &Eval(r#"["gaming"]"#),
                &Machine::new(None),
                &config(Operation::Boot, true),
                "/repo",
                &to,
                &path
            ),
            None
        );
    }
}
