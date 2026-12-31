use std::io;
use std::path::{Component, Path};

use feanor_kit::{Directory, Invocation, ProviderFailure};

use crate::app::live::Live;
use crate::app::ports::Ports;
use crate::domain::order::Machine;
use crate::error::Error;
use crate::settings::{REPOSITORY, SetupConfig};

pub(crate) fn write(config: &SetupConfig, live: &Live, machine: &Machine) -> Result<(), Error> {
    let root = Path::new(REPOSITORY);
    match live.ports.storage.remove_dir_all(root) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(ProviderFailure::of("remove", root)(error).into());
        }
        _ => {}
    }

    let source = config.source.display().to_string();
    live.capture(Invocation::new(
        "cp",
        &["-r", "--no-preserve=ownership", &source, REPOSITORY],
    ))?;
    live.capture(Invocation::new("chmod", &["-R", "u+w", REPOSITORY]))?;
    if let Machine::New(machine) = machine {
        let written = live.ports.writer.write(root, machine);
        written.map_err(Error::Bound)?;
    }
    commit(config, live, machine)
}

fn commit(config: &SetupConfig, live: &Live, machine: &Machine) -> Result<(), Error> {
    let name = format!("user.name={}", machine.author());
    let email = format!("user.email={}@{}", machine.user(), machine.host());
    let subject = format!("feat: add {}", machine.host());
    for args in [
        &["init", "--quiet", "--initial-branch=main"] as &[&str],
        &["add", "--all"],
        &[
            "-c",
            &name,
            "-c",
            &email,
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--quiet",
            "--message",
            &subject,
        ],
        &["remote", "add", "upstream", &config.upstream],
    ] {
        let in_the_repository = [&["-C", REPOSITORY], args].concat();
        live.capture(Invocation::new("git", &in_the_repository))?;
    }
    Ok(())
}

pub(crate) struct Home<'a> {
    user: &'a str,
    checkout: String,
    is_wiped: bool,
}

pub(crate) fn hand_to(live: &mut Live, home: &Home) -> Result<(), Error> {
    let owner = owner(live.ports, home.user)?;
    let root = if home.is_kept_elsewhere() {
        "/mnt/persist"
    } else {
        "/mnt"
    };
    let checkout = format!("{root}{}", home.checkout);

    let folders = home.folders();
    for folder in &folders {
        let folder = format!("{root}{folder}");
        live.capture(Invocation::new("mkdir", &["-p", "-m", "700", &folder]))?;
        live.capture(Invocation::new("chown", &[&owner, &folder]))?;
    }
    live.capture(Invocation::new("rm", &["-rf", "--", &checkout]))?;
    live.capture(Invocation::new(
        "cp",
        &["-r", "--preserve=mode", REPOSITORY, &checkout],
    ))?;
    live.capture(Invocation::new("chown", &["-R", &owner, &checkout]))?;
    Ok(())
}

impl<'a> Home<'a> {
    pub(crate) fn new(user: &'a str, configured: Option<&str>, is_wiped: bool) -> Self {
        let checkout = configured
            .filter(|checkout| may_be_replaced(Path::new(checkout), user))
            .map_or_else(|| format!("/home/{user}/feanor"), str::to_owned);
        Self {
            user,
            checkout,
            is_wiped,
        }
    }

    fn is_kept_elsewhere(&self) -> bool {
        self.is_wiped && self.checkout.starts_with("/home/")
    }

    fn folders(&self) -> Vec<String> {
        let home = format!("/home/{}", self.user);
        let is_under_home = |folder: &Path| folder.starts_with(&home);
        let mut folders: Vec<String> = Path::new(&self.checkout)
            .ancestors()
            .skip(1)
            .filter(|folder| is_under_home(folder))
            .map(|folder| folder.display().to_string())
            .collect();
        folders.reverse();
        folders
    }
}

fn may_be_replaced(checkout: &Path, user: &str) -> bool {
    let is_inside = |folder: &str| checkout != Path::new(folder) && checkout.starts_with(folder);
    let climbs = checkout
        .components()
        .any(|part| part == Component::ParentDir);
    let belongs_to_nix = ["/nix/store", "/nix/var"]
        .iter()
        .any(|folder| checkout.starts_with(folder));
    let home = format!("/home/{user}");
    let is_allowed = [&home, "/nix", "/persist"].into_iter().any(is_inside);
    is_allowed && !climbs && !belongs_to_nix
}

fn owner(ports: &Ports, user: &str) -> Result<String, Error> {
    let passwd = ports.files.read(Path::new("/mnt/etc/passwd"));
    let passwd = passwd.map_err(ProviderFailure::of("read", Path::new("/mnt/etc/passwd")))?;
    Directory::parse(&String::from_utf8_lossy(&passwd), "")
        .users
        .into_iter()
        .find(|known| known.name == user)
        .map(|known| format!("{}:{}", known.uid, known.gid))
        .ok_or_else(|| Error::NoAccount(user.to_owned()))
}
