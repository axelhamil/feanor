#![expect(clippy::disallowed_methods)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use walkdir::WalkDir;

use crate::app::check::PENDING_FILE;
use crate::domain::model::{Page, Tree};
use crate::domain::paths;
use crate::domain::sections::KINDS;
use crate::error::Error;

pub(crate) fn read_pending(root: &Path) -> Result<BTreeSet<String>, Error> {
    let path = root.join(PENDING_FILE);
    if !path.is_file() {
        return Ok(BTreeSet::new());
    }

    let text = read(&path)?;
    Ok(text
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Missing,
    Directory,
    File,
}

pub(crate) fn kind_of(path: &Path) -> Kind {
    if path.is_dir() {
        return Kind::Directory;
    }
    if path.exists() {
        return Kind::File;
    }
    Kind::Missing
}

impl Tree {
    pub(crate) fn load(root: &Path) -> Result<Self, Error> {
        let root = fs::canonicalize(root).map_err(|source| Error::Root {
            path: root.to_path_buf(),
            source,
        })?;

        let readme = root
            .join("README.md")
            .is_file()
            .then(|| Page::load(&root, "README.md"))
            .transpose()?;

        let docs = markdown_files(&root, "docs")?
            .into_iter()
            .map(|path| Page::load(&root, &path))
            .collect::<Result<_, _>>()?;

        let modules = KINDS
            .iter()
            .map(|(_, dir)| (*dir, directories(&root.join(dir))))
            .collect();

        Ok(Self {
            root,
            readme,
            docs,
            modules,
        })
    }
}

impl Page {
    fn load(root: &Path, path: &str) -> Result<Self, Error> {
        Ok(Self {
            path: path.to_owned(),
            text: read(&root.join(path))?,
        })
    }
}

pub(crate) fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn markdown_files(root: &Path, dir: &str) -> Result<Vec<String>, Error> {
    let base = root.join(dir);
    if !base.is_dir() {
        return Ok(Vec::new());
    }

    let mut files = Vec::new();
    for entry in WalkDir::new(&base) {
        let entry = entry.map_err(|source| Error::Walk {
            path: base.clone(),
            source,
        })?;
        if !entry.file_type().is_file() || entry.path().extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        if let Ok(relative) = entry.path().strip_prefix(root) {
            files.push(paths::to_slash(relative));
        }
    }
    files.sort();
    Ok(files)
}

fn directories(parent: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
