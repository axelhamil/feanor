use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use feanor_kit::Owner;

const EFIVARS: &str = "/sys/firmware/efi/efivars";
const EFI_GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
const EFI_ATTRIBUTES: [u8; 4] = [7, 0, 0, 0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Link(PathBuf, PathBuf),
    Dir(PathBuf, u32),
    File(PathBuf, Vec<u8>, u32),
    Renamed(PathBuf, PathBuf),
    Removed(PathBuf),
}

#[derive(Default)]
pub(crate) struct Tree {
    pub files: BTreeMap<PathBuf, Vec<u8>>,
    pub dirs: BTreeSet<PathBuf>,
    pub links: BTreeMap<PathBuf, PathBuf>,
    pub devices: BTreeSet<PathBuf>,
    pub owners: BTreeMap<PathBuf, Owner>,
}

impl Tree {
    pub(crate) fn add_dir(&mut self, path: &Path) {
        self.dirs.extend(path.ancestors().map(Path::to_path_buf));
    }

    pub(crate) fn add_file(&mut self, path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            self.add_dir(parent);
        }
        self.files.insert(path.to_path_buf(), bytes.to_vec());
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.files
            .keys()
            .chain(&self.dirs)
            .chain(self.links.keys())
            .chain(&self.devices)
    }

    pub(crate) fn holds(&self, path: &Path) -> bool {
        self.paths().any(|held| held == path)
    }

    pub(crate) fn resolved(&self, path: &Path) -> PathBuf {
        self.links
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.to_path_buf())
    }

    pub(crate) fn forget(&mut self, path: &Path) {
        self.files.remove(path);
        self.dirs.remove(path);
        self.links.remove(path);
        self.devices.remove(path);
    }

    pub(crate) fn forget_under(&mut self, dir: &Path) {
        let held: Vec<PathBuf> = self
            .paths()
            .filter(|path| path.starts_with(dir))
            .cloned()
            .collect();
        for path in held {
            self.forget(&path);
        }
    }
}

pub(crate) fn efi_variable(name: &str, value: u8) -> (PathBuf, Vec<u8>) {
    let path = Path::new(EFIVARS).join(format!("{name}-{EFI_GLOBAL}"));
    (path, [&EFI_ATTRIBUTES[..], &[value]].concat())
}
