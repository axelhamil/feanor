use std::io;
use std::path::Path;

pub trait TpmHost {
    fn has_tpm(&self) -> bool;
    fn write_unlock_key(&self, path: &Path) -> io::Result<()>;
    fn remove_file(&self, path: &Path) -> io::Result<()>;
}
