use std::fs;
use std::io;
use std::path::Path;

pub fn statics_declared_under(dir: &Path) -> io::Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            count += statics_declared_under(&path)?;
            continue;
        }
        count += fs::read_to_string(&path)?
            .lines()
            .map(|line| line.trim_start().trim_start_matches("pub(crate) "))
            .filter(|line| line.starts_with("static ") && line.contains(": Pattern ="))
            .count();
    }
    Ok(count)
}
