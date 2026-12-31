use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use feanor_kit::git::remote::{fork_flake, fork_remote, github_repository, is_upstream};
use feanor_kit::interrupt::Interrupted;
use feanor_kit::{Answer, Coded, Exit, Git, Invocation, ProviderFailure};

use crate::app::key::{self, DeployKey};
use crate::app::ports::{Environment, Ports};
use crate::app::questions::Asker;
use crate::domain::answers::{
    Answers, EXAMPLE_PERSON, Example, HOSTS_INDEX, PEOPLE_INDEX, PERSON_TEMPLATE,
};
use crate::domain::options::Flags;
use crate::domain::render::{
    nix_string, point_readme, render_host, render_index, render_person, update_example,
};
use crate::error::Error;

const FORMAT_TIMEOUT: Duration = Duration::from_secs(600);
const KEPT_EXAMPLES: [Example; 2] = [Example::Server, Example::Pi];
const CHECKOUT: &str = ".";
const REPOSITORY_URL: &str = "tooling/installer/_repository.nix";

pub fn init(flags: &Flags, env: &Environment, ports: &mut Ports) -> Result<Exit, Error> {
    match steps(flags, env, ports) {
        Ok(()) => Ok(Exit::Success),
        Err(error) if error.is_silent() => Ok(error.exit()),
        Err(error) => Err(error),
    }
}

fn steps(flags: &Flags, env: &Environment, ports: &mut Ports) -> Result<(), Error> {
    let (root, answers, sources) = prepare(flags, env, ports)?;
    let key = key::create(ports, env)?;
    let fork = Fork {
        root: &root,
        answers: &answers,
        key: &key,
        env,
    };
    fork.write(ports, &sources)
        .map_err(|error| error.keeping_key(&key.file))
}

struct Sources {
    host: String,
    person: String,
    hosts_index: String,
    people_index: String,
}

fn dropped_hosts(answers: &Answers) -> Vec<&'static str> {
    let mut dropped = vec!["example"];
    if !answers.keep_server {
        dropped.push("example-server");
    }
    if !answers.keep_pi {
        dropped.push("example-pi");
    }
    dropped.retain(|example| *example != answers.host);
    dropped
}

fn dropped_people(answers: &Answers) -> &'static [&'static str] {
    if answers.login == EXAMPLE_PERSON {
        return &[];
    }
    &[EXAMPLE_PERSON]
}

fn prepare(
    flags: &Flags,
    env: &Environment,
    ports: &mut Ports,
) -> Result<(PathBuf, Answers, Sources), Error> {
    let root = checkout(ports)?;
    let read = |ports: &Ports, template: &'static str, example: &'static str| {
        ports
            .files
            .read(&root.join(template))
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|source| Error::TemplateMissing {
                template,
                example,
                source,
            })
    };
    read(ports, Example::Desktop.file(), "example host")?;
    let person = read(ports, PERSON_TEMPLATE, "example person")?;
    let hosts_index = read_index(ports, &root, HOSTS_INDEX)?;
    let people_index = read_index(ports, &root, PEOPLE_INDEX)?;

    let answers = Asker {
        ports: &mut *ports,
        root: &root,
        env,
        yes: flags.yes,
    }
    .collect(flags)?;
    ports.checkpoint()?;
    let host = read(ports, answers.example.file(), "example host")?;

    let sources = Sources {
        host,
        person,
        hosts_index: render_index(&hosts_index, &dropped_hosts(&answers), &answers.host)?
            .ok_or(Error::IndexInvalid(HOSTS_INDEX))?,
        people_index: render_index(&people_index, dropped_people(&answers), &answers.login)?
            .ok_or(Error::IndexInvalid(PEOPLE_INDEX))?,
    };
    Ok((root, answers, sources))
}

fn read_index(ports: &Ports, root: &Path, index: &'static str) -> Result<String, Error> {
    let bytes = ports
        .files
        .read(&root.join(index))
        .map_err(|source| Error::IndexMissing { index, source })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn checkout(ports: &mut Ports) -> Result<PathBuf, Error> {
    let answer = ports.run(&Invocation::new(
        "git",
        &["rev-parse", "--is-inside-work-tree", "--show-cdup"],
    ))?;
    let mut lines = answer.stdout.lines();
    if !answer.succeeded() || lines.next() != Some("true") {
        return Err(Error::NotACheckout);
    }
    let top = match lines.next().unwrap_or_default() {
        "" => Path::new(CHECKOUT),
        up => Path::new(up),
    };
    (ports.enter)(top).map_err(|_| Error::NotACheckout)
}

#[must_use]
pub(crate) fn shell_quoted(text: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c);
    if !text.is_empty() && text.chars().all(safe) {
        return text.to_owned();
    }
    if text.chars().any(char::is_control) || text.is_empty() {
        return format!("'{}'", text.replace('\'', r"'\''"));
    }
    text.chars().fold(String::new(), |mut quoted, c| {
        if !safe(c) {
            quoted.push('\\');
        }
        quoted.push(c);
        quoted
    })
}

fn git(ports: &Ports, args: &[&str]) -> Result<(), Error> {
    let answer = Git::new(ports.commands, CHECKOUT).loud(args);
    ports.checkpoint()?;
    if answer.is_ok_and(|answer| answer.succeeded()) {
        return Ok(());
    }
    Err(Error::Git(args.join(" ")))
}

fn origin(ports: &Ports) -> Result<Option<String>, Interrupted> {
    let answer = Git::new(ports.commands, CHECKOUT).quiet(&["remote", "get-url", "origin"]);
    ports.checkpoint()?;
    Ok(answer
        .ok()
        .filter(Answer::succeeded)
        .map(|answer| answer.line().to_owned()))
}

fn cannot_write(relative: &str, source: io::Error) -> ProviderFailure {
    ProviderFailure {
        action: "write",
        path: PathBuf::from(relative),
        source,
    }
}

struct Fork<'f> {
    root: &'f Path,
    answers: &'f Answers,
    key: &'f DeployKey,
    env: &'f Environment,
}

impl Fork<'_> {
    fn target(&self) -> String {
        format!("hosts/{}/default.nix", self.answers.host)
    }

    fn person(&self) -> String {
        format!("users/{}/default.nix", self.answers.login)
    }

    fn write(&self, ports: &mut Ports, sources: &Sources) -> Result<(), Error> {
        let (target, person) = (self.target(), self.person());
        let origin = origin(ports)?;
        let flake = fork_flake(origin.as_deref(), &self.env.upstream)?;
        let host = render_host(&sources.host, self.answers, &flake, &self.key.signer)?;
        let you = render_person(&sources.person, self.answers)?;
        self.install(ports, &target, &host)?;
        self.install(ports, &person, &you)?;
        self.format(ports, &[&target, &person])?;
        self.rewrite(ports, HOSTS_INDEX, &sources.hosts_index)?;
        self.rewrite(ports, PEOPLE_INDEX, &sources.people_index)?;
        git(
            ports,
            &["add", "--", &target, &person, HOSTS_INDEX, PEOPLE_INDEX],
        )?;

        let removed = dropped_hosts(self.answers);
        self.remove_examples(ports, &removed)?;
        self.update_kept_examples(ports, &removed, &flake)?;
        self.point_readme(ports)?;
        if let Some(remote) = fork_remote(origin.as_deref(), &self.env.upstream)? {
            self.point_installer(ports, &remote)?;
        }

        let repository = origin
            .as_deref()
            .map(github_repository)
            .transpose()?
            .flatten()
            .filter(|repository| !is_upstream(repository, &self.env.upstream));
        let steps = self.next_steps(repository.as_deref());
        ports
            .out
            .write_all(steps.as_bytes())
            .and_then(|()| ports.out.flush())
            .map_err(Error::NextSteps)
    }

    fn install(&self, ports: &Ports, relative: &str, text: &str) -> Result<(), ProviderFailure> {
        let path = self.root.join(relative);
        let cannot = |source| cannot_write(relative, source);
        if let Some(parent) = path.parent() {
            ports.storage.create_dirs(parent).map_err(cannot)?;
        }
        ports
            .storage
            .install_file(&path, text.as_bytes(), 0o644)
            .map_err(cannot)
    }

    fn rewrite(&self, ports: &Ports, relative: &str, text: &str) -> Result<(), ProviderFailure> {
        ports
            .storage
            .write(&self.root.join(relative), text.as_bytes())
            .map_err(|source| cannot_write(relative, source))
    }

    fn read(&self, ports: &Ports, relative: &str) -> Option<String> {
        let bytes = ports.files.read(&self.root.join(relative)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn format(&self, ports: &mut Ports, files: &[&str]) -> Result<(), Interrupted> {
        if !self.env.nix_on_path {
            return Ok(());
        }
        let args: Vec<&str> = ["fmt", "--"]
            .into_iter()
            .chain(files.iter().copied())
            .collect();
        let invocation = Invocation::new("nix", &args)
            .timeout(FORMAT_TIMEOUT)
            .discard_output();
        if !ports.run(&invocation)?.succeeded() {
            ports.warn("feanor init: nix fmt failed, run it yourself");
        }
        Ok(())
    }

    fn remove_examples(&self, ports: &Ports, removed: &[&str]) -> Result<(), Error> {
        for example in removed {
            let dir = format!("hosts/{example}");
            if !ports.files.is_dir(&self.root.join(&dir)) {
                continue;
            }
            git(ports, &["rm", "-r", "-q", "--", &dir])?;
        }
        for person in dropped_people(self.answers) {
            git(ports, &["rm", "-r", "-q", "--", &format!("users/{person}")])?;
        }
        Ok(())
    }

    fn update_kept_examples(
        &self,
        ports: &Ports,
        removed: &[&str],
        flake: &str,
    ) -> Result<(), Error> {
        for example in KEPT_EXAMPLES {
            if removed.contains(&example.name()) || example.name() == self.answers.host {
                continue;
            }
            let file = example.file();
            let Some(text) = self.read(ports, file) else {
                continue;
            };
            let updated = update_example(&text, &self.answers.login, flake, &self.key.signer)?;
            self.rewrite(ports, file, &updated)?;
            git(ports, &["add", "--", file])?;
        }
        Ok(())
    }

    fn point_readme(&self, ports: &Ports) -> Result<(), Error> {
        let Some(text) = self.read(ports, "README.md") else {
            return Ok(());
        };
        let pointed = point_readme(&text, &self.answers.host, &self.answers.login);
        self.rewrite(ports, "README.md", &pointed)?;
        git(ports, &["add", "--", "README.md"])
    }

    fn point_installer(&self, ports: &Ports, remote: &str) -> Result<(), Error> {
        if self.read(ports, REPOSITORY_URL).is_none() {
            return Ok(());
        }
        let url = format!("\"{}\"\n", nix_string(remote));
        self.rewrite(ports, REPOSITORY_URL, &url)?;
        git(ports, &["add", "--", REPOSITORY_URL])
    }

    fn next_steps(&self, repository: Option<&str>) -> String {
        let (target, person) = (self.target(), self.person());
        let Answers {
            host,
            login,
            example,
            ..
        } = self.answers;
        let example = example.name();
        let key_file = self.key.file.display().to_string();
        let quoted = shell_quoted(&key_file);
        let repo =
            repository.map_or_else(String::new, |repository| format!(" --repo {repository}"));

        let mut text = String::new();
        let _ = write!(
            text,
            "
{target} and {person} are ready and staged; the example hosts you did not
keep are removed.

Edit them first: {host} is a copy of {example} with your values.
  {target}
                       comment out the imports your machine does not need, its hardware
                       first, and uncomment the ones it does: every shipped module has a line.
                       wipe-home (an empty /home at every boot) is off: uncomment it to turn
                       it on (docs/how-to/wipe-home.md)
  {person}
                       your apps, your shell and your SSH keys

Next steps:
  nix develop          installs the pre-push hook
  nix flake check -L   builds every host and boots it in a VM
  nix build .#nixosConfigurations.{host}.config.system.build.vm && ./result/bin/run-{host}-vm
                       boots {host} in a VM: log in as {login} with the password \"test\"
  nix build .#installer-{host}
                       the installer ISO, for a host with the disk feature (docs/tutorials/install.md)

Deploy signing key: CI signs every deploy/<host> commit with it, and auto-upgrade
applies only commits signed by its public key, written in the signers of your hosts.
The private key is in {key_file}, outside the repository and readable
by you alone. In your fork, create the environment deploy limited to the main branch
(Settings, Environments; docs/how-to/ci.md), then store the key there and delete the file:

  gh secret set DEPLOY_SIGNING_KEY --env deploy{repo} < {quoted} && shred -u {quoted}

or, on GitHub, paste the content of the file in the secret DEPLOY_SIGNING_KEY of the
environment deploy, then run: shred -u {quoted}
"
        );
        text
    }
}

#[cfg(test)]
mod tests {
    use feanor_kit::Answer;
    use feanor_kit::Storage;
    use feanor_kit::interrupt::Flag;
    use feanor_testkit::{Expect, Typed};

    use super::*;
    use crate::app::fake::{ForkFiles as _, ROOT, environment, fork, run_init, run_init_into};

    const ARGS: [&str; 9] = [
        "--yes",
        "--host",
        "box",
        "--login",
        "bob",
        "--full-name",
        "Bob",
        "--email",
        "",
    ];

    const KEPT: &str = "feanor init: the deploy signing key is kept in /run/user/1000/deploy-key.42-7/deploy, its public key may already be in the signers of your hosts\n";

    #[test]
    fn an_interrupt_once_the_key_exists_exits_130_and_says_where_the_key_is_once() {
        let flag = Flag::default();
        let raised = flag.clone();
        let machine = fork()
            .answer(Expect::starts_with("git -C . add"), Answer::exited(130))
            .on(Expect::starts_with("git -C . add"), move |_, _| {
                raised.raise(2);
            });

        let outcome = run_init(&machine, &mut Typed::new(&[]), &flag, &environment(), &ARGS);

        assert_eq!(outcome.code, 130);
        assert_eq!(outcome.err, KEPT);
        assert!(machine.exists(std::path::Path::new(
            "/run/user/1000/deploy-key.42-7/deploy"
        )));
        assert!(!machine.ran().iter().any(|line| line.contains(" rm ")));
    }

    #[test]
    fn a_failing_step_names_itself_then_the_kept_key() {
        let machine = fork().answer("git -C . rm -r -q -- hosts/example", Answer::exited(128));

        let outcome = run_init(
            &machine,
            &mut Typed::new(&[]),
            &Flag::default(),
            &environment(),
            &ARGS,
        );

        assert_eq!(outcome.code, 1);
        assert_eq!(
            outcome.err,
            format!("feanor init: git rm -r -q -- hosts/example failed\n{KEPT}")
        );
    }

    #[test]
    fn the_indexes_list_the_new_folders_and_are_staged_with_them() {
        let machine = fork();

        run_init(
            &machine,
            &mut Typed::new(&[]),
            &Flag::default(),
            &environment(),
            &ARGS,
        );

        assert_eq!(
            machine.text("hosts/default.nix").unwrap(),
            "{\n  box = ./box;\n}\n"
        );
        assert_eq!(
            machine.text("users/default.nix").unwrap(),
            "{\n  bob = ./bob;\n}\n"
        );
        assert!(machine.ran().contains(
            &"git -C . add -- hosts/box/default.nix users/bob/default.nix hosts/default.nix users/default.nix".to_owned()
        ));
    }

    #[test]
    fn an_unreadable_index_stops_before_anything_is_written() {
        let path = |index: &str| std::path::Path::new(ROOT).join(index);
        let invalid = fork().file(path(PEOPLE_INDEX), "{ alice = ./alice; }\n");
        let missing = fork();
        missing.remove(&path(HOSTS_INDEX));

        for (machine, expected) in [
            (
                invalid,
                "feanor init: users/default.nix is not a set with one `name = ./folder;` per line, so init cannot add yours\n",
            ),
            (
                missing,
                "feanor init: cannot read hosts/default.nix, which lists the folders next to it: ",
            ),
        ] {
            let outcome = run_init(
                &machine,
                &mut Typed::new(&[]),
                &Flag::default(),
                &environment(),
                &ARGS,
            );

            assert_eq!(outcome.code, 1);
            assert!(outcome.err.starts_with(expected), "{}", outcome.err);
            assert_eq!(machine.text("hosts/box/default.nix"), None);
            assert!(!machine.ran().iter().any(|line| line.contains("ssh-keygen")));
        }
    }

    struct Closed;

    impl std::io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn next_steps_that_cannot_be_printed_exit_1_and_say_where_the_key_is_once() {
        let machine = fork();

        let outcome = run_init_into(
            &machine,
            &mut Typed::new(&[]),
            &Flag::default(),
            &environment(),
            &ARGS,
            &mut Closed,
        );

        assert_eq!(outcome.code, 1);
        assert_eq!(
            outcome.err,
            format!("feanor init: cannot print the next steps: broken pipe\n{KEPT}")
        );
    }

    #[test]
    fn nix_fmt_runs_only_when_nix_is_there_and_its_failure_only_warns() {
        let machine = fork().answer(
            "nix fmt -- hosts/box/default.nix users/bob/default.nix",
            Answer::exited(1),
        );
        let env = Environment {
            nix_on_path: true,
            ..environment()
        };

        let outcome = run_init(
            &machine,
            &mut Typed::new(&[]),
            &Flag::default(),
            &env,
            &ARGS,
        );

        assert_eq!(outcome.code, 0);
        assert_eq!(
            outcome.err,
            "feanor init: nix fmt failed, run it yourself\n"
        );

        let machine = fork();
        run_init(
            &machine,
            &mut Typed::new(&[]),
            &Flag::default(),
            &environment(),
            &ARGS,
        );
        assert!(!machine.ran().iter().any(|line| line.starts_with("nix ")));
    }

    #[test]
    fn the_next_steps_are_printed_on_stdout_and_never_the_private_key() {
        let machine = fork();

        let outcome = run_init(
            &machine,
            &mut Typed::new(&[]),
            &Flag::default(),
            &environment(),
            &ARGS,
        );

        insta::assert_snapshot!(outcome.out);
        assert!(!outcome.out.contains("PRIVATE"));
        assert!(machine.text("hosts/box/default.nix").is_some());
    }

    #[test]
    fn a_key_path_with_shell_characters_is_quoted_in_the_commands() {
        assert_eq!(
            shell_quoted("/run/user/1000/deploy-key.1-2/deploy"),
            "/run/user/1000/deploy-key.1-2/deploy"
        );
        assert_eq!(shell_quoted("/tmp/my keys/deploy"), r"/tmp/my\ keys/deploy");
        assert_eq!(shell_quoted("/tmp/a\nb"), "'/tmp/a\nb'");
    }
}
