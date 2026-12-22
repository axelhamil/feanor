#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    Line(String),
    StartsWith(String),
}

impl Expect {
    pub fn starts_with(prefix: &str) -> Self {
        Self::StartsWith(prefix.to_owned())
    }

    pub(crate) fn matches(&self, line: &str) -> bool {
        match self {
            Self::Line(expected) => line == expected,
            Self::StartsWith(prefix) => line.starts_with(prefix),
        }
    }
}

impl From<&str> for Expect {
    fn from(line: &str) -> Self {
        Self::Line(line.to_owned())
    }
}

impl From<String> for Expect {
    fn from(line: String) -> Self {
        Self::Line(line)
    }
}
