import os
import subprocess
import tempfile

state = tempfile.mkdtemp()
disk = os.path.join(state, "disk.qcow2")
network_card = "-device virtio-net-pci,netdev=vlan1 -netdev vde,id=vlan1,sock="

login_password = "azerty mot"
disk_passphrase = "quiz wagram"

subprocess.run([qemu_img, "create", "-f", "qcow2", disk, "20G"], check=True)


def boot(name, *extra):
    vm = create_uefi_machine(name, state, "-m 3072 -smp 3", *disk_drive(disk, 1, boot_first=True), *extra)
    vm.start()
    return vm


def on_azerty(text):
    return text.translate(str.maketrans("aqzwmM", "qawz;:"))


def shows(title, minutes=1):
    installer.wait_until_tty_matches("1", title, timeout=timedelta(minutes=minutes))


def answer(title, *lines):
    shows(title)
    for line in lines:
        installer.send_chars(f"{line}\n")


def answer_until_the_summary(titles, language_row, typed):
    shows(titles["language"], minutes=5)
    for _ in range(language_row):
        installer.send_key("down")
    installer.send_key("ret")
    answer(titles["keyboard"], "")
    answer(titles["zone"], "")
    person = ["Bob Martin", "bob", login_password, login_password, ""]
    answer(titles["you"], *map(typed, person))
    answer(titles["desktop"], "")
    answer(titles["options"], "")
    answer(titles["disk"], "")
    answer(titles["passphrase"], *map(typed, [disk_passphrase, disk_passphrase]))
    shows(titles["summary"])


english = {
    "language": "Language",
    "keyboard": "Keyboard",
    "zone": "Time zone",
    "you": "You and the machine",
    "desktop": "Desktop",
    "options": "Options",
    "disk": "/dev/vda",
    "passphrase": "Disk passphrase",
    "summary": "to install",
}
french = {
    **english,
    "keyboard": "Clavier",
    "zone": "Fuseau horaire",
    "you": "Vous et la machine",
    "desktop": "Bureau",
    "passphrase": "Phrase secr",
    "summary": "pour installer",
}

cache.wait_for_unit("harmonia.socket")
cache.wait_for_unit("dnsmasq.service")

installer = boot("installer", f"-cdrom {iso}", network_card + os.environ["QEMU_VDE_SOCKET_1"])

installer.wait_until_succeeds("nm-online -q -t 5", timeout=timedelta(minutes=5))

with subtest("in English, nothing is written before the summary is confirmed"):
    answer_until_the_summary(english, 0, str)
    installer.screenshot("summary-en")
    installer.succeed("cmp -n $((64 * 1024 * 1024)) /dev/vda /dev/zero")
    installer.send_key("ctrl-c")
    shows("Run feanor setup to start again")

with subtest("in French, on an AZERTY keyboard, the machine is installed from the answers"):
    installer.send_chars("feanor setup\n")
    answer_until_the_summary(french, 2, on_azerty)
    installer.screenshot("summary-fr")
    installer.send_chars(on_azerty("vda") + "\n")
    installer.wait_until_tty_matches(
        "1", "La machine est pr|est arr", timeout=timedelta(minutes=20)
    )
    installer.screenshot("installed")
    print(installer.succeed("grep -v '^copying path' /run/feanor-setup/install.log | tail -n 40"))
    shows("La machine est pr")
    installer.send_key("ret")
    installer.wait_for_shutdown()

machine = boot("machine")
test_passphrase = on_azerty(disk_passphrase)
unlock_disk(machine)
machine.wait_for_unit("multi-user.target")

with subtest("the machine is the one its repository describes"):
    system = machine.succeed("readlink -f /run/current-system").strip()
    assert system == expected_system, f"installed {system}, expected {expected_system}"

with subtest("its user logs in with the password typed at install"):
    machine.wait_until_tty_matches("1", "Nom d'utilisateur", timeout=timedelta(minutes=2))
    machine.send_chars("bob\n")
    machine.wait_until_tty_matches("1", "Password", timeout=timedelta(minutes=1))
    machine.send_chars(on_azerty(login_password) + "\n")
    machine.wait_until_succeeds("su - bob -c 'tmux list-clients -t main | grep -q .'", timeout=timedelta(minutes=2))
    machine.screenshot("machine")

with subtest("the machine repository belongs to its user, with one commit and its upstream"):

    def in_the_repository(command):
        return machine.succeed(f"su - bob -c 'git -C ~/feanor {command}'").strip()

    assert machine.succeed("find /home/bob ! -user bob").strip() == ""
    assert in_the_repository("rev-list --count HEAD") == "1"
    assert in_the_repository("status --porcelain") == ""
    assert in_the_repository("remote get-url upstream") == upstream
