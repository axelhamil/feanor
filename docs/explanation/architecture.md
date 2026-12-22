# Architecture

Not a distro: the forge where you build your own NixOS distro. Fork it, customize everything, and CI tests every machine before it reaches you: build, VM boot, install on a blank disk. This page explains how the flake is put together, and why a host is a short list of names.

## The forge rule

Upstream ships mechanisms, your fork chooses policy. Ask one question of any setting: could two forks choose it differently without either being wrong?

- **Yes: it is policy.** It lives in a named profile, feature, hardware module or app that a host lists. At most, it sits behind a `mkDefault` you override without `mkForce`.
- **No: it is a mechanism.** Every fork needs it the same way: the registry and its checks, impermanence, `forge doctor`, `forge update`. Only mechanisms go in `base`, which every host imports.

Your fork is not bound by that rule. Once `nix run .#init` made it yours, it sets whatever policy it wants.

## Words used here

| Word | Meaning |
|---|---|
| module | a Nix file that adds settings; NixOS merges all modules into one system |
| index | a file that lists others by hand: `modules/default.nix` lists every feature, profile, hardware module and app |
| registry | every host entry of the fork, `configurations.nixos.<name>` |
| namespace | a named group of modules, one per registry field: `features`, `apps`, `hardware`, `profiles` |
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

**What builds the flake is a [flake-parts](https://flake.parts) module.** `flake.nix` imports four of them:

- `modules/flake`, `modules/users` and `modules/hosts`, where each `default.nix` imports what its folder holds;
- `modules/checks.nix`, the list of the `check.nix` files that sit next to the modules they test.

A new file needs its line, and a deleted one loses it. The `imports` check stops on a file that nothing imports, and names it. It skips a file whose name starts with `_`, a value a neighbour imports by hand. It also reads `lib/`, where each folder's `default.nix` names every file next to it.

## A host entry becomes a system

A host is a registry entry in plain values ([options.md](../reference/options.md)). Each list field is resolved in its own namespace only. A name found nowhere stops the evaluation with the names that field accepts.

```mermaid
flowchart LR
  host["configurations.nixos.host"] --> profile["profile"]
  host --> features["features"]
  host --> hardware["hardware"]
  host --> apps["apps"]
  host --> users["users"]
  profile -->|"profiles.name"| system
  features -->|"features.name"| system
  hardware -->|"hardware.name, else a nixos-hardware profile"| system
  apps -->|"apps.name, else pkgs.name"| system
  apps -->|"home-manager part, for every user"| home
  users -->|"a person of modules/users, with the person's apps and module"| home
  home["home-manager of each user"] --> system
  base["base"] --> system
  system["NixOS system"] --> checks["generated checks: host-toplevel, host-boots, host-disk, ..."]
```

- `profile` resolves to `profiles.<name>`, `features` to `features.<name>`, `hardware` to `hardware.<name>` or a [nixos-hardware](https://github.com/NixOS/nixos-hardware) profile, `apps` to `apps.<name>` or the nixpkgs package of that name.
- An app's NixOS part goes on the host, its home-manager part to every user when the host lists it, or to one user when that person or that host user lists it. No app imports another: they fit together by reading each other's options.
- A person is defined once in `modules/users/<user>`; a host's `users.<user>` creates the account on that machine, with per-machine fields only.
- A host's `specialisations` add `features`, `apps`, `hardware` and a `module` on top of the host, resolved the same way ([specialisations.md](../how-to/specialisations.md)).

### An example

The file `modules/hosts/my-laptop/default.nix` sets `configurations.nixos.my-laptop`, an entry of the **registry** (every host entry of the fork). Its `features = [ "disk" ]` names `disk` in the `features` **namespace**, which the index maps to `modules/features/disk`. From that one entry, the flake builds:

- `nixosConfigurations.my-laptop`, the system you switch to;
- the checks `my-laptop-toplevel`, `my-laptop-boots` and, with `disk`, `my-laptop-disk`;
- with `disk`, the package `installer-my-laptop`, its installer ISO.

`nix flake show` lists them all.

## Layout of `modules/`

One folder per tool, never a loose `.nix` file at layer level but an index:

- `flake/`: the wiring, the registry, the checks, the installer, the `init` and `upstream` wrappers, the dev shell, the CI scripts and `rust/` (which builds `crates/`).
- `features/`: `base/` (`nix`, `home-manager`, `impermanence`, `resolved`, `journald`, `doctor`, `update`, `forge`: mechanisms every fork needs, their choices set with `mkDefault`), `profiles/` (`desktop`, `laptop`, `server`, `pi`), `hardware/`, and one folder per feature ([features.md](../reference/features.md)). `disk` has the sub-folders `snapshots/` and `beside-windows/`.
- `apps/`: everything a user runs, with its config ([apps.md](../reference/apps.md)).
- `users/` (one folder per person) and `hosts/` (one per machine): they belong to the fork.

## Shared functions: `lib/`

`lib/` holds plain Nix functions, one file per topic, and is not a flake-parts module. A file that uses one says where it comes from:

```nix
inherit (import ../../../lib { inherit lib; }) mkDefaults relativeToHome;
```

- `lib/default.nix` is the index. Its functions read nixpkgs' `lib` alone; one that needs more takes it as an argument, as `appPart` takes the `apps` namespace.
- `lib/testing/` is the kit of the tests: module checks, test machines, disk tests ([ci.md](../reference/ci.md#revision-and-helpers)). Its index also takes the `inputs`, `config` and `options` of flake-parts, and only the helpers that build a system from the registry or a namespace need them.
- App values go through `mkDefaults`, so a user overrides them without `mkForce`; lists meant to be extended stay plain.

## Namespaces

`modules/flake/hosts/namespaces.nix` declares one flake-level option per registry field and fills it from `modules/default.nix`, which no other file reads:

- `base`: one module, on every host, which imports the `base` list.
- `profiles.<name>`, `features.<name>`, `hardware.<name>`: NixOS modules. Each is wrapped with the `key` `nixos-forge/<field>/<name>`, so NixOS imports it once however many times it is named. <!-- docs-check: allow nixos-forge -->
- `apps.<name>`: a `nixos` part (`system.nix`) and a `homeManager` part (`home.nix`), each imported with `_class` set to its part, so a home-manager module put in a `nixos` part stops the evaluation.

A name in two namespaces stops the evaluation (the `flake-modules` check).

`flake.modules.nixos.<name>` and `flake.modules.homeManager.<name>` are outputs only, for other flakes to import. `modules/flake/flake-parts/modules.nix` maps them from `base`, the three namespaces and the app parts some file defines (an app with no `nixos` part is absent from `flake.modules.nixos`). Nothing in the flake reads them. A flake that imports one passes the arguments of this flake, not its own: `specialArgs = { inherit (inputs.<fork>) inputs; self = inputs.<fork>; }`, or `extraSpecialArgs` for a home-manager module outside NixOS.

## How names resolve

The registry options live in `modules/flake/hosts/options.nix`, which assembles each host from `_resolve.nix` (name resolution), `_account.nix` (accounts) and `_fields.nix` (the fields). Names are lists, never `enable` booleans, and become imports at the flake-parts level, in the registry's `config.module`. The registry sets `nixpkgs.hostPlatform` from `system`. A host name has 1 to 63 letters, digits, `-` and `_`, and starts and ends with a letter or a digit.

- An app's two parts go through `appPart` (`lib/apps.nix`) with the `key` `nixos-forge/apps/<name>/<part>`, so an app named by both the host and a person is imported once (the `apps-once` check). <!-- docs-check: allow nixos-forge -->
- A name of `apps` that is not an app is the nixpkgs attribute path `pkgs.<name>`, with its unfree name allowed: `apps = [ "docker" ]` installs `pkgs.docker`. Tools with nothing to configure (`ripgrep`, `fd`, `jq`) stay nixpkgs names, not apps.
- An unknown name stops the evaluation naming the field. For `profile`, `features` and `hardware` it lists that namespace alone; for `apps` it lists the configured apps and says any nixpkgs attribute path works; for `users` it lists the people of `modules/users`. The `wrong-namespace` check proves these messages, one of them from a variant.
- A host's `specialisations.<name>` takes `features`, `apps`, `hardware` and `module`, resolved by the same code (`selection` in `modules/flake/hosts/_resolve.nix`) into `specialisation.<name>.configuration`, which also writes the name to `/etc/specialisation`. A variant inherits the host only, never another variant. Lists merge, so a variant adds to the host's and the person's `apps` and cannot remove one. `forge update` (through `nh`) and `auto-upgrade` in `switch` mode read `/etc/specialisation` to stay on the running variant; the `specialisations` check switches a host to a variant and back.

## Apps stand alone

No app imports another app or a feature. An app keeps only what it cannot start or do its core job without: `hyprland` brings uwsm, its portal, a polkit agent, fonts and its binds. Every choice (terminal, launcher, bar, notifications, lock screen, login manager, prompt, editor, pager) is an app or a feature the host or the person lists.

An app fits its neighbours by reading their home-manager options (`config.programs.fuzzel.enable`), never by importing them. Hyprland binds the launcher, clipboard and lock keys only when `fuzzel` and `lock` are listed, and its terminal key runs `xdg-terminal-exec`, whose default `kitty` registers ([desktop.md](../reference/desktop.md)). The `hyprland-alone` check proves it.

## People and accounts

People are the flake-level `users.<name>` of `modules/flake/hosts/users.nix`. `modules/users/<user>/default.nix` sets `fullName`, `email`, `sshKeys`, `apps` (`[ ]` by default, installed on every host that gives the person an account) and `module`, the person's own home-manager config. `module` is wrapped with the `key` `nixos-forge/users/<user>` and `_class = "homeManager"`; several files of the folder may each set part of it. <!-- docs-check: allow nixos-forge -->

A host's `users.<user>` holds per-machine fields only (`admin`, `groups`, `apps` added to the person's) and creates the account: `wheel` when `admin`, the password from `/persist/passwords/<user>` with persistence, `test` in the VM. Its home-manager config imports the host's `apps`, the person's and the host user's, then the person's `module`. zsh is the login shell when one of those lists names `zsh`. A host naming a person without a `modules/users/<user>` folder stops the evaluation with the known people.

## Rust workspace

`crates/` is a Cargo workspace built by `modules/flake/rust/` with [crane](https://github.com/ipetkov/crane) (the `crane` input, which lanzaboote follows) and the Rust toolchain of the locked nixpkgs. `buildDepsOnly` runs once and its `cargoArtifacts` are shared by `packages.forge` and the Rust checks ([ci.md](../reference/ci.md#checks-of-the-rust-code)). The source is filtered to `crates/`, so a docs change rebuilds no Rust.

| Crate | Holds | Reaches |
|---|---|---|
| `forge-kit` (`crates/forge-kit`) | what the others share: the ports (commands, files, accounts, clock, terminal...), the `Machine` adapter that runs them for real, process control, git, and the parsers of OS files (boot entries, mounts, free space) | linked by the other crates; it depends on none of them |
| `forge-contracts` (`crates/forge-contracts`) | the formats `forge` and `forge-apps` agree on: the `forge-<name>` plugin description, the auto-upgrade state files, the subject of a promotion commit, and the git URLs auto-upgrade accepts, which its NixOS module reads too | linked by `forge` and `forge-apps` |
| `forge` (`crates/forge`) | the `forge` command, a binary that binds one `forge-<capability>` crate per built-in command (`forge-doctor`, `forge-install`, ...), none of which depends on another | every host, through the base tool `forge`; `packages.forge` is built with `-p forge` |
| `forge-ci` (`crates/forge-ci`) | the CI scripts `plan`, `build`, `report`, `promote`, `badges`, `drv-unchanged`, `flaky`, `flaky-plan`, `flaky-report`, `reproducibility`, `boot-time`, `closure-diff`, `mirror`, `pin-kernels`, `pr-policy`, the scan `check-vm-launchers` and the developer tool `try-install`, on top of the `forge-kit` ports | no host; each `packages.ci-*` (and `closure-diff`, `drv-unchanged`, `reproducibility`, `try-install`) wraps `forge-ci <name>` through `forgeCommand` (`lib/forge.nix`), as `init` and `upstream` wrap `forge` |
| `forge-testkit` (`crates/forge-testkit`) | the fake machine, the scripted terminal and the sandbox that the Rust tests share | no binary: a dev-dependency only |
| `forge-apps` (`crates/forge-apps`) | `stow-dotfiles` and `upgrade-notify`, the programs of the `stow` and `upgrade-notify` apps | `packages.forge-apps`, wrapped by each app's module, so only a host listing the app carries it |

`forge-ci` and `forge-apps` do not depend on `forge`: a CI script or an app program never links the host command.

`forge` has built-in commands and runs any other `forge <name>` as the first `forge-<name>` found, after checking its contract ([forge.md](../reference/forge.md)). The base tool `forge` wraps it with the `bin` of every package of `forge.commands` in `FORGE_COMMANDS_PATH`, the `bin` of the internal `forge.runtimeInputs` before `PATH`, and the internal `forge.environment` variables. The `doctor` base tool sets `FORGE_DOCTOR_CONFIG` to its system's settings and the `dual-boot` feature `FORGE_DUAL_BOOT_CONFIG`, so a variant's `forge` reads its own. `forge install --beside-windows` runs a `forge` built for the target, `system.build.installBesideWindows`, with `FORGE_BESIDE_WINDOWS_CONFIG`. `base-forge` proves the contract in a VM, `base-doctor` the doctor checks a fork adds.

## Checks follow the registry

Nobody lists checks one by one. Every host gets `<host>-toplevel` and a boot test, a host with `disk` an install test, and each `check.nix` of `modules/checks.nix` its own VM test. A new host or module reaches CI without touching a workflow ([reference/ci.md](../reference/ci.md#checks)).
