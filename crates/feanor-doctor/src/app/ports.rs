use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use feanor_contracts::plugin::DoctorLine;
use feanor_kit::{Clock, Commands, Files, Space};

use crate::domain::mountinfo::Mount;

pub trait DoctorHost {
    fn uid(&self) -> u32;
    fn sudo_user(&self) -> Option<String>;
    fn space(&self, path: &Path) -> io::Result<Space>;
    fn mounts(&self) -> io::Result<Vec<Mount>>;
    fn lost_files(&self, walk: &Walk) -> Vec<PathBuf>;
}

pub struct Walk<'a> {
    pub root: &'a Path,
    pub pruned: &'a HashSet<PathBuf>,
    pub owned: &'a HashSet<PathBuf>,
    pub since_micros: i64,
}

pub struct ForkReport {
    pub name: String,
    pub lines: Vec<DoctorLine>,
    pub problem: Option<String>,
}

pub trait ForkDoctors {
    fn doctor_lines(
        &self,
        root: bool,
        report: &mut dyn FnMut(ForkReport) -> io::Result<()>,
    ) -> io::Result<()>;
}

pub struct System<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub host: &'a dyn DoctorHost,
    pub clock: &'a dyn Clock,
    pub root: PathBuf,
    pub forks: &'a dyn ForkDoctors,
}
