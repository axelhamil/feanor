use std::io;
use std::path::{Path, PathBuf};

use super::coded::Coded;

#[derive(Debug, thiserror::Error)]
#[error("cannot {action} {}: {source}", path.display())]
pub struct ProviderFailure {
    pub action: &'static str,
    pub path: PathBuf,
    #[source]
    pub source: io::Error,
}

impl ProviderFailure {
    pub fn of(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        let path = path.to_path_buf();
        move |source| Self {
            action,
            path,
            source,
        }
    }
}

impl Coded for ProviderFailure {
    fn code(&self) -> &'static str {
        "SYSTEM_PROVIDER_FAILURE"
    }
}
