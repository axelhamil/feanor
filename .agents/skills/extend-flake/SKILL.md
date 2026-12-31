---
name: extend-flake
description: Recipes to add an app, feature, hardware module, profile, base tool, host, person, helper, flake package, CI script or flake input to this NixOS flake, with the checks, example host lines and docs each one needs. Use before creating or renaming anything under modules/ or touching flake.nix inputs.
---

# Extend the flake

The root `AGENTS.md` and the one of each root folder hold the rules; this skill holds the steps. Every recipe ends with "Finish" below.

## Rules for every recipe

- One folder per tool under its layer (`modules/apps/<name>/`, `modules/features/<name>/`...), never a loose `.nix` at layer level. A file starting with `_` is not a module: use it for a value a neighbour imports by hand.
- Nothing is loaded on its own. `modules/default.nix` names every feature, profile, hardware module, base tool and app by its path, sorted (`base` aside); `modules/checks.nix` lists every `check.nix` and `*-check.nix` under `modules/`, sorted; any other new file goes in the `imports` of the `default.nix` beside it. The `imports` check names what you forgot.
- Imports go one way, held by the `boundaries` check: a module imports its own folder and `lib/`, a profile also another profile, only a test imports `lib/testing`, `lib/` imports itself, `hosts/` and `users/` nothing of `tooling/`.
- A feature, profile, hardware module, base tool or app part is a plain NixOS or home-manager module. Beside the usual arguments it may take `inputs` and `self`; it never sees `feanor` nor the flake-parts `config`. A host and a person also take `feanor`. A check is a flake-parts module, which takes `feanor` too.
- `git add` every new file before any `nix` command, or nix does not see it.
- No comments in `.nix` and `.sh`, except the example hosts and `users/alice`.
- Values a user may override go through `mkDefaults` of `lib/`. `enable` flags and lists meant to be extended stay plain.
- Unfree package: add its `lib.getName` to `nixpkgs.config.allowUnfreePackages`, never `allowUnfree = true`.
- State outside `/nix`, `/home`, `/persist` is wiped at boot: persist it from the module that owns it (`environment.persistence."/persist".directories`), or list it in `doctor.ephemeralPaths` when it may vanish. Home state: `home.persistence."/persist".directories` with `relativeToHome`, or `persistInEveryHome` from a NixOS module.
- No module imports an app or a feature. Read a neighbour's option instead (`config.programs.fuzzel.enable`).
- Helpers are plain functions of `lib/` and `lib/testing/`, imported by path in each file that uses them; count one `../` per folder down from the repo root (3 in `modules/<layer>/<name>/`, 2 in `tooling/<tool>/`). A package of the flake is `self.packages.${pkgs.stdenv.hostPlatform.system}.<name>`, with `self` an argument of the module.
- Only a host sets `nixpkgs.hostPlatform`.

## App: `modules/apps/<name>/`

Everything a user runs, with its config. Tools with nothing to configure are nixpkgs packages in `home.packages` or `environment.systemPackages`, not apps.

`home.nix`, a home-manager module for every user of the app:

```nix
{ lib, config, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults relativeToHome;
in
{
  programs.<name> = {
    enable = true;
    settings = mkDefaults { };
  };

  home.persistence."/persist".directories = [
    (relativeToHome config "${config.xdg.configHome}/<name>")
  ];
}
```

`system.nix`, a NixOS module for the host, only when the app needs one:

```nix
{
  nixpkgs.config.allowUnfreePackages = [ "<name>" ];
}
```

- Index: `<name>.home = ./apps/<name>/home.nix;` in the `apps` of `modules/default.nix`, or `<name> = { system = ./apps/<name>/system.nix; home = ./apps/<name>/home.nix; };`. No `default.nix` in the folder. A host imports `feanor.apps.<name>`; a person `feanor.apps.<name>.home`, and `feanor.apps.<name>.system` when it exists. A home-manager option in `system.nix` throws.
- Smallest real one: `modules/apps/btop/home.nix`. With persistence and a test: `modules/apps/firefox/`. With both parts: `modules/apps/zsh/`.
- Test: `check.nix`, listed as `./apps/<name>/check.nix` in `modules/checks.nix`, giving `app-<name>`. The machine has user `tester`; `test.py` starts with `machine.wait_for_unit("home-manager-tester.service")`. An app whose `system.nix` sets `nixpkgs.config` has no such test, as `steam`: the packages of a test machine are read-only.

```nix
{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) appCheck;
in
{
  perSystem = appCheck "<name>" { testScripts = [ ./test.py ]; };
}
```

- Docs: the table and text of `docs/reference/apps.md`.

## Feature: `modules/features/<name>/`

`default.nix`, a NixOS module:

```nix
{
  programs.nix-ld.enable = true;
}
```

- Index: `<name> = ./features/<name>;` in the `features` of `modules/default.nix`.
- Several files: `default.nix` imports the others (`imports = [ ./rollback.nix ];`), as `disk`.
- A setting NixOS lacks: `options.<name>.<setting> = lib.mkOption { type; default; description; }` in that module, as `hibernate.swapSize`. The description is required; add `defaultText` when the default reads `config`, or the page shows the value of a machine with every module on. Then `nix run .#options-doc` writes it to `docs/reference/options.md`.
- Real ones: `nix-ld` (smallest), `printing` (`doctor.ephemeralPaths`), `docker` (home state through `persistInEveryHome`), `secrets` (a module of a flake input, `imports = [ inputs.sops-nix.nixosModules.sops ];`).
- Test: `check.nix` as for an app, with `featureCheck "<name>" { machine = { }; testScripts = [ ./test.py ]; }`, giving `feature-<name>`. Persistence in the test: `machine.environment.persistence."/persist".enable = true;`. An emulated device that needs another QEMU build: `qemu = pkgs: pkgs.qemu_test.override { canokeySupport = true; };`, as `fido2`. A test longer than 2 minutes in CI sets `globalTimeout` (seconds, 400 by default) to about 3 times its duration, as `plymouth`.
- Docs: a section in the matching `docs/` page (`reference/services.md`, `reference/dev.md`...), whose heading names the feature in backticks (the `docs` check fails otherwise), and its name in the `features` row of the README's "Make it yours" table.

## Hardware: `modules/hardware/<name>/`

- A NixOS module in `default.nix`. Index: `<name> = ./hardware/<name>;` in the `hardware` of `modules/default.nix`.
- Several names from one folder: one file per name over a shared `_board.nix`, each with its line in the index, as `raspberry-pi`.
- A host imports it as `feanor.hardware.<name>`, and a nixos-hardware profile as `inputs.nixos-hardware.nixosModules.<name>`: add a module only for what nixos-hardware lacks.
- No module check: the hosts' `<host>-toplevel` covers it.

## Profile: `modules/profiles/<name>/`

- A NixOS module in `default.nix`, one role per host (`feanor.profiles.<name>`). Index: `<name> = ./profiles/<name>;` in the `profiles` of `modules/default.nix`.
- Built on another profile: `imports = [ ../desktop ];`, as `laptop`.
- Test: `check.nix` as for an app, with `profileCheck "<name>" { testScripts = [ ./test.py ]; }`, giving `profile-<name>`.
- Give it a line in every example host, with the other roles.

## Base tool: `modules/base/<tool>/`

- A NixOS module in `default.nix`, on every host. Index: `./base/<tool>` at the end of the `base` list of `modules/default.nix`, whose order decides how lists set by several tools merge.
- Think twice: a feature is opt-in, base is not.
- Test: `check.nix` as for an app, with `baseCheck "<tool>" { testScripts = [ ./test.py ]; }`, giving `base-<tool>`.

## Host: `hosts/<name>/default.nix`

A plain NixOS module: imports, then options.

```nix
{ inputs, feanor, ... }:

{
  imports = [
    feanor.profiles.desktop
    feanor.features.disk
    feanor.hardware.firmware
    inputs.nixos-hardware.nixosModules.common-pc-ssd
    feanor.apps.firefox
    feanor.users.<person>
  ];

  nixpkgs.hostPlatform = "x86_64-linux";
  system.stateVersion = "26.05";
  time.timeZone = "Europe/Paris";
}
```

- Index: `<name> = ./<name>;` in `hosts/default.nix`. That name is the host name: 1 to 63 letters, digits, `-`, `_`.
- Copy `hosts/example` rather than writing from scratch; a fresh fork runs `nix run .#init` instead.
- Optional: `disk.testInstaller = true;` adds `<name>-installer`; a `test.py` next to the file is added to `<name>-boots`. Checks `<name>-toplevel`, `<name>-boots` and the disk ones are generated.
- A variant: `specialisation.gaming.configuration.imports = [ feanor.apps.steam feanor.apps.gamemode ];` adds to the host; `feanor update -s gaming` switches to it, `feanor update -S` goes back ([docs/how-to/specialisations.md](../../../docs/how-to/specialisations.md)). A variant that changes the kernel or a kernel module package applies from the boot menu only.
- No field of ours: a setting without a NixOS option gets one in the module that owns it, as `disk.testInstaller` in `modules/features/disk`.

## Person: `users/<name>/default.nix`

```nix
{ feanor, pkgs, ... }:

{
  imports = [ feanor.apps.zsh.system ];

  users.users.<name> = {
    isNormalUser = true;
    description = "Full Name";
    extraGroups = [ "wheel" ];
    shell = pkgs.zsh;
  };

  home-manager.users.<name>.imports = [ feanor.apps.zsh.home ];
}
```

- Index: `<name> = ./<name>;` in `users/default.nix`. A host gives the account with `feanor.users.<name>`.
- Other files of the folder may each hold a part of the home-manager config, named in `home-manager.users.<name>.imports`.
- What differs on one machine is an option of that host: `users.users.<name>.extraGroups = [ "docker" ];`.

## Helper: `lib/<topic>.nix`

- `{ lib }: { <name> = ...; }`, one file per topic, never a flake-parts module. It reads `lib` alone; what it needs from the flake is an argument of the function, as `mkHost` takes `inputs` and `feanor`.
- Index: `inherit (import ./<topic>.nix { inherit lib; }) <name>;` in `lib/default.nix`. The `imports` check names a file it lacks.
- For tests only: `lib/testing/<topic>.nix`, indexed in `lib/testing/default.nix`, which may also hand it `inputs` or `feanor`.
- Use: `inherit (import <path to lib> { inherit lib; }) <name>;` in each file. No option, module argument or overlay carries helpers.
- A question about the hosts goes in `tooling/host-checks/_queries.nix`.
- A check that needs a whole system reuses `hostMachine` (a host module) or `layerMachine` (`base` plus layers), and `testStateVersion`; never a hand-built `nixosSystem`.
- A check decided at evaluation is `evalChecks.<name> = { text = "..."; expect."<failure message>" = <condition>; };`, never a `perSystem` with `assert` and `writeText`.

## `feanor` command: `crates/feanor/` and `crates/feanor-<capability>/`

- A built-in subcommand is a variant of `Command` in `crates/feanor/src/main.rs`, its `crates/feanor/src/commands/<name>.rs` and a capability crate `crates/feanor-<name>/`, laid out as `crates/AGENTS.md` says; its count in `crates/feanor/tests/crate_graph.rs` goes up by one.
- Tests under the capability's `tests/` (under `crates/feanor/tests/` when they run the binary), one per rule, with the fakes of `crates/feanor-testkit`, `tempfile` and `insta` snapshots: write them with `INSTA_UPDATE=always cargo nextest run` in `crates/`, review and `git add` the `.snap` files.
- A command a fork adds needs no Rust: a package with a `bin/feanor-<name>` that answers `--feanor-describe` ([docs/reference/feanor.md](../../../docs/reference/feanor.md)), listed in `feanor.commands`.
- Checks: `rust-clippy`, `rust-fmt`, `rust-deny`, `rust-audit`, `rust-machete`, `rust-tests`, and `feanor-reference`, which wants a row in the table of `docs/reference/feanor.md`; a new dependency has a license of `crates/deny.toml`.

## Flake package or CI script

- Index: `tooling/default.nix`.
- Folder `tooling/<tool>/` (CI: `tooling/ci/`) with `<tool>.sh` and a `default.nix`:

```nix
{
  perSystem =
    { pkgs, ... }:
    {
      packages.<tool> = pkgs.writeShellApplication {
        name = "<tool>";
        runtimeInputs = [ pkgs.git ];
        text = builtins.readFile ./<tool>.sh;
      };
    };
}
```

- Run with `nix run .#<tool>`. A script this short is glue and has no test of its own, as `tooling/ci/close-release-pr.sh`, unless it holds a rule, as `sync-develop.sh` with `sync-develop-check.nix` in the same folder. One past about 20 lines, or sharing data with another, goes into the `feanor-ci` crate (`crates/feanor-ci`) instead: a module, Rust tests in `crates/feanor-ci/tests/`, and one entry in the `feanorCommand` set of `tooling/ci/default.nix`: `<package> = { command = "<name>"; runtimeInputs = [ ... ]; };`, which writes `exec feanor-ci <name> "$@"`.
- A workflow only calls `- run: nix run .#<tool>`; never a multi-line script in YAML. Text for people is static, written by the script itself. Document it in `docs/reference/ci.md` (a check or a script) or `docs/how-to/ci.md` (a setting a fork must make).

## Flake input: `flake.nix`

- `<name> = { url = "github:owner/repo"; inputs.nixpkgs.follows = "nixpkgs"; };`, then take `inputs` as an argument of the module that uses it (`modules/apps/nix-index/system.nix`).
- `nix flake lock`, then `git add flake.nix flake.lock`.

## Finish

1. Every new profile, feature, hardware module or app: one line in each of `hosts/example`, `example-server` and `example-pi`, in its `imports`, as `feanor.<namespace>.<name> # what the forker gets (docs/<page>.md)`, commented out where it does not fit the role. A commented line changes nothing in the build. The `example-hosts` check names any missing line.
2. Every new page of `docs/` gets a line in `docs/README.md`, and every new app, feature, hardware module or profile a heading or first table cell naming it in backticks; `nix run .#feanor -- check-docs` names what is missing. Fix a violation rather than adding it to `tooling/docs/pending.txt`, and delete the line of one you fixed.
3. `ROADMAP.md` when the change ships a lot, with its guardrail check.
4. `nix fmt`, then `nix flake check --no-build`; build the new check: `nix build -L .#checks.x86_64-linux.<check>`.
5. Show the staged diff and wait for the maintainer's go before committing.
