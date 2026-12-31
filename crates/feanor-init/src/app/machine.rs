use std::io;
use std::path::Path;

use feanor_contracts::machine::NewMachine;
use feanor_kit::{Files, PatternInvalid, ProviderFailure, Storage};

use crate::domain::answers::{
    AnswerRejected, Answers, Check, EXAMPLE_PERSON, Example, HOSTS_INDEX, PEOPLE_INDEX,
    PERSON_TEMPLATE,
};
use crate::domain::render::{
    point_readme, render_host, render_index, render_person, switch_imports, update_from,
};
use crate::domain::skeleton;
use crate::error::Error;

const SYSTEM: &str = "x86_64-linux";

#[must_use]
pub fn is_shipped_example(host: &str) -> bool {
    Example::named(host).is_some()
}

pub fn refuse_names(
    storage: &dyn Storage,
    root: &Path,
    machine: &NewMachine,
) -> Result<Option<AnswerRejected>, PatternInvalid> {
    for (check, value) in [
        (Check::Text, &machine.full_name),
        (Check::Login, &machine.login),
        (Check::Host, &machine.host),
    ] {
        if let Some(rejected) = check.rejection(value)? {
            return Ok(Some(rejected));
        }
    }
    let host = &machine.host;
    let taken = !is_shipped_example(host) && storage.exists(&root.join("hosts").join(host));
    Ok(taken.then(|| AnswerRejected::HostTaken(host.clone())))
}

pub fn write_machine(
    files: &dyn Files,
    storage: &dyn Storage,
    root: &Path,
    machine: &NewMachine,
) -> Result<(), Error> {
    let checkout = Checkout {
        files,
        storage,
        root,
    };
    checkout.write_host(machine)?;
    checkout.write_person(machine)?;
    checkout.drop_examples(machine)?;
    checkout.point_readme(machine)
}

struct Checkout<'a> {
    files: &'a dyn Files,
    storage: &'a dyn Storage,
    root: &'a Path,
}

impl Checkout<'_> {
    fn write_host(&self, machine: &NewMachine) -> Result<(), Error> {
        let template = self
            .read(Example::Desktop.file())
            .unwrap_or_else(|| skeleton::HOST.to_owned());
        let host = render_host(&template, &answers(machine), "", "")?;
        let host = update_from(&host, &machine.checkout);
        let host = switch_imports(&host, &machine.on, &machine.off);
        self.install(&format!("hosts/{}/default.nix", machine.host), &host)
    }

    fn write_person(&self, machine: &NewMachine) -> Result<(), Error> {
        let person = format!("users/{}/default.nix", machine.login);
        let belongs_to_the_fork = machine.login != EXAMPLE_PERSON && self.read(&person).is_some();
        if belongs_to_the_fork {
            return Ok(());
        }
        let template = self
            .read(PERSON_TEMPLATE)
            .unwrap_or_else(|| skeleton::PERSON.to_owned());
        self.install(&person, &render_person(&template, &answers(machine))?)
    }

    fn drop_examples(&self, machine: &NewMachine) -> Result<(), Error> {
        let hosts: Vec<&str> = Example::ALL
            .map(Example::name)
            .into_iter()
            .filter(|example| *example != machine.host)
            .collect();
        for host in &hosts {
            self.remove(&format!("hosts/{host}"))?;
        }
        self.reindex(HOSTS_INDEX, &hosts, &machine.host)?;

        let people: &[&str] = if self.example_person_stays(machine) {
            &[]
        } else {
            &[EXAMPLE_PERSON]
        };
        for person in people {
            self.remove(&format!("users/{person}"))?;
        }
        self.reindex(PEOPLE_INDEX, people, &machine.login)
    }

    fn example_person_stays(&self, machine: &NewMachine) -> bool {
        let import = format!("feanor.users.{EXAMPLE_PERSON}");
        let hosts = self.files.list(&self.root.join("hosts"));
        machine.login == EXAMPLE_PERSON
            || hosts
                .iter()
                .filter_map(|host| self.read(&format!("hosts/{host}/default.nix")))
                .any(|host| host.split_whitespace().any(|word| word == import))
    }

    fn reindex(&self, index: &'static str, dropped: &[&str], added: &str) -> Result<(), Error> {
        let text = self
            .files
            .read(&self.root.join(index))
            .map_err(|source| Error::IndexMissing { index, source })?;
        let text = render_index(&String::from_utf8_lossy(&text), dropped, added)?
            .ok_or(Error::IndexInvalid(index))?;
        self.install(index, &text)
    }

    fn point_readme(&self, machine: &NewMachine) -> Result<(), Error> {
        let Some(readme) = self.read("README.md") else {
            return Ok(());
        };
        let pointed = point_readme(&readme, &machine.host, &machine.login);
        self.install("README.md", &pointed)
    }

    fn read(&self, relative: &str) -> Option<String> {
        let bytes = self.files.read(&self.root.join(relative)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn install(&self, relative: &str, text: &str) -> Result<(), Error> {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            self.storage
                .create_dirs(parent)
                .map_err(ProviderFailure::of("create", parent))?;
        }
        self.storage
            .install_file(&path, text.as_bytes(), 0o644)
            .map_err(ProviderFailure::of("write", &path))?;
        Ok(())
    }

    fn remove(&self, relative: &str) -> Result<(), Error> {
        let path = self.root.join(relative);
        match self.storage.remove_dir_all(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(ProviderFailure::of("remove", &path)(error).into())
            }
            _ => Ok(()),
        }
    }
}

fn answers(machine: &NewMachine) -> Answers {
    Answers {
        host: machine.host.clone(),
        system: SYSTEM.to_owned(),
        login: machine.login.clone(),
        full_name: machine.full_name.clone(),
        time_zone: machine.time_zone.clone(),
        locale: machine.locale.clone(),
        keyboard: machine.layout.clone(),
        keymap: machine.keymap.clone(),
        ..Answers::default()
    }
}

#[cfg(test)]
mod tests {
    use feanor_testkit::FakeMachine;

    use super::*;
    use crate::app::fake::{HOST, HOSTS, PEOPLE, PERSON, SERVER};

    const ROOT: &str = "/work";

    fn bob() -> NewMachine {
        let named = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
        NewMachine {
            host: "box".to_owned(),
            login: "bob".to_owned(),
            full_name: "Bob".to_owned(),
            time_zone: "Europe/Zurich".to_owned(),
            locale: "de_CH.UTF-8".to_owned(),
            layout: "ch".to_owned(),
            keymap: "de_CH-latin1".to_owned(),
            checkout: "/home/bob/feanor".to_owned(),
            on: named(&["feanor.apps.gnome"]),
            off: named(&["feanor.features.greetd", "feanor.hardware.nvidia"]),
        }
    }

    fn upstream() -> FakeMachine {
        FakeMachine::new()
            .file("/work/hosts/default.nix", HOSTS)
            .file("/work/hosts/example/default.nix", HOST)
            .file("/work/hosts/example-server/default.nix", SERVER)
            .file("/work/users/default.nix", PEOPLE)
            .file("/work/users/alice/default.nix", PERSON)
    }

    fn written(tree: &FakeMachine) -> impl Fn(&str) -> Option<String> {
        write_machine(tree, tree, Path::new(ROOT), &bob()).unwrap();
        |file| {
            let bytes = tree.content(&Path::new(ROOT).join(file))?;
            Some(String::from_utf8(bytes).unwrap())
        }
    }

    #[test]
    fn a_new_machine_replaces_the_examples_with_the_answers() {
        let tree = upstream();
        let read = written(&tree);

        let host = read("hosts/box/default.nix").unwrap();
        for line in [
            "\n    feanor.apps.gnome",
            "\n    # feanor.hardware.nvidia #",
            "\n    # feanor.features.wipe-home #",
            "\n    feanor.users.bob\n",
            "\n  services.xserver.xkb.layout = \"ch\";",
            "\n  console.keyMap = \"de_CH-latin1\";",
            "\n  update.flake = \"/home/bob/feanor\";",
            "\n  # update.signers = [ \"",
        ] {
            assert!(host.contains(line), "{line:?} is missing from {host}");
        }
        assert_eq!(read("hosts/default.nix").unwrap(), "{\n  box = ./box;\n}\n");
        assert_eq!(read("users/default.nix").unwrap(), "{\n  bob = ./bob;\n}\n");
        assert_eq!(read("hosts/example/default.nix"), None);
        assert_eq!(read("users/alice/default.nix"), None);
    }

    #[test]
    fn a_fork_without_examples_gets_a_machine_and_keeps_its_own() {
        let person = "{ users.users.bob = { }; }\n";
        let tree = FakeMachine::new()
            .file("/work/hosts/default.nix", "{\n  forge = ./forge;\n}\n")
            .file("/work/hosts/forge/default.nix", "{ }\n")
            .file("/work/users/default.nix", "{\n  bob = ./bob;\n}\n")
            .file("/work/users/bob/default.nix", person);
        let read = written(&tree);

        let host = read("hosts/box/default.nix").unwrap();
        assert!(host.contains("\n    feanor.apps.gnome\n"), "{host}");
        assert!(host.contains("\n    feanor.users.bob\n"), "{host}");
        assert_eq!(
            read("hosts/default.nix").unwrap(),
            "{\n  box = ./box;\n  forge = ./forge;\n}\n"
        );
        assert_eq!(read("users/bob/default.nix").unwrap(), person);
    }

    #[test]
    fn the_name_of_a_host_of_the_fork_is_refused() {
        let tree = FakeMachine::new().dir("/work/hosts/box");

        let refused = refuse_names(&tree, Path::new(ROOT), &bob()).unwrap();

        assert_eq!(refused, Some(AnswerRejected::HostTaken("box".to_owned())));
    }
}
