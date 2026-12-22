#![expect(clippy::disallowed_methods)]

use std::env;
use std::fs;
use std::io;
use std::path::Path;

use forge_kit::Space;

use crate::app::ports::DoctorHost;
use crate::domain::mountinfo::{self, Mount};

pub struct HostProbe;

impl DoctorHost for HostProbe {
    fn uid(&self) -> u32 {
        rustix::process::getuid().as_raw()
    }

    fn sudo_user(&self) -> Option<String> {
        env::var("SUDO_USER").ok().filter(|user| !user.is_empty())
    }

    fn space(&self, path: &Path) -> io::Result<Space> {
        forge_kit::space(path)
    }

    fn mounts(&self) -> io::Result<Vec<Mount>> {
        fs::read_to_string("/proc/self/mountinfo").map(|text| mountinfo::parse(&text))
    }
}
