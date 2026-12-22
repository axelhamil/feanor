use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::sandbox::{find_program, write_executable};

pub struct FakeBin {
    dir: PathBuf,
}

impl FakeBin {
    pub fn under(root: &Path) -> Self {
        let dir = root.join("bin");
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    pub fn script(&self, name: &str, text: &str) -> &Self {
        write_executable(&self.dir.join(name), text);
        self
    }

    pub fn bash(&self, name: &str, body: &str) -> &Self {
        let shebang = format!("#!{}\n", find_program("bash").display());
        self.script(name, &(shebang + body))
    }

    pub fn real(&self, program: &str) -> &Self {
        symlink(find_program(program), self.dir.join(program)).unwrap();
        self
    }
}
