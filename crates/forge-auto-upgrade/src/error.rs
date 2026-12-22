use std::io;
use std::path::PathBuf;

use forge_kit::PatternInvalid;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("git {0} failed")]
    Git(String),
    #[error(transparent)]
    Pattern(#[from] PatternInvalid),
    #[error("cannot {action} {}: {source}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
