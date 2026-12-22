use std::collections::BTreeSet;

use forge_kit::{Pattern, PatternInvalid};

pub(crate) static LAUNCHER: Pattern = Pattern::new(r"(create_\w*machine)\(");
pub(crate) static DEFINED_LAUNCHER: Pattern = Pattern::new(r"def (create_\w*machine)\(");
pub(crate) static THROUGH_HELPER: Pattern = Pattern::new(r"^\s*start_command=machine_command\(");
pub(crate) static HAND_BUILT: Pattern = Pattern::new(r"\[\s*(qemu|secure_machine)\s*,");

pub(super) struct Script {
    pub(super) name: String,
    pub(super) text: String,
}

struct Found<'a> {
    name: &'a str,
    line: usize,
    before: &'a str,
    after: &'a str,
}

impl Found<'_> {
    fn is_call(&self) -> bool {
        let continues_a_name = |last: char| last.is_alphanumeric() || last == '_' || last == '.';
        !self.before.ends_with(continues_a_name) && !self.before.ends_with("def ")
    }
}

impl Script {
    fn find(&self, pattern: &'static Pattern) -> Result<Vec<Found<'_>>, PatternInvalid> {
        let found = pattern
            .captures_iter(&self.text)?
            .filter_map(|captures| {
                let whole = captures.get(0)?;
                let before = self.text.get(..whole.start())?;
                Some(Found {
                    name: captures.get(1)?.as_str(),
                    line: before.matches('\n').count() + 1,
                    before,
                    after: self.text.get(whole.end()..)?,
                })
            })
            .collect();
        Ok(found)
    }

    fn bypasses(&self, helpers: &BTreeSet<&str>) -> Result<Vec<String>, PatternInvalid> {
        let mut problems = Vec::new();
        for call in self.find(&LAUNCHER)? {
            if !call.is_call()
                || helpers.contains(call.name)
                || THROUGH_HELPER.is_match(call.after)?
            {
                continue;
            }
            problems.push(format!(
                "modules/{}:{}: {} needs start_command=machine_command(...)",
                self.name, call.line, call.name
            ));
        }
        Ok(problems)
    }

    fn hand_built(&self) -> Result<Vec<String>, PatternInvalid> {
        let problems = self
            .find(&HAND_BUILT)?
            .iter()
            .map(|built| {
                format!(
                    "modules/{}:{}: a {} command built by hand, not by machine_command",
                    self.name, built.line, built.name
                )
            })
            .collect();
        Ok(problems)
    }
}

pub(super) fn problems(
    scripts: &[Script],
    run_scripts: &[String],
) -> Result<Vec<String>, PatternInvalid> {
    let mut helpers = BTreeSet::new();
    for script in scripts {
        let defined = script.find(&DEFINED_LAUNCHER)?;
        helpers.extend(defined.iter().map(|launcher| launcher.name));
    }

    let mut problems = Vec::new();
    for script in scripts {
        if !run_scripts.contains(&script.name) {
            problems.extend(script.bypasses(&helpers)?);
        }
        problems.extend(script.hand_built()?);
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(scripts: &[(&str, &str)]) -> Vec<String> {
        let scripts: Vec<Script> = scripts
            .iter()
            .map(|(name, text)| Script {
                name: (*name).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
        problems(&scripts, &["perf.py".to_owned()]).unwrap()
    }

    #[test]
    fn a_launcher_defined_under_modules_is_allowed_in_every_script() {
        assert_eq!(
            found(&[
                ("a.py", "m = create_uefi_machine(disk)\n"),
                ("b.py", "def create_uefi_machine(disk):\n    pass\n"),
            ]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn machine_command_may_start_on_the_next_line() {
        assert_eq!(
            found(&[(
                "a.py",
                "m = create_machine(\n    start_command=machine_command(disk))\n"
            )]),
            Vec::<String>::new()
        );
        assert_eq!(
            found(&[("a.py", "\nm = create_machine(\n    name=\"x\")\n")]),
            ["modules/a.py:2: create_machine needs start_command=machine_command(...)"]
        );
    }

    #[test]
    fn a_method_or_a_longer_name_is_not_a_launcher() {
        assert_eq!(
            found(&[("a.py", "self.create_x_machine(1)\nre_create_machine(1)\n")]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_run_script_may_start_a_machine_but_never_build_qemu_by_hand() {
        assert_eq!(
            found(&[("perf.py", "m = create_machine(run)\nc = [ qemu, \"-m\"]\n")]),
            ["modules/perf.py:2: a qemu command built by hand, not by machine_command"]
        );
    }

    #[test]
    fn problems_keep_file_order_then_launchers_then_hand_built() {
        assert_eq!(
            found(&[
                (
                    "a.py",
                    "c = [secure_machine,\n]\nm = create_test_machine()\n"
                ),
                ("b.py", "m = create_machine()\n"),
            ]),
            [
                "modules/a.py:3: create_test_machine needs start_command=machine_command(...)",
                "modules/a.py:1: a secure_machine command built by hand, not by machine_command",
                "modules/b.py:1: create_machine needs start_command=machine_command(...)",
            ]
        );
    }
}
