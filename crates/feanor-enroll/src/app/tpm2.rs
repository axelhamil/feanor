use std::io::{self, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use feanor_kit::interrupt::{Flag, SIGTERM};
use feanor_kit::os::efi::{self, SecureBoot};
use feanor_kit::os::luks::Header;
use feanor_kit::{Answer, Commands, Exit, Files, Invocation, ProviderFailure, report};

use crate::app::ports::TpmHost;
use crate::error::Error;
use crate::settings::Config;

pub const TEMPORARY_SLOT: u32 = 31;

const COMMAND: &str = "feanor enroll tpm2";
const TPM2_TOKEN: &str = "systemd-tpm2";
const STOPPED: Exit = Exit::Signal(SIGTERM);

pub struct Settings<'a> {
    pub device: &'a str,
    pub volume_key_description: &'a str,
    pub pcrs: &'a str,
    pub runtime_dir: &'a Path,
}

impl<'a> Settings<'a> {
    pub fn resolve(config: &'a Config, runtime_dir: Option<&'a Path>) -> Result<Self, Error> {
        let (Some(device), Some(volume_key_description), Some(pcrs)) = (
            config.luks_device.as_deref(),
            config.volume_key_description.as_deref(),
            config.pcrs.as_deref(),
        ) else {
            return Err(Error::NothingToEnroll);
        };
        let runtime_dir = runtime_dir.ok_or(Error::NoRuntimeDirectory)?;
        Ok(Self {
            device,
            volume_key_description,
            pcrs,
            runtime_dir,
        })
    }
}

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub host: &'a dyn TpmHost,
    pub interrupt: &'a Flag,
}

struct Session {
    volume_key: String,
    unlock_key: PathBuf,
    temporary_key_added: bool,
}

pub fn run(
    settings: &Settings,
    ports: &Ports,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    let device = settings.device;
    let mut header = Header::read(ports.commands, device)?;

    if is_leftover(&header) {
        if let ControlFlow::Break(exit) = wipe_leftover(device, ports, out, err) {
            return Ok(exit);
        }
        header = Header::read(ports.commands, device)?;
    }
    if let ControlFlow::Break(exit) = unless_stopped(ports) {
        return Ok(exit);
    }

    let Some(volume_key) = linked_volume_key(settings, ports.commands) else {
        let _ = writeln!(
            out,
            "No volume key of {device} linked at this boot, nothing to enroll"
        );
        return Ok(Exit::Success);
    };
    let mut session = Session {
        volume_key,
        unlock_key: settings.runtime_dir.join("unlock-key"),
        temporary_key_added: false,
    };
    let enrolled = enroll(settings, ports, &header, &mut session, out, err);

    if !clean_up(&session, device, ports, out, err) {
        let _ = writeln!(out, "Cleanup failed, check the keyslots of {device}");
        return Ok(Exit::Failure);
    }
    Ok(enrolled.break_value().unwrap_or(Exit::Success))
}

fn is_leftover(header: &Header) -> bool {
    header.keyslots().contains(&TEMPORARY_SLOT)
        && header.keyslots().len() > 1
        && !header.slot_has_token(TEMPORARY_SLOT)
}

fn wipe_leftover(
    device: &str,
    ports: &Ports,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ControlFlow<Exit> {
    unless_failed(&wipe_temporary_slot(ports.commands, device, err), ports)?;
    let _ = writeln!(
        out,
        "Wiped the temporary keyslot {TEMPORARY_SLOT} left by an interrupted enrollment"
    );
    ControlFlow::Continue(())
}

fn attach(commands: &dyn Commands, invocation: Invocation, err: &mut dyn Write) -> Answer {
    commands
        .run(&invocation.attached())
        .unwrap_or_else(|error| {
            report(COMMAND, &error, err);
            Answer::default()
        })
}

fn wipe_temporary_slot(commands: &dyn Commands, device: &str, err: &mut dyn Write) -> Answer {
    let wipe = format!("--wipe-slot={TEMPORARY_SLOT}");
    attach(
        commands,
        Invocation::new("systemd-cryptenroll", &[&wipe, device]),
        err,
    )
}

fn linked_volume_key(settings: &Settings, commands: &dyn Commands) -> Option<String> {
    let search = Invocation::new(
        "keyctl",
        &["search", "@u", "user", settings.volume_key_description],
    )
    .loud();
    commands
        .run(&search)
        .ok()
        .filter(Answer::succeeded)
        .map(|found| found.line().to_owned())
}

fn unless_stopped(ports: &Ports) -> ControlFlow<Exit> {
    if ports.interrupt.raised().is_some() {
        return ControlFlow::Break(STOPPED);
    }
    ControlFlow::Continue(())
}

fn unless_failed(answer: &Answer, ports: &Ports) -> ControlFlow<Exit> {
    if answer.succeeded() {
        return ControlFlow::Continue(());
    }
    unless_stopped(ports)?;
    ControlFlow::Break(Exit::Child(answer.exit_code()))
}

fn enroll(
    settings: &Settings,
    ports: &Ports,
    header: &Header,
    session: &mut Session,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ControlFlow<Exit> {
    let device = settings.device;

    if let Some(reason) = nothing_to_do(device, ports, header) {
        let _ = writeln!(out, "{reason}");
        return ControlFlow::Break(Exit::Success);
    }

    if let Err(source) = ports.host.write_unlock_key(&session.unlock_key) {
        say_failed("write", &session.unlock_key, source, err);
        return ControlFlow::Break(Exit::Failure);
    }
    unless_stopped(ports)?;

    let unlock_key = session.unlock_key.display().to_string();
    let added = add_temporary_key(settings, &unlock_key, ports.commands, err);
    unless_failed(&added, ports)?;
    session.temporary_key_added = true;
    unless_stopped(ports)?;

    let enrolled = enroll_token(settings, &unlock_key, ports.commands, err);
    unless_failed(&enrolled, ports)?;
    unless_stopped(ports)?;

    let _ = writeln!(
        out,
        "Enrolled a TPM2 token on {device} bound to PCRs {}, the passphrase stays as a fallback",
        settings.pcrs
    );
    ControlFlow::Continue(())
}

fn nothing_to_do(device: &str, ports: &Ports, header: &Header) -> Option<String> {
    if header.has_token(TPM2_TOKEN) {
        return Some(format!(
            "{device} already has a TPM2 token, nothing to enroll"
        ));
    }
    if !ports.host.has_tpm() {
        return Some(format!(
            "No TPM2 on this machine, the passphrase stays the only way to unlock {device}"
        ));
    }
    if efi::secure_boot(ports.files) != SecureBoot::Enforced {
        return Some(format!(
            "Secure Boot is not enforced yet, TPM2 enrollment of {device} waits for a boot in user mode"
        ));
    }
    None
}

fn add_temporary_key(
    settings: &Settings,
    unlock_key: &str,
    commands: &dyn Commands,
    err: &mut dyn Write,
) -> Answer {
    let keyring = format!("%user:{}", settings.volume_key_description);
    let slot = TEMPORARY_SLOT.to_string();
    let add = Invocation::new(
        "cryptsetup",
        &[
            "luksAddKey",
            "--batch-mode",
            "--volume-key-keyring",
            &keyring,
            "--new-key-slot",
            &slot,
            "--pbkdf",
            "pbkdf2",
            "--pbkdf-force-iterations",
            "1000",
            settings.device,
            unlock_key,
        ],
    );
    attach(commands, add, err)
}

fn enroll_token(
    settings: &Settings,
    unlock_key: &str,
    commands: &dyn Commands,
    err: &mut dyn Write,
) -> Answer {
    let unlock_key_file = format!("--unlock-key-file={unlock_key}");
    let pcrs = format!("--tpm2-pcrs={}", settings.pcrs);
    let enroll = Invocation::new(
        "systemd-cryptenroll",
        &[
            &unlock_key_file,
            "--tpm2-device=auto",
            &pcrs,
            settings.device,
        ],
    );
    attach(commands, enroll, err)
}

fn clean_up(
    session: &Session,
    device: &str,
    ports: &Ports,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let invalidate = Invocation::new("keyctl", &["invalidate", &session.volume_key]);
    let mut cleaned = attach(ports.commands, invalidate, err).succeeded();

    if session.temporary_key_added {
        if wipe_temporary_slot(ports.commands, device, err).succeeded() {
            let _ = writeln!(out, "Removed the temporary keyslot {TEMPORARY_SLOT}");
        } else {
            cleaned = false;
        }
    }

    if let Err(source) = ports.host.remove_file(&session.unlock_key) {
        say_failed("remove", &session.unlock_key, source, err);
        cleaned = false;
    }
    cleaned
}

fn say_failed(action: &'static str, path: &Path, source: io::Error, err: &mut dyn Write) {
    let failure = ProviderFailure {
        action,
        path: path.to_path_buf(),
        source,
    };
    let _ = writeln!(err, "{COMMAND}: {failure}");
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use feanor_testkit::{Expect, FakeMachine};

    use super::*;

    const DEVICE: &str = "/dev/disk/by-partlabel/disk-main-luks";
    const DESCRIPTION: &str = "tpm2-enroll-cryptroot";
    const PCRS: &str = "7+15:sha256=0000";
    const RUNTIME_DIR: &str = "/run/tpm2-enroll";
    const UNLOCK_KEY: &str = "/run/tpm2-enroll/unlock-key";
    const KEY_ID: &str = "812345678";

    const PASSPHRASE_ONLY: &str = r#"{"keyslots": {"0": {}}, "tokens": {}}"#;
    const LEFTOVER_SLOT_31: &str = r#"{"keyslots": {"0": {}, "31": {}}, "tokens": {}}"#;
    const TPM2_ON_SLOT_1: &str = r#"{"keyslots": {"0": {}, "1": {}},
        "tokens": {"0": {"type": "systemd-tpm2", "keyslots": ["1"]}}}"#;

    struct Shell {
        machine: FakeMachine,
        runs: RefCell<Vec<String>>,
    }

    impl Shell {
        fn with_header(header: &str) -> Self {
            Self::with_headers(&[header])
        }

        fn with_headers(headers: &[&str]) -> Self {
            let machine = FakeMachine::new()
                .otherwise(Answer::exited(0))
                .answers(
                    Expect::starts_with("cryptsetup luksDump"),
                    headers.iter().map(|header| Answer::ok(header)),
                )
                .answer(
                    format!("keyctl search @u user {DESCRIPTION}"),
                    Answer::ok(&format!("{KEY_ID}\n")),
                );
            Self {
                machine,
                runs: RefCell::default(),
            }
        }

        fn answer(mut self, command: &str, answer: Answer) -> Self {
            self.machine = self.machine.answer(Expect::starts_with(command), answer);
            self
        }

        fn raise_during(mut self, command: &str, flag: &Flag) -> Self {
            let flag = flag.clone();
            self.machine = self.machine.on(Expect::starts_with(command), move |_, _| {
                flag.raise(SIGTERM);
            });
            self
        }

        fn ran(&self, command: &str) -> bool {
            !self.machine.ran_starting(command).is_empty()
        }
    }

    fn efivars(secure_boot: u8) -> FakeMachine {
        FakeMachine::new().efi_variable("SecureBoot", secure_boot)
    }

    struct Tpm {
        present: bool,
        write_fails: bool,
        removal_fails: bool,
        written: RefCell<Vec<PathBuf>>,
        removed: RefCell<Vec<PathBuf>>,
    }

    impl Tpm {
        fn present() -> Self {
            Self {
                present: true,
                write_fails: false,
                removal_fails: false,
                written: RefCell::default(),
                removed: RefCell::default(),
            }
        }
    }

    impl TpmHost for Tpm {
        fn has_tpm(&self) -> bool {
            self.present
        }

        fn write_unlock_key(&self, path: &Path) -> io::Result<()> {
            self.written.borrow_mut().push(path.to_path_buf());
            if self.write_fails {
                return Err(io::Error::from(io::ErrorKind::StorageFull));
            }
            Ok(())
        }

        fn remove_file(&self, path: &Path) -> io::Result<()> {
            self.removed.borrow_mut().push(path.to_path_buf());
            if self.removal_fails {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            Ok(())
        }
    }

    struct Run {
        code: u8,
        out: String,
        err: String,
    }

    fn settings() -> Settings<'static> {
        Settings {
            device: DEVICE,
            volume_key_description: DESCRIPTION,
            pcrs: PCRS,
            runtime_dir: Path::new(RUNTIME_DIR),
        }
    }

    fn enroll_with(shell: &Shell, efivars: &FakeMachine, tpm: &Tpm, interrupt: &Flag) -> Run {
        let ports = Ports {
            commands: &shell.machine,
            files: efivars,
            host: tpm,
            interrupt,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&settings(), &ports, &mut out, &mut err).unwrap().code();
        shell.runs.replace(shell.machine.ran());
        Run {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn enroll(shell: &Shell) -> Run {
        enroll_with(shell, &efivars(1), &Tpm::present(), &Flag::default())
    }

    fn wipe() -> String {
        format!("systemd-cryptenroll --wipe-slot=31 {DEVICE}")
    }

    #[test]
    fn a_host_without_disk_or_secure_boot_has_nothing_to_enroll_before_any_runtime_check() {
        let config = Config {
            luks_device: Some(DEVICE.to_owned()),
            ..Config::default()
        };

        let unready = Settings::resolve(&config, None).err();

        assert!(matches!(unready, Some(Error::NothingToEnroll)));
    }

    #[test]
    fn an_enrollable_host_outside_its_service_lacks_the_runtime_directory() {
        let config = Config {
            luks_device: Some(DEVICE.to_owned()),
            volume_key_description: Some(DESCRIPTION.to_owned()),
            pcrs: Some(PCRS.to_owned()),
        };

        let unready = Settings::resolve(&config, None).err();

        assert!(matches!(unready, Some(Error::NoRuntimeDirectory)));
        assert!(Settings::resolve(&config, Some(Path::new(RUNTIME_DIR))).is_ok());
    }

    #[test]
    fn a_leftover_slot_31_is_wiped_at_the_next_start_before_anything_else() {
        let shell = Shell::with_headers(&[LEFTOVER_SLOT_31, PASSPHRASE_ONLY])
            .answer("keyctl search", Answer::exited(1));

        let run = enroll(&shell);

        assert_eq!(run.code, 0);
        assert_eq!(
            shell.runs.borrow()[..3],
            [
                format!("cryptsetup luksDump --dump-json-metadata {DEVICE}"),
                wipe(),
                format!("cryptsetup luksDump --dump-json-metadata {DEVICE}"),
            ]
        );
        assert_eq!(
            run.out,
            format!(
                "Wiped the temporary keyslot 31 left by an interrupted enrollment\nNo volume key of {DEVICE} linked at this boot, nothing to enroll\n"
            )
        );
    }

    #[test]
    fn a_slot_31_that_is_the_only_keyslot_or_opened_by_a_token_is_kept() {
        let only = r#"{"keyslots": {"31": {}}, "tokens": {}}"#;
        let tokened = r#"{"keyslots": {"0": {}, "31": {}},
            "tokens": {"0": {"type": "systemd-fido2", "keyslots": ["31"]}}}"#;

        for header in [only, tokened] {
            let shell = Shell::with_header(header).answer("keyctl search", Answer::exited(1));

            enroll(&shell);

            assert!(!shell.ran(&wipe()), "{header}");
        }
    }

    #[test]
    fn a_failed_wipe_of_the_leftover_stops_with_its_exit_code() {
        let shell = Shell::with_header(LEFTOVER_SLOT_31).answer(&wipe(), Answer::exited(5));

        let run = enroll(&shell);

        assert_eq!(run.code, 5);
        assert!(!shell.ran("keyctl"));
    }

    #[test]
    fn a_command_that_cannot_start_says_why_at_every_step() {
        for (command, program, header) in [
            (wipe(), "systemd-cryptenroll", LEFTOVER_SLOT_31),
            (
                "cryptsetup luksAddKey".to_owned(),
                "cryptsetup",
                PASSPHRASE_ONLY,
            ),
            (
                "systemd-cryptenroll --unlock-key-file".to_owned(),
                "systemd-cryptenroll",
                PASSPHRASE_ONLY,
            ),
        ] {
            let mut shell = Shell::with_header(header);
            shell.machine = shell
                .machine
                .missing(Expect::starts_with(&command), program);

            let run = enroll(&shell);

            assert_eq!(run.code, 1, "{command}");
            assert_eq!(
                run.err,
                format!(
                    "feanor enroll tpm2: cannot run {program}: No such file or directory (os error 2)\n"
                )
            );
        }
    }

    #[test]
    fn without_a_linked_volume_key_nothing_is_enrolled_or_cleaned() {
        let shell = Shell::with_header(PASSPHRASE_ONLY).answer("keyctl search", Answer::exited(1));

        let run = enroll(&shell);

        assert_eq!(run.code, 0);
        assert_eq!(
            run.out,
            format!("No volume key of {DEVICE} linked at this boot, nothing to enroll\n")
        );
        assert!(!shell.ran("keyctl invalidate"));
    }

    #[test]
    fn an_existing_tpm2_token_ends_the_run_and_invalidates_the_key() {
        let shell = Shell::with_header(TPM2_ON_SLOT_1);

        let run = enroll(&shell);

        assert_eq!(run.code, 0);
        assert_eq!(
            run.out,
            format!("{DEVICE} already has a TPM2 token, nothing to enroll\n")
        );
        assert!(shell.ran(&format!("keyctl invalidate {KEY_ID}")));
        assert!(!shell.ran("cryptsetup luksAddKey"));
    }

    #[test]
    fn a_machine_without_a_tpm_keeps_the_passphrase_alone() {
        let shell = Shell::with_header(PASSPHRASE_ONLY);
        let tpm = Tpm {
            present: false,
            ..Tpm::present()
        };

        let run = enroll_with(&shell, &efivars(1), &tpm, &Flag::default());

        assert_eq!(run.code, 0);
        assert_eq!(
            run.out,
            format!(
                "No TPM2 on this machine, the passphrase stays the only way to unlock {DEVICE}\n"
            )
        );
        assert!(shell.ran("keyctl invalidate"));
        assert!(tpm.written.borrow().is_empty());
    }

    #[test]
    fn enrollment_waits_for_secure_boot_to_be_enforced() {
        let shell = Shell::with_header(PASSPHRASE_ONLY);

        let run = enroll_with(&shell, &efivars(0), &Tpm::present(), &Flag::default());

        assert_eq!(run.code, 0);
        assert_eq!(
            run.out,
            format!(
                "Secure Boot is not enforced yet, TPM2 enrollment of {DEVICE} waits for a boot in user mode\n"
            )
        );
        assert!(!shell.ran("cryptsetup luksAddKey"));
    }

    #[test]
    fn an_enrollment_adds_slot_31_enrolls_the_tpm2_then_removes_slot_31() {
        let shell = Shell::with_header(PASSPHRASE_ONLY);
        let tpm = Tpm::present();

        let run = enroll_with(&shell, &efivars(1), &tpm, &Flag::default());

        assert_eq!(run.code, 0);
        assert_eq!(
            shell.runs.borrow()[1..],
            [
                format!("keyctl search @u user {DESCRIPTION}"),
                format!(
                    "cryptsetup luksAddKey --batch-mode --volume-key-keyring %user:{DESCRIPTION} --new-key-slot 31 --pbkdf pbkdf2 --pbkdf-force-iterations 1000 {DEVICE} {UNLOCK_KEY}"
                ),
                format!(
                    "systemd-cryptenroll --unlock-key-file={UNLOCK_KEY} --tpm2-device=auto --tpm2-pcrs={PCRS} {DEVICE}"
                ),
                format!("keyctl invalidate {KEY_ID}"),
                wipe(),
            ]
        );
        assert_eq!(
            run.out,
            format!(
                "Enrolled a TPM2 token on {DEVICE} bound to PCRs {PCRS}, the passphrase stays as a fallback\nRemoved the temporary keyslot 31\n"
            )
        );
        assert_eq!(*tpm.written.borrow(), [PathBuf::from(UNLOCK_KEY)]);
        assert_eq!(*tpm.removed.borrow(), [PathBuf::from(UNLOCK_KEY)]);
    }

    #[test]
    fn a_failed_tpm2_enrollment_passes_its_exit_code_after_removing_slot_31() {
        let shell = Shell::with_header(PASSPHRASE_ONLY)
            .answer("systemd-cryptenroll --unlock-key-file", Answer::exited(3));

        let run = enroll(&shell);

        assert_eq!(run.code, 3);
        assert!(shell.ran(&wipe()));
        assert!(shell.ran("keyctl invalidate"));
        assert_eq!(run.out, "Removed the temporary keyslot 31\n");
    }

    #[test]
    fn a_failed_luks_add_key_has_no_slot_31_to_remove() {
        let shell =
            Shell::with_header(PASSPHRASE_ONLY).answer("cryptsetup luksAddKey", Answer::exited(2));

        let run = enroll(&shell);

        assert_eq!(run.code, 2);
        assert!(!shell.ran(&wipe()));
        assert!(shell.ran("keyctl invalidate"));
    }

    #[test]
    fn a_stop_between_luks_add_key_and_the_enrollment_wipes_slot_31_and_the_key() {
        let flag = Flag::default();
        let shell =
            Shell::with_header(PASSPHRASE_ONLY).raise_during("cryptsetup luksAddKey", &flag);
        let tpm = Tpm::present();

        let run = enroll_with(&shell, &efivars(1), &tpm, &flag);

        assert_eq!(run.code, 143);
        assert!(!shell.ran("systemd-cryptenroll --unlock-key-file"));
        assert!(shell.ran(&format!("keyctl invalidate {KEY_ID}")));
        assert!(shell.ran(&wipe()));
        assert_eq!(*tpm.removed.borrow(), [PathBuf::from(UNLOCK_KEY)]);
        assert_eq!(run.out, "Removed the temporary keyslot 31\n");
    }

    #[test]
    fn a_cleanup_that_fails_exits_1_and_says_so() {
        let shell = Shell::with_header(PASSPHRASE_ONLY);
        let tpm = Tpm {
            removal_fails: true,
            ..Tpm::present()
        };

        let run = enroll_with(&shell, &efivars(1), &tpm, &Flag::default());

        assert_eq!(run.code, 1);
        assert!(
            run.out
                .ends_with(&format!("Cleanup failed, check the keyslots of {DEVICE}\n"))
        );
        assert_eq!(
            run.err,
            format!("feanor enroll tpm2: cannot remove {UNLOCK_KEY}: permission denied\n")
        );
    }

    #[test]
    fn an_unlock_key_that_cannot_be_written_is_said_before_the_cleanup() {
        let shell = Shell::with_header(PASSPHRASE_ONLY);
        let tpm = Tpm {
            write_fails: true,
            removal_fails: true,
            ..Tpm::present()
        };

        let run = enroll_with(&shell, &efivars(1), &tpm, &Flag::default());

        assert_eq!(run.code, 1);
        assert_eq!(
            run.err,
            format!(
                "feanor enroll tpm2: cannot write {UNLOCK_KEY}: no storage space\nfeanor enroll tpm2: cannot remove {UNLOCK_KEY}: permission denied\n"
            )
        );
        assert!(!shell.ran("cryptsetup luksAddKey"));
        assert!(shell.ran("keyctl invalidate"));
    }

    #[test]
    fn a_header_that_cannot_be_read_is_the_error_of_the_run() {
        let machine = FakeMachine::new().answer(
            Expect::starts_with("cryptsetup luksDump"),
            Answer::failed("no LUKS\n"),
        );
        let interrupt = Flag::default();
        let ports = Ports {
            commands: &machine,
            files: &machine,
            host: &Tpm::present(),
            interrupt: &interrupt,
        };

        let error = run(&settings(), &ports, &mut Vec::new(), &mut Vec::new()).unwrap_err();

        assert_eq!(
            error.to_string(),
            format!("cannot read the LUKS header of {DEVICE}: no LUKS")
        );
    }

    #[test]
    fn a_stop_during_a_failing_command_exits_for_the_signal_not_the_command() {
        let flag = Flag::default();
        let shell = Shell::with_header(PASSPHRASE_ONLY)
            .answer("cryptsetup luksAddKey", Answer::exited(2))
            .raise_during("cryptsetup luksAddKey", &flag);

        let run = enroll_with(&shell, &efivars(1), &Tpm::present(), &flag);

        assert_eq!(run.code, 143);
        assert!(!shell.ran(&wipe()));
    }
}
