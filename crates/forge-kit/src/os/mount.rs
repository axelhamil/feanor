#![expect(clippy::disallowed_methods)]

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::invocation::Invocation;
use crate::ports::commands::Commands;

static NEXT_MOUNT: AtomicU32 = AtomicU32::new(0);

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

pub struct TempMounts<'a> {
    commands: &'a dyn Commands,
    root: PathBuf,
}

impl<'a> TempMounts<'a> {
    #[must_use]
    pub fn new(commands: &'a dyn Commands) -> Self {
        Self::under(commands, env::temp_dir())
    }

    #[must_use]
    pub fn under(commands: &'a dyn Commands, root: PathBuf) -> Self {
        Self { commands, root }
    }

    fn unique_dir(&self) -> io::Result<PathBuf> {
        loop {
            let number = NEXT_MOUNT.fetch_add(1, Ordering::Relaxed);
            let dir = self
                .root
                .join(format!("forge-mount-{}-{number}", process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Ok(dir),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Mounts for TempMounts<'_> {
    fn mount_read_only(&self, device: &str, options: &str) -> io::Result<ReadOnlyMount<'_>> {
        let dir = self.unique_dir()?;
        let target = dir.display().to_string();
        let mount = Invocation::new("mount", &["-o", options, device, &target]);
        let refusal = match self.commands.run(&mount) {
            Ok(mounted) if mounted.succeeded() => None,
            Ok(mounted) => Some(mounted.stderr.trim().to_owned()),
            Err(error) => Some(error.to_string()),
        };
        if let Some(refusal) = refusal {
            let _ = fs::remove_dir(&dir);
            return Err(io::Error::other(format!(
                "cannot mount {device}: {refusal}"
            )));
        }
        let commands = self.commands;
        Ok(ReadOnlyMount::new(dir, move |path| {
            let target = path.display().to_string();
            let _ = commands.run(&Invocation::new("umount", &[&target]));
            let _ = fs::remove_dir(path);
        }))
    }
}
