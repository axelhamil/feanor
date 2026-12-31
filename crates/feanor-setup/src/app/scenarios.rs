use feanor_kit::{Answer, Exit};
use feanor_testkit::Expect;

use crate::app::fake::{BESIDE, DOWNLOAD, ERASE, EVALUATION, Guided, evaluated, machine};
use crate::domain::event::NameRefusal;
use crate::domain::order::CarriedHost;
use crate::domain::view::Block;
use crate::error::Error;

const IN_FRENCH: &str = "↓↓\n\n\n";
const BOB: &str = "Bob Martin\nbob\npass word\npass word\n\n";
const TERMINAL_WITHOUT_OPTIONS: &str = "\n\n";
const DISK: &str = "\nopen sesame\nopen sesame\n";
const CONFIRMED: &str = "vda\n";

fn answers() -> String {
    [IN_FRENCH, BOB, TERMINAL_WITHOUT_OPTIONS, DISK].concat()
}

fn answers_with(desktop_and_options: &str) -> String {
    [IN_FRENCH, BOB, desktop_and_options, DISK, CONFIRMED].concat()
}

fn forge() -> CarriedHost {
    CarriedHost {
        name: "forge".to_owned(),
        users: vec!["bob".to_owned()],
        locale: "en_US.UTF-8".to_owned(),
        keymap: "us".to_owned(),
        dual_boot: false,
    }
}

#[test]
fn a_new_machine_is_written_then_checked_then_installed_from_the_answers() {
    let guided = Guided::on(machine());

    let exit = guided.run(&(answers() + CONFIRMED + "\n")).unwrap();

    assert_eq!(exit, Exit::Success);
    let written = guided.written.borrow()[0].clone();
    assert_eq!(
        [
            &written.host,
            &written.login,
            &written.full_name,
            &written.time_zone,
            &written.locale,
            &written.keymap,
            &written.checkout,
        ],
        [
            "feanor",
            "bob",
            "Bob Martin",
            "Europe/Paris",
            "fr_FR.UTF-8",
            "fr",
            "/home/bob/feanor",
        ]
    );
    assert!(
        written
            .on
            .contains(&"feanor.apps.terminal-session".to_owned())
    );
    assert!(
        written
            .off
            .contains(&"feanor.features.wipe-home".to_owned())
    );

    let places = [
        "loadkeys fr",
        "git -C /run/feanor-setup/repository remote add upstream https://example.org/feanor.git",
        EVALUATION,
        ERASE,
        "store-password bob",
        DOWNLOAD,
        "nixos-install --system /nix/store/system",
        "chown -R 1000:100 /mnt/home/bob/feanor",
        "release",
        "systemctl reboot",
    ]
    .map(|step| match step {
        "release" => guided.machine.ran().len() - 2,
        step => guided.place_of(step),
    });
    assert!(
        places.is_sorted(),
        "{places:?}: {:#?}",
        guided.machine.ran()
    );
}

#[test]
fn nothing_is_erased_before_the_name_of_the_disk_is_typed() {
    let guided = Guided::on(machine());

    let _ = guided.run(&(answers() + "\nvdb\n"));

    assert_eq!(
        guided.last().message,
        "Le nom du disque ne correspond pas, rien n'a été modifié."
    );
    assert_eq!(guided.machine.ran_starting("erase"), Vec::<String>::new());
    assert!(guided.written.borrow().is_empty());
}

#[test]
fn going_back_keeps_the_answers() {
    let guided = Guided::on(machine());

    let _ = guided.run(&([IN_FRENCH, BOB].concat() + "←"));

    assert_eq!(
        guided.values(),
        ["Bob Martin", "bob", "*********", "*********", "feanor"]
    );
}

#[test]
fn a_line_of_the_summary_is_changed_without_going_through_the_other_steps() {
    let guided = Guided::on(machine());

    let to_the_desktop = "↑↑↑\n";
    let _ = guided.run(&(answers() + to_the_desktop + "↓\n" + CONFIRMED));

    let written = guided.written.borrow()[0].clone();
    assert!(written.on.contains(&"feanor.apps.hyprland".to_owned()));
    assert_eq!(written.login, "bob");
}

#[test]
fn gnome_brings_its_own_login_screen_and_the_others_keep_greetd() {
    let greeter = "feanor.features.greetd".to_owned();
    for (desktop, app, has_greeter) in [
        ("↓↓\n\n", "feanor.apps.plasma", true),
        ("↓↓↓\n\n", "feanor.apps.gnome", false),
    ] {
        let guided = Guided::on(machine());
        let _ = guided.run(&answers_with(desktop));

        let written = guided.written.borrow()[0].clone();
        assert!(written.on.contains(&app.to_owned()));
        assert_eq!(written.on.contains(&greeter), has_greeter);
        assert_eq!(written.off.contains(&greeter), !has_greeter);
    }
}

#[test]
fn nvidia_is_offered_only_when_the_card_is_found() {
    let offered = |guided: &Guided| {
        let _ = guided.run(&([IN_FRENCH, BOB].concat() + "\n"));
        match guided.last().blocks.first() {
            Some(Block::List { rows, .. }) => rows.iter().any(|row| row.label.contains("NVIDIA")),
            _ => false,
        }
    };
    let card = "/sys/bus/pci/devices/0000:01:00.0";

    assert!(!offered(&Guided::on(machine())));
    assert!(offered(&Guided::on(
        machine()
            .file(format!("{card}/vendor"), "0x10de\n")
            .file(format!("{card}/class"), "0x030000\n")
    )));
}

#[test]
fn the_microcode_follows_the_processor_of_the_machine() {
    let intel = "inputs.nixos-hardware.nixosModules.common-cpu-intel-cpu-only".to_owned();
    let amd = "inputs.nixos-hardware.nixosModules.common-cpu-amd".to_owned();
    for (vendor, on, off) in [
        ("GenuineIntel", vec![&intel], vec![&amd]),
        ("AuthenticAMD", vec![&amd], vec![&intel]),
        ("Unheard", vec![], vec![&intel, &amd]),
    ] {
        let processor = format!("processor\t: 0\nvendor_id\t: {vendor}\n");
        let guided = Guided::on(machine().file("/proc/cpuinfo", processor));

        let _ = guided.run(&answers_with(TERMINAL_WITHOUT_OPTIONS));

        let written = guided.written.borrow()[0].clone();
        assert!(on.iter().all(|import| written.on.contains(import)));
        assert!(off.iter().all(|import| written.off.contains(import)));
    }
}

#[test]
fn a_checkout_outside_the_folders_kept_for_it_falls_back_to_the_home() {
    for checkout in [
        "/",
        "/etc/nixos",
        "/home/bob",
        "/home/bob/",
        "/home/bob/../../nix",
        "/home/alice/nixos",
        "/nix",
        "/nix/store",
        "/nix/var/nix",
        "/persist/.",
        "github:bob/nixos",
    ] {
        let guided = Guided::on(
            machine().answer(Expect::starts_with(EVALUATION), evaluated(checkout, false)),
        );

        guided.run(&(answers() + CONFIRMED + "\n")).unwrap();

        assert_eq!(
            guided.machine.ran_starting("rm"),
            ["rm -rf -- /mnt/home/bob/feanor"],
            "{checkout}"
        );
    }
}

#[test]
fn a_name_the_repository_refuses_is_asked_again() {
    let mut guided = Guided::on(machine());
    guided.taken = Some(NameRefusal::HostTaken);

    let _ = guided.run(&[IN_FRENCH, BOB].concat());

    assert_eq!(guided.last().title, "Vous et la machine");
    assert_eq!(
        guided.last().message,
        "Ce dépôt a déjà une machine de ce nom."
    );
}

#[test]
fn a_wrong_configuration_stops_before_the_disk_and_keeps_all_but_the_secrets() {
    let refused = Answer::failed("error: a package is missing");
    let guided = Guided::on(machine().answer(Expect::starts_with(EVALUATION), refused));

    let _ = guided.run(&(answers() + CONFIRMED + "\n"));

    assert_eq!(guided.machine.ran_starting("erase"), Vec::<String>::new());
    let stopped = guided.seen.borrow().iter().any(|view| {
        view.title == "L'installation s'est arrêtée"
            && format!("{:?}", view.blocks).contains("a package is missing")
    });
    assert!(stopped);
    assert_eq!(guided.values(), ["Bob Martin", "bob", "", "", "feanor"]);
}

#[test]
fn a_failed_build_starts_again_without_erasing_the_disk_twice() {
    let guided = Guided::on(machine().answers(
        Expect::starts_with(DOWNLOAD),
        [Answer::failed("error: no space"), Answer::ok("")],
    ));

    let exit = guided.run(&(answers() + CONFIRMED + "\n\n")).unwrap();

    assert_eq!(exit, Exit::Success);
    assert_eq!(guided.machine.ran_starting("erase"), [ERASE]);
    assert_eq!(guided.machine.ran_starting(DOWNLOAD).len(), 2);
    assert_eq!(guided.machine.ran_starting("store-password").len(), 1);
}

#[test]
fn a_host_of_the_fork_asks_only_for_the_network_the_disk_and_the_passwords() {
    let offline_then_online = [Answer::failed(""), Answer::ok("")];
    let mut guided = Guided::on(
        machine()
            .answers(Expect::starts_with("curl"), offline_then_online)
            .answer(
                Expect::starts_with("nmcli --terse"),
                Answer::ok("Home:80:WPA2\n"),
            )
            .answer(
                Expect::starts_with(EVALUATION),
                evaluated("/home/bob/nixos", true),
            ),
    );
    guided.hosts = vec![
        CarriedHost {
            name: "example".to_owned(),
            ..forge()
        },
        forge(),
    ];

    let keys = "\n\nwifi pass\n\nopen sesame\nopen sesame\npass word\npass word\nvda\n\n";
    guided.run(keys).unwrap();

    assert_eq!(
        guided.titles(),
        [
            "Machine",
            "Network",
            "Disk",
            "Disk passphrase",
            "Passwords",
            "Summary",
            "Install",
            "The machine is ready",
        ]
    );
    assert!(guided.written.borrow().is_empty());
    guided.place_of("chown -R 1000:100 /mnt/persist/home/bob/nixos");
    let kept = "/mnt/persist/etc/NetworkManager/system-connections/feanor-setup.nmconnection";
    assert!(guided.machine.content(kept).is_some());
}

#[test]
fn a_secret_is_never_shown_nor_given_to_a_command_nor_written_elsewhere() {
    let guided = Guided::on(
        machine()
            .answers(
                Expect::starts_with("curl"),
                [Answer::failed(""), Answer::ok("")],
            )
            .answer(
                Expect::starts_with("nmcli --terse"),
                Answer::ok("Home:80:WPA2\n"),
            ),
    );
    let with_wifi = ["↓↓\n\n\nwifi pass\n\n", BOB, TERMINAL_WITHOUT_OPTIONS, DISK].concat();

    guided.run(&(with_wifi + CONFIRMED + "\n")).unwrap();

    let ran = guided.machine.ran().join("\n");
    let changes = guided.machine.changes();
    for secret in ["pass word", "open sesame", "wifi pass"] {
        assert!(!ran.contains(secret), "{secret} is in a command");
        for change in &changes {
            let feanor_testkit::Change::File(path, bytes, mode) = change else {
                continue;
            };
            let holds_it = String::from_utf8_lossy(bytes).contains(secret);
            let is_its_file = secret == "wifi pass"
                && path.ends_with("system-connections/feanor-setup.nmconnection")
                && *mode == 0o600;
            assert!(!holds_it || is_its_file, "{secret} is in {path:?}");
        }
    }
    let screens = format!("{:?}", guided.seen.borrow());
    for secret in ["pass word", "open sesame", "wifi pass"] {
        assert!(!screens.contains(secret), "{secret} is on a screen");
    }
}

#[test]
fn windows_is_kept_and_the_system_is_built_before_its_disk_changes() {
    let guided = Guided::on(machine());

    let _ = guided.run(&answers_with("\n↓ \n"));

    assert_eq!(guided.machine.ran_starting("erase"), Vec::<String>::new());
    assert!(guided.place_of("nix-store --realise /nix/store/system.drv") < guided.place_of(BESIDE));
}

#[test]
fn a_machine_with_too_little_memory_is_refused_before_any_question() {
    let guided = Guided::on(machine().file("/proc/meminfo", "MemTotal: 2048000 kB\n"));

    let refused = guided.run("");

    assert!(matches!(
        refused,
        Err(Error::Memory {
            found: 2000,
            needed: 4000
        })
    ));
    assert!(guided.seen.borrow().is_empty());
}
