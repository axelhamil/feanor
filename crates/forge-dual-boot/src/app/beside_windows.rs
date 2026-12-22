use std::path::{Path, PathBuf};
use std::time::Duration;

use forge_kit::interrupt::Interrupted;
use forge_kit::os::partitions::{self, Partition};
use forge_kit::{
    Answer, Coded, Commands, Exit, Files, Interactive, Invocation, Mounts, ProviderFailure, Sizes,
    Storage,
};

use crate::domain::esp::{BOOT_MANAGER, GENERATIONS, MIB};
use crate::error::BesideWindowsError as Error;
use crate::settings::BesideWindowsSettings;

const MARGIN: u64 = 32 * MIB;
const STORE_MARGIN: u64 = 1024 * MIB;
const REUSED_ON_THE_ESP: [&str; 3] = ["EFI/nixos", "EFI/Linux", "loader"];
const LUKS_TYPE_CODE: &str = "8309";
const SETTLE_TIMEOUT: Duration = Duration::from_secs(150);

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub mounts: &'a dyn Mounts,
    pub sizes: &'a dyn Sizes,
    pub terminal: &'a mut dyn Interactive,
}

impl Ports<'_> {
    fn say(&mut self, text: &str) {
        self.terminal.say(text);
    }

    fn checkpoint(&self) -> Result<(), Interrupted> {
        self.terminal.checkpoint()
    }
}

pub struct Labels {
    pub esp: String,
    luks: String,
}

impl Labels {
    #[must_use]
    pub fn of(settings: &BesideWindowsSettings) -> Self {
        let last = |path: &Path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        Self {
            esp: last(&settings.esp_device),
            luks: last(&settings.luks_device),
        }
    }
}

pub fn install(
    settings: &BesideWindowsSettings,
    disk: &str,
    system: &str,
    ports: &mut Ports,
) -> Result<Exit, Error> {
    let installed = steps(settings, disk, system, ports);
    if let Err(Error::Interrupted(interrupted)) = installed {
        return Ok(interrupted.exit());
    }
    if installed.is_err() {
        ports.say("");
    }
    installed
}

#[must_use]
pub fn usage(esp_label: Option<&str>) -> String {
    let renamed = esp_label.map_or_else(String::new, |label| format!("to {label}, "));
    format!(
        "Usage: forge dual-boot install-beside-windows DISK SYSTEM

Creates the encrypted NixOS partition in the free space of DISK, which holds
Windows, and mounts it on /mnt with the Windows ESP on /mnt/boot. The Windows
partitions and their content are kept; only the GPT name of the ESP changes,
{renamed}so the installed system finds it.
SYSTEM is the system to install: it sets the room needed on the ESP and the disk.
"
    )
}

fn steps(
    settings: &BesideWindowsSettings,
    disk_arg: &str,
    system: &str,
    ports: &mut Ports,
) -> Result<Exit, Error> {
    let labels = Labels::of(settings);
    let disk = whole_disk(ports, disk_arg)?;
    let system = System::at(ports, system)?;

    let partitions = list_partitions(ports, &disk)?;
    refuse_a_partition(&disk, &partitions)?;
    let esp = only_esp(&disk, &partitions)?;
    let generation = size_of(ports, &system.kernel)? + size_of(ports, &system.initrd)?;
    check_esp_room(ports, &disk, &esp.name, generation)?;

    make_room(ports, &disk, system.path, &labels.luks, &partitions)?;
    name_esp(ports, &disk, esp, &labels.esp)?;
    reread_partitions(ports, &disk, settings)?;

    let luks_device = settings.luks_device.display().to_string();
    succeed(ports, &Invocation::new("wipefs", &["-a", &luks_device]))?;
    format_and_mount(ports, settings)
}

fn whole_disk(ports: &Ports, disk_arg: &str) -> Result<String, Error> {
    let disk = ports
        .files
        .canonicalize(Path::new(disk_arg))
        .display()
        .to_string();
    if !ports.storage.is_block_device(Path::new(&disk)) {
        return Err(Error::NotABlockDevice(disk_arg.to_owned()));
    }
    Ok(disk)
}

struct System<'s> {
    path: &'s str,
    kernel: PathBuf,
    initrd: PathBuf,
}

impl<'s> System<'s> {
    fn at(ports: &Ports, path: &'s str) -> Result<Self, Error> {
        let kernel = Path::new(path).join("kernel");
        let initrd = Path::new(path).join("initrd");
        if !ports.storage.exists(&kernel) || !ports.storage.exists(&initrd) {
            return Err(Error::NotASystem(path.to_owned()));
        }
        Ok(Self {
            path,
            kernel,
            initrd,
        })
    }
}

fn refuse_a_partition(disk: &str, partitions: &[Partition]) -> Result<(), Error> {
    let parent = partitions
        .iter()
        .find_map(|partition| partition.disk.as_deref().filter(|parent| *parent != disk));
    match parent {
        Some(parent) => Err(Error::APartition {
            disk: disk.to_owned(),
            parent: parent.to_owned(),
        }),
        None => Ok(()),
    }
}

fn make_room(
    ports: &mut Ports,
    disk: &str,
    system: &str,
    luks_label: &str,
    partitions: &[Partition],
) -> Result<(), Error> {
    let previous = partitions
        .iter()
        .find(|partition| partition.label.as_deref() == Some(luks_label));
    let Some(luks) = previous else {
        return create_partition(ports, disk, system, luks_label);
    };
    ports.say(&format!(
        "Reusing {}, the NixOS partition of a previous install: its content is erased.",
        luks.name
    ));
    Ok(())
}

fn name_esp(ports: &mut Ports, disk: &str, esp: &Partition, label: &str) -> Result<(), Error> {
    if esp.label.as_deref() == Some(label) {
        return Ok(());
    }
    let number = esp
        .number
        .ok_or_else(|| Error::UnnumberedEsp(esp.name.clone()))?;
    succeed(
        ports,
        &Invocation::new(
            "sgdisk",
            &[&format!("--change-name={number}:{label}"), disk],
        ),
    )?;
    ports.say(&format!(
        "Named the ESP {} {label} in the partition table.",
        esp.name
    ));
    Ok(())
}

fn reread_partitions(
    ports: &Ports,
    disk: &str,
    settings: &BesideWindowsSettings,
) -> Result<(), Error> {
    succeed(ports, &Invocation::new("partprobe", &[disk]))?;
    succeed(
        ports,
        &Invocation::new("udevadm", &["settle"]).timeout(SETTLE_TIMEOUT),
    )?;
    let links = [&settings.luks_device, &settings.esp_device];
    if links.iter().any(|link| !ports.storage.exists(link)) {
        return Err(Error::LabelsNotShown);
    }
    let relisted = list_partitions(ports, disk)?;
    for link in links {
        on_disk(ports, link, disk, &relisted)?;
    }
    Ok(())
}

fn format_and_mount(ports: &Ports, settings: &BesideWindowsSettings) -> Result<Exit, Error> {
    let formatted = ports
        .commands
        .run(&Invocation::new(&settings.format_mount, &[]).attached());
    ports.checkpoint()?;
    let formatted = formatted.map_err(|source| Error::CommandNotRun {
        command: settings.format_mount.clone(),
        source,
    })?;
    Ok(Exit::Child(formatted.exit_code()))
}

fn list_partitions(ports: &Ports, disk: &str) -> Result<Vec<Partition>, Error> {
    let listed = partitions::list(ports.commands, Some(disk));
    ports.checkpoint()?;
    listed.map_err(|source| Error::Partitions {
        disk: disk.to_owned(),
        source,
    })
}

fn on_disk(ports: &Ports, link: &Path, disk: &str, partitions: &[Partition]) -> Result<(), Error> {
    let device = ports.files.canonicalize(link).display().to_string();
    if partitions
        .iter()
        .any(|partition| partition.name == device && partition.disk.as_deref() == Some(disk))
    {
        return Ok(());
    }
    Err(Error::LabelElsewhere {
        link: link.to_owned(),
        device,
        disk: disk.to_owned(),
    })
}

fn only_esp<'p>(disk: &str, partitions: &'p [Partition]) -> Result<&'p Partition, Error> {
    let esps: Vec<&Partition> = partitions
        .iter()
        .filter(|partition| partition.is_esp())
        .collect();
    match esps.as_slice() {
        [esp] => Ok(esp),
        [] => Err(Error::NoEsp(disk.to_owned())),
        _ => Err(Error::SeveralEsps {
            disk: disk.to_owned(),
            esps: esps.iter().map(|esp| esp.name.clone()).collect(),
        }),
    }
}

fn size_of(ports: &Ports, path: &Path) -> Result<u64, ProviderFailure> {
    ports
        .sizes
        .file_size(path)
        .map_err(|source| ProviderFailure {
            action: "read the size of",
            path: path.to_owned(),
            source,
        })
}

fn check_esp_room(ports: &Ports, disk: &str, esp: &str, generation: u64) -> Result<(), Error> {
    let mounted = ports.mounts.mount_read_only(esp, "ro");
    ports.checkpoint()?;
    let mounted = mounted.map_err(|source| Error::EspNotMounted {
        esp: esp.to_owned(),
        source,
    })?;
    if !ports.storage.exists(&mounted.path().join(BOOT_MANAGER)) {
        return Err(Error::NoWindows {
            esp: esp.to_owned(),
            disk: disk.to_owned(),
        });
    }
    let available = ports
        .sizes
        .available(mounted.path())
        .map_err(|source| ProviderFailure {
            action: "read the free space of the ESP",
            path: PathBuf::from(esp),
            source,
        })?;
    let reused: u64 = REUSED_ON_THE_ESP
        .iter()
        .map(|dir| ports.sizes.tree_size(&mounted.path().join(dir)))
        .sum();
    ports.checkpoint()?;
    drop(mounted);

    let needed = GENERATIONS * generation + MARGIN;
    let free = available.saturating_add(reused);
    if free >= needed {
        return Ok(());
    }
    Err(Error::SmallEsp {
        esp: esp.to_owned(),
        free,
        needed,
        generation,
    })
}

fn create_partition(
    ports: &mut Ports,
    disk: &str,
    system: &str,
    luks_label: &str,
) -> Result<(), Error> {
    let needed_space = closure_size(ports, system)? + STORE_MARGIN;
    let start = last_number(
        ports,
        &Invocation::new("sgdisk", &["--first-aligned-in-largest", disk]),
    )?;
    let end = last_number(
        ports,
        &Invocation::new("sgdisk", &["--end-of-largest", disk]),
    )?;
    let sector = last_number(ports, &Invocation::new("blockdev", &["--getss", disk]))?;
    let largest = if end >= start {
        (end - start + 1).saturating_mul(sector)
    } else {
        0
    };
    if start >= end || largest < needed_space {
        return Err(Error::SmallDisk {
            disk: disk.to_owned(),
            free: largest,
            needed: needed_space,
        });
    }

    let printed = succeed(ports, &Invocation::new("sgdisk", &["--print", disk]))?;
    let number = printed
        .stdout
        .lines()
        .rev()
        .find_map(|line| line.split_whitespace().next()?.parse::<u32>().ok())
        .unwrap_or_default()
        + 1;
    succeed(
        ports,
        &Invocation::new(
            "sgdisk",
            &[
                &format!("--new={number}:{start}:{end}"),
                &format!("--change-name={number}:{luks_label}"),
                &format!("--typecode={number}:{LUKS_TYPE_CODE}"),
                disk,
            ],
        ),
    )?;
    ports.say(&format!(
        "Created partition {number} of {disk}, {} MiB, for NixOS.",
        largest / MIB
    ));
    Ok(())
}

fn closure_size(ports: &Ports, system: &str) -> Result<u64, Error> {
    let requisites = succeed(
        ports,
        &Invocation::new("nix-store", &["--query", "--requisites", system]),
    )?;
    let paths: Vec<&str> = requisites.stdout.split_whitespace().collect();
    let args: Vec<&str> = ["--query", "--size"].into_iter().chain(paths).collect();
    let sizes = succeed(ports, &Invocation::new("nix-store", &args))?;
    Ok(sizes
        .stdout
        .split_whitespace()
        .filter_map(|size| size.parse::<u64>().ok())
        .sum())
}

fn last_number(ports: &Ports, invocation: &Invocation) -> Result<u64, Error> {
    let answer = succeed(ports, invocation)?;
    answer
        .stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .and_then(|line| line.trim().parse().ok())
        .ok_or_else(|| Error::NotANumber {
            command: invocation.command_line(),
            printed: answer.stdout.trim().to_owned(),
        })
}

fn succeed(ports: &Ports, invocation: &Invocation) -> Result<Answer, Error> {
    let ran = ports.commands.run(invocation);
    ports.checkpoint()?;
    let command = || invocation.command_line();
    match ran {
        Ok(answer) if answer.succeeded() => Ok(answer),
        Ok(answer) => Err(Error::CommandFailed {
            command: command(),
            complaint: answer.stderr.trim().to_owned(),
        }),
        Err(source) => Err(Error::CommandNotRun {
            command: command(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use forge_kit::interrupt::Flag;
    use forge_kit::{Answer, Output, report};
    use forge_testkit::{FakeMachine, Typed};

    use super::*;

    const MIB: u64 = 1024 * 1024;
    const LSBLK: &str = "lsblk -J -l -p -o NAME,TYPE,PKNAME,PARTN,PARTTYPE,PARTLABEL /dev/vdb";
    const ESP_TYPE: &str = "C12A7328-F81F-11D2-BA4B-00A0C93EC93B";
    const LUKS_TYPE: &str = "ca7d7ccb-63ed-4c53-861c-1742536059cc";
    const BASIC_DATA: &str = "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";
    const ESP_MOUNT: &str = "/run/esp";
    const BOOT_MANAGER: &str = "/run/esp/EFI/Microsoft/Boot/bootmgfw.efi";
    const LUKS: &str = "/dev/disk/by-partlabel/disk-main-luks";
    const ESP: &str = "/dev/disk/by-partlabel/disk-main-ESP";
    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    const CREATE: &str =
        "sgdisk --new=4:1050624:25163742 --change-name=4:disk-main-luks --typecode=4:8309 /dev/vdb";

    fn row(number: u32, part_type: &str, label: &str) -> String {
        format!(
            r#"{{"name":"/dev/vdb{number}","type":"part","pkname":"/dev/vdb","partn":{number},"parttype":"{part_type}","partlabel":"{label}"}}"#
        )
    }

    fn lsblk(rows: &[String]) -> String {
        let disk = r#"{"name":"/dev/vdb","type":"disk","pkname":null,"partn":null,"parttype":null,"partlabel":null}"#;
        let rows = std::iter::once(disk.to_owned())
            .chain(rows.iter().cloned())
            .collect::<Vec<_>>()
            .join(",");
        format!(r#"{{"blockdevices": [{rows}]}}"#)
    }

    fn windows_rows() -> Vec<String> {
        vec![
            row(1, ESP_TYPE, "EFI system partition"),
            row(
                2,
                "e3c9e316-0b5c-4db8-817d-f92df00215ae",
                "Microsoft reserved partition",
            ),
            row(3, BASIC_DATA, "Basic data partition"),
        ]
    }

    fn windows() -> FakeMachine {
        let mut created = windows_rows();
        created.push(row(4, LUKS_TYPE, "disk-main-luks"));
        FakeMachine::new()
            .otherwise(Answer::ok(""))
            .block_device("/dev/vdb")
            .block_device("/dev/vdb1")
            .symlink("/dev/disk/by-id/windows", "/dev/vdb")
            .symlink(LUKS, "/dev/vdb4")
            .symlink(ESP, "/dev/vdb1")
            .file("/nix/store/system/kernel", "")
            .file("/nix/store/system/initrd", "")
            .sized("/nix/store/system/kernel", 20 * MIB)
            .sized("/nix/store/system/initrd", 30 * MIB)
            .mountable("/dev/vdb1", ESP_MOUNT)
            .file(BOOT_MANAGER, "")
            .free_space(ESP_MOUNT, 400 * MIB)
            .answers(
                LSBLK,
                [windows_rows(), created].map(|rows| Answer::ok(&lsblk(&rows))),
            )
            .answer(
                "nix-store --query --requisites /nix/store/system",
                Answer::ok("/nix/store/a\n/nix/store/b\n"),
            )
            .answer(
                "nix-store --query --size /nix/store/a /nix/store/b",
                Answer::ok("1048576\n2097152\n"),
            )
            .answer(
                "sgdisk --first-aligned-in-largest /dev/vdb",
                Answer::ok("Warning: a note\n1050624\n"),
            )
            .answer("sgdisk --end-of-largest /dev/vdb", Answer::ok("25163742\n"))
            .answer("blockdev --getss /dev/vdb", Answer::ok("512\n"))
            .answer(
                "sgdisk --print /dev/vdb",
                Answer::ok(
                    "Disk /dev/vdb: 25165824 sectors, 12.0 GiB\nNumber  Start (sector)    End (sector)  Size       Code  Name\n   1            2048          206847   100.0 MiB   EF00  EFI system partition\n   2          206848          239615   16.0 MiB    0C01  Microsoft reserved partition\n   3          239616         1050623   396.0 MiB   0700  Basic data partition\n",
                ),
            )
    }

    fn raising(flag: &Flag, command: &str, signal: i32) -> FakeMachine {
        let flag = flag.clone();
        windows().on(command, move |_, _| flag.raise(signal))
    }

    trait Wrote {
        fn wrote(&self) -> bool;
    }

    impl Wrote for FakeMachine {
        fn wrote(&self) -> bool {
            [
                "sgdisk --new",
                "sgdisk --change-name",
                "wipefs",
                "/nix/store/disko",
            ]
            .iter()
            .any(|command| !self.ran_starting(command).is_empty())
        }
    }

    fn settings() -> BesideWindowsSettings {
        BesideWindowsSettings {
            format_mount: "/nix/store/disko".to_owned(),
            esp_device: PathBuf::from(ESP),
            luks_device: PathBuf::from(LUKS),
        }
    }

    fn installed(windows: &FakeMachine, disk: &str) -> (u8, String) {
        installed_until(windows, disk, &Flag::default())
    }

    fn installed_until(windows: &FakeMachine, disk: &str, interrupt: &Flag) -> (u8, String) {
        let mut terminal = Typed::new(&[]).stopped_by(interrupt);
        let mut ports = Ports {
            commands: windows,
            files: windows,
            storage: windows,
            mounts: windows,
            sizes: windows,
            terminal: &mut terminal,
        };
        let done = install(&settings(), disk, "/nix/store/system", &mut ports);
        let mut reported = Vec::new();
        let code = done
            .unwrap_or_else(|error| report("forge dual-boot", &error, &mut reported))
            .code();
        for invocation in windows.calls.borrow().iter() {
            if invocation.program == "/nix/store/disko" {
                assert_eq!(invocation.output, Output::Attached);
            }
            if invocation.program == "udevadm" {
                assert_eq!(invocation.timeout, Some(Duration::from_secs(150)));
            }
        }
        (code, terminal.said + &String::from_utf8(reported).unwrap())
    }

    fn refused(windows: &FakeMachine) -> String {
        let (code, out) = installed(windows, "/dev/vdb");
        assert_eq!(code, 1, "{out}");
        assert!(!windows.wrote(), "{:?}", windows.ran());
        out
    }

    #[test]
    fn a_command_that_cannot_run_is_named_with_its_cause() {
        let windows = windows().missing("sgdisk --first-aligned-in-largest /dev/vdb", "sgdisk");

        assert!(refused(&windows).ends_with(
            "forge dual-boot: sgdisk --first-aligned-in-largest /dev/vdb failed: cannot run sgdisk: No such file or directory (os error 2)\n"
        ));
    }

    #[test]
    fn the_usage_names_the_esp_label_only_when_it_is_known() {
        assert!(
            usage(Some("disk-main-ESP"))
                .starts_with("Usage: forge dual-boot install-beside-windows DISK SYSTEM\n")
        );
        assert!(
            usage(Some("disk-main-ESP"))
                .contains("only the GPT name of the ESP changes,\nto disk-main-ESP, so")
        );
        assert!(usage(None).contains("only the GPT name of the ESP changes,\nso the installed"));
    }

    #[test]
    fn a_partition_given_as_the_disk_is_refused() {
        let windows = windows().answer(
            "lsblk -J -l -p -o NAME,TYPE,PKNAME,PARTN,PARTTYPE,PARTLABEL /dev/vdb1",
            Answer::ok(&format!(
                r#"{{"blockdevices": [{}]}}"#,
                row(1, ESP_TYPE, "EFI system partition")
            )),
        );

        let (code, out) = installed(&windows, "/dev/vdb1");

        assert_eq!(code, 1);
        assert_eq!(
            out,
            "\nforge dual-boot: /dev/vdb1 is a partition of /dev/vdb: name the whole disk that holds Windows.\n"
        );
        assert!(!windows.wrote(), "{:?}", windows.ran());
        assert!(!windows.ran().iter().any(|line| line.starts_with("mount")));
    }

    #[test]
    fn a_label_that_points_to_another_disk_stops_before_the_wipe() {
        let windows = windows().symlink(ESP, "/dev/vdc1");

        let (code, out) = installed(&windows, "/dev/vdb");

        assert_eq!(code, 1);
        assert!(
            out.ends_with("\nforge dual-boot: /dev/disk/by-partlabel/disk-main-ESP points to /dev/vdc1, not a partition of /dev/vdb: remove the old forge labels on the other disk, then run again.\n"),
            "{out}"
        );
        assert!(
            !windows
                .ran()
                .iter()
                .any(|line| line.starts_with("wipefs") || line == "/nix/store/disko")
        );
    }

    #[test]
    fn an_interrupt_during_the_esp_inspection_unmounts_it_and_exits_130() {
        let flag = Flag::default();
        let windows = raising(&flag, "mount -o ro /dev/vdb1", SIGINT);

        let (code, _) = installed_until(&windows, "/dev/vdb", &flag);

        assert_eq!(code, 130);
        assert_eq!(
            windows.ran(),
            [LSBLK, "mount -o ro /dev/vdb1", "umount /run/esp"]
        );
    }

    #[test]
    fn a_stop_request_before_the_wipe_exits_143_without_wiping() {
        let flag = Flag::default();
        let windows = raising(&flag, "partprobe /dev/vdb", SIGTERM);

        let (code, _) = installed_until(&windows, "/dev/vdb", &flag);

        assert_eq!(code, 143);
        assert_eq!(
            windows.ran().last().map(String::as_str),
            Some("partprobe /dev/vdb")
        );
    }

    #[test]
    fn a_disk_that_is_not_a_block_device_or_a_system_that_is_not_nixos_is_refused() {
        let windows = windows();
        let (code, out) = installed(&windows, "/dev/vdz");
        assert_eq!(code, 1);
        assert_eq!(out, "\nforge dual-boot: /dev/vdz is not a block device.\n");

        let windows = windows.without("/nix/store/system/initrd");
        assert_eq!(
            refused(&windows),
            "\nforge dual-boot: /nix/store/system is not a NixOS system.\n"
        );
    }

    #[test]
    fn a_disk_without_an_esp_is_refused() {
        let windows = windows().answer(LSBLK, Answer::ok(&lsblk(&[row(1, BASIC_DATA, "data")])));

        assert_eq!(
            refused(&windows),
            "\nforge dual-boot: /dev/vdb has no EFI system partition, so no Windows to install beside. Install on a whole disk instead, or check the disk name.\n"
        );
    }

    #[test]
    fn a_disk_with_two_esps_is_refused() {
        let mut rows = windows_rows();
        rows.push(row(4, &ESP_TYPE.to_lowercase(), "second"));
        let windows = windows().answer(LSBLK, Answer::ok(&lsblk(&rows)));

        assert_eq!(
            refused(&windows),
            "\nforge dual-boot: /dev/vdb has 2 EFI system partitions (/dev/vdb1 /dev/vdb4): keep one, then run again.\n"
        );
    }

    #[test]
    fn an_esp_without_the_windows_boot_manager_is_refused_and_unmounted() {
        let windows = windows().without(BOOT_MANAGER);

        assert_eq!(
            refused(&windows),
            "\nforge dual-boot: the ESP /dev/vdb1 holds no EFI/Microsoft/Boot/bootmgfw.efi: Windows is not installed on /dev/vdb.\n"
        );
        assert_eq!(
            windows.ran(),
            [LSBLK, "mount -o ro /dev/vdb1", "umount /run/esp"]
        );
    }

    #[test]
    fn an_esp_too_small_for_three_generations_is_refused() {
        let windows = windows().free_space(ESP_MOUNT, 100 * MIB);

        assert_eq!(
            refused(&windows),
            "\nforge dual-boot: the ESP /dev/vdb1 has 100 MiB free, and this system needs 182 MiB to keep 3 generations (50 MiB each).
Grow the ESP to 1 GiB first: shrink the Windows partition in Windows Disk Management, then move it and grow the ESP with GParted from a live USB.
Otherwise install NixOS on its own disk, which gets its own ESP.\n"
        );
    }

    #[test]
    fn a_disk_with_too_little_free_space_is_refused() {
        let windows = windows().answer("sgdisk --end-of-largest /dev/vdb", Answer::ok("1060000\n"));

        assert_eq!(
            refused(&windows),
            "\nforge dual-boot: /dev/vdb has 4 MiB of free space in one block, and NixOS needs at least 1027 MiB.
Shrink the Windows partition in Windows Disk Management (Shrink Volume), then run again.\n"
        );
    }

    #[test]
    fn reuses_the_partition_of_a_previous_install() {
        let mut rows = windows_rows();
        rows[0] = row(1, ESP_TYPE, "disk-main-ESP");
        rows.push(row(4, LUKS_TYPE, "disk-main-luks"));
        let windows = windows()
            .free_space(ESP_MOUNT, 150 * MIB)
            .sized("/run/esp/EFI/nixos", 40 * MIB)
            .answer(LSBLK, Answer::ok(&lsblk(&rows)));

        let (code, out) = installed(&windows, "/dev/vdb");

        assert_eq!(code, 0, "{out}");
        assert_eq!(
            out,
            "Reusing /dev/vdb4, the NixOS partition of a previous install: its content is erased.\n"
        );
        assert_eq!(
            windows.ran(),
            [
                LSBLK,
                "mount -o ro /dev/vdb1",
                "umount /run/esp",
                "partprobe /dev/vdb",
                "udevadm settle",
                LSBLK,
                "wipefs -a /dev/disk/by-partlabel/disk-main-luks",
                "/nix/store/disko",
            ]
        );
    }

    #[test]
    fn creates_a_partition_in_the_largest_free_block_and_names_the_esp() {
        let windows = windows();

        let (code, out) = installed(&windows, "/dev/disk/by-id/windows");

        assert_eq!(code, 0, "{out}");
        assert_eq!(
            out,
            "Created partition 4 of /dev/vdb, 11773 MiB, for NixOS.\nNamed the ESP /dev/vdb1 disk-main-ESP in the partition table.\n"
        );
        let ran = windows.ran();
        let position = |command: &str| ran.iter().position(|line| line == command);
        let created = position(CREATE).unwrap();
        let named = position("sgdisk --change-name=1:disk-main-ESP /dev/vdb").unwrap();
        let wiped = position("wipefs -a /dev/disk/by-partlabel/disk-main-luks").unwrap();
        assert!(created < named && named < wiped);
        assert_eq!(ran.last().map(String::as_str), Some("/nix/store/disko"));
    }

    #[test]
    fn labels_the_kernel_does_not_show_yet_stop_before_the_wipe() {
        let windows = windows().without(LUKS);

        let (code, out) = installed(&windows, "/dev/vdb");

        assert_eq!(code, 1);
        assert!(out.ends_with("\nforge dual-boot: the kernel does not show the new partition labels yet: reboot the installer and run again.\n"));
        assert!(!windows.ran().iter().any(|line| line.starts_with("wipefs")));
    }

    #[test]
    fn a_format_mount_that_cannot_start_says_why() {
        let windows = windows().missing("/nix/store/disko", "/nix/store/disko");

        let (code, out) = installed(&windows, "/dev/vdb");

        assert_eq!(code, 1);
        assert!(
            out.ends_with(
                "\nforge dual-boot: /nix/store/disko failed: cannot run /nix/store/disko: No such file or directory (os error 2)\n"
            ),
            "{out}"
        );
    }

    #[test]
    fn the_exit_code_of_the_format_mount_is_returned() {
        let windows = windows().answer("/nix/store/disko", Answer::exited(3));

        let (code, _) = installed(&windows, "/dev/vdb");

        assert_eq!(code, 3);
    }
}
