#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    NotBuilt,
    LeftOver(String),
    Identical,
    NotFinished,
    Differs,
}

pub const REPRODUCIBILITY_HEADING: &str = "## Reproducibility";
pub const REPRODUCIBILITY_INTRO: &str = "Each system is built, then built again with `nix build --rebuild` and compared. A difference is expected now and then and fails nothing.";

const NOT_BUILT: &str = "the system did not build, see the job log.";
const LEFT_OVER: &str = ".check` is left from an earlier run and cannot be removed, so a difference could not be told apart; remove it as root and run again.";
const IDENTICAL: &str = "the rebuild is identical.";
const NOT_FINISHED: &str = "the rebuild did not finish, see the job log.";
const DIFFERS: &str = "the rebuild differs from the first build.";

impl Verdict {
    #[must_use]
    pub fn line(&self, host: &str) -> String {
        let verdict = match self {
            Self::NotBuilt => NOT_BUILT.to_owned(),
            Self::LeftOver(path) => format!("`{path}{LEFT_OVER}"),
            Self::Identical => IDENTICAL.to_owned(),
            Self::NotFinished => NOT_FINISHED.to_owned(),
            Self::Differs => DIFFERS.to_owned(),
        };
        format!("- `{host}`: {verdict}")
    }

    #[must_use]
    pub fn parse(line: &str) -> Option<(&str, Self)> {
        let (host, verdict) = line.strip_prefix("- `")?.split_once("`: ")?;
        if host.is_empty() || host.contains('`') {
            return None;
        }

        let verdict = match verdict {
            NOT_BUILT => Self::NotBuilt,
            IDENTICAL => Self::Identical,
            NOT_FINISHED => Self::NotFinished,
            DIFFERS => Self::Differs,
            other => {
                let path = other.strip_prefix('`')?;
                Self::LeftOver(path.strip_suffix(LEFT_OVER).unwrap_or(path).to_owned())
            }
        };
        Some((host, verdict))
    }

    #[must_use]
    pub fn finished(&self) -> bool {
        matches!(self, Self::Identical | Self::Differs)
    }

    #[must_use]
    pub fn rebuilt(&self) -> bool {
        matches!(self, Self::Identical | Self::NotFinished | Self::Differs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reproducibility_line_parses_back_to_its_verdict() {
        let verdicts = [
            Verdict::NotBuilt,
            Verdict::LeftOver("/nix/store/abc-nixos-system".to_owned()),
            Verdict::Identical,
            Verdict::NotFinished,
            Verdict::Differs,
        ];
        for verdict in verdicts {
            let line = verdict.line("example");
            assert_eq!(Verdict::parse(&line), Some(("example", verdict)), "{line}");
        }
    }

    #[test]
    fn the_reproducibility_lines_keep_the_shell_text() {
        assert_eq!(
            Verdict::Differs.line("example"),
            "- `example`: the rebuild differs from the first build."
        );
        assert_eq!(
            Verdict::LeftOver("/nix/store/p".to_owned()).line("example"),
            "- `example`: `/nix/store/p.check` is left from an earlier run and cannot be removed, so a difference could not be told apart; remove it as root and run again."
        );
    }

    #[test]
    fn other_lines_are_no_verdict() {
        for line in [
            REPRODUCIBILITY_HEADING,
            "- ``: the rebuild is identical.",
            "- `example`: something else.",
            "<summary>diffoscope of example, first 200 lines</summary>",
        ] {
            assert_eq!(Verdict::parse(line), None, "{line}");
        }
    }

    #[test]
    fn a_verdict_tells_whether_the_rebuild_finished_and_ran() {
        assert!(Verdict::Identical.finished() && Verdict::Identical.rebuilt());
        assert!(Verdict::Differs.finished() && Verdict::Differs.rebuilt());
        assert!(!Verdict::NotFinished.finished() && Verdict::NotFinished.rebuilt());
        assert!(!Verdict::NotBuilt.finished() && !Verdict::NotBuilt.rebuilt());
        assert!(!Verdict::LeftOver(String::new()).finished());
        assert!(!Verdict::LeftOver(String::new()).rebuilt());
    }
}
