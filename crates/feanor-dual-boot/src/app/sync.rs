use std::io;
use std::path::{Path, PathBuf};

use feanor_kit::os::partitions::{self, Partition};
use feanor_kit::os::{efi, firmware};
use feanor_kit::{Commands, Files, Interactive, Invocation, Mounts, Storage};

use crate::domain::esp::BOOT_MANAGER;
use crate::error::SyncError;
use crate::settings::SyncSettings;

const COPY_MARK: &str = "EFI/Microsoft/Boot/copied-by-nixos";
const LINUX_LABEL: &str = "Linux Boot Manager";
const LINUX_LOADER: &str = "\\EFI\\systemd\\systemd-bootx64.efi";
const WINDOWS_LABEL: &str = "Windows Boot Manager";
const WINDOWS_LOADER: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";
const MOUNT_OPTIONS: &str = "ro,nodev,nosuid,noexec";

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub mounts: &'a dyn Mounts,
    pub terminal: &'a mut dyn Interactive,
}

impl Ports<'_> {
    fn say(&mut self, text: &str) {
        self.terminal.say(&format!("feanor dual-boot: {text}"));
    }
}

struct Esp<'s> {
    mount: &'s Path,
    copy: PathBuf,
    mark: PathBuf,
}

pub fn sync(settings: &SyncSettings, ports: &mut Ports) -> Result<(), SyncError> {
    let mount = settings.esp_mount.as_path();
    let Some(our_esp) = mounted_esp(ports, mount) else {
        ports.say(&format!(
            "no ESP is mounted on {}, nothing to do.",
            mount.display()
        ));
        return Ok(());
    };
    let partitions = partitions::list(ports.commands, None)?;
    let esp = Esp {
        mount,
        copy: mount.join(BOOT_MANAGER),
        mark: mount.join(COPY_MARK),
    };

    let windows_esp = if ports.storage.exists(&esp.copy) && !ports.storage.exists(&esp.mark) {
        Some(our_esp.clone())
    } else {
        scan(ports, &esp, &partitions, &our_esp)
    };
    let Some(windows_esp) = windows_esp else {
        return Ok(());
    };
    if !efi::is_uefi(ports.files) {
        return Ok(());
    }
    order_entries(ports, &partitions, &our_esp, &windows_esp).ok_or(SyncError::BootEntries)
}

fn mounted_esp(ports: &Ports, mount: &Path) -> Option<String> {
    let mount = mount.display().to_string();
    let found = ports
        .commands
        .run(&Invocation::new(
            "findmnt",
            &["-nvo", "SOURCE", "--mountpoint", &mount],
        ))
        .unwrap_or_default();
    let source = found.line().trim();
    if !found.succeeded() || source.is_empty() {
        return None;
    }
    Some(
        ports
            .files
            .canonicalize(Path::new(source))
            .display()
            .to_string(),
    )
}

enum Probe {
    Holds,
    Lacks,
    Unreadable,
}

fn scan(ports: &mut Ports, esp: &Esp, partitions: &[Partition], our_esp: &str) -> Option<String> {
    let mut all_read = true;
    for partition in partitions
        .iter()
        .filter(|partition| partition.is_esp() && partition.name != our_esp)
    {
        match copy_boot_manager(ports, esp, &partition.name) {
            Probe::Holds => return Some(partition.name.clone()),
            Probe::Lacks => {}
            Probe::Unreadable => all_read = false,
        }
    }
    if all_read && ports.storage.exists(&esp.mark) {
        remove_copy(ports, esp);
        ports.say("no other disk holds Windows any more: removed the copy of its boot manager.");
    }
    None
}

fn copy_boot_manager(ports: &mut Ports, esp: &Esp, device: &str) -> Probe {
    let Ok(mounted) = ports.mounts.mount_read_only(device, MOUNT_OPTIONS) else {
        return Probe::Unreadable;
    };
    let source = mounted.path().join(BOOT_MANAGER);
    if !ports.storage.exists(&source) {
        return Probe::Lacks;
    }
    let message = match copy_if_changed(ports, &source, esp) {
        Ok(false) => return Probe::Holds,
        Ok(true) => format!(
            "copied the Windows boot manager of {device} to {}, so the menu shows Windows.",
            esp.copy.display()
        ),
        Err(_) => format!(
            "could not copy the Windows boot manager of {device} to {}.",
            esp.mount.display()
        ),
    };
    drop(mounted);
    ports.say(&message);
    Probe::Holds
}

fn copy_if_changed(ports: &Ports, source: &Path, esp: &Esp) -> io::Result<bool> {
    let bytes = ports.files.read(source)?;
    if ports.files.read(&esp.copy).is_ok_and(|copy| copy == bytes) {
        return Ok(false);
    }
    let staged = esp.copy.with_extension("efi.new");
    if let Some(parent) = esp.copy.parent() {
        ports.storage.create_dirs(parent)?;
    }
    ports.storage.write(&staged, &bytes)?;
    ports.storage.rename(&staged, &esp.copy)?;
    ports.storage.write(&esp.mark, &[])?;
    Ok(true)
}

fn remove_copy(ports: &Ports, esp: &Esp) {
    ports.storage.remove(&esp.copy);
    ports.storage.remove(&esp.mark);
    let mut dir = esp.copy.parent();
    while let Some(current) = dir.filter(|dir| *dir != esp.mount && dir.starts_with(esp.mount)) {
        if ports.storage.remove_dir(current).is_err() {
            return;
        }
        dir = current.parent();
    }
}

fn ensure_entry(
    ports: &mut Ports,
    partitions: &[Partition],
    label: &str,
    loader: &str,
    esp: &str,
) -> Option<String> {
    if let Some(number) = firmware::entry_number(ports.commands, label) {
        return Some(number);
    }
    let partition = partitions.iter().find(|partition| partition.name == esp)?;
    let disk = partition.disk.as_deref()?;
    let part = partition.number?.to_string();
    let created = ports.commands.run(&Invocation::new(
        "efibootmgr",
        &[
            "--create-only",
            "--disk",
            disk,
            "--part",
            &part,
            "--label",
            label,
            "--loader",
            loader,
        ],
    ));
    if !created.is_ok_and(|created| created.succeeded()) {
        return None;
    }
    ports.say(&format!("created the firmware entry {label}."));
    firmware::entry_number(ports.commands, label)
}

fn order_entries(
    ports: &mut Ports,
    partitions: &[Partition],
    our_esp: &str,
    windows_esp: &str,
) -> Option<()> {
    let linux = ensure_entry(ports, partitions, LINUX_LABEL, LINUX_LOADER, our_esp)?;
    let windows = ensure_entry(
        ports,
        partitions,
        WINDOWS_LABEL,
        WINDOWS_LOADER,
        windows_esp,
    )?;
    let current = firmware::boot_order(ports.commands);
    let wanted = [linux.as_str(), windows.as_str()]
        .into_iter()
        .chain(
            current
                .iter()
                .map(String::as_str)
                .filter(|entry| *entry != linux && *entry != windows),
        )
        .collect::<Vec<_>>();
    if wanted == current {
        return Some(());
    }
    let wanted = wanted.join(",");
    let ordered = ports
        .commands
        .run(&Invocation::new("efibootmgr", &["--bootorder", &wanted]));
    if !ordered.is_ok_and(|ordered| ordered.succeeded()) {
        return None;
    }
    ports.say(&format!(
        "firmware boot order set to {wanted}, NixOS first and Windows next."
    ));
    Some(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::io;
    use std::path::PathBuf;

    use feanor_kit::{Answer, ReadOnlyMount, report};
    use feanor_testkit::{FakeMachine, Typed};

    use super::*;

    const FINDMNT: &str = "findmnt -nvo SOURCE --mountpoint /boot";
    const LSBLK: &str = "lsblk -J -l -p -o NAME,TYPE,PKNAME,PARTN,PARTTYPE,PARTLABEL";
    const ESP: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
    const COPY: &str = "/boot/EFI/Microsoft/Boot/bootmgfw.efi";
    const MARK: &str = "/boot/EFI/Microsoft/Boot/copied-by-nixos";
    const EFI: &str = "/sys/firmware/efi";
    const CREATE_WINDOWS: &str = "efibootmgr --create-only --disk /dev/vdb --part 1 --label Windows Boot Manager --loader \\EFI\\Microsoft\\Boot\\bootmgfw.efi";

    fn partition(name: &str, disk: &str, number: u32, part_type: &str) -> String {
        format!(
            r#"{{"name":"{name}","type":"part","pkname":"{disk}","partn":{number},"parttype":"{part_type}","partlabel":null}}"#
        )
    }

    fn lsblk(esps: &[&str]) -> String {
        let mut rows = vec![
            r#"{"name":"/dev/vda","type":"disk","pkname":null,"partn":null,"parttype":null,"partlabel":null}"#.to_owned(),
            partition("/dev/vda1", "/dev/vda", 1, ESP),
            partition("/dev/vda2", "/dev/vda", 2, "0fc63daf-8483-4772-8e79-3d69d8477de4"),
        ];
        for esp in esps {
            let disk = esp.trim_end_matches(|c: char| c.is_ascii_digit());
            rows.push(partition(esp, disk, 1, &ESP.to_uppercase()));
        }
        format!(r#"{{"blockdevices": [{}]}}"#, rows.join(","))
    }

    fn efibootmgr(entries: &[(&str, &str)], order: &str) -> String {
        let listed = entries
            .iter()
            .map(|(number, label)| {
                format!("Boot{number}* {label}\tHD(1,GPT,abc)/File(\\EFI\\x.efi)")
            })
            .collect::<Vec<_>>()
            .join("\n");
        format!("BootCurrent: 0001\nTimeout: 0 seconds\nBootOrder: {order}\n{listed}\n")
    }

    fn machine(esps: &[&str]) -> FakeMachine {
        FakeMachine::new()
            .otherwise(Answer::ok(""))
            .answer(
                FINDMNT,
                Answer::ok("/dev/disk/by-partlabel/disk-main-ESP\n"),
            )
            .answer(LSBLK, Answer::ok(&lsblk(esps)))
    }

    fn disk() -> FakeMachine {
        FakeMachine::new()
            .dir("/boot/EFI/systemd")
            .symlink("/dev/disk/by-partlabel/disk-main-ESP", "/dev/vda1")
    }

    #[derive(Default)]
    struct Esps {
        contents: HashMap<String, PathBuf>,
        log: RefCell<Vec<String>>,
    }

    impl Esps {
        fn holding(mut self, device: &str, mount: &str) -> Self {
            self.contents
                .insert(device.to_owned(), PathBuf::from(mount));
            self
        }

        fn log(&self) -> Vec<String> {
            self.log.borrow().clone()
        }
    }

    impl Mounts for Esps {
        fn mount_read_only(&self, device: &str, options: &str) -> io::Result<ReadOnlyMount<'_>> {
            assert_eq!(options, "ro,nodev,nosuid,noexec");
            let Some(path) = self.contents.get(device) else {
                self.log.borrow_mut().push(format!("failed {device}"));
                return Err(io::Error::other("wrong fs type"));
            };
            self.log.borrow_mut().push(format!("mount {device}"));
            let unmounted = format!("umount {device}");
            Ok(ReadOnlyMount::new(path.clone(), move |_| {
                self.log.borrow_mut().push(unmounted);
            }))
        }
    }

    fn settings() -> SyncSettings {
        SyncSettings {
            esp_mount: PathBuf::from("/boot"),
        }
    }

    fn synced(machine: &FakeMachine, disk: &FakeMachine, esps: &Esps) -> String {
        let mut terminal = Typed::new(&[]);
        let mut ports = Ports {
            commands: machine,
            files: disk,
            storage: disk,
            mounts: esps,
            terminal: &mut terminal,
        };
        let done = sync(&settings(), &mut ports);
        let mut reported = Vec::new();
        if let Err(error) = done {
            assert_eq!(report("feanor dual-boot", &error, &mut reported).code(), 0);
        }
        terminal.said + &String::from_utf8(reported).unwrap()
    }

    #[test]
    fn sync_does_nothing_without_a_mounted_esp() {
        let machine = machine(&["/dev/vdb1"]).answer(FINDMNT, Answer::exited(1));
        let disk = disk();
        let esps = Esps::default().holding("/dev/vdb1", "/mnt/vdb1");

        let out = synced(&machine, &disk, &esps);

        assert_eq!(
            out,
            "feanor dual-boot: no ESP is mounted on /boot, nothing to do.\n"
        );
        assert_eq!(machine.ran(), [FINDMNT]);
        assert_eq!(esps.log(), Vec::<String>::new());
    }

    #[test]
    fn sync_copies_the_boot_manager_of_another_disk_and_marks_it() {
        let machine = machine(&["/dev/vdb1"]);
        let disk = disk().file("/mnt/vdb1/EFI/Microsoft/Boot/bootmgfw.efi", b"windows");
        let esps = Esps::default().holding("/dev/vdb1", "/mnt/vdb1");

        let out = synced(&machine, &disk, &esps);

        assert_eq!(
            out,
            "feanor dual-boot: copied the Windows boot manager of /dev/vdb1 to /boot/EFI/Microsoft/Boot/bootmgfw.efi, so the menu shows Windows.\n"
        );
        assert_eq!(disk.content(COPY).as_deref(), Some(&b"windows"[..]));
        assert!(disk.content(MARK).is_some());
        assert!(disk.content(&format!("{COPY}.new")).is_none());
        assert_eq!(esps.log(), ["mount /dev/vdb1", "umount /dev/vdb1"]);
        assert_eq!(machine.ran_starting("efibootmgr"), Vec::<String>::new());
    }

    #[test]
    fn an_identical_copy_is_left_as_it_is() {
        let machine = machine(&["/dev/vdb1"]);
        let disk = disk()
            .file("/mnt/vdb1/EFI/Microsoft/Boot/bootmgfw.efi", b"windows")
            .file(COPY, b"windows")
            .file(MARK, b"");

        let out = synced(
            &machine,
            &disk,
            &Esps::default().holding("/dev/vdb1", "/mnt/vdb1"),
        );

        assert_eq!(out, "");
    }

    #[test]
    fn sync_skips_an_esp_that_fails_to_mount() {
        let machine = machine(&["/dev/vdb1", "/dev/vdc1"]);
        let disk = disk().file("/mnt/vdc1/EFI/Microsoft/Boot/bootmgfw.efi", b"windows");
        let esps = Esps::default().holding("/dev/vdc1", "/mnt/vdc1");

        let out = synced(&machine, &disk, &esps);

        assert!(
            out.contains("copied the Windows boot manager of /dev/vdc1"),
            "{out}"
        );
        assert_eq!(disk.content(COPY).as_deref(), Some(&b"windows"[..]));
        assert_eq!(
            esps.log(),
            ["failed /dev/vdb1", "mount /dev/vdc1", "umount /dev/vdc1"]
        );
    }

    #[test]
    fn an_esp_without_windows_is_released_and_the_next_one_is_tried() {
        let machine = machine(&["/dev/vdb1", "/dev/vdc1"]);
        let disk = disk().file("/mnt/vdc1/EFI/Microsoft/Boot/bootmgfw.efi", b"windows");
        let esps = Esps::default()
            .holding("/dev/vdb1", "/mnt/vdb1")
            .holding("/dev/vdc1", "/mnt/vdc1");

        synced(&machine, &disk, &esps);

        assert_eq!(
            esps.log(),
            [
                "mount /dev/vdb1",
                "umount /dev/vdb1",
                "mount /dev/vdc1",
                "umount /dev/vdc1"
            ]
        );
    }

    #[test]
    fn the_read_only_mount_is_released_when_the_copy_fails() {
        let machine = machine(&["/dev/vdb1"]);
        let disk = disk()
            .full()
            .file("/mnt/vdb1/EFI/Microsoft/Boot/bootmgfw.efi", b"windows");
        let esps = Esps::default().holding("/dev/vdb1", "/mnt/vdb1");

        let out = synced(&machine, &disk, &esps);

        assert_eq!(
            out,
            "feanor dual-boot: could not copy the Windows boot manager of /dev/vdb1 to /boot.\n"
        );
        assert_eq!(esps.log(), ["mount /dev/vdb1", "umount /dev/vdb1"]);
        assert!(disk.content(MARK).is_none());
    }

    #[test]
    fn sync_removes_its_copy_when_windows_left() {
        let machine = machine(&[]);
        let disk = disk().file(COPY, b"windows").file(MARK, b"");

        let out = synced(&machine, &disk, &Esps::default());

        assert_eq!(
            out,
            "feanor dual-boot: no other disk holds Windows any more: removed the copy of its boot manager.\n"
        );
        assert!(disk.content(COPY).is_none() && disk.content(MARK).is_none());
        assert!(!disk.has_dir("/boot/EFI/Microsoft/Boot") && !disk.has_dir("/boot/EFI/Microsoft"));
        assert!(disk.has_dir("/boot/EFI/systemd"));
    }

    #[test]
    fn an_esp_that_fails_to_mount_keeps_the_copy() {
        let machine = machine(&["/dev/vdb1"]);
        let disk = disk().file(COPY, b"windows").file(MARK, b"");

        let out = synced(&machine, &disk, &Esps::default());

        assert_eq!(out, "");
        assert_eq!(disk.content(COPY).as_deref(), Some(&b"windows"[..]));
        assert!(disk.content(MARK).is_some());
    }

    #[test]
    fn sync_never_touches_windows_on_its_own_esp() {
        let machine = machine(&["/dev/vdb1"]);
        let disk = disk()
            .file(COPY, b"shared")
            .file("/mnt/vdb1/EFI/Microsoft/Boot/bootmgfw.efi", b"other build");
        let esps = Esps::default().holding("/dev/vdb1", "/mnt/vdb1");

        let out = synced(&machine, &disk, &esps);

        assert_eq!(out, "");
        assert_eq!(disk.content(COPY).as_deref(), Some(&b"shared"[..]));
        assert!(disk.content(MARK).is_none());
        assert_eq!(esps.log(), Vec::<String>::new());
    }

    #[test]
    fn partitions_that_cannot_be_listed_leave_the_copy_alone() {
        let machine = machine(&[]).answer(LSBLK, Answer::failed("lsblk: boom"));
        let disk = disk().file(COPY, b"windows").file(MARK, b"");

        let out = synced(&machine, &disk, &Esps::default());

        assert_eq!(
            out,
            "feanor dual-boot: cannot list the partitions: lsblk failed: lsblk: boom\n"
        );
        assert!(disk.content(COPY).is_some());
    }

    #[test]
    fn without_efi_variables_the_firmware_is_left_alone() {
        let machine = machine(&["/dev/vdb1"]);
        let disk = disk().file(COPY, b"shared");

        synced(&machine, &disk, &Esps::default());

        assert_eq!(machine.ran_starting("efibootmgr"), Vec::<String>::new());
    }

    fn with_efivars() -> FakeMachine {
        disk()
            .dir(EFI)
            .file("/mnt/vdb1/EFI/Microsoft/Boot/bootmgfw.efi", b"windows")
            .file(COPY, b"windows")
            .file(MARK, b"")
    }

    #[test]
    fn an_ordered_boot_order_is_left_alone() {
        let machine = machine(&["/dev/vdb1"]).answer(
            "efibootmgr",
            Answer::ok(&efibootmgr(
                &[
                    ("0001", "Linux Boot Manager"),
                    ("0003", "Windows Boot Manager"),
                    ("0000", "UEFI Shell"),
                ],
                "0001,0003,0000",
            )),
        );
        let disk = with_efivars();

        let out = synced(
            &machine,
            &disk,
            &Esps::default().holding("/dev/vdb1", "/mnt/vdb1"),
        );

        assert_eq!(out, "");
        assert_eq!(machine.ran_starting("efibootmgr "), Vec::<String>::new());
    }

    #[test]
    fn an_unordered_boot_order_puts_nixos_then_windows_first() {
        let machine = machine(&["/dev/vdb1"]).answer(
            "efibootmgr",
            Answer::ok(&efibootmgr(
                &[
                    ("0001", "Linux Boot Manager"),
                    ("0003", "Windows Boot Manager"),
                    ("0000", "UEFI Shell"),
                ],
                "0000,0003,0004,0001",
            )),
        );
        let disk = with_efivars();

        let out = synced(
            &machine,
            &disk,
            &Esps::default().holding("/dev/vdb1", "/mnt/vdb1"),
        );

        assert_eq!(
            out,
            "feanor dual-boot: firmware boot order set to 0001,0003,0000,0004, NixOS first and Windows next.\n"
        );
        assert_eq!(
            machine.ran_starting("efibootmgr "),
            ["efibootmgr --bootorder 0001,0003,0000,0004"]
        );
    }

    #[test]
    fn a_missing_windows_entry_is_created_on_the_esp_partition() {
        let without = efibootmgr(
            &[("0001", "Linux Boot Manager"), ("0000", "UEFI Shell")],
            "0001,0000",
        );
        let with = efibootmgr(
            &[
                ("0001", "Linux Boot Manager"),
                ("0000", "UEFI Shell"),
                ("0003", "Windows Boot Manager"),
            ],
            "0001,0000",
        );
        let listings = [&without, &without, &with].map(|entries| Answer::ok(entries));
        let machine = machine(&["/dev/vdb1"]).answers("efibootmgr", listings);
        let disk = with_efivars();

        let out = synced(
            &machine,
            &disk,
            &Esps::default().holding("/dev/vdb1", "/mnt/vdb1"),
        );

        assert_eq!(
            out,
            "feanor dual-boot: created the firmware entry Windows Boot Manager.\nfeanor dual-boot: firmware boot order set to 0001,0003,0000, NixOS first and Windows next.\n"
        );
        assert_eq!(
            machine.ran_starting("efibootmgr "),
            [CREATE_WINDOWS, "efibootmgr --bootorder 0001,0003,0000"]
        );
    }

    #[test]
    fn windows_on_its_own_esp_gets_its_entry_on_that_esp() {
        let without = efibootmgr(&[("0001", "Linux Boot Manager")], "0001");
        let with = efibootmgr(
            &[
                ("0001", "Linux Boot Manager"),
                ("0002", "Windows Boot Manager"),
            ],
            "0001,0002",
        );
        let listings = [&without, &without, &with].map(|entries| Answer::ok(entries));
        let machine = machine(&[]).answers("efibootmgr", listings);
        let disk = disk().dir(EFI).file(COPY, b"shared");

        let out = synced(&machine, &disk, &Esps::default());

        assert_eq!(
            out,
            "feanor dual-boot: created the firmware entry Windows Boot Manager.\n"
        );
        assert_eq!(
            machine.ran_starting("efibootmgr "),
            [
                "efibootmgr --create-only --disk /dev/vda --part 1 --label Windows Boot Manager --loader \\EFI\\Microsoft\\Boot\\bootmgfw.efi"
            ]
        );
    }

    #[test]
    fn an_inactive_windows_entry_is_reused_not_duplicated() {
        let machine = machine(&["/dev/vdb1"]).answer(
            "efibootmgr",
            Answer::ok(
                "BootCurrent: 0001\nBootOrder: 0001,0003\nBoot0001* Linux Boot Manager\tHD(1,GPT,abc)/File(\\EFI\\x.efi)\nBoot0003  Windows Boot Manager\tHD(1,GPT,def)/File(\\EFI\\y.efi)\n",
            ),
        );
        let disk = with_efivars();

        let out = synced(
            &machine,
            &disk,
            &Esps::default().holding("/dev/vdb1", "/mnt/vdb1"),
        );

        assert_eq!(out, "");
        assert_eq!(machine.ran_starting("efibootmgr "), Vec::<String>::new());
    }

    #[test]
    fn a_failed_entry_creation_warns_and_leaves_the_order() {
        let machine = machine(&["/dev/vdb1"])
            .answer(
                "efibootmgr",
                Answer::ok(&efibootmgr(&[("0001", "Linux Boot Manager")], "0001")),
            )
            .answer(CREATE_WINDOWS, Answer::exited(5));
        let disk = with_efivars();

        let out = synced(
            &machine,
            &disk,
            &Esps::default().holding("/dev/vdb1", "/mnt/vdb1"),
        );

        assert_eq!(
            out,
            "feanor dual-boot: could not set the firmware boot entries: pick Windows in the menu once its firmware entry exists.\n"
        );
        assert_eq!(machine.ran_starting("efibootmgr "), [CREATE_WINDOWS]);
    }
}
