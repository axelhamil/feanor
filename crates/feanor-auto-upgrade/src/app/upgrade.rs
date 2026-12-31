use std::io::{self, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use feanor_contracts::auto_upgrade::{Outcome, State};

use feanor_kit::{
    Answer, Git, Invocation, ProviderFailure, Revision, boot_entries, generation_went_back,
};

use crate::app::history::GitHistory;
use crate::app::ports::Ports;
use crate::app::signature::Signers;
use crate::app::state_store as state;
use crate::app::trust::{self, Checkout, InspectError};
use crate::app::{nix, sources};
use crate::domain::apply::{self, Failure};
use crate::domain::decision::{self, Decision, Revisions};
use crate::domain::sources::Found;
use crate::error::Error;
use crate::infra::lock;
use crate::settings::{Config, Operation};

pub struct Paths {
    pub current_system: PathBuf,
    pub system_profile: PathBuf,
    pub running_variant: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            current_system: PathBuf::from("/run/current-system"),
            system_profile: PathBuf::from("/nix/var/nix/profiles/system"),
            running_variant: PathBuf::from("/etc/specialisation"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub current_rev: Option<String>,
    pub next_rev: Option<String>,
    pub next_did_not_start: Option<String>,
}

struct Run<'a> {
    config: &'a Config,
    ports: &'a Ports<'a>,
    paths: &'a Paths,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    state: State,
}

impl Run<'_> {
    fn finish(&mut self, outcome: Outcome, message: &str) -> Result<Outcome, Error> {
        self.state.outcome = outcome;
        message.clone_into(&mut self.state.message);
        let dir = &self.config.state_dir;
        state::record(self.ports.storage, &self.state, dir)
            .map_err(cannot("record the state in", dir))?;
        let _ = self.out.write_all(state::summary(&self.state).as_bytes());
        Ok(outcome)
    }
}

pub fn run(
    config: &Config,
    ports: &Ports,
    paths: &Paths,
    overrides: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Option<Outcome>, Error> {
    let lock_file = state::lock_path(&config.state_dir);
    let held = ports
        .storage
        .create_dirs(&config.state_dir)
        .and_then(|()| lock::hold(&lock_file))
        .map_err(cannot("lock", &lock_file))?;
    let Some(_held) = held else {
        let _ = writeln!(
            out,
            "another auto-upgrade run holds {}: this run stops without changing anything",
            lock_file.display()
        );
        return Ok(None);
    };

    let mut run = Run {
        config,
        ports,
        paths,
        out,
        err,
        state: State {
            time: state::iso_time(ports.clock.now(), &ports.clock.zone()),
            outcome: Outcome::Failed,
            from: None,
            to: None,
            source: None,
            message: String::new(),
            changes: None,
        },
    };
    attempt(&mut run, overrides).map(Some)
}

fn attempt(run: &mut Run, overrides: &Overrides) -> Result<Outcome, Error> {
    let config = run.config;
    let ports = run.ports;

    let candidates = match candidates(config, ports)? {
        ControlFlow::Continue(candidates) => candidates,
        ControlFlow::Break(refusal) => return run.finish(Outcome::Refused, &refusal),
    };

    let repo = config.state_dir.join("repo");
    init_repo(ports, &repo)?;
    clear_stale_locks(ports, &repo);
    let git = Git::new(ports.commands, &repo.display().to_string());

    let to = match find_source(config, &git, &candidates)? {
        Found::Source { source, to } => {
            run.state.source = Some(source);
            run.state.to = Some(to.to_string());
            to
        }
        missing => {
            let (outcome, message) = decision::not_found(missing, &config.branch());
            return run.finish(outcome, &message);
        }
    };

    if let Some((outcome, message)) = verdict(run, &git, &to, overrides) {
        return run.finish(outcome, &message);
    }
    upgrade(run, &git, &to)
}

fn candidates(config: &Config, ports: &Ports) -> Result<ControlFlow<String, Vec<String>>, Error> {
    let mut candidates = Vec::new();
    if let Some(checkout) = &config.checkout {
        match inspect(checkout, ports)? {
            Checkout::Origin(url) => candidates.push(url),
            Checkout::Absent | Checkout::NoOrigin => {}
            Checkout::Untrusted => return Ok(ControlFlow::Break(decision::untrusted(checkout))),
            Checkout::Cleartext => return Ok(ControlFlow::Break(decision::cleartext(checkout))),
        }
    }
    candidates.extend(config.sources.iter().filter(|url| !url.is_empty()).cloned());
    Ok(ControlFlow::Continue(candidates))
}

fn inspect(checkout: &Path, ports: &Ports) -> Result<Checkout, Error> {
    trust::inspect(checkout, &ports.accounts.directory(), ports.commands).map_err(|error| {
        match error {
            InspectError::Io(source) => cannot("open the checkout", checkout)(source),
            InspectError::Urls(error) => error.into(),
        }
    })
}

fn init_repo(ports: &Ports, repo: &Path) -> Result<(), Error> {
    if ports.files.is_dir(repo) {
        return Ok(());
    }

    let fresh = repo.with_extension("new");
    match ports.storage.remove_dir_all(&fresh) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(cannot("remove", &fresh)(error));
        }
        _ => {}
    }

    let fresh_arg = fresh.display().to_string();
    let init = ports
        .commands
        .run(&Invocation::new("git", &["init", "--quiet", "--bare", &fresh_arg]).loud());
    if !init.as_ref().is_ok_and(Answer::succeeded) {
        return Err(Error::InitRepository {
            repo: repo.to_path_buf(),
            source: init.err(),
        });
    }

    ports
        .storage
        .rename(&fresh, repo)
        .map_err(cannot("move the new repository to", repo))
}

fn clear_stale_locks(ports: &Ports, repo: &Path) {
    let candidates = repo.join("refs/candidates");
    for name in ports.files.list(&candidates) {
        let path = candidates.join(name);
        if path
            .extension()
            .is_some_and(|extension| extension == "lock")
        {
            ports.storage.remove(&path);
        }
    }
}

fn find_source(config: &Config, git: &Git, candidates: &[String]) -> Result<Found, Error> {
    let signers = config
        .allowed_signers
        .as_deref()
        .map(|allowed| Signers::new(git, &config.host, allowed));
    sources::find(git, candidates, &config.branch(), signers.as_ref())
}

fn verdict(
    run: &mut Run,
    git: &Git,
    to: &Revision,
    overrides: &Overrides,
) -> Option<(Outcome, String)> {
    let config = run.config;
    let ports = run.ports;
    let paths = run.paths;

    let running = overrides
        .current_rev
        .clone()
        .unwrap_or_else(|| revision_of(ports, &paths.current_system));
    let next = overrides
        .next_rev
        .clone()
        .unwrap_or_else(|| revision_of(ports, &paths.system_profile));
    run.state.from = Some(running.clone()).filter(|running| !running.is_empty());
    let (next, failed) = decision::settle(&running, &next, || {
        next_did_not_start(ports, paths, overrides)
    });

    let revisions = Revisions {
        running: &running,
        next,
        failed,
        to,
    };
    let history = GitHistory {
        git,
        host: &config.host,
    };
    let decision = decision::decide(&revisions, &history);
    if decision != Decision::Uncommitted {
        keep(git, "current", &running);
        keep(git, "next", next);
    }

    let short = || {
        git.loud(&["rev-parse", "--short", to.as_str()])
            .unwrap_or_default()
            .line()
            .to_owned()
    };
    decision::verdict(decision, &config.branch(), short)
}

fn upgrade(run: &mut Run, git: &Git, to: &Revision) -> Result<Outcome, Error> {
    let config = run.config;
    let ports = run.ports;
    let paths = run.paths;

    let variant = nix::kept_variant(
        ports.commands,
        ports.files,
        config,
        git.repo(),
        to,
        &paths.running_variant,
    );
    let mut new_system = paths.system_profile.clone();
    if let Some(variant) = &variant {
        new_system = new_system.join("specialisation").join(variant);
    }
    let old_system = ports.files.canonicalize(&paths.current_system);

    let invocation = apply::rebuild(config, git.repo(), to, variant.as_deref());
    if let ControlFlow::Break((outcome, message)) = rebuild(run, &invocation)? {
        return run.finish(outcome, &message);
    }

    keep(git, "next", to.as_str());
    if config.operation != Operation::Boot {
        keep(git, "current", to.as_str());
    }

    run.state.changes = nix::closure_changes(ports.commands, &old_system, &new_system);
    let message = match config.operation {
        Operation::Boot => "applies at next boot",
        Operation::Switch => "running now",
    };
    run.finish(Outcome::Upgraded, message)
}

fn rebuild(
    run: &mut Run,
    invocation: &Invocation,
) -> Result<ControlFlow<(Outcome, String)>, Error> {
    let log = run.config.state_dir.join("rebuild.log");
    let streamed = run
        .ports
        .streams
        .stream(invocation, &log)
        .map_err(cannot("run the rebuild, logging to", &log))?;
    if let Err(error) = &streamed.logged {
        let _ = writeln!(
            run.err,
            "feanor auto-upgrade: cannot write {}, the rebuild went on without it: {error}",
            log.display()
        );
    }
    if streamed.succeeded {
        return Ok(ControlFlow::Continue(()));
    }

    let output = run.ports.files.read(&log).unwrap_or_default();
    let cache_miss = streamed.logged.is_ok()
        && apply::classify(&String::from_utf8_lossy(&output)) == Failure::CacheLacksVersion;
    if cache_miss {
        return Ok(ControlFlow::Break((
            Outcome::Waiting,
            "the cache does not have this version yet".to_owned(),
        )));
    }
    Ok(ControlFlow::Break((
        Outcome::Failed,
        format!(
            "nixos-rebuild {} failed: journalctl -u auto-upgrade shows why",
            run.config.operation.as_str()
        ),
    )))
}

fn cannot(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Error {
    move |source| {
        ProviderFailure {
            action,
            path: path.to_path_buf(),
            source,
        }
        .into()
    }
}

fn keep(git: &Git, name: &str, commit: &str) {
    let Ok(commit) = commit.parse::<Revision>() else {
        return;
    };
    let reference = format!("refs/auto-upgrade/{name}");
    let _ = git.quiet(&["update-ref", &reference, commit.as_str()]);
}

fn revision_of(ports: &Ports, system: &Path) -> String {
    let program = system.join("sw/bin/nixos-version");
    if !ports.files.is_executable(&program) {
        return String::new();
    }
    let program = program.display().to_string();
    ports
        .commands
        .run(&Invocation::new(&program, &["--configuration-revision"]))
        .unwrap_or_default()
        .line()
        .to_owned()
}

fn next_did_not_start(ports: &Ports, paths: &Paths, overrides: &Overrides) -> bool {
    if let Some(value) = &overrides.next_did_not_start {
        return value == "true";
    }
    let Some(generation) = ports
        .files
        .read_link(&paths.system_profile)
        .and_then(|link| profile_generation(&link.to_string_lossy()))
    else {
        return false;
    };
    let profiles = paths.system_profile.parent().unwrap_or(Path::new("/"));
    boot_entries(ports.commands)
        .iter()
        .filter(|entry| entry.generation == generation)
        .any(|entry| generation_went_back(ports.files, entry, profiles, &paths.current_system))
}

fn profile_generation(link: &str) -> Option<u64> {
    let digits = link.strip_prefix("system-")?.strip_suffix("-link")?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;

    use feanor_contracts::auto_upgrade::STATE_FILE;
    use feanor_kit::{RunError, Streamed, Streams};
    use feanor_testkit::{Expect, FakeMachine};
    use tempfile::TempDir;

    use super::*;
    use crate::domain::decision::WAITING;

    const LIST: &str =
        "git ls-remote --quiet --exit-code --end-of-options https://a refs/heads/deploy/machine";

    const INIT: &str = "git init --quiet --bare ";
    const NO_SUCH_FILE: i32 = 2;
    const NO_SPACE_LEFT: i32 = 28;

    struct Machine {
        dir: TempDir,
        fake: FakeMachine,
        checkout: Option<PathBuf>,
        rebuild: Option<&'static str>,
        rebuild_starts: bool,
        log_is_full: bool,
        rebuilt: RefCell<Vec<String>>,
        err: RefCell<String>,
    }

    impl Machine {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir(dir.path().join("repo")).unwrap();
            let fake = FakeMachine::new()
                .at("2026-10-23T02:00:00Z".parse().unwrap())
                .otherwise(Answer::exited(128))
                .answer(Expect::starts_with(INIT), Answer::exited(0))
                .on(Expect::starts_with(INIT), |_, invocation| {
                    fs::create_dir(invocation.args.last().unwrap()).unwrap();
                });
            Self {
                dir,
                fake,
                checkout: None,
                rebuild: None,
                rebuild_starts: true,
                log_is_full: false,
                rebuilt: RefCell::default(),
                err: RefCell::default(),
            }
        }

        fn git(&self, args: &str) -> String {
            format!("git -C {}/repo {args}", self.dir.path().display())
        }

        fn answer(mut self, command: impl Into<Expect>, answer: Answer) -> Self {
            self.fake = self.fake.answer(command, answer);
            self
        }

        fn serving(self, commits: &[(&str, &str)]) -> Self {
            let fetch = self.git("fetch --quiet --no-tags --end-of-options https://a +refs/heads/deploy/machine:refs/candidates/0");
            let parse = self.git("rev-parse refs/candidates/0");
            let mut machine = self
                .answer(LIST.to_owned(), Answer::ok(""))
                .answer(fetch, Answer::ok(""))
                .answer(
                    parse,
                    Answer::ok(&format!("{}\n", commits[commits.len() - 1].0)),
                );
            for (index, (commit, subject)) in commits.iter().enumerate() {
                let log = machine.git(&format!("log -1 --format=%s {commit}"));
                machine = machine.answer(log, Answer::ok(&format!("{subject}\n")));
                for (older, _) in &commits[..=index] {
                    let ancestry =
                        machine.git(&format!("merge-base --is-ancestor {older} {commit}"));
                    machine = machine.answer(ancestry, Answer::ok(""));
                }
            }
            machine
        }

        fn attempt(
            &self,
            current: &str,
            next: &str,
            started: bool,
            operation: Operation,
        ) -> (Result<Option<Outcome>, Error>, String) {
            let config = Config {
                host: "machine".to_owned(),
                state_dir: self.dir.path().to_path_buf(),
                checkout: self.checkout.clone(),
                sources: vec!["https://a".to_owned()],
                operation,
                rebuild_command: "rebuild".to_owned(),
                allow_local_build: false,
                allowed_signers: None,
            };
            let disk = feanor_kit::Machine::new(None);
            let ports = Ports {
                commands: &self.fake,
                streams: self,
                clock: &self.fake,
                accounts: &self.fake,
                files: &disk,
                storage: &disk,
            };
            let paths = Paths {
                current_system: self.dir.path().join("current-system"),
                system_profile: self.dir.path().join("system"),
                running_variant: self.dir.path().join("specialisation"),
            };
            let overrides = Overrides {
                current_rev: Some(current.to_owned()),
                next_rev: Some(next.to_owned()),
                next_did_not_start: Some((!started).to_string()),
            };
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let result = run(&config, &ports, &paths, &overrides, &mut out, &mut err);
            self.err.replace(String::from_utf8(err).unwrap());
            (result, String::from_utf8(out).unwrap())
        }

        fn without_repository(self) -> Self {
            fs::remove_dir(self.path("repo")).unwrap();
            self
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().join(name)
        }

        fn stopped_by(&self) -> String {
            let (result, out) = self.attempt("a", "a", true, Operation::Boot);

            assert_eq!(out, "");
            result.unwrap_err().to_string()
        }

        fn run(
            &self,
            current: &str,
            next: &str,
            started: bool,
            operation: Operation,
        ) -> (Outcome, State, String) {
            let (result, out) = self.attempt(current, next, started, operation);
            let outcome = result.unwrap().unwrap();
            let state = State::load(&fs::read(self.dir.path().join(STATE_FILE)).unwrap()).unwrap();
            assert_eq!(state.outcome, outcome);
            (outcome, state, out)
        }
    }

    impl Streams for Machine {
        fn stream(&self, invocation: &Invocation, log: &Path) -> io::Result<Streamed> {
            self.rebuilt.borrow_mut().push(invocation.command_line());
            if !self.rebuild_starts {
                return Err(io::Error::from_raw_os_error(NO_SUCH_FILE));
            }
            fs::write(log, self.rebuild.unwrap_or_default())?;
            let logged = if self.log_is_full {
                Err(io::Error::from_raw_os_error(NO_SPACE_LEFT))
            } else {
                Ok(())
            };
            Ok(Streamed {
                succeeded: self.rebuild.is_none(),
                logged,
            })
        }
    }

    #[test]
    fn a_source_without_the_branch_waits_for_ci() {
        let machine = Machine::new().answer(LIST.to_owned(), Answer::exited(2));

        let (outcome, state, out) = machine.run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Waiting);
        assert_eq!(state.message, WAITING);
        assert_eq!(out, format!("waiting: {WAITING}\n"));
        assert_eq!(state.time, "2026-10-23T02:00:00+00:00");
    }

    #[test]
    fn no_answering_source_is_unreachable() {
        let (outcome, state, _) = Machine::new().run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Unreachable);
        assert_eq!(
            state.message,
            "no source reachable: this machine stays on its version"
        );
    }

    #[test]
    fn a_newer_commit_is_built_for_the_next_boot() {
        let machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        let diff = format!(
            "nvd diff {0}/current-system {0}/system",
            machine.dir.path().display()
        );
        let machine = machine.answer(
            diff,
            Answer::ok("<<< old\nClosure size: 10 -> 11 (2 paths added)\n"),
        );

        let (outcome, state, out) = machine.run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Upgraded);
        assert_eq!(
            (
                state.from.as_deref(),
                state.to.as_deref(),
                state.source.as_deref()
            ),
            (Some("a"), Some("b"), Some("https://a"))
        );
        assert_eq!(state.message, "applies at next boot");
        assert_eq!(
            state.changes.as_deref(),
            Some("Closure size: 10 -> 11 (2 paths added)")
        );
        assert_eq!(out, "upgraded: applies at next boot\n");
        assert_eq!(
            machine.rebuilt.borrow().as_slice(),
            [format!(
                "rebuild boot --flake git+file://{}/repo?rev=b#machine --option max-jobs 0 --option always-allow-substitutes true",
                machine.dir.path().display()
            )]
        );
    }

    #[test]
    fn a_cache_miss_waits_and_another_failure_fails() {
        let mut machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        machine.rebuild = Some("error: local builds are disabled\n");

        let (outcome, state, _) = machine.run("a", "a", true, Operation::Boot);
        assert_eq!(outcome, Outcome::Waiting);
        assert_eq!(state.message, "the cache does not have this version yet");

        machine.rebuild = Some("error: attribute 'machine' missing\n");
        let (outcome, state, _) = machine.run("a", "a", true, Operation::Switch);
        assert_eq!(outcome, Outcome::Failed);
        assert_eq!(
            state.message,
            "nixos-rebuild switch failed: journalctl -u auto-upgrade shows why"
        );
    }

    #[test]
    fn the_running_or_installed_commit_is_up_to_date() {
        let machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);

        let (outcome, state, _) = machine.run("b", "b", true, Operation::Boot);
        assert_eq!(outcome, Outcome::UpToDate);
        assert_eq!(state.message, "deploy/machine is the running commit");

        let (outcome, state, _) = machine.run("a", "b", true, Operation::Boot);
        assert_eq!(outcome, Outcome::UpToDate);
        assert_eq!(
            state.message,
            "deploy/machine is installed and applies at next boot"
        );
        assert!(machine.rebuilt.borrow().is_empty());
    }

    #[test]
    fn the_commit_that_did_not_start_is_rolled_back() {
        let machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        let short = machine.git("rev-parse --short b");
        let machine = machine.answer(short, Answer::ok("b123456\n"));

        let (outcome, state, _) = machine.run("a", "b", false, Operation::Boot);

        assert_eq!(outcome, Outcome::RolledBack);
        assert_eq!(
            state.message,
            "b123456 did not start and the machine went back to the previous generation: fix it and push, CI will validate the fix"
        );
        assert_eq!(state.from.as_deref(), Some("a"));
    }

    #[test]
    fn uncommitted_or_unrelated_revisions_are_refused() {
        let machine = Machine::new().serving(&[("c", "C")]);

        let (outcome, state, _) = machine.run("a-dirty", "a-dirty", true, Operation::Boot);
        assert_eq!(outcome, Outcome::Refused);
        assert_eq!(
            state.message,
            "this machine runs uncommitted changes: commit and push them, CI will validate them"
        );

        let machine = machine.serving(&[("a", "A")]).serving(&[("c", "C")]);
        let (outcome, state, _) = machine.run("a", "a", true, Operation::Boot);
        assert_eq!(outcome, Outcome::Refused);
        assert_eq!(
            state.message,
            "deploy/machine does not contain the main commit this machine runs: push it, or the pointer was moved back"
        );
        assert!(machine.rebuilt.borrow().is_empty());
    }

    #[test]
    fn an_interrupted_init_leaves_no_repository_behind() {
        let machine = Machine::new()
            .answer(Expect::starts_with(INIT), Answer::exited(1))
            .without_repository();

        let stopped = machine.stopped_by();

        let repo = machine.path("repo");
        assert_eq!(stopped, format!("git init {} failed", repo.display()));
        assert!(!repo.exists());
        assert!(!machine.path(STATE_FILE).exists());
    }

    #[test]
    fn a_git_that_cannot_start_stops_the_init_and_stays_the_cause() {
        let mut machine = Machine::new().without_repository();
        machine.fake = machine.fake.missing(Expect::starts_with(INIT), "git");

        let (result, _) = machine.attempt("a", "a", true, Operation::Boot);

        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("git init {} failed", machine.path("repo").display())
        );
        assert!(matches!(
            error,
            Error::InitRepository {
                source: Some(RunError::Spawn { program, .. }),
                ..
            } if program == "git"
        ));
    }

    #[test]
    fn a_leftover_that_cannot_be_removed_stops_before_the_init() {
        let machine = Machine::new().without_repository();
        let leftover = machine.path("repo.new");
        fs::write(&leftover, "").unwrap();

        assert_eq!(
            machine.stopped_by(),
            format!(
                "cannot remove {}: Not a directory (os error 20)",
                leftover.display()
            )
        );
        assert_eq!(machine.fake.ran_starting(INIT), Vec::<String>::new());
    }

    #[test]
    fn a_repository_that_cannot_be_moved_into_place_stops_the_run() {
        let machine = Machine::new().without_repository();
        let moved = machine.path("repo.new");
        let machine = Machine {
            fake: machine.fake.on(Expect::starts_with(INIT), move |_, _| {
                fs::remove_dir(&moved).unwrap();
            }),
            ..machine
        };

        assert_eq!(
            machine.stopped_by(),
            format!(
                "cannot move the new repository to {}: No such file or directory (os error 2)",
                machine.path("repo").display()
            )
        );
    }

    #[test]
    fn a_lock_that_cannot_be_opened_stops_the_run() {
        let machine = Machine::new();
        let lock = machine.path("lock");
        fs::create_dir(&lock).unwrap();

        assert_eq!(
            machine.stopped_by(),
            format!(
                "cannot lock {}: Is a directory (os error 21)",
                lock.display()
            )
        );
        assert_eq!(machine.fake.ran(), Vec::<String>::new());
    }

    #[test]
    fn a_state_that_cannot_be_recorded_stops_the_run_without_a_summary() {
        let machine = Machine::new().answer(LIST.to_owned(), Answer::exited(2));
        fs::create_dir(machine.path(STATE_FILE)).unwrap();

        assert_eq!(
            machine.stopped_by(),
            format!(
                "cannot record the state in {}: Is a directory (os error 21)",
                machine.dir.path().display()
            )
        );
    }

    #[test]
    fn a_checkout_that_cannot_be_opened_stops_the_run() {
        let checkout = Path::new("/").join("x".repeat(256));
        let machine = Machine {
            checkout: Some(checkout.clone()),
            ..Machine::new()
        };

        assert_eq!(
            machine.stopped_by(),
            format!(
                "cannot open the checkout {}: File name too long (os error 36)",
                checkout.display()
            )
        );
    }

    #[test]
    fn a_checkout_no_admin_owns_is_refused_before_any_source_is_asked() {
        let checkout = tempfile::tempdir().unwrap();
        let machine = Machine {
            checkout: Some(checkout.path().to_path_buf()),
            ..Machine::new()
        };

        let (outcome, state, _) = machine.run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Refused);
        assert_eq!(state.message, decision::untrusted(checkout.path()));
        assert_eq!(machine.fake.ran(), Vec::<String>::new());
    }

    #[test]
    fn a_fetched_commit_git_cannot_name_stops_the_run() {
        let machine = Machine::new().serving(&[("a", "A")]);
        let parse = machine.git("rev-parse refs/candidates/0");
        let machine = machine.answer(parse, Answer::exited(128));

        assert_eq!(
            machine.stopped_by(),
            "git rev-parse refs/candidates/0 failed"
        );
        assert!(!machine.path(STATE_FILE).exists());
    }

    #[test]
    fn a_rebuild_that_cannot_start_stops_the_run() {
        let mut machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        machine.rebuild_starts = false;

        assert_eq!(
            machine.stopped_by(),
            format!(
                "cannot run the rebuild, logging to {}: No such file or directory (os error 2)",
                machine.path("rebuild.log").display()
            )
        );
        assert!(!machine.path(STATE_FILE).exists());
    }

    #[test]
    fn a_log_that_cannot_be_written_is_said_and_the_upgrade_goes_on() {
        let mut machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        machine.log_is_full = true;

        let (outcome, _, _) = machine.run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Upgraded);
        assert_eq!(
            *machine.err.borrow(),
            format!(
                "feanor auto-upgrade: cannot write {}, the rebuild went on without it: No space left on device (os error 28)\n",
                machine.path("rebuild.log").display()
            )
        );
    }

    #[test]
    fn a_cut_log_never_passes_for_a_cache_miss() {
        let mut machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        machine.rebuild = Some("error: local builds are disabled\n");
        machine.log_is_full = true;

        let (outcome, _, _) = machine.run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Failed);
    }

    #[test]
    fn the_revisions_come_from_the_systems_when_nothing_overrides_them() {
        let fake = FakeMachine::new()
            .file("/run/current-system/sw/bin/nixos-version", "")
            .answer(
                "/run/current-system/sw/bin/nixos-version --configuration-revision",
                Answer::ok("a\n"),
            );
        let streams = Machine::new();
        let ports = Ports {
            commands: &fake,
            streams: &streams,
            clock: &fake,
            accounts: &fake,
            files: &fake,
            storage: &fake,
        };

        assert_eq!(revision_of(&ports, Path::new("/run/current-system")), "a");
        assert_eq!(revision_of(&ports, Path::new("/nowhere")), "");
    }

    #[test]
    fn an_init_left_half_done_is_started_again() {
        let machine = Machine::new().answer(LIST.to_owned(), Answer::exited(2));
        fs::remove_dir(machine.dir.path().join("repo")).unwrap();
        fs::create_dir(machine.dir.path().join("repo.new")).unwrap();

        let (outcome, _, _) = machine.run("a", "a", true, Operation::Boot);

        assert_eq!(outcome, Outcome::Waiting);
        assert!(machine.dir.path().join("repo").is_dir());
        assert!(!machine.dir.path().join("repo.new").exists());
    }

    #[test]
    fn a_run_while_another_holds_the_lock_changes_nothing() {
        let machine = Machine::new().serving(&[("a", "A"), ("b", "B")]);
        let lock = fs::File::create(machine.dir.path().join("lock")).unwrap();
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive).unwrap();

        let (result, out) = machine.attempt("a", "a", true, Operation::Boot);

        assert!(matches!(result, Ok(None)));
        assert_eq!(
            out,
            format!(
                "another auto-upgrade run holds {}/lock: this run stops without changing anything\n",
                machine.dir.path().display()
            )
        );
        assert!(!machine.dir.path().join("state.json").exists());
        assert!(machine.rebuilt.borrow().is_empty());
    }

    #[test]
    fn a_stale_candidate_lock_is_removed_before_fetching() {
        let machine = Machine::new().answer(LIST.to_owned(), Answer::exited(2));
        let candidates = machine.dir.path().join("repo/refs/candidates");
        fs::create_dir_all(&candidates).unwrap();
        fs::write(candidates.join("0.lock"), "").unwrap();

        machine.run("a", "a", true, Operation::Boot);

        assert!(!candidates.join("0.lock").exists());
    }

    #[test]
    fn only_a_numbered_system_link_names_a_generation() {
        assert_eq!(profile_generation("system-12-link"), Some(12));
        assert_eq!(profile_generation("system--link"), None);
        assert_eq!(
            profile_generation("/nix/var/nix/profiles/system-12-link"),
            None
        );
        assert_eq!(profile_generation("system-1x-link"), None);
    }
}
