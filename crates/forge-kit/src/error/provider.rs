use std::io;
use std::path::PathBuf;

use super::coded::Coded;

#[derive(Debug, thiserror::Error)]
#[error("cannot {action} {}: {source}", path.display())]
pub struct ProviderFailure {
    pub action: &'static str,
    pub path: PathBuf,
    #[source]
    pub source: io::Error,
}

impl Coded for ProviderFailure {
    fn code(&self) -> &'static str {
        "SYSTEM_PROVIDER_FAILURE"
    }
}
