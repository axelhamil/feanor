use std::mem;
use std::path::Path;

use forge_kit::{Coded, Invocation};
use zeroize::Zeroizing;

use crate::app::ports::Session;
use crate::app::run::Stop;

const PASSWORDS: &str = "/mnt/persist/passwords";

pub fn read_file(
    session: &Session,
    path: &Path,
    holding: &str,
) -> Result<Zeroizing<Vec<u8>>, Stop> {
    let Ok(content) = session.ports.files.read(path) else {
        return Err(Stop::Refused(format!("cannot read {}.", path.display())));
    };
    let mut content = Zeroizing::new(content);
    while content.last() == Some(&b'\n') {
        content.pop();
    }
    if content.is_empty() {
        return Err(Stop::Refused(format!(
            "{} is empty: it must hold {holding}.",
            path.display()
        )));
    }
    Ok(content)
}

pub fn ask_twice(session: &mut Session, prompt: &str) -> Result<Zeroizing<Vec<u8>>, Stop> {
    loop {
        let mut first = session.secret(prompt)?;
        let second = session.secret("Same again")?;
        if first.is_empty() {
            session.print("It cannot be empty.\n");
        } else if first != second {
            session.print("They differ, try again.\n");
        } else {
            return Ok(Zeroizing::new(mem::take(&mut *first).into_bytes()));
        }
    }
}

pub fn hash(session: &mut Session, password: &[u8]) -> Result<String, Stop> {
    let hashed = session
        .run(&Invocation::new("mkpasswd", &["--method=yescrypt", "--stdin"]).input(password))?;
    let hashed = match hashed {
        Ok(hashed) => hashed,
        Err(error) => {
            session.print(&error.to_string());
            return Err(Stop::Quit(error.exit().code()));
        }
    };
    if !hashed.succeeded() {
        session.print(&hashed.stderr);
        return Err(Stop::failed(&hashed));
    }
    Ok(hashed.stdout.trim_end_matches('\n').to_owned())
}

pub fn write(session: &Session, hashes: &[(String, String)]) -> Result<(), Stop> {
    let storage = session.ports.storage;
    let directory = Path::new(PASSWORDS);
    storage
        .install_dir(directory, 0o700)
        .map_err(|error| Stop::Refused(format!("cannot create {PASSWORDS}: {error}")))?;
    for (user, hash) in hashes {
        let file = directory.join(user);
        storage
            .install_file(&file, format!("{hash}\n").as_bytes(), 0o600)
            .map_err(|error| Stop::Refused(format!("cannot write {}: {error}", file.display())))?;
    }
    Ok(())
}
