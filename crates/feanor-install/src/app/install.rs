use std::time::Duration;

use feanor_kit::interrupt::Interrupted;
use feanor_kit::{Coded, Commands, Confirm, Exit, Invocation, ProviderFailure, Storage};
use zeroize::Zeroizing;

use crate::app::ports::{Ports, Session};
use crate::app::{disks, secrets};
use crate::domain::args::Options;
use crate::error::Error;
use crate::settings::Config;

const UNMOUNT_TIMEOUT: Duration = Duration::from_secs(600);

pub fn install(config: &Config, options: &Options, ports: &mut Ports) -> Result<Exit, Error> {
    let mut session = Session { config, ports };
    let Err(error) = steps(&mut session, options) else {
        return Ok(Exit::Success);
    };
    if error.is_silent() {
        return Ok(error.exit());
    }
    session.print("\n");
    Err(error)
}

struct Plan {
    disk: String,
    target: String,
    passphrase: Zeroizing<Vec<u8>>,
    hashes: Vec<(String, String)>,
}

fn steps(session: &mut Session, options: &Options) -> Result<(), Error> {
    refuse_conflicts(session.config, options)?;
    introduce(session, options);
    let plan = prepare(session, options)?;
    let report_saved = apply(session, options, &plan)?;
    finish(session, options, &plan.disk, report_saved)
}

fn refuse_conflicts(config: &Config, options: &Options) -> Result<(), Error> {
    if let Some((user, _)) = options
        .password_files
        .iter()
        .find(|(user, _)| !config.has_user(user))
    {
        return Err(Error::UnknownUser {
            user: user.clone(),
            host: config.host_name.clone(),
            users: config.user_list(),
        });
    }

    if options.beside_windows && !config.dual_boot {
        return Err(Error::WithoutDualBoot {
            host: config.host_name.clone(),
        });
    }
    Ok(())
}

fn introduce(session: &mut Session, options: &Options) {
    let host = session.config.host_name.clone();
    session.title(&format!("Install {host}"));
    if options.beside_windows {
        session.print(&format!("This installer keeps Windows and installs {host}, encrypted, in the free space of its disk.\n"));
    } else {
        session.print(&format!(
            "This installer erases one whole disk and installs {host} on it, encrypted.\n"
        ));
    }
}

fn prepare(session: &mut Session, options: &Options) -> Result<Plan, Error> {
    let config = session.config;
    let disk = match &options.disk {
        Some(disk) => disk.clone(),
        None if options.yes => return Err(Error::UnansweredByYes("--disk".to_owned())),
        None => choose_disk(session)?,
    };
    let target = check_disk(session.ports, &disk)?;

    let passphrase = match &options.passphrase_file {
        Some(file) => secrets::read_file(session, file, "the disk passphrase")?,
        None if options.yes => {
            return Err(Error::UnansweredByYes("--passphrase-file".to_owned()));
        }
        None => secrets::ask_twice(session, "Disk passphrase, asked at boot to unlock it")?,
    };

    let mut hashes = Vec::new();
    for user in &config.users {
        let password = match options.password_file(user) {
            Some(file) => secrets::read_file(session, file, &format!("the password of {user}"))?,
            None if options.yes => {
                return Err(Error::UnansweredByYes(format!(
                    "--password-file {user}=FILE"
                )));
            }
            None => secrets::ask_twice(session, &format!("Login password of {user}"))?,
        };
        hashes.push((user.clone(), secrets::hash(session.ports, &password)?));
    }

    if !options.yes {
        confirm(session, &disk, options.beside_windows)?;
    }
    Ok(Plan {
        disk,
        target,
        passphrase,
        hashes,
    })
}

fn apply(session: &mut Session, options: &Options, plan: &Plan) -> Result<bool, Error> {
    let release = Release {
        commands: session.ports.commands,
        storage: session.ports.storage,
        config: session.config,
    };
    release.target();
    session.checkpoint()?;
    hand_over(
        session.config,
        session.ports,
        &plan.target,
        &plan.passphrase,
    )?;
    create_layout(session, options.beside_windows, plan)?;
    secrets::write(session.ports, &plan.hashes)?;
    let report_saved = record_hardware(session)?;
    install_system(session)?;
    release.target();
    session.checkpoint()?;
    Ok(report_saved)
}

pub(crate) fn hand_over(
    config: &Config,
    ports: &Ports,
    target: &str,
    passphrase: &[u8],
) -> Result<(), ProviderFailure> {
    let storage = ports.storage;
    storage
        .link(target.as_ref(), &config.target_link)
        .map_err(|source| ProviderFailure {
            action: "link",
            path: config.target_link.clone(),
            source,
        })?;
    storage
        .install_file(&config.passphrase_file, passphrase, 0o600)
        .map_err(|source| ProviderFailure {
            action: "write",
            path: config.passphrase_file.clone(),
            source,
        })
}

fn create_layout(session: &mut Session, beside_windows: bool, plan: &Plan) -> Result<(), Error> {
    let Plan { disk, target, .. } = plan;
    session.title(&if beside_windows {
        format!("Creating the encrypted layout beside Windows on {disk}")
    } else {
        format!("Erasing {disk} and creating the encrypted layout")
    });
    let layout = layout(session.config, target, beside_windows);
    session.succeed(&layout.attached())
}

pub(crate) fn layout(config: &Config, target: &str, beside_windows: bool) -> Invocation {
    if !beside_windows {
        return Invocation::new(&config.disko, &["--yes-wipe-all-disks"]);
    }
    Invocation::new(
        &config.beside_windows,
        &[
            "dual-boot",
            "install-beside-windows",
            target,
            &config.system,
        ],
    )
}

pub(crate) fn hardware_report() -> Invocation {
    Invocation::new("nixos-facter", &["-o", "/mnt/persist/facter.json"])
}

pub(crate) fn nixos_install(system: &str) -> Invocation {
    Invocation::new(
        "nixos-install",
        &["--system", system, "--no-root-passwd", "--no-channel-copy"],
    )
}

fn record_hardware(session: &mut Session) -> Result<bool, Interrupted> {
    session.title("Recording the hardware report in /persist/facter.json");
    let facter = hardware_report().attached();
    let ran = session.ports.commands.run(&facter);
    session.checkpoint()?;
    let failure = match ran {
        Ok(report) if report.succeeded() => return Ok(true),
        Ok(_) => "nixos-facter failed".to_owned(),
        Err(error) => error.to_string(),
    };
    session.print(&format!(
        "No hardware report: {failure}, the install goes on.\n"
    ));
    Ok(false)
}

fn install_system(session: &mut Session) -> Result<(), Error> {
    let config = session.config;
    session.title(&format!("Installing {}", config.host_name));
    session.succeed(&nixos_install(&config.system).attached())
}

fn finish(
    session: &mut Session,
    options: &Options,
    disk: &str,
    report_saved: bool,
) -> Result<(), Error> {
    let host = session.config.host_name.clone();
    session.title(&format!("{host} is installed on {disk}."));
    if report_saved {
        session.print("Its hardware report is in /persist/facter.json: copy it next to the host file, git add it and add hardware.facter.reportPath = ./facter.json; to the host.\n");
    }
    if !options.reboot {
        return Ok(());
    }

    if !options.yes {
        let reboot = session.ports.terminal.confirm(
            "Remove the installer medium, then reboot now? [Y/n] ",
            Confirm::UnlessLeadingN,
        )?;
        if !reboot {
            session.print("Reboot when ready with: systemctl reboot\n");
            return Ok(());
        }
    }
    session.succeed(&Invocation::new("systemctl", &["reboot"]).attached())
}

fn choose_disk(session: &mut Session) -> Result<String, Error> {
    let disks = disks::list(session.ports)?;
    if disks.is_empty() {
        return Err(Error::NoDisk);
    }

    session.title("Disks:");
    for (index, disk) in disks.iter().enumerate() {
        let description = disks::describe(session.ports, disk)?;
        session.print(&format!("  {}) {disk}  ({description})\n", index + 1));
    }
    session.print("\n");

    let prompt = format!("Disk to install on, 1 to {}: ", disks.len());
    loop {
        let choice = session.ports.terminal.line(&prompt)?;
        let picked = Some(choice.as_str())
            .filter(|choice| !choice.is_empty() && choice.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|choice| choice.parse::<usize>().ok())
            .and_then(|number| number.checked_sub(1))
            .and_then(|index| disks.get(index));
        if let Some(disk) = picked {
            return Ok(disk.clone());
        }
        session.print("Type a number from the list.\n");
    }
}

pub(crate) fn check_disk(ports: &Ports, disk: &str) -> Result<String, Error> {
    if !ports.storage.is_block_device(disk.as_ref()) {
        return Err(Error::NotABlockDevice(disk.to_owned()));
    }
    let target = ports
        .files
        .canonicalize(disk.as_ref())
        .display()
        .to_string();
    if !disks::list(ports)?.contains(&target) {
        return Err(Error::NotACandidate(disk.to_owned()));
    }

    let holders = disks::others_with_layout(ports, &target)?;
    if !holders.is_empty() {
        return Err(Error::LayoutElsewhere {
            holders,
            disk: disk.to_owned(),
        });
    }
    Ok(target)
}

fn confirm(session: &mut Session, disk: &str, beside_windows: bool) -> Result<(), Error> {
    let fate = if beside_windows {
        "Windows kept, NixOS in its free space"
    } else {
        "erased entirely"
    };
    let description = disks::describe(session.ports, disk)?;
    let config = session.config;
    session.title("Ready to install");
    session.print(&format!(
        "  Host:   {}\n  Disk:   {disk} ({description}), {fate}\n  Users:  {}\n\n",
        config.host_name,
        config.user_list()
    ));
    let typed = session
        .ports
        .terminal
        .line(&format!("Type {disk} to install on it: "))?;
    if typed != disk {
        return Err(Error::Unconfirmed);
    }
    Ok(())
}

pub(crate) struct Release<'a> {
    pub commands: &'a dyn Commands,
    pub storage: &'a dyn Storage,
    pub config: &'a Config,
}

impl Release<'_> {
    fn target(&self) {
        let _ = self.commands.run(
            &Invocation::new("umount", &["-R", "/mnt"])
                .timeout(UNMOUNT_TIMEOUT)
                .discard_output(),
        );
        let _ = self.commands.run(
            &Invocation::new("cryptsetup", &["close", &self.config.luks_name]).discard_output(),
        );
    }
}

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.storage.remove(&self.config.passphrase_file);
        self.storage.remove(&self.config.target_link);
        self.target();
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write as _};
    use std::path::PathBuf;

    use feanor_kit::interrupt::Flag;
    use feanor_kit::{Answer, Console, InteractError, Interactive, report};
    use feanor_testkit::{Change, FakeMachine, Typed};

    use super::*;
    use crate::domain::args::Parsed;

    const HASH: &str = "$y$j9T$salt$hash";

    fn config() -> Config {
        Config {
            host_name: "example".to_owned(),
            system: "/nix/store/system".to_owned(),
            disko: "/nix/store/disko".to_owned(),
            beside_windows: "/nix/store/install-beside-windows".to_owned(),
            dual_boot: false,
            target_link: PathBuf::from("/run/install-host/disk"),
            passphrase_file: PathBuf::from("/tmp/secret.key"),
            luks_name: "crypted".to_owned(),
            users: vec!["alice".to_owned(), "bob".to_owned()],
        }
    }

    const LSBLK: &str = r#"{"blockdevices": [
        {"name": "/dev/sr0", "type": "rom", "size": 1000000, "ro": false},
        {"name": "/dev/vda", "type": "disk", "size": 17179869184, "ro": false},
        {"name": "/dev/vdb", "type": "disk", "size": 8589934592, "ro": false}
    ]}"#;

    const NO_LAYOUT: &str = r#"{"blockdevices": [
        {"name": "/dev/vda", "type": "disk", "pkname": null, "partlabel": null},
        {"name": "/dev/vdb", "type": "disk", "pkname": null, "partlabel": null}
    ]}"#;

    fn installer() -> FakeMachine {
        FakeMachine::new()
            .otherwise(Answer::ok(""))
            .answer("findmnt -no SOURCE /iso", Answer::exited(1))
            .answer("lsblk -J -d -p -b -o NAME,TYPE,SIZE,RO", Answer::ok(LSBLK))
            .answer(
                "lsblk -J -l -p -o NAME,TYPE,PKNAME,PARTN,PARTTYPE,PARTLABEL",
                Answer::ok(NO_LAYOUT),
            )
            .answer("lsblk -dno SIZE /dev/vda", Answer::ok("  16G\n"))
            .answer(
                "lsblk -dno MODEL /dev/vda",
                Answer::ok("QEMU HARDDISK   \n"),
            )
            .answer("lsblk -dno SIZE /dev/vdb", Answer::ok("8G\n"))
            .answer("lsblk -dno MODEL /dev/vdb", Answer::ok("\n"))
            .answer(
                "mkpasswd --method=yescrypt --stdin",
                Answer::ok(&format!("{HASH}\n")),
            )
    }

    fn interrupted(command: &str, flag: &Flag, signal: i32) -> FakeMachine {
        let flag = flag.clone();
        installer()
            .answer(command, Answer::exited(128 + signal))
            .on(command, move |_, _| flag.raise(signal))
    }

    trait Erased {
        fn erased(&self) -> bool;
    }

    impl Erased for FakeMachine {
        fn erased(&self) -> bool {
            [
                "/nix/store/disko",
                "/nix/store/install-beside-windows",
                "nixos-install",
            ]
            .iter()
            .any(|command| !self.ran_starting(command).is_empty())
        }
    }

    struct Outcome {
        code: u8,
        printed: String,
    }

    struct Screen<'a> {
        answers: &'a mut dyn Interactive,
        interrupt: &'a Flag,
        printed: String,
    }

    impl Interactive for Screen<'_> {
        fn print(&mut self, text: &str) {
            self.printed.push_str(text);
        }

        fn line(&mut self, prompt: &str) -> Result<String, InteractError> {
            self.answers.line(prompt)
        }

        fn secret(&mut self, prompt: &str) -> Result<Zeroizing<String>, InteractError> {
            self.answers.secret(prompt)
        }

        fn checkpoint(&self) -> Result<(), Interrupted> {
            self.interrupt.checkpoint()
        }
    }

    fn options(args: &[&str]) -> Options {
        let args: Vec<_> = args.iter().map(std::ffi::OsString::from).collect();
        match crate::domain::args::parse(&args) {
            Ok(Parsed::Run(options)) => options,
            other => panic!("unexpected {other:?}"),
        }
    }

    fn run_with(
        config: &Config,
        args: &[&str],
        machine: &FakeMachine,
        disk: &FakeMachine,
        terminal: &mut dyn Interactive,
        flag: &Flag,
    ) -> Outcome {
        let mut screen = Screen {
            answers: terminal,
            interrupt: flag,
            printed: String::new(),
        };
        let mut ports = Ports {
            commands: machine,
            files: disk,
            storage: disk,
            terminal: &mut screen,
        };
        let done = install(config, &options(args), &mut ports);
        let mut reported = Vec::new();
        let code = done
            .unwrap_or_else(|error| report("feanor install", &error, &mut reported))
            .code();
        Outcome {
            code,
            printed: screen.printed + &String::from_utf8(reported).unwrap(),
        }
    }

    fn run(
        args: &[&str],
        machine: &FakeMachine,
        disk: &FakeMachine,
        terminal: &mut Typed,
    ) -> Outcome {
        run_with(&config(), args, machine, disk, terminal, &Flag::default())
    }

    fn with_files() -> FakeMachine {
        FakeMachine::new()
            .block_device("/dev/sr0")
            .block_device("/dev/vda")
            .block_device("/dev/vdb")
            .file("/tmp/pass", "disk-secret\n\n")
            .file("/tmp/alice", "alice-password\n")
            .file("/tmp/bob", "bob-password")
    }

    const UNATTENDED: [&str; 10] = [
        "--disk",
        "/dev/vda",
        "--passphrase-file",
        "/tmp/pass",
        "--password-file",
        "alice=/tmp/alice",
        "--password-file",
        "bob=/tmp/bob",
        "--yes",
        "--no-reboot",
    ];

    fn cleanup() -> Vec<Change> {
        vec![
            Change::Removed(PathBuf::from("/tmp/secret.key")),
            Change::Removed(PathBuf::from("/run/install-host/disk")),
        ]
    }

    #[test]
    fn a_password_that_cannot_be_hashed_shows_why_and_erases_nothing() {
        let machine = installer().missing("mkpasswd --method=yescrypt --stdin", "mkpasswd");

        let outcome = run(&UNATTENDED, &machine, &with_files(), &mut Typed::new(&[]));

        assert_eq!(outcome.code, 1);
        assert!(
            outcome.printed.ends_with(
                "\nfeanor install: cannot run mkpasswd: No such file or directory (os error 2)\n"
            ),
            "{}",
            outcome.printed
        );
        assert!(!machine.erased());
    }

    #[test]
    fn a_killed_mkpasswd_is_named_and_exits_128_plus_the_signal() {
        let machine = installer().answer("mkpasswd --method=yescrypt --stdin", Answer::killed(9));

        let outcome = run(&UNATTENDED, &machine, &with_files(), &mut Typed::new(&[]));

        assert_eq!(outcome.code, 137);
        assert!(
            outcome
                .printed
                .ends_with("\nmkpasswd was killed by signal 9\n"),
            "{}",
            outcome.printed
        );
        assert!(!machine.erased());
    }

    #[test]
    fn a_hardware_report_that_cannot_start_says_why_and_the_install_goes_on() {
        let machine =
            installer().missing("nixos-facter -o /mnt/persist/facter.json", "nixos-facter");

        let outcome = run(&UNATTENDED, &machine, &with_files(), &mut Typed::new(&[]));

        assert_eq!(outcome.code, 0);
        assert!(outcome.printed.contains(
            "No hardware report: cannot run nixos-facter: No such file or directory (os error 2), the install goes on.\n"
        ));
    }

    #[test]
    fn an_unattended_install_runs_every_step_in_order_and_cleans_up() {
        let machine = installer();
        let disk = with_files();

        let outcome = run(&UNATTENDED, &machine, &disk, &mut Typed::new(&[]));

        assert_eq!(outcome.code, 0, "{}", outcome.printed);
        let ran: Vec<String> = machine
            .ran()
            .into_iter()
            .filter(|line| !line.starts_with("lsblk") && !line.starts_with("findmnt"))
            .collect();
        assert_eq!(
            ran,
            [
                "mkpasswd --method=yescrypt --stdin",
                "mkpasswd --method=yescrypt --stdin",
                "umount -R /mnt",
                "cryptsetup close crypted",
                "/nix/store/disko --yes-wipe-all-disks",
                "nixos-facter -o /mnt/persist/facter.json",
                "nixos-install --system /nix/store/system --no-root-passwd --no-channel-copy",
                "umount -R /mnt",
                "cryptsetup close crypted",
                "umount -R /mnt",
                "cryptsetup close crypted",
            ]
        );
        assert_eq!(
            *machine.stdin.borrow(),
            [b"alice-password".to_vec(), b"bob-password".to_vec()]
        );
        let mut expected = vec![
            Change::Link(
                PathBuf::from("/dev/vda"),
                PathBuf::from("/run/install-host/disk"),
            ),
            Change::File(
                PathBuf::from("/tmp/secret.key"),
                b"disk-secret".to_vec(),
                0o600,
            ),
            Change::Dir(PathBuf::from("/mnt/persist/passwords"), 0o700),
            Change::File(
                PathBuf::from("/mnt/persist/passwords/alice"),
                format!("{HASH}\n").into_bytes(),
                0o600,
            ),
            Change::File(
                PathBuf::from("/mnt/persist/passwords/bob"),
                format!("{HASH}\n").into_bytes(),
                0o600,
            ),
        ];
        expected.extend(cleanup());
        assert_eq!(disk.changes(), expected);
        assert!(outcome.printed.contains("\nInstall example\nThis installer erases one whole disk and installs example on it, encrypted.\n"));
        assert!(outcome.printed.contains(
            "\nexample is installed on /dev/vda.\nIts hardware report is in /persist/facter.json"
        ));
    }

    #[test]
    fn a_password_file_for_an_unknown_user_is_refused_before_anything_runs() {
        let machine = installer();

        let outcome = run(
            &["--password-file", "carol=/tmp/carol"],
            &machine,
            &with_files(),
            &mut Typed::new(&[]),
        );

        assert_eq!(outcome.code, 1);
        assert_eq!(
            outcome.printed,
            "\nfeanor install: carol is not a user of example (alice bob).\n"
        );
        assert_eq!(machine.ran(), Vec::<String>::new());
    }

    #[test]
    fn beside_windows_is_refused_on_a_host_without_dual_boot() {
        let outcome = run(
            &["--beside-windows"],
            &installer(),
            &with_files(),
            &mut Typed::new(&[]),
        );

        assert_eq!(outcome.code, 1);
        assert!(outcome.printed.contains("feanor install: example does not import the dual-boot feature, so Windows would be missing from its boot menu. Add feanor.features.dual-boot to its imports, rebuild the installer, then run again.\n"));
    }

    #[test]
    fn beside_windows_hands_the_resolved_disk_and_the_system_to_its_script() {
        let machine = installer();
        let mut args = UNATTENDED.to_vec();
        args.push("--beside-windows");
        let config = Config {
            dual_boot: true,
            ..config()
        };

        let outcome = run_with(
            &config,
            &args,
            &machine,
            &with_files(),
            &mut Typed::new(&[]),
            &Flag::default(),
        );

        assert_eq!(outcome.code, 0, "{}", outcome.printed);
        assert!(
            machine.ran_command(
                "/nix/store/install-beside-windows dual-boot install-beside-windows /dev/vda /nix/store/system"
            )
        );
        assert!(!machine.ran_command("/nix/store/disko --yes-wipe-all-disks"));
        assert!(
            outcome
                .printed
                .contains("\nCreating the encrypted layout beside Windows on /dev/vda\n")
        );
    }

    #[test]
    fn yes_without_a_disk_is_refused() {
        let outcome = run(
            &["--yes"],
            &installer(),
            &with_files(),
            &mut Typed::new(&[]),
        );

        assert_eq!(outcome.code, 1);
        assert!(
            outcome
                .printed
                .ends_with("\nfeanor install: --yes needs --disk.\n")
        );
    }

    #[test]
    fn a_path_that_is_not_a_block_device_is_refused() {
        let outcome = run(
            &["--disk", "/dev/nope", "--yes"],
            &installer(),
            &with_files(),
            &mut Typed::new(&[]),
        );

        assert_eq!(outcome.code, 1);
        assert!(
            outcome
                .printed
                .ends_with("feanor install: /dev/nope is not a block device.\n")
        );
    }

    #[test]
    fn a_block_device_that_is_not_a_candidate_is_refused() {
        let machine = installer();

        let outcome = run(
            &["--disk", "/dev/sr0", "--yes"],
            &machine,
            &with_files(),
            &mut Typed::new(&[]),
        );

        assert_eq!(outcome.code, 1);
        assert!(outcome.printed.ends_with(
            "feanor install: /dev/sr0 is not a whole writable disk, or it holds this installer.\n"
        ));
        assert!(!machine.erased());
    }

    #[test]
    fn the_disk_holding_the_live_media_is_not_a_candidate() {
        let machine = installer()
            .answer("findmnt -no SOURCE /iso", Answer::ok("/dev/loop0\n"))
            .answer("losetup -nO BACK-FILE /dev/loop0", Answer::ok("/iso.img\n"))
            .answer("findmnt -no SOURCE -T /iso.img", Answer::ok("/dev/vdb1\n"))
            .answer(
                "lsblk -nprs -o NAME /dev/vdb1",
                Answer::ok("/dev/vdb1\n/dev/vdb\n"),
            );
        let disk = with_files().block_device("/dev/vdb1");

        let outcome = run(
            &["--disk", "/dev/vdb", "--yes"],
            &machine,
            &disk,
            &mut Typed::new(&[]),
        );

        assert!(outcome.printed.ends_with(
            "feanor install: /dev/vdb is not a whole writable disk, or it holds this installer.\n"
        ));
    }

    #[test]
    fn another_disk_carrying_the_layout_labels_is_refused_by_name() {
        let machine = installer().answer(
            "lsblk -J -l -p -o NAME,TYPE,PKNAME,PARTN,PARTTYPE,PARTLABEL",
            Answer::ok(
                r#"{"blockdevices": [
                {"name": "/dev/vdb1", "type": "part", "pkname": "/dev/vdb", "partlabel": "disk-main-ESP"},
                {"name": "/dev/vdb2", "type": "part", "pkname": "/dev/vdb", "partlabel": "disk-main-luks"}
            ]}"#,
            ),
        );

        let outcome = run(&UNATTENDED, &machine, &with_files(), &mut Typed::new(&[]));

        assert_eq!(outcome.code, 1);
        assert!(outcome.printed.ends_with("\nfeanor install: /dev/vdb1 /dev/vdb2 already carries this layout's partition labels, so the install could format it instead of /dev/vda. Unplug that disk or erase its partitions (wipefs -a), then run feanor install again.\n"));
        assert!(!machine.erased());
    }

    #[test]
    fn a_symlinked_disk_with_spaces_resolves_like_realpath_and_is_installed() {
        let machine = installer();
        let by_id = "/dev/disk/by-id/virtio-My Disk";
        let disk = with_files().symlink(by_id, "/dev/vda");
        let mut args = UNATTENDED.to_vec();
        args[1] = by_id;
        args.retain(|&arg| arg != "--yes");

        let mut terminal = Typed::new(&[by_id]);
        let outcome = run(&args, &machine, &disk, &mut terminal);

        assert_eq!(outcome.code, 0, "{}", outcome.printed);
        assert_eq!(
            terminal.prompts,
            [format!("Type {by_id} to install on it: ")]
        );
        assert!(outcome.printed.contains(&format!(
            "  Disk:   {by_id} (, unknown model), erased entirely\n"
        )));
        assert_eq!(
            disk.changes()[0],
            Change::Link(
                PathBuf::from("/dev/vda"),
                PathBuf::from("/run/install-host/disk")
            )
        );
    }

    #[test]
    fn the_disk_list_numbers_each_candidate_and_asks_again_until_a_valid_number() {
        let machine = installer();
        let mut terminal =
            Typed::new(&["0", "two", "3", "2"]).then_fail(io::ErrorKind::UnexpectedEof);

        let outcome = run(&[], &machine, &with_files(), &mut terminal);

        assert!(outcome.printed.contains(
            "\nDisks:\n  1) /dev/vda  (16G, QEMU HARDDISK)\n  2) /dev/vdb  (8G, unknown model)\n\n"
        ));
        assert_eq!(
            outcome
                .printed
                .matches("Type a number from the list.\n")
                .count(),
            3
        );
        assert_eq!(terminal.prompts[..4], ["Disk to install on, 1 to 2: "; 4]);
        assert_eq!(
            terminal.prompts[4],
            "Disk passphrase, asked at boot to unlock it"
        );
        assert_eq!(outcome.code, 1);
    }

    #[test]
    fn no_candidate_disk_stops_with_a_hint() {
        let machine = installer().answer(
            "lsblk -J -d -p -b -o NAME,TYPE,SIZE,RO",
            Answer::ok(r#"{"blockdevices": []}"#),
        );

        let outcome = run(&[], &machine, &with_files(), &mut Typed::new(&[]));

        assert_eq!(outcome.code, 1);
        assert!(outcome.printed.ends_with(
            "feanor install: no disk to install on: plug one in and run feanor install again.\n"
        ));
    }

    #[test]
    fn a_secret_is_asked_twice_until_both_match_and_are_not_empty() {
        let machine = installer();
        let disk = with_files();
        let mut terminal = Typed::new(&[
            "",
            "",
            "one",
            "two",
            "disk-secret",
            "disk-secret",
            "a",
            "a",
            "b",
            "b",
            "no",
        ]);

        let outcome = run(&["--disk", "/dev/vda"], &machine, &disk, &mut terminal);

        assert!(
            outcome
                .printed
                .contains("It cannot be empty.\nThey differ, try again.\n")
        );
        assert_eq!(
            terminal.prompts[..8],
            [
                "Disk passphrase, asked at boot to unlock it",
                "Same again",
                "Disk passphrase, asked at boot to unlock it",
                "Same again",
                "Disk passphrase, asked at boot to unlock it",
                "Same again",
                "Login password of alice",
                "Same again",
            ]
        );
        assert_eq!(*machine.stdin.borrow(), [b"a".to_vec(), b"b".to_vec()]);
        assert_eq!(outcome.code, 1);
        assert!(
            outcome
                .printed
                .ends_with("feanor install: the name did not match, nothing was changed.\n")
        );
    }

    #[test]
    fn a_confirmation_that_does_not_match_changes_nothing() {
        let machine = installer();
        let disk = with_files();
        let mut args = UNATTENDED.to_vec();
        args.retain(|&arg| arg != "--yes");

        let outcome = run(&args, &machine, &disk, &mut Typed::new(&["/dev/vdb"]));

        assert_eq!(outcome.code, 1);
        assert!(outcome.printed.contains("\nReady to install\n  Host:   example\n  Disk:   /dev/vda (16G, QEMU HARDDISK), erased entirely\n  Users:  alice bob\n\n"));
        assert_eq!(disk.changes(), Vec::<Change>::new());
        assert!(!machine.ran_command("umount -R /mnt"));
        assert!(!machine.erased());
    }

    #[test]
    fn yes_without_a_passphrase_or_a_password_file_stops_before_erasing() {
        let machine = installer();
        let disk = with_files();

        let no_passphrase = run(
            &["--disk", "/dev/vda", "--yes"],
            &machine,
            &disk,
            &mut Typed::new(&[]),
        );
        let no_password = run(
            &[
                "--disk",
                "/dev/vda",
                "--passphrase-file",
                "/tmp/pass",
                "--password-file",
                "alice=/tmp/alice",
                "--yes",
            ],
            &machine,
            &disk,
            &mut Typed::new(&[]),
        );

        assert!(
            no_passphrase
                .printed
                .ends_with("feanor install: --yes needs --passphrase-file.\n")
        );
        assert!(
            no_password
                .printed
                .ends_with("feanor install: --yes needs --password-file bob=FILE.\n")
        );
        assert_eq!(disk.changes(), Vec::<Change>::new());
        assert!(!machine.erased());
    }

    #[test]
    fn a_secret_file_must_be_readable_and_not_empty() {
        let disk = with_files().file("/tmp/empty", "\n");
        let unreadable = run(
            &[
                "--disk",
                "/dev/vda",
                "--passphrase-file",
                "/tmp/missing",
                "--yes",
            ],
            &installer(),
            &disk,
            &mut Typed::new(&[]),
        );
        let empty = run(
            &[
                "--disk",
                "/dev/vda",
                "--passphrase-file",
                "/tmp/pass",
                "--password-file",
                "alice=/tmp/empty",
                "--yes",
            ],
            &installer(),
            &disk,
            &mut Typed::new(&[]),
        );

        assert!(
            unreadable
                .printed
                .ends_with("feanor install: cannot read /tmp/missing.\n")
        );
        assert!(empty.printed.ends_with(
            "feanor install: /tmp/empty is empty: it must hold the password of alice.\n"
        ));
    }

    #[test]
    fn secrets_piped_twice_each_are_read_like_the_shell_read_s() {
        let machine = installer();
        let disk = with_files();
        let (reader, mut writer) = io::pipe().unwrap();
        writer
            .write_all(b"disk-secret\ndisk-secret\nalice-pw\nalice-pw\nbob-pw\nbob-pw\n/dev/vda\n")
            .unwrap();
        let mut console = Console::new(reader, Vec::new(), None);

        let outcome = run_with(
            &config(),
            &["--disk", "/dev/vda", "--no-reboot"],
            &machine,
            &disk,
            &mut console,
            &Flag::default(),
        );

        assert_eq!(outcome.code, 0, "{}", outcome.printed);
        assert_eq!(
            *machine.stdin.borrow(),
            [b"alice-pw".to_vec(), b"bob-pw".to_vec()]
        );
        assert!(disk.changes().contains(&Change::File(
            PathBuf::from("/tmp/secret.key"),
            b"disk-secret".to_vec(),
            0o600
        )));
        assert!(machine.ran_command(
            "nixos-install --system /nix/store/system --no-root-passwd --no-channel-copy"
        ));
    }

    #[test]
    fn an_interrupted_prompt_exits_130_without_touching_the_disk() {
        let machine = installer();
        let disk = with_files();
        let mut terminal = Typed::new(&[]).then_fail(io::ErrorKind::Interrupted);

        let outcome = run(&["--disk", "/dev/vda"], &machine, &disk, &mut terminal);

        assert_eq!(outcome.code, 130);
        assert!(!outcome.printed.contains("feanor install:"));
        assert_eq!(disk.changes(), Vec::<Change>::new());
    }

    #[test]
    fn an_interrupted_nixos_install_releases_the_target_and_removes_the_passphrase_then_exits_130()
    {
        let flag = Flag::default();
        let install = "nixos-install --system /nix/store/system --no-root-passwd --no-channel-copy";
        let machine = interrupted(install, &flag, 2);
        let disk = with_files();

        let outcome = run_with(
            &config(),
            &UNATTENDED,
            &machine,
            &disk,
            &mut Typed::new(&[]),
            &flag,
        );

        assert_eq!(outcome.code, 130);
        let ran = machine.ran();
        let after: Vec<&str> = ran
            .iter()
            .skip_while(|line| *line != install)
            .skip(1)
            .map(String::as_str)
            .collect();
        assert_eq!(after, ["umount -R /mnt", "cryptsetup close crypted"]);
        assert!(disk.changes().ends_with(&cleanup()));
    }

    #[test]
    fn a_stop_request_during_the_layout_exits_143_and_cleans_up() {
        let flag = Flag::default();
        let machine = interrupted("/nix/store/disko --yes-wipe-all-disks", &flag, 15);
        let disk = with_files();

        let outcome = run_with(
            &config(),
            &UNATTENDED,
            &machine,
            &disk,
            &mut Typed::new(&[]),
            &flag,
        );

        assert_eq!(outcome.code, 143);
        assert!(!machine.ran_command(
            "nixos-install --system /nix/store/system --no-root-passwd --no-channel-copy"
        ));
        assert!(disk.changes().ends_with(&cleanup()));
    }

    #[test]
    fn a_failed_step_exits_with_its_own_code() {
        let layout = "/nix/store/disko --yes-wipe-all-disks";
        let ran = |answer: Answer| {
            let machine = installer().answer(layout, answer);
            run(&UNATTENDED, &machine, &with_files(), &mut Typed::new(&[])).code
        };

        assert_eq!(ran(Answer::exited(4)), 4);
        assert_eq!(ran(Answer::failed("killed")), 1);
    }

    #[test]
    fn a_step_that_cannot_start_says_why_and_cleans_up() {
        let machine =
            installer().missing("/nix/store/disko --yes-wipe-all-disks", "/nix/store/disko");
        let disk = with_files();

        let outcome = run(&UNATTENDED, &machine, &disk, &mut Typed::new(&[]));

        assert_eq!(outcome.code, 1);
        assert!(
            outcome.printed.ends_with(
                "\nfeanor install: cannot run /nix/store/disko: No such file or directory (os error 2)\n"
            ),
            "{}",
            outcome.printed
        );
        assert!(disk.changes().ends_with(&cleanup()));
    }

    #[test]
    fn a_failed_layout_exits_with_its_code_and_cleans_up() {
        let machine =
            installer().answer("/nix/store/disko --yes-wipe-all-disks", Answer::exited(3));
        let disk = with_files();

        let outcome = run(&UNATTENDED, &machine, &disk, &mut Typed::new(&[]));

        assert_eq!(outcome.code, 3);
        assert!(!machine.ran_command(
            "nixos-install --system /nix/store/system --no-root-passwd --no-channel-copy"
        ));
        assert!(disk.changes().ends_with(&cleanup()));
    }

    #[test]
    fn a_failed_hardware_report_only_warns() {
        let machine = installer().answer(
            "nixos-facter -o /mnt/persist/facter.json",
            Answer::exited(1),
        );

        let outcome = run(&UNATTENDED, &machine, &with_files(), &mut Typed::new(&[]));

        assert_eq!(outcome.code, 0);
        assert!(
            outcome
                .printed
                .contains("No hardware report: nixos-facter failed, the install goes on.\n")
        );
        assert!(!outcome.printed.contains("Its hardware report"));
        assert!(machine.ran_command(
            "nixos-install --system /nix/store/system --no-root-passwd --no-channel-copy"
        ));
    }

    #[test]
    fn the_reboot_question_answered_no_stays_on_the_installer() {
        let machine = installer();
        let mut args = UNATTENDED.to_vec();
        args.retain(|&arg| arg != "--yes" && arg != "--no-reboot");
        let mut terminal = Typed::new(&["/dev/vda", "No"]);

        let outcome = run(&args, &machine, &with_files(), &mut terminal);

        assert_eq!(outcome.code, 0);
        assert_eq!(
            terminal.prompts[1],
            "Remove the installer medium, then reboot now? [Y/n] "
        );
        assert!(
            outcome
                .printed
                .ends_with("Reboot when ready with: systemctl reboot\n")
        );
        assert!(!machine.ran_command("systemctl reboot"));
    }

    #[test]
    fn an_empty_answer_to_the_reboot_question_reboots() {
        let machine = installer();
        let mut args = UNATTENDED.to_vec();
        args.retain(|&arg| arg != "--yes" && arg != "--no-reboot");

        let outcome = run(
            &args,
            &machine,
            &with_files(),
            &mut Typed::new(&["/dev/vda", ""]),
        );

        assert_eq!(outcome.code, 0);
        assert!(machine.ran_command("systemctl reboot"));
    }

    #[test]
    fn the_reboot_comes_by_default_and_with_yes_without_a_question() {
        let machine = installer();
        let mut args = UNATTENDED.to_vec();
        args.retain(|&arg| arg != "--no-reboot");
        let mut terminal = Typed::new(&[]);

        let outcome = run(&args, &machine, &with_files(), &mut terminal);

        assert_eq!(outcome.code, 0);
        assert_eq!(terminal.prompts, Vec::<String>::new());
        assert!(machine.ran_command("systemctl reboot"));
    }
}
