use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use feanor_kit::{
    Accounts, Answer, Clock, Commands, Directory, Files, Invocation, Mounts, Owner, ReadOnlyMount,
    RunError, Sizes, Storage,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::expect::Expect;
use crate::files::{Change, Tree, efi_variable};

const MISSING: i32 = 2;

type Reply = Box<dyn Fn() -> Result<Answer, RunError>>;
type Effect = Box<dyn Fn(&FakeMachine, &Invocation)>;

struct Script {
    expect: Expect,
    replies: Vec<Reply>,
    played: Cell<usize>,
}

impl Script {
    fn next(&self) -> Option<Result<Answer, RunError>> {
        let last = self.replies.len().checked_sub(1)?;
        let turn = self.played.get();
        self.played.set(turn + 1);
        self.replies.get(turn.min(last)).map(|reply| reply())
    }
}

#[derive(Default)]
pub struct FakeMachine {
    pub ran: RefCell<Vec<String>>,
    pub calls: RefCell<Vec<Invocation>>,
    pub stdin: RefCell<Vec<Vec<u8>>>,
    scripts: Vec<Script>,
    effects: Vec<(Expect, Effect)>,
    fallback: Option<Answer>,
    tree: RefCell<Tree>,
    changes: RefCell<Vec<Change>>,
    full: bool,
    sizes: BTreeMap<PathBuf, u64>,
    free: BTreeMap<PathBuf, u64>,
    mounts: BTreeMap<String, PathBuf>,
    now: Timestamp,
}

impl FakeMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn answer(self, expect: impl Into<Expect>, answer: Answer) -> Self {
        self.answers(expect, [answer])
    }

    pub fn answers(
        self,
        expect: impl Into<Expect>,
        answers: impl IntoIterator<Item = Answer>,
    ) -> Self {
        let replies = answers
            .into_iter()
            .map(|answer| Box::new(move || Ok(answer.clone())) as Reply)
            .collect();
        self.script(expect, replies)
    }

    pub fn fails(self, expect: impl Into<Expect>, error: impl Fn() -> RunError + 'static) -> Self {
        self.script(expect, vec![Box::new(move || Err(error()))])
    }

    pub fn missing(self, expect: impl Into<Expect>, program: &str) -> Self {
        let program = program.to_owned();
        self.fails(expect, move || RunError::Spawn {
            program: program.clone(),
            source: io::Error::from_raw_os_error(MISSING),
        })
    }

    fn script(mut self, expect: impl Into<Expect>, replies: Vec<Reply>) -> Self {
        self.scripts.push(Script {
            expect: expect.into(),
            replies,
            played: Cell::new(0),
        });
        self
    }

    pub fn otherwise(mut self, answer: Answer) -> Self {
        self.fallback = Some(answer);
        self
    }

    pub fn on(
        mut self,
        expect: impl Into<Expect>,
        effect: impl Fn(&Self, &Invocation) + 'static,
    ) -> Self {
        self.effects.push((expect.into(), Box::new(effect)));
        self
    }

    pub fn file(self, path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> Self {
        self.tree
            .borrow_mut()
            .add_file(path.as_ref(), bytes.as_ref());
        self
    }

    pub fn efi_variable(self, name: &str, value: u8) -> Self {
        let (path, bytes) = efi_variable(name, value);
        self.file(path, bytes)
    }

    pub fn dir(self, path: impl AsRef<Path>) -> Self {
        self.tree.borrow_mut().add_dir(path.as_ref());
        self
    }

    pub fn symlink(self, link: impl Into<PathBuf>, target: impl Into<PathBuf>) -> Self {
        self.tree
            .borrow_mut()
            .links
            .insert(link.into(), target.into());
        self
    }

    pub fn block_device(self, path: impl Into<PathBuf>) -> Self {
        self.tree.borrow_mut().devices.insert(path.into());
        self
    }

    pub fn owned_by(self, path: impl Into<PathBuf>, owner: Owner) -> Self {
        self.tree.borrow_mut().owners.insert(path.into(), owner);
        self
    }

    pub fn without(self, path: impl AsRef<Path>) -> Self {
        self.tree.borrow_mut().forget(path.as_ref());
        self
    }

    pub fn full(mut self) -> Self {
        self.full = true;
        self
    }

    pub fn sized(mut self, path: impl Into<PathBuf>, bytes: u64) -> Self {
        self.sizes.insert(path.into(), bytes);
        self
    }

    pub fn free_space(mut self, path: impl Into<PathBuf>, bytes: u64) -> Self {
        self.free.insert(path.into(), bytes);
        self
    }

    pub fn mountable(mut self, device: &str, mount: impl Into<PathBuf>) -> Self {
        self.mounts.insert(device.to_owned(), mount.into());
        self
    }

    pub fn at(mut self, now: Timestamp) -> Self {
        self.now = now;
        self
    }

    pub fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }

    pub fn ran_command(&self, line: &str) -> bool {
        self.ran.borrow().iter().any(|ran| ran == line)
    }

    pub fn ran_starting(&self, prefix: &str) -> Vec<String> {
        self.ran()
            .into_iter()
            .filter(|line| line.starts_with(prefix))
            .collect()
    }

    pub fn changes(&self) -> Vec<Change> {
        self.changes.borrow().clone()
    }

    pub fn content(&self, path: &(impl AsRef<Path> + ?Sized)) -> Option<Vec<u8>> {
        self.tree.borrow().files.get(path.as_ref()).cloned()
    }

    pub fn has_dir(&self, path: &(impl AsRef<Path> + ?Sized)) -> bool {
        self.tree.borrow().dirs.contains(path.as_ref())
    }

    fn log(&self, invocation: &Invocation) -> String {
        let line = invocation.command_line();
        self.ran.borrow_mut().push(line.clone());
        self.calls.borrow_mut().push(invocation.clone());
        if let Some(input) = &invocation.input {
            self.stdin.borrow_mut().push(input.to_vec());
        }
        for (expect, effect) in &self.effects {
            if expect.matches(&line) {
                effect(self, invocation);
            }
        }
        line
    }

    fn store(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        if self.full {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.tree.borrow_mut().add_file(path, bytes);
        self.record(Change::File(path.to_path_buf(), bytes.to_vec(), mode));
        Ok(())
    }

    fn record(&self, change: Change) {
        self.changes.borrow_mut().push(change);
    }
}

impl Commands for FakeMachine {
    fn run(&self, invocation: &Invocation) -> Result<Answer, RunError> {
        let line = self.log(invocation);
        self.scripts
            .iter()
            .rev()
            .find(|script| script.expect.matches(&line))
            .and_then(Script::next)
            .or_else(|| self.fallback.clone().map(Ok))
            .unwrap_or_else(|| {
                Ok(Answer {
                    stderr: format!("no fake answer for {line}"),
                    ..Answer::exited(127)
                })
            })
    }
}

impl Files for FakeMachine {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.content(path)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn read_link(&self, path: &Path) -> Option<PathBuf> {
        self.tree.borrow().links.get(path).cloned()
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.has_dir(path)
    }

    fn is_executable(&self, path: &Path) -> bool {
        self.tree.borrow().files.contains_key(path)
    }

    fn list(&self, dir: &Path) -> Vec<String> {
        self.tree
            .borrow()
            .paths()
            .filter(|path| path.parent() == Some(dir))
            .filter_map(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }

    fn canonicalize(&self, path: &Path) -> PathBuf {
        self.tree.borrow().resolved(path)
    }

    fn owner(&self, path: &Path) -> Option<Owner> {
        let owner = self.tree.borrow().owners.get(path).copied();
        Some(owner.unwrap_or_default())
    }
}

impl Storage for FakeMachine {
    fn is_block_device(&self, path: &Path) -> bool {
        let tree = self.tree.borrow();
        tree.devices.contains(&tree.resolved(path))
    }

    fn exists(&self, path: &Path) -> bool {
        self.tree.borrow().holds(path)
    }

    fn link(&self, target: &Path, link: &Path) -> io::Result<()> {
        let (target, link) = (target.to_path_buf(), link.to_path_buf());
        self.tree
            .borrow_mut()
            .links
            .insert(link.clone(), target.clone());
        self.record(Change::Link(target, link));
        Ok(())
    }

    fn create_new_dir(&self, path: &Path, mode: u32) -> io::Result<()> {
        if self.exists(path) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.install_dir(path, mode)
    }

    fn install_dir(&self, path: &Path, mode: u32) -> io::Result<()> {
        self.tree.borrow_mut().add_dir(path);
        self.record(Change::Dir(path.to_path_buf(), mode));
        Ok(())
    }

    fn install_file(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        self.store(path, bytes, mode)
    }

    fn create_dirs(&self, path: &Path) -> io::Result<()> {
        self.install_dir(path, 0o755)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.store(path, bytes, 0o644)
    }

    fn append(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let held = self.content(path).unwrap_or_default();
        self.write(path, &[held.as_slice(), bytes].concat())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut tree = self.tree.borrow_mut();
        let bytes = tree.files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        tree.add_file(to, &bytes);
        self.record(Change::Renamed(from.to_path_buf(), to.to_path_buf()));
        Ok(())
    }

    fn remove(&self, path: &Path) {
        let mut tree = self.tree.borrow_mut();
        tree.files.remove(path);
        tree.links.remove(path);
        self.record(Change::Removed(path.to_path_buf()));
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        let mut tree = self.tree.borrow_mut();
        if tree
            .paths()
            .any(|held| held != path && held.starts_with(path))
        {
            return Err(io::ErrorKind::DirectoryNotEmpty.into());
        }
        if !tree.dirs.remove(path) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.record(Change::Removed(path.to_path_buf()));
        Ok(())
    }

    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        if !self.has_dir(path) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.tree.borrow_mut().forget_under(path);
        self.record(Change::Removed(path.to_path_buf()));
        Ok(())
    }
}

impl Mounts for FakeMachine {
    fn mount_read_only(&self, device: &str, options: &str) -> io::Result<ReadOnlyMount<'_>> {
        self.log(&Invocation::new("mount", &["-o", options, device]));
        let mount = self
            .mounts
            .get(device)
            .ok_or_else(|| io::Error::other("wrong fs type"))?;
        Ok(ReadOnlyMount::new(mount.clone(), |path| {
            let path = path.display().to_string();
            self.log(&Invocation::new("umount", &[&path]));
        }))
    }
}

impl Sizes for FakeMachine {
    fn available(&self, path: &Path) -> io::Result<u64> {
        self.free
            .get(path)
            .copied()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn file_size(&self, path: &Path) -> io::Result<u64> {
        self.sizes
            .get(path)
            .copied()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn tree_size(&self, path: &Path) -> u64 {
        self.sizes.get(path).copied().unwrap_or_default()
    }
}

impl Clock for FakeMachine {
    fn now(&self) -> Timestamp {
        self.now
    }

    fn zone(&self) -> TimeZone {
        TimeZone::UTC
    }
}

impl Accounts for FakeMachine {
    fn directory(&self) -> Directory {
        Directory::default()
    }
}

#[cfg(test)]
mod tests {
    use feanor_kit::interrupt::Flag;

    use super::*;

    fn run(machine: &FakeMachine, line: &str) -> Answer {
        let words: Vec<&str> = line.split(' ').collect();
        machine
            .run(&Invocation::new(words[0], &words[1..]))
            .unwrap()
    }

    #[test]
    fn the_last_expectation_given_wins_so_a_test_overrides_the_defaults() {
        let machine = FakeMachine::new()
            .answer("git status", Answer::ok("default"))
            .answer(Expect::starts_with("git"), Answer::ok("any git"))
            .answer("git status", Answer::ok("override"));

        assert_eq!(run(&machine, "git status").stdout, "override");
        assert_eq!(run(&machine, "git log").stdout, "any git");
        assert_eq!(machine.ran(), ["git status", "git log"]);
    }

    #[test]
    fn several_answers_are_played_in_order_and_the_last_one_stays() {
        let machine =
            FakeMachine::new().answers("efibootmgr", [Answer::ok("before"), Answer::ok("after")]);

        let printed = [(); 3].map(|()| run(&machine, "efibootmgr").stdout);

        assert_eq!(printed, ["before", "after", "after"]);
    }

    #[test]
    fn an_unanswered_command_exits_127_naming_it() {
        let answer = run(&FakeMachine::new(), "lsblk -J");

        assert_eq!(answer.code, Some(127));
        assert_eq!(answer.stderr, "no fake answer for lsblk -J");

        let quiet = FakeMachine::new().otherwise(Answer::ok(""));
        assert!(run(&quiet, "lsblk -J").succeeded());
    }

    #[test]
    fn an_effect_runs_with_its_command_and_leaves_the_answer_to_the_script() {
        let flag = Flag::default();
        let raised = flag.clone();
        let machine = FakeMachine::new()
            .answer("sleep 9", Answer::exited(130))
            .on("sleep 9", move |_, _| raised.raise(2));

        assert_eq!(run(&machine, "sleep 9").code, Some(130));
        assert_eq!(flag.raised(), Some(2));
    }

    #[test]
    fn a_command_that_fails_to_run_is_an_error_at_every_call() {
        let machine = FakeMachine::new().missing("nvd diff", "nvd");
        let nvd = Invocation::new("nvd", &["diff"]);

        for _ in 0..2 {
            assert!(matches!(
                machine.run(&nvd),
                Err(RunError::Spawn { program, .. }) if program == "nvd"
            ));
        }
    }

    #[test]
    fn files_written_are_read_back() {
        let machine = FakeMachine::new();
        let (new, kept) = (Path::new("/etc/feanor/a.new"), Path::new("/etc/feanor/a"));

        machine.write(new, b"text").unwrap();
        machine.rename(new, kept).unwrap();

        assert_eq!(machine.read(kept).unwrap(), b"text");
        assert!(!machine.exists(new));
        assert_eq!(machine.list(Path::new("/etc/feanor")), ["a"]);
    }

    #[test]
    fn a_folder_that_still_holds_something_is_not_removed() {
        let machine = FakeMachine::new().file("/boot/EFI/x.efi", "");

        let busy = machine.remove_dir(Path::new("/boot/EFI")).unwrap_err();
        assert_eq!(busy.kind(), io::ErrorKind::DirectoryNotEmpty);

        machine.remove(Path::new("/boot/EFI/x.efi"));
        machine.remove_dir(Path::new("/boot/EFI")).unwrap();
        assert!(!machine.has_dir("/boot/EFI"));
        assert!(machine.has_dir("/boot"));
    }

    #[test]
    fn a_removed_tree_takes_what_it_holds_and_nothing_beside_it() {
        let machine = FakeMachine::new()
            .file("/state/repo.new/HEAD", "")
            .file("/state/repo.newer", "");
        let tree = Path::new("/state/repo.new");

        machine.remove_dir_all(tree).unwrap();

        assert_eq!(machine.list(Path::new("/state")), ["repo.newer"]);
        let gone = machine.remove_dir_all(tree).unwrap_err();
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_mount_is_logged_with_its_release_and_an_unknown_device_fails() {
        let machine = FakeMachine::new().mountable("/dev/vdb1", "/run/esp");

        drop(machine.mount_read_only("/dev/vdb1", "ro").unwrap());

        assert!(machine.mount_read_only("/dev/vdc1", "ro").is_err());
        assert_eq!(
            machine.ran(),
            [
                "mount -o ro /dev/vdb1",
                "umount /run/esp",
                "mount -o ro /dev/vdc1"
            ]
        );
    }
}
