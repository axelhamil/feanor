# feanor

`feanor` is the command line of your flake. It is on every host, and in the flake as `nix run .#feanor -- <command>`. Its built-in commands are written in Rust, in the Cargo workspace `crates/`; the commands your fork adds are any programs you list, in any language, without rebuilding `feanor`.

## Built-in commands

| Command | What it does |
|---|---|
| `feanor agent [NAME \| --list]` | opens the AI agent `NAME`, the default one without it, in the checkout of the host's `update.flake`, and becomes it, so its exit code is the agent's; `--list` prints the installed ones as `<name>: <title>`, the default marked. It reads `FEANOR_AGENT_CONFIG`, set only on a host with `agents`, refuses to run as root, and exits 2 on a name that is not installed ([AI agents](agents.md)) |
| `feanor auto-upgrade` | what the `auto-upgrade` service runs: fetches `deploy/<host>` from the host's sources, checks it (signature, history, the generation that did not start) and applies it with `nixos-rebuild`, then writes `/var/lib/auto-upgrade/state.json` and a row of `history.tsv` and prints `<outcome>: <message>` ([updates](../explanation/updates.md#a-machine-upgrades-on-its-own)). It reads the host's settings from `FEANOR_AUTO_UPGRADE_CONFIG`, set only on a host with `auto-upgrade`, and exits 1 only when the outcome is `failed` |
| `feanor check-docs [ROOT]` | checks the docs of the flake at `ROOT` (the current directory by default), as the `docs` check does: every relative link and `#anchor` of `README.md` and `docs/` resolves, every page of `docs/` is in `docs/README.md`, no page outside `docs/maintenance/` names upstream's examples or repository, and every app, feature, hardware module and profile has a heading or first table cell naming it in backticks. Violations listed in `tooling/docs/pending.txt` pass; a listed one that no longer fails is an error |
| `feanor doctor [--all \| --history]` | checks how the machine is doing, then runs the doctor checks of the commands your fork adds ([doctor](../how-to/doctor.md)). `--all` lists every file the next boot erases, `--history` prints the last 10 runs of `auto-upgrade` instead of the checks. It reads the host's settings from `FEANOR_DOCTOR_CONFIG`, which the wrapper of each system sets, else `/etc/feanor/doctor.json`, and exits 1 when a check fails |
| `feanor dual-boot sync` | what the boot loader hooks and the `dual-boot` service run: copies the Windows boot manager of another ESP next to NixOS so the menu shows Windows, and keeps the `Windows Boot Manager` firmware entry in place, recreating it when deleted. It always exits 0 so a boot loader install never fails on it. It reads the ESP mount from `FEANOR_DUAL_BOOT_CONFIG` ([dual-boot](../how-to/dual-boot.md)) |
| `feanor dual-boot install-beside-windows DISK SYSTEM` | what `feanor install --beside-windows` runs on the installer: checks the ESP of `DISK`, creates or reuses the NixOS LUKS partition beside Windows without touching its partitions, then formats and mounts it for `SYSTEM`. It exits 2 on a usage error, 1 when it refuses, with a message prefixed `feanor dual-boot: `, and 130 on an interrupt or 143 on a stop request, after unmounting what it mounted. It reads the mount, ESP device and LUKS device from `FEANOR_BESIDE_WINDOWS_CONFIG` ([dual-boot](../how-to/dual-boot.md)) |
| `feanor enroll fido2 [DEVICE]` | enrolls a FIDO2 security key on the LUKS volume `DEVICE`, the disk of the host's `disk` feature by default, with `systemd-cryptenroll --fido2-device=auto`; the passphrase stays as a fallback ([fido2](../how-to/fido2.md#unlock-the-disk-with-the-key)). It reads the disk from `FEANOR_ENROLL_CONFIG` |
| `feanor enroll tpm2` | what the `tpm2-enroll` service runs at boot on a host with `disk` and `secure-boot`: once Secure Boot is enforced, it enrolls a TPM2 token bound to it with the volume key the initrd left in the keyring, then drops that key ([install](../tutorials/install.md#step-6-check-the-tpm2-unlocks-the-disk)). It refuses to run outside the service |
| `feanor install` | the installer ISO's assistant, started on its first console: picks the disk, asks the passphrase and the passwords, partitions with the host's disko layout and installs the prebuilt system; `--disk`, `--passphrase-file`, `--password-file USER=FILE`, `--beside-windows`, `--yes` and `--no-reboot` script it ([install](../tutorials/install.md#step-4-run-the-installer)) |
| `feanor setup` | the guided ISO's assistant: asks the language, keyboard, network, time zone, account, desktop, options, disk and passphrase on a full screen, writes the machine repository, evaluates the system from it, and only then erases the disk and installs. It takes no argument and reads `FEANOR_SETUP_CONFIG` ([below](#the-settings-of-the-guided-iso)) |
| `feanor update [ARGS...]` | pulls the checkout in the host's `update.flake` with `git pull --ff-only`, or refetches its flake reference, then runs `nh os switch ARGS...`; every argument, `--help` included, goes to nh ([updates](../explanation/updates.md)). It reads the flake from `FEANOR_UPDATE_FLAKE`, set on a host with `update.flake` |
| `feanor init` | what `nix run .#init` runs: makes a fresh fork yours, writing its host and person from the examples, a deploy signing key, and removing the examples; `--yes` and the options of `--help` script it ([README](../../README.md#quick-start)) |
| `feanor upstream [--yes] [SOURCE]` | what `nix run .#upstream` runs: shows what upstream changed since your last merge, then merges its latest release into a branch of `origin` and opens its PR ([updates](../explanation/updates.md#your-fork-follows-upstream)) |
| `feanor help`, `feanor --help` | lists the built-in commands, then the commands found on the machine with their summary |

In `check-docs`, a root-relative link (`/README.md`) resolves from the repository root, and a fragment on a folder link (`../reference/#x`) must be an anchor of that folder's `README.md`.

A built-in command always wins: a `feanor-agent`, `feanor-check-docs`, `feanor-doctor`, `feanor-dual-boot`, `feanor-enroll`, `feanor-init`, `feanor-install`, `feanor-setup`, `feanor-update`, `feanor-upstream` or `feanor-auto-upgrade` program is never run.

## The settings of the guided ISO

`feanor setup` reads one JSON file, named by `FEANOR_SETUP_CONFIG`, and refuses to start without it. A key it does not know is an error.

| Key | Value |
|---|---|
| `source` | the sources the ISO carries, without `.git`; the machine repository is a copy of them |
| `upstream` | the git URL of the `upstream` remote of the machine repository |
| `version` | the version shown at the top of each screen |
| `onlineCheck` | the URL that must answer a `HEAD` request for the machine to count as online, such as the `nix-cache-info` of a binary cache |
| `minimumMemory` | MiB of memory under which it refuses to start |
| `minimumMemoryBesideWindows` | MiB of memory an install beside Windows needs: the system is built in the live system before the disk changes, since its size decides the partition |
| `hosts` | the hosts of `source` it can install, each `{ "name", "users", "locale", "keymap", "dualBoot" }`: `users` are the accounts whose password is asked, `dualBoot` says whether it imports `dual-boot`. The shipped examples are left out; when nothing else is listed, the step that lists the hosts is skipped |

It runs as root, through `sudo` when needed, and works in `/run/feanor-setup`: `repository/`, and `install.log`, the whole output of the last install. On the installed system the repository is where `update.flake` of the host points, `~/feanor` of its first user when that is not a path. No password is ever in it, in the log, in the arguments of a command or in the Nix store.

An install that stops keeps the answers and asks the passwords again. When the disk is already formatted, it starts again without erasing it and without asking anything.

## Commands a fork adds

`feanor <name> [args...]` runs the first executable `feanor-<name>` found in the directories of `FEANOR_COMMANDS_PATH` (separated by `:`), then of `PATH`, as git and cargo do. The arguments pass through untouched, and `feanor` exits with the command's exit code.

On a host, list the packages that hold such programs in `feanor.commands`, in the host or in any module of your fork:

```nix
{ pkgs, ... }:
{
  feanor.commands = [
    (pkgs.writeShellApplication {
      name = "feanor-hello";
      text = ''
        if [ "''${1:-}" = --feanor-describe ]; then
          echo '{"contract":1,"name":"hello","summary":"Greets whoever is named"}'
          exit 0
        fi
        echo "hello $*"
      '';
    })
  ];
}
```

`feanor` is then installed wrapped so that `FEANOR_COMMANDS_PATH` starts with the `bin` of every package of the list; `feanor hello world` prints `hello world`. The wrapper also puts the tools of the built-in commands (coreutils, util-linux, git, systemd, nh, nix, nvd and openssh where `update` and `auto-upgrade` need them, keyutils and cryptsetup where `enroll tpm2` does, efibootmgr and util-linux where `dual-boot sync` needs them) before `PATH` and sets `FEANOR_DOCTOR_CONFIG`, `FEANOR_DUAL_BOOT_CONFIG`, `FEANOR_ENROLL_CONFIG`, `FEANOR_UPDATE_FLAKE` and `FEANOR_AUTO_UPGRADE_CONFIG` to the host's settings, so a command a fork adds inherits both. `feanor install --beside-windows` runs the target's own `feanor`, built with its `FEANOR_BESIDE_WINDOWS_CONFIG`.

## The command contract

A command follows contract `1`, the only version this `feanor` speaks:

- `feanor-<name> --feanor-describe` prints one JSON object on stdout and exits 0: `{"contract":1,"name":"<name>","summary":"<one line>"}`. `feanor` runs it before every call and for `feanor --help`, which shows the summary. The object may add `"doctor":true` to offer doctor checks.
- `feanor` sets `FEANOR_CONTRACT=1` in the command's environment, for the describe call and the real one.
- A command whose description declares another `contract` is refused before it runs, with a message naming its version and the one `feanor` speaks. A description that fails or is not that JSON object refuses the command the same way.
- An unknown name fails with exit code 1 and names the command and where it was looked for.

A new contract version comes with a new `feanor` release and its notes; a command checks `FEANOR_CONTRACT` to support several.

## The doctor checks of a command

`feanor doctor`, after its own checks, looks for commands as `feanor <name>` does, sorted by name, the first one of each name only, built-ins left out. It describes each one and calls those whose description has `"doctor":true`:

- `feanor-<name> --feanor-doctor` runs with `FEANOR_CONTRACT=1` and `FEANOR_DOCTOR_ROOT` set to `1` when `feanor doctor` runs as root, `0` otherwise.
- It prints one JSON object per line on stdout: `{"status":"OK","check":"<name>","detail":"<one line>","hint":"<what to do>"}`. `status` is `OK`, `WARN`, `FAIL` or `SKIP`, `check` has 1 to 14 characters, and `hint` is optional. Each line is reported and counted like a built-in check.
- It is stopped, with every process it started, after 30 seconds.
- A command that exits non-zero, prints nothing or prints a line that is not such an object gets one more line, `FAIL` named `feanor-<name>`, saying why; the valid lines it printed before it are kept. A command stopped at 30 seconds, or that prints more than 1 MiB on stdout or stderr, gets that `FAIL` line alone.
- A command whose description fails is left out.
