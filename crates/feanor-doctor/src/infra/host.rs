#![expect(clippy::disallowed_methods)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use feanor_kit::Space;

use crate::app::ports::{DoctorHost, Walk};
use crate::domain::mountinfo::{self, Mount};
use crate::infra::lost_files;

pub struct HostProbe {
    pub sudo_user: Option<String>,
}

impl DoctorHost for HostProbe {
    fn uid(&self) -> u32 {
        rustix::process::getuid().as_raw()
    }

    fn sudo_user(&self) -> Option<String> {
        self.sudo_user.clone()
    }

    fn space(&self, path: &Path) -> io::Result<Space> {
        feanor_kit::space(path)
    }

    fn mounts(&self) -> io::Result<Vec<Mount>> {
        fs::read_to_string("/proc/self/mountinfo").map(|text| mountinfo::parse(&text))
    }

    fn lost_files(&self, walk: &Walk) -> Vec<PathBuf> {
        lost_files::lost_files(walk)
    }
}
