#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Check,
    Write,
    Evaluate,
    Format,
    Build,
    Install,
    Finish,
}

impl Stage {
    pub(crate) const ALL: [Self; 7] = [
        Self::Check,
        Self::Write,
        Self::Evaluate,
        Self::Format,
        Self::Build,
        Self::Install,
        Self::Finish,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Progress {
    pub stage: Stage,
    pub count: Count,
    pub line: String,
}

impl Progress {
    pub(crate) fn at(stage: Stage) -> Self {
        Self {
            stage,
            count: Count::default(),
            line: String::new(),
        }
    }

    pub(crate) fn read(&mut self, line: &str) {
        self.count.read(line);
        line.clone_into(&mut self.line);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Count {
    expected: u64,
    done: u64,
}

impl Count {
    fn read(&mut self, nix_line: &str) {
        let line = nix_line.trim_start();
        let announced = line.contains(" will be fetched") || line.contains(" will be built");
        let fetched = line.starts_with("copying path ") && line.contains("' from '");
        if announced {
            self.expected += line
                .split_whitespace()
                .find_map(|word| word.parse::<u64>().ok())
                .unwrap_or(1);
        } else if fetched || line.starts_with("building '") {
            self.done += 1;
        }
    }

    pub(crate) fn percent(self) -> Option<u16> {
        let percent = (self.done.min(self.expected) * 100).checked_div(self.expected)?;
        u16::try_from(percent).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nix_announces_and_does_gives_the_percentage() {
        let mut progress = Progress::at(Stage::Build);
        assert_eq!(progress.count.percent(), None);

        for line in [
            "copying path '/nix/store/a.drv' to 'local'...",
            "this derivation will be built:",
            "  /nix/store/a.drv",
            "these 3 paths will be fetched (10.0 MiB download, 40.0 MiB unpacked):",
            "copying path '/nix/store/b' from 'https://cache.nixos.org'...",
            "copying path '/nix/store/c' from 'https://cache.nixos.org'...",
            "building '/nix/store/a.drv'...",
        ] {
            progress.read(line);
        }

        assert_eq!(progress.count.percent(), Some(75));
    }
}
