use std::mem;
use std::path::Path;

use forge_kit::{Coded, Invocation, ProviderFailure};
use zeroize::Zeroizing;

use crate::app::ports::Session;
use crate::error::Error;

const PASSWORDS: &str = "/mnt/persist/passwords";

pub(crate) fn read_file(
    session: &Session,
    path: &Path,
    holding: &str,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let content = session
        .ports
        .files
        .read(path)
        .map_err(|source| Error::SecretUnreadable {
            path: path.to_owned(),
            source,
        })?;
    let mut content = Zeroizing::new(content);
    while content.last() == Some(&b'\n') {
        content.pop();
    }
    if content.is_empty() {
        return Err(Error::SecretEmpty {
            path: path.to_owned(),
            holding: holding.to_owned(),
        });
    }
    Ok(content)
}

pub(crate) fn ask_twice(session: &mut Session, prompt: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    loop {
        let mut first = session.ports.terminal.secret(prompt)?;
        let second = session.ports.terminal.secret("Same again")?;
        if first.is_empty() {
            session.print("It cannot be empty.\n");
        } else if first != second {
            session.print("They differ, try again.\n");
        } else {
            return Ok(Zeroizing::new(mem::take(&mut *first).into_bytes()));
        }
    }
}

pub(crate) fn hash(session: &mut Session, password: &[u8]) -> Result<String, Error> {
    let mkpasswd = Invocation::new("mkpasswd", &["--method=yescrypt", "--stdin"]).input(password);
    let hashed = session.ports.commands.run(&mkpasswd);
    session.checkpoint()?;
    let hashed = match hashed {
        Ok(hashed) => hashed,
        Err(error) => {
            session.print(&error.to_string());
            return Err(Error::ChildFailed(error.exit().code()));
        }
    };
    if !hashed.succeeded() {
        session.print(&hashed.stderr);
        return Err(Error::ChildFailed(hashed.exit_code()));
    }
    Ok(hashed.stdout.trim_end_matches('\n').to_owned())
}

pub(crate) fn write(session: &Session, hashes: &[(String, String)]) -> Result<(), ProviderFailure> {
    let storage = session.ports.storage;
    let directory = Path::new(PASSWORDS);
    storage
        .install_dir(directory, 0o700)
        .map_err(|source| ProviderFailure {
            action: "create",
            path: directory.to_owned(),
            source,
        })?;
    for (user, hash) in hashes {
        let file = directory.join(user);
        storage
            .install_file(&file, format!("{hash}\n").as_bytes(), 0o600)
            .map_err(|source| ProviderFailure {
                action: "write",
                path: file,
                source,
            })?;
    }
    Ok(())
}
