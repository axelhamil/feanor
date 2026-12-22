# Architecture

Not a distro: the forge where you build your own NixOS distro. Fork it, customize everything, and CI tests every machine before it reaches you: build, VM boot, install on a blank disk. This page explains how the flake is put together, and why a host is a short list of imports.

## The forge rule

Upstream ships mechanisms, your fork chooses policy. Ask one question of any setting: could two forks choose it differently without either being wrong?

- **Yes: it is policy.** It lives in a named profile, feature, hardware module or app that a host imports. At most, it sits behind a `mkDefault` you override without `mkForce`.
- **No: it is a mechanism.** Every fork needs it the same way: the checks of every host, impermanence, `forge doctor`, `forge update`. Only mechanisms go in `base`, which every host imports.

Your fork is not bound by that rule. Once `nix run .#init` made it yours, it sets whatever policy it wants.

## Words used here

| Word | Meaning |
|---|---|
| module | a Nix file that adds settings; NixOS merges all modules into one system |
| index | a file that lists others by hand: `modules/default.nix` lists every feature, profile, hardware module and app, `modules/hosts/default.nix` the machines, `modules/users/default.nix` the people |
| `forge` | the argument every host and person receives: the modules of the repository by name, `forge.features.<name>`, `forge.apps.<name>`, `forge.hardware.<name>`, `forge.profiles.<name>`, `forge.users.<name>` |
| generation | one built version of a system; the boot menu lists the recent ones |
| closure | a system and everything it needs from the Nix store |
| impermanence | `/` wiped at every boot, with the state you declare kept in `/persist` ([doctor](../how-to/doctor.md#what-the-next-boot-erases)) |

## Two kinds of module, all listed by hand

**What a machine runs is a plain module.** Open `modules/features/docker/default.nix` and you read a NixOS module, with nothing around it. Open `modules/apps/kitty/home.nix` and you read a home-manager module. One file, `modules/default.nix`, names them all:

```nix
{
  base = [ ./features/base/nix ];
  profiles.desktop = ./features/profiles/desktop;
  features.docker = ./features/docker;
  hardware.audio = ./features/hardware/audio;
  apps.kitty.home = ./apps/kitty/home.nix;
}
```

| Folder | Holds | Line in `modules/default.nix` |
|---|---|---|
| `modules/features/base/<tool>` | a NixOS module, on every host | in the `base` list |
| `modules/features/profiles/<name>` | a NixOS module | `profiles.<name>` |
| `modules/features/<name>` | a NixOS module | `features.<name>` |
| `modules/features/hardware/<name>` | a NixOS module | `hardware.<name>` |
| `modules/apps/<name>` | `system.nix`, a NixOS module, and `home.nix`, a home-manager module, each optional | `apps.<name>.system` and `apps.<name>.home` |

- A module made of several files has a `default.nix` that imports its parts: `disk` imports `rollback.nix`, `snapshots/` and `beside-windows/`. No module imports another folder's, except a profile built on another: `laptop` imports `desktop`, `pi` imports `server`.
- Besides the usual arguments, every module can take `inputs` and `self`, the flake's own. They come from `moduleArgs` (`lib/module-args.nix`), given to each system as `specialArgs` and to home-manager as `extraSpecialArgs`.

A host and a person are plain NixOS modules too, named in `modules/hosts/default.nix` and `modules/users/default.nix`. They also take `forge`, which a module of `modules/features` or `modules/apps` never does: only a host or a person composes.

**What builds the flake is a [flake-parts](https://flake.parts) module.** `flake.nix` imports two of them:

- `modules/flake`, where each `default.nix` imports what its folder holds;
- `modules/checks.nix`, the list of the `check.nix` files that sit next to the modules they test.

A new file needs its line, and a deleted one loses it. The `imports` check stops on a file that nothing imports, and names it. It skips a file whose name starts with `_`, a value a neighbour imports by hand. It also reads `lib/`, where each folder's `default.nix` names every file next to it.

## A host becomes a system

A host is a NixOS module. Its `imports` name what it uses, and the rest of the file is plain [NixOS options](https://search.nixos.org/options). `flake.nix` reads top to bottom:

```nix
hosts = import ./modules/hosts;

forge = forgeModules {
  modules = import ./modules;
  users = import ./modules/users;
};

flake.nixosConfigurations = lib.mapAttrs (mkHost inputs forge) hosts;
```

`mkHost` (`lib/hosts.nix`) calls `nixosSystem` with three things and resolves no name: `forge.base`, `networking.hostName` from the index, and the host.

```mermaid
flowchart LR
  index["modules/hosts/default.nix"] -->|"name and path"| mkHost
  base["forge.base, on every host"] --> mkHost
  profile["forge.profiles.name"] --> host
  features["forge.features.name"] --> host
  hardware["forge.hardware.name, or a nixos-hardware profile"] --> host
  apps["forge.apps.name"] --> host
  person["forge.users.name"] --> host
  host["modules/hosts/name"] --> mkHost
  mkHost --> system["NixOS system"]
  system --> checks["generated checks: host-toplevel, host-boots, host-disk, ..."]
```

- **The name of a host is its line in the index**, nowhere else: it becomes the host name, the `nixosConfigurations` entry, the prefix of its checks and its `deploy/<host>` branch. It has 1 to 63 letters, digits, `-` and `_`, and starts and ends with a letter or a digit.
- **An app has up to three faces.** `forge.apps.<name>`, imported by a host, brings the system part and gives the home part to every user. `forge.apps.<name>.system` and `forge.apps.<name>.home` are the two parts alone, for a person's file. An app without one of the parts has no such attribute.
- **A person** sets their account and their home-manager config; what differs on one machine is a plain option in that host.
- **A variant** is NixOS' own `specialisation.<name>.configuration`, with its own `imports` ([specialisations.md](../how-to/specialisations.md)).
- **A mistyped name** stops the evaluation: Nix says `attribute 'dsk' missing` and shows the line.

### An example

`modules/hosts/default.nix` says `my-laptop = ./my-laptop;`, and `modules/hosts/my-laptop/default.nix` imports `forge.features.disk`. From that, the flake builds:

- `nixosConfigurations.my-laptop`, the system you switch to;
- the checks `my-laptop-toplevel`, `my-laptop-boots` and, with `disk`, `my-laptop-disk`;
- with `disk`, the package `installer-my-laptop`, its installer ISO.

`nix flake show` lists them all.

## Layout of `modules/`

One folder per tool, never a loose `.nix` file at layer level but an index:

- `flake/`: the wiring, the checks, the installer, the `init` and `upstream` wrappers, the dev shell, the CI scripts and `rust/` (which builds `crates/`).
- `features/`: `base/` (`nix`, `home-manager`, `accounts`, `impermanence`, `resolved`, `journald`, `doctor`, `update`, `forge`: mechanisms every fork needs, their choices set with `mkDefault`), `profiles/` (`desktop`, `laptop`, `server`, `pi`), `hardware/`, and one folder per feature ([features.md](../reference/features.md)). `disk` has the sub-folders `snapshots/` and `beside-windows/`.
- `apps/`: everything a user runs, with its config ([apps.md](../reference/apps.md)).
- `users/` (one folder per person) and `hosts/` (one per machine): they belong to the fork.

## Shared functions: `lib/`

`lib/` holds plain Nix functions, one file per topic, and is not a flake-parts module. A file that uses one says where it comes from:

```nix
inherit (import ../../../lib { inherit lib; }) mkDefaults relativeToHome;
```

- `lib/default.nix` is the index. Its functions read nixpkgs' `lib` alone; one that needs more takes it as an argument, as `mkHost` takes `inputs` and `forge`.
- `lib/testing/` is the kit of the tests: module checks, test machines, disk tests ([ci.md](../reference/ci.md#revision-and-helpers)). Its index also takes `inputs` and `forge`, and only the helpers that build a system need them.
- App values go through `mkDefaults`, so a user overrides them without `mkForce`; lists meant to be extended stay plain.

## What `forge` holds

`forgeModules` (`lib/forge-modules.nix`) turns the indexes into `forge`. Each module keeps its path and gets two things around it:

- a `key`, `nixos-forge/<namespace>/<name>`: NixOS imports it once however many times it is named, by the host, a profile and a person (the `apps-once` check); <!-- docs-check: allow nixos-forge -->
- a `_class`, so a home-manager module put in a `system.nix` stops the evaluation.

`flake.nix` hands `forge` to the checks as a flake-parts argument, and `mkHost` to the hosts as a `specialArgs`. Module tests do not pass it, so a feature that takes `forge` fails its own test.

`flake.modules.nixos.<name>` and `flake.modules.homeManager.<name>` are outputs only, for other flakes to import. `modules/flake/flake-parts/modules.nix` maps them from `forge` (an app with no `system.nix` is absent from `flake.modules.nixos`), and a name in two namespaces stops the evaluation (the `flake-modules` check). Nothing in the flake reads them. A flake that imports one passes the arguments of this flake, not its own: `specialArgs = { inherit (inputs.<fork>) inputs; self = inputs.<fork>; }`, or `extraSpecialArgs` for a home-manager module outside NixOS.

The registry that resolved names before (`configurations.nixos.<name>`, in `modules/flake/hosts/options.nix` and the files beside it) builds nothing any more. Only its own checks and `docs/reference/options.md` still read it, until it is removed.

## Apps stand alone

No app imports another app or a feature. An app keeps only what it cannot start or do its core job without: `hyprland` brings uwsm, its portal, a polkit agent, fonts and its binds. Every choice (terminal, launcher, bar, notifications, lock screen, login manager, prompt, editor, pager) is an app or a feature the host or the person imports.

An app fits its neighbours by reading their home-manager options (`config.programs.fuzzel.enable`), never by importing them. Hyprland binds the launcher, clipboard and lock keys only when `fuzzel` and `lock` are there, and its terminal key runs `xdg-terminal-exec`, whose default `kitty` registers ([desktop.md](../reference/desktop.md)). The `hyprland-alone` check proves it.

## People and accounts

`modules/users/<user>/default.nix` is a NixOS module with two halves: `users.users.<user>` (full name, groups, login shell, SSH keys, security keys) and `home-manager.users.<user>` (apps, packages, git identity, own config). A host that imports `forge.users.<user>` gives the account.

The base tool `accounts` (`modules/features/base/accounts`) completes every normal user, wherever it is declared:

- the password file `/persist/passwords/<user>` when persistence is on and the user sets no password;
- the group `networkmanager` when NetworkManager is on;
- the password `test` in the VM of `system.build.vm`;
- the option `u2fKeys`, which the `fido2` feature reads, so a person can set it for hosts with and without that feature.

`home.stateVersion` follows the host's `system.stateVersion`. The login shell is the one the person sets: `shell = pkgs.zsh;` next to `forge.apps.zsh.system`.

## Rust workspace

`crates/` is a Cargo workspace built by `modules/flake/rust/` with [crane](https://github.com/ipetkov/crane) (the `crane` input, which lanzaboote follows) and the Rust toolchain of the locked nixpkgs. `buildDepsOnly` runs once and its `cargoArtifacts` are shared by `packages.forge` and the Rust checks ([ci.md](../reference/ci.md#checks-of-the-rust-code)). The source is filtered to `crates/`, so a docs change rebuilds no Rust.

| Crate | Holds | Reaches |
|---|---|---|
| `forge-kit` (`crates/forge-kit`) | what the others share: the ports (commands, files, accounts, clock, terminal...), the `Machine` adapter that runs them for real, process control, git, and the parsers of OS files (boot entries, mounts, free space) | linked by the other crates; it depends on none of them |
| `forge-contracts` (`crates/forge-contracts`) | the formats `forge` and `forge-apps` agree on: the `forge-<name>` plugin description, the auto-upgrade state files, the subject of a promotion commit, and the git URLs auto-upgrade accepts, which its NixOS module reads too | linked by `forge` and `forge-apps` |
| `forge` (`crates/forge`) | the `forge` command, a binary that binds one `forge-<capability>` crate per built-in command (`forge-doctor`, `forge-install`, ...), none of which depends on another | every host, through the base tool `forge`; `packages.forge` is built with `-p forge` |
| `forge-ci` (`crates/forge-ci`) | the CI scripts `plan`, `build`, `report`, `promote`, `badges`, `drv-unchanged`, `flaky`, `flaky-plan`, `flaky-report`, `reproducibility`, `boot-time`, `closure-diff`, `mirror`, `pin-kernels`, `pr-policy`, the scan `check-vm-launchers` and the developer tool `try-install`, on top of the `forge-kit` ports | no host; each `packages.ci-*` (and `closure-diff`, `drv-unchanged`, `reproducibility`, `try-install`) wraps `forge-ci <name>` through `forgeCommand` (`lib/forge.nix`), as `init` and `upstream` wrap `forge` |
| `forge-testkit` (`crates/forge-testkit`) | the fake machine, the scripted terminal and the sandbox that the Rust tests share | no binary: a dev-dependency only |
| `forge-apps` (`crates/forge-apps`) | `stow-dotfiles` and `upgrade-notify`, the programs of the `stow` and `upgrade-notify` apps | `packages.forge-apps`, wrapped by each app's module, so only a host with the app carries it |

`forge-ci` and `forge-apps` do not depend on `forge`: a CI script or an app program never links the host command.

`forge` has built-in commands and runs any other `forge <name>` as the first `forge-<name>` found, after checking its contract ([forge.md](../reference/forge.md)). The base tool `forge` wraps it with the `bin` of every package of `forge.commands` in `FORGE_COMMANDS_PATH`, the `bin` of the internal `forge.runtimeInputs` before `PATH`, and the internal `forge.environment` variables. The `doctor` base tool sets `FORGE_DOCTOR_CONFIG` to its system's settings and the `dual-boot` feature `FORGE_DUAL_BOOT_CONFIG`, so a variant's `forge` reads its own. `forge install --beside-windows` runs a `forge` built for the target, `system.build.installBesideWindows`, with `FORGE_BESIDE_WINDOWS_CONFIG`. `base-forge` proves the contract in a VM, `base-doctor` the doctor checks a fork adds.

## Checks follow the hosts

Nobody lists checks one by one. They derive from `nixosConfigurations`: every host gets `<host>-toplevel` and a boot test, a host with `disk` an install test, and each `check.nix` of `modules/checks.nix` its own VM test. A new host or module reaches CI without touching a workflow ([reference/ci.md](../reference/ci.md#checks)).
