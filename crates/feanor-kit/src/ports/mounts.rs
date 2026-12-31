use std::io;
use std::path::{Path, PathBuf};

pub trait Mounts {
    fn mount_read_only(&self, device: &str, options: &str) -> io::Result<ReadOnlyMount<'_>>;
}

type Release<'a> = Box<dyn FnOnce(&Path) + 'a>;

pub struct ReadOnlyMount<'a> {
    path: PathBuf,
    release: Option<Release<'a>>,
}

impl<'a> ReadOnlyMount<'a> {
    #[must_use]
    pub fn new(path: PathBuf, release: impl FnOnce(&Path) + 'a) -> Self {
        Self {
            path,
            release: Some(Box::new(release)),
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ReadOnlyMount<'_> {
    fn drop(&mut self) {
        if let Some(release) = self.release.take() {
            release(&self.path);
        }
    }
}
