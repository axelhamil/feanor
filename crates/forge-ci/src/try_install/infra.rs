#![expect(clippy::disallowed_methods)]

use std::fs;
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

use forge_kit::ProviderFailure;
use rustix::fs::{Access, Mode, access};
use rustix::process::{Pid, Signal, kill_process, umask};
use tempfile::TempDir;

fn failed(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> ProviderFailure {
    let path = path.to_path_buf();
    move |source| ProviderFailure {
        action,
        path,
        source,
    }
}

pub(super) fn is_writable(path: &Path) -> bool {
    access(path, Access::WRITE_OK).is_ok()
}

pub(super) fn is_socket(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.file_type().is_socket())
}

pub(super) fn exists(path: &Path) -> bool {
    path.exists()
}

pub(super) struct State(PathBuf);

impl State {
    pub(super) fn prepare(
        state_home: &Path,
        host: &str,
        reset: bool,
        firmware_variables: &Path,
    ) -> Result<Self, ProviderFailure> {
        let state = Self(state_home.join("try-install").join(host));
        if reset && exists(&state.0) {
            fs::remove_dir_all(&state.0).map_err(failed("erase", &state.0))?;
        }

        umask(Mode::RWXG | Mode::RWXO);
        fs::create_dir_all(state.tpm()).map_err(failed("create", &state.tpm()))?;
        let variables = state.variables();
        if !exists(&variables) {
            let blank = fs::read(firmware_variables).map_err(failed("read", firmware_variables))?;
            fs::write(&variables, blank).map_err(failed("write", &variables))?;
        }
        Ok(state)
    }

    pub(super) fn dir(&self) -> &Path {
        &self.0
    }

    pub(super) fn tpm(&self) -> PathBuf {
        self.0.join("swtpm")
    }

    pub(super) fn variables(&self) -> PathBuf {
        self.0.join("vars.fd")
    }

    pub(super) fn disk(&self) -> PathBuf {
        self.0.join("disk.qcow2")
    }
}

pub(super) struct Runtime(TempDir);

impl Runtime {
    pub(super) fn create(parent: &Path) -> Result<Self, ProviderFailure> {
        tempfile::Builder::new()
            .prefix("try-install.")
            .tempdir_in(parent)
            .map(Self)
            .map_err(failed("create a directory in", parent))
    }

    pub(super) fn socket(&self) -> PathBuf {
        self.0.path().join("swtpm.sock")
    }

    pub(super) fn pid_file(&self) -> PathBuf {
        self.0.path().join("swtpm.pid")
    }

    fn tpm(&self) -> Option<Pid> {
        let pid = fs::read_to_string(self.pid_file()).ok()?;
        pid.trim().parse().ok().and_then(Pid::from_raw)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        if let Some(tpm) = self.tpm() {
            let _ = kill_process(tpm, Signal::TERM);
        }
    }
}
