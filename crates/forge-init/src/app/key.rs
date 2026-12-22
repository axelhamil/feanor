use std::io;
use std::path::{Path, PathBuf};

use forge_kit::{Invocation, ProviderFailure};

use crate::app::ports::Ports;
use crate::app::run::Environment;
use crate::error::Error;

const PRIVATE: u32 = 0o700;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployKey {
    pub file: PathBuf,
    pub signer: String,
}

#[must_use]
pub fn key_dir(ports: &Ports, env: &Environment) -> PathBuf {
    let base = env
        .runtime_dir
        .as_ref()
        .filter(|dir| ports.files.is_dir(dir))
        .unwrap_or(&env.temp_dir);
    base.join(format!("deploy-key.{}", env.unique))
}

pub fn create(ports: &Ports, env: &Environment) -> Result<DeployKey, Error> {
    let dir = key_dir(ports, env);
    ports
        .storage
        .create_new_dir(&dir, PRIVATE)
        .map_err(|source| match source.kind() {
            io::ErrorKind::AlreadyExists => Error::KeyFolderExists(dir.clone()),
            _ => Error::System(ProviderFailure {
                action: "create",
                path: dir.clone(),
                source,
            }),
        })?;

    let file = dir.join("deploy");
    let public = dir.join("deploy.pub");
    let generated = generate(ports, &file);
    let signer = generated.and_then(|()| read_signer(ports, &public));
    ports.storage.remove(&public);
    match signer {
        Ok(signer) => Ok(DeployKey { file, signer }),
        Err(error) if ports.storage.exists(&file) => Err(error.keeping_key(&file)),
        Err(error) => Err(error),
    }
}

fn generate(ports: &Ports, file: &Path) -> Result<(), Error> {
    let path = file.display().to_string();
    let answer = ports.commands.run(&Invocation::new(
        "ssh-keygen",
        &["-q", "-t", "ed25519", "-N", "", "-C", "deploy", "-f", &path],
    ));
    ports.checkpoint()?;
    match answer {
        Ok(answer) if answer.succeeded() => Ok(()),
        Ok(answer) => Err(Error::KeygenFailed {
            path: file.to_owned(),
            complaint: answer.stderr.trim_end().to_owned(),
        }),
        Err(source) => Err(Error::KeygenNotRun {
            path: file.to_owned(),
            source,
        }),
    }
}

fn read_signer(ports: &Ports, public: &Path) -> Result<String, Error> {
    let unreadable = || Error::PublicKey(public.to_owned());
    let bytes = ports.files.read(public).map_err(|_| unreadable())?;
    let text = String::from_utf8_lossy(&bytes);
    let mut fields = text.split_whitespace();
    match (fields.next(), fields.next()) {
        (Some(kind), Some(body)) => Ok(format!("{kind} {body} deploy")),
        _ => Err(unreadable()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use forge_kit::Storage;
    use forge_kit::interrupt::Flag;
    use forge_testkit::{Expect, FakeMachine, Typed};

    use super::*;
    use crate::app::fake::{environment, fork};

    fn created(machine: &FakeMachine, env: &Environment) -> Result<DeployKey, Error> {
        let mut terminal = Typed::new(&[]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let enter = |_: &Path| Ok(PathBuf::from(crate::app::fake::ROOT));
        let flag = Flag::default();
        let ports = Ports {
            commands: machine,
            files: machine,
            storage: machine,
            terminal: &mut terminal,
            interrupt: &flag,
            enter: &enter,
            out: &mut out,
            err: &mut err,
        };
        create(&ports, env)
    }

    #[test]
    fn the_key_goes_in_a_private_folder_of_the_runtime_dir_and_its_public_half_is_removed() {
        let machine = fork();

        let key = created(&machine, &environment()).unwrap();

        assert_eq!(
            key.file,
            PathBuf::from("/run/user/1000/deploy-key.42-7/deploy")
        );
        assert_eq!(
            key.signer,
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFake deploy"
        );
        assert!(!machine.exists(Path::new("/run/user/1000/deploy-key.42-7/deploy.pub")));
    }

    #[test]
    fn without_a_runtime_dir_the_key_goes_in_the_temp_dir() {
        let machine = fork();
        let env = Environment {
            runtime_dir: Some(PathBuf::from("/run/user/missing")),
            ..environment()
        };

        let key = created(&machine, &env).unwrap();

        assert_eq!(key.file, PathBuf::from("/tmp/deploy-key.42-7/deploy"));
    }

    #[test]
    fn a_missing_ssh_keygen_is_named_in_the_refusal() {
        let machine = fork().missing(Expect::starts_with("ssh-keygen "), "ssh-keygen");

        let failure = created(&machine, &environment()).unwrap_err();
        let Error::KeyKept { source, .. } = failure else {
            panic!("the key file is not named: {failure}");
        };

        assert_eq!(
            source.to_string(),
            "ssh-keygen cannot write /run/user/1000/deploy-key.42-7/deploy: cannot run ssh-keygen: No such file or directory (os error 2)"
        );
    }

    #[test]
    fn a_folder_already_there_is_never_reused() {
        let machine = fork().dir("/run/user/1000/deploy-key.42-7");

        let failure = created(&machine, &environment()).unwrap_err();

        assert!(matches!(failure, Error::KeyFolderExists(_)), "{failure}");
        assert_eq!(machine.ran(), Vec::<String>::new());
    }
}
