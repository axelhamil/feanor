# Architecture

Not a distro: the forge where you build your own NixOS distro. Fork it, customize everything, and CI tests every machine before it reaches you: build, VM boot, install on a blank disk. This page follows a machine from `flake.nix` to its checks, in the order you would read the code.

## The forge rule

Upstream ships mechanisms, your fork chooses policy. Ask one question of any setting: could two forks choose it differently without either being wrong?

- **Yes: it is policy.** It lives in a named profile, feature, hardware module or app that a host imports. At most, it sits behind a `mkDefault` you override without `mkForce`.
- **No: it is a mechanism.** Every fork needs it the same way: the checks of every host, impermanence, `feanor doctor`, `feanor update`. Only mechanisms go in `base`, which every host imports.

Your fork is not bound by that rule. Once `nix run .#init` made it yours, it sets whatever policy it wants.

## Words used here

| Word | Meaning |
|---|---|
| module | a Nix file that adds settings; NixOS merges all modules into one system |
| index | a file that lists others by hand: `modules/default.nix` lists every feature, profile, hardware module and app, `hosts/default.nix` the machines, `users/default.nix` the people |
| `feanor` | the argument every host and person receives: the modules of the repository by name, `feanor.features.<name>`, `feanor.apps.<name>`, `feanor.hardware.<name>`, `feanor.profiles.<name>`, `feanor.users.<name>`; each of these groups is a namespace |
| generation | one built version of a system; the boot menu lists the recent ones |
| closure | a system and everything it needs from the Nix store |
| impermanence | `/` wiped at every boot, with the state you declare kept in `/persist` ([doctor](../how-to/doctor.md#what-the-next-boot-erases)) |

## From `flake.nix` to a tested machine

```mermaid
flowchart LR
  flake["flake.nix"] --> mkHost["mkHost (lib/)"]
  host["hosts/name"] --> mkHost
  modules["modules/"] -->|"feanor.features, feanor.apps..."| host
  users["users/"] -->|"feanor.users"| host
  base["modules/base"] -->|"on every host"| mkHost
  mkHost --> system["NixOS system"]
  system --> checks["checks and installer (tooling/)"]
```

### 1. `flake.nix`

After the inputs, it reads top to bottom, with no directory scan:

```nix
hosts = import ./hosts;

feanor = feanorModules {
  modules = import ./modules;
  users = import ./users;
};

flake.nixosConfigurations = lib.mapAttrs (mkHost inputs feanor) hosts;
```

`mkHost` (`lib/hosts.nix`) calls `nixosSystem` with three things and resolves no name: `feanor.base`, the host name, and the host.

### 2. A host

`hosts/default.nix` names each machine: `my-laptop = ./my-laptop;`. That name is the host name, the `nixosConfigurations` entry, the prefix of its checks and its `deploy/<host>` branch. It has 1 to 63 letters, digits, `-` and `_`, and starts and ends with a letter or a digit.

`hosts/my-laptop/default.nix` is a NixOS module. Its `imports` name what it uses, the rest is plain [NixOS options](https://search.nixos.org/options). A variant is NixOS' own `specialisation.<name>.configuration`, with its own `imports` ([specialisations.md](../how-to/specialisations.md)).

### 3. `feanor`

`feanorModules` (`lib/feanor-modules.nix`) turns the indexes into the `feanor` argument. `feanor.features.disk` is the line `disk` of `features` in `modules/default.nix`, so the module `modules/features/disk`. Each one gets two things on the way:

- a `key`, `feanor/<namespace>/<name>`: NixOS imports it once however many times the host, a profile and a person name it (the `apps-once` check);
- a `_class`, so a home-manager module put in a `system.nix` stops the evaluation.

An app has up to three faces. `feanor.apps.<name>`, imported by a host, brings the system part and gives the home part to every user. `feanor.apps.<name>.system` and `feanor.apps.<name>.home` are the two parts alone, for a person's file. An app without one of the parts has no such attribute.

### 4. A module

Open `modules/features/docker/default.nix` and you read a NixOS module, with nothing around it.

| Folder | Holds | Line in `modules/default.nix` |
|---|---|---|
| `modules/base/<tool>` | a NixOS module, on every host | in the `base` list |
| `modules/profiles/<name>` | a NixOS module, one per role | `profiles.<name>` |
| `modules/features/<name>` | a NixOS module | `features.<name>` |
| `modules/hardware/<name>` | a NixOS module | `hardware.<name>` |
| `modules/apps/<name>` | `system.nix`, a NixOS module, and `home.nix`, a home-manager module, each optional | `apps.<name>.system` and `apps.<name>.home` |

A module can take `inputs` and `self`, the flake's own, beside the usual arguments (`moduleArgs`, `lib/module-args.nix`). It never takes `feanor`: only a host or a person composes, and a module that asks for it fails its own test. A module made of several files has a `default.nix` that imports its parts, as `disk` does with `rollback.nix`, `snapshots/` and `beside-windows/`.

### 5. A check

Nobody lists the checks of a machine: they derive from `nixosConfigurations`. From `my-laptop`, the flake builds:

- `my-laptop-toplevel` and `my-laptop-boots`;
- with `disk`, the install test `my-laptop-disk` and the package `installer-my-laptop`, its installer ISO.

The test of a module is the `check.nix` beside it, listed in `modules/checks.nix`. A new host or module reaches CI without touching a workflow ([ci.md](../reference/ci.md#checks)).

## The five roots

| Root | Role | Imports |
|---|---|---|
| `hosts/` | one folder per machine, yours | `feanor`, its own files |
| `users/` | one folder per person, yours | `feanor`, its own files |
| `modules/` | what a machine can run | its own folder and `lib/`; a profile may build on another profile |
| `lib/` | plain functions, one file per topic: `mkHost`, defaults, home persistence; `lib/testing/` for the tests | `lib/` only |
| `tooling/` | what builds and checks the flake, as [flake-parts](https://flake.parts) modules: checks of the hosts, CI, installer, `init`, `upstream`, options page, dev shell, formatter, build of `crates/` | anything |

`crates/` holds the Rust code ([below](#rust-workspace)) and `docs/` these pages.

Two checks hold that shape, and name the file at fault:

- **`boundaries`** reads the paths each `.nix` file names. Beyond the table, only a test (`check.nix`, `*-check.nix`, `*-test.nix`) imports `lib/testing`, and no module imports a test. One exception, listed in `tooling/eval-checks/boundaries-check.nix`: `auto-upgrade` and its check read JSON files of `crates/feanor-contracts`, so that Nix and Rust accept the same git URLs.
- **`imports`** finds a file nobody names. Every file is imported by hand: a module by `modules/default.nix`, its test by `modules/checks.nix`, any other file by the `default.nix` of its folder. A file whose name starts with `_` is a value a neighbour imports, and is skipped.

A file that uses a function of `lib/` says where it comes from: `inherit (import ../../../lib { inherit lib; }) mkDefaults;`. App values go through `mkDefaults`, so a user overrides them without `mkForce`; lists meant to be extended stay plain.

## Modules for other flakes

`flake.modules.nixos.<name>` and `flake.modules.homeManager.<name>` are outputs, mapped from `feanor` by `tooling/flake-parts/modules.nix`; nothing in the flake reads them. Each name carries its namespace, `features-disk` for `feanor.features.disk`; `base` has none, and an app with no `system.nix` is absent from `flake.modules.nixos`. A flake that imports one passes the arguments of this flake, not its own: `specialArgs = { inherit (inputs.<fork>) inputs; self = inputs.<fork>; }`, or `extraSpecialArgs` for a home-manager module outside NixOS.

## Apps stand alone

No app imports another app or a feature. An app keeps only what it cannot start or do its core job without: `hyprland` brings uwsm, its portal, a polkit agent, fonts and its binds. Every choice (terminal, launcher, bar, notifications, lock screen, login manager, prompt, editor, pager) is an app or a feature the host or the person imports.

An app fits its neighbours by reading their home-manager options (`config.programs.fuzzel.enable`), never by importing them. Hyprland binds the launcher, clipboard and lock keys only when `fuzzel` and `lock` are there, and its terminal key runs `xdg-terminal-exec`, whose default `kitty` registers ([desktop.md](../reference/desktop.md)). The `hyprland-alone` check proves it.

## People and accounts

`users/<user>/default.nix` is a NixOS module with two halves: `users.users.<user>` (full name, groups, login shell, SSH keys, security keys) and `home-manager.users.<user>` (apps, packages, git identity, own config). A host that imports `feanor.users.<user>` gives the account.

The base tool `accounts` (`modules/base/accounts`) completes every normal user, wherever it is declared:

- the password file `/persist/passwords/<user>` when persistence is on and the user sets no password;
- the group `networkmanager` when NetworkManager is on: every normal user joins it, so a service account is `isSystemUser`;
- the password `test`, and no other, in the VM of `system.build.vm`;
- the option `u2fKeys`, which the `fido2` feature reads, so a person can set it for hosts with and without that feature.

`home.stateVersion` follows the host's `system.stateVersion`. The login shell is the one the person sets: `shell = pkgs.zsh;` next to `feanor.apps.zsh.system`.

## Rust workspace

`crates/` is a Cargo workspace built by `tooling/rust/` with [crane](https://github.com/ipetkov/crane) (the `crane` input, which lanzaboote follows) and the Rust toolchain of the locked nixpkgs. `buildDepsOnly` runs once and its `cargoArtifacts` are shared by `packages.feanor` and the Rust checks ([ci.md](../reference/ci.md#checks-of-the-rust-code)). The source is filtered to `crates/`, so a docs change rebuilds no Rust.

| Crate | Holds | Reaches |
|---|---|---|
| `feanor-kit` (`crates/feanor-kit`) | what the others share: the ports (commands, files, accounts, clock, terminal...), the `Machine` adapter that runs them for real, process control, git, and the parsers of OS files (boot entries, mounts, free space) | linked by the other crates; it depends on none of them |
| `feanor-contracts` (`crates/feanor-contracts`) | what two crates agree on: the `feanor-<name>` plugin description, the auto-upgrade state files, the subject of a promotion commit, the new machine `feanor setup` describes and `feanor-init` writes, and the git URLs auto-upgrade accepts, which its NixOS module reads too | linked by `feanor` and `feanor-apps` |
| `feanor` (`crates/feanor`) | the `feanor` command, a binary that binds one `feanor-<capability>` crate per built-in command (`feanor-doctor`, `feanor-install`, ...), none of which depends on another: `feanor-setup` declares what it needs of `feanor-init` and `feanor-install` as ports, bound here | every host, through the base tool `feanor`; `packages.feanor` is built with `-p feanor` |
| `feanor-ci` (`crates/feanor-ci`) | the CI scripts `plan`, `build`, `report`, `promote`, `badges`, `drv-unchanged`, `flaky`, `flaky-plan`, `flaky-report`, `reproducibility`, `boot-time`, `closure-diff`, `mirror`, `pin-kernels`, `pr-policy`, the scan `check-vm-launchers` and the developer tool `try-install`, on top of the `feanor-kit` ports | no host; each `packages.ci-*` (and `closure-diff`, `drv-unchanged`, `reproducibility`, `try-install`) wraps `feanor-ci <name>` through `feanorCommand` (`lib/feanor.nix`), as `init` and `upstream` wrap `feanor` |
| `feanor-testkit` (`crates/feanor-testkit`) | the fake machine, the scripted terminal and the sandbox that the Rust tests share | no binary: a dev-dependency only |
| `feanor-apps` (`crates/feanor-apps`) | `stow-dotfiles` and `upgrade-notify`, the programs of the `stow` and `upgrade-notify` apps | `packages.feanor-apps`, wrapped by each app's module, so only a host with the app carries it |

`feanor-ci` and `feanor-apps` do not depend on `feanor`: a CI script or an app program never links the host command.

`feanor` has built-in commands and runs any other `feanor <name>` as the first `feanor-<name>` found, after checking its contract ([feanor.md](../reference/feanor.md)). The base tool `feanor` wraps it with the `bin` of every package of `feanor.commands` in `FEANOR_COMMANDS_PATH`, the `bin` of the internal `feanor.runtimeInputs` before `PATH`, and the internal `feanor.environment` variables. The `doctor` base tool sets `FEANOR_DOCTOR_CONFIG` to its system's settings and the `dual-boot` feature `FEANOR_DUAL_BOOT_CONFIG`, so a variant's `feanor` reads its own. `feanor install --beside-windows` runs a `feanor` built for the target, `system.build.installBesideWindows`, with `FEANOR_BESIDE_WINDOWS_CONFIG`. `base-feanor` proves the contract in a VM, `base-doctor` the doctor checks a fork adds.
