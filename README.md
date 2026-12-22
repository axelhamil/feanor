<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg">
    <img src="docs/assets/hero-light.svg" alt="Fëanor: a doorway drawn in fine lines, its arch keyed by the Nix snowflake between two holly trees" width="100%">
  </picture>
</p>

<h3 align="center">Not a distro. The forge where you make your own.</h3>

<p align="center">Build your own NixOS distro. Fork it, customize everything, and CI tests every machine before it reaches you: build, VM boot, install on a blank disk.</p>

> [!WARNING]
> **Work in progress.** Fëanor is in `0.x`. Every release is a pre-release, and options, names and commands may still change. Read the [CHANGELOG](CHANGELOG.md) before you merge upstream into your fork.

<div align="center">

<table>
  <tr>
    <td>Proved by CI</td>
    <td>
      <a href="https://github.com/axelhamil/feanor/actions/workflows/check.yml"><img alt="check" src="https://img.shields.io/github/actions/workflow/status/axelhamil/feanor/check.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=check"></a>
      <a href="https://github.com/axelhamil/feanor/actions/workflows/reproducibility.yml"><img alt="reproducibility workflow" src="https://img.shields.io/github/actions/workflow/status/axelhamil/feanor/reproducibility.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=reproducibility"></a>
      <a href="https://github.com/axelhamil/feanor/actions/workflows/update-flake-lock.yml"><img alt="update-flake-lock" src="https://img.shields.io/github/actions/workflow/status/axelhamil/feanor/update-flake-lock.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=update-flake-lock"></a>
      <a href="https://github.com/axelhamil/feanor/actions/workflows/release.yml"><img alt="release" src="https://img.shields.io/github/actions/workflow/status/axelhamil/feanor/release.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=release"></a>
      <br>
      <a href="docs/how-to/ci.md#live-badges"><img alt="checks passing" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Faxelhamil%2Ffeanor%2Fbadges%2Fchecks.json&style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="docs/how-to/ci.md#live-badges"><img alt="VM tests" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Faxelhamil%2Ffeanor%2Fbadges%2Fvm-tests.json&style=flat-square&logo=qemu&logoColor=white"></a>
      <a href="docs/how-to/ci.md#live-badges"><img alt="hosts built" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Faxelhamil%2Ffeanor%2Fbadges%2Fhosts.json&style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="docs/how-to/ci.md#live-badges"><img alt="boot time" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Faxelhamil%2Ffeanor%2Fbadges%2Fboot-time.json&style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="docs/reference/ci.md#reproducibility"><img alt="reproducibility" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Faxelhamil%2Ffeanor%2Fbadges%2Freproducibility.json&style=flat-square&logo=nixos&logoColor=white"></a>
    </td>
  </tr>
  <tr>
    <td>Built on</td>
    <td>
      <a href="https://nixos.org"><img alt="NixOS unstable" src="https://img.shields.io/badge/NixOS-unstable-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://flake.parts"><img alt="flake-parts" src="https://img.shields.io/badge/flake--parts-modules-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://github.com/nix-community/home-manager"><img alt="home-manager" src="https://img.shields.io/badge/home--manager-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://github.com/nix-community/disko"><img alt="disko" src="https://img.shields.io/badge/disko-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://github.com/nix-community/lanzaboote"><img alt="lanzaboote" src="https://img.shields.io/badge/lanzaboote-Secure%20Boot-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://github.com/nix-community/impermanence"><img alt="impermanence" src="https://img.shields.io/badge/impermanence-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://github.com/Mic92/sops-nix"><img alt="sops-nix" src="https://img.shields.io/badge/sops--nix-3F4D66?style=flat-square&logo=nixos&logoColor=white"></a>
      <a href="https://hypr.land"><img alt="Hyprland" src="https://img.shields.io/badge/Hyprland-3F4D66?style=flat-square&logo=hyprland&logoColor=white"></a>
    </td>
  </tr>
  <tr>
    <td>Project</td>
    <td>
      <a href="https://github.com/axelhamil/feanor/releases"><img alt="latest release" src="https://img.shields.io/github/v/release/axelhamil/feanor?include_prereleases&sort=semver&style=flat-square&color=6B7A90&label=release"></a>
      <a href="LICENSE"><img alt="license" src="https://img.shields.io/github/license/axelhamil/feanor?style=flat-square&color=6B7A90"></a>
      <a href="https://www.conventionalcommits.org"><img alt="Conventional Commits" src="https://img.shields.io/badge/Conventional%20Commits-1.0.0-6B7A90?style=flat-square&logo=conventionalcommits&logoColor=white"></a>
      <a href="https://github.com/googleapis/release-please"><img alt="release-please" src="https://img.shields.io/badge/release--please-6B7A90?style=flat-square"></a>
      <a href="https://github.com/axelhamil/feanor/commits/develop"><img alt="commit activity" src="https://img.shields.io/github/commit-activity/w/axelhamil/feanor/develop?style=flat-square&color=6B7A90"></a>
    </td>
  </tr>
</table>

</div>

**Fëanor** is [kickstart.nvim](https://github.com/nvim-lua/kickstart.nvim) for a whole NixOS distro. You fork it, describe your machines, CI proves them, and they pull only what CI proved.

Why it is different:

- **CI proves every machine before it reaches you.** CI builds each host of your fork and boots it in a VM. A host with `disk` is also installed on a blank encrypted disk, rebooted and checked. You add a host, CI tests it: no YAML to write.
- **One file per machine, and everything is in it.** Profile, features, hardware, apps and accounts are plain lists of names. No `enable = true` scattered around.
- **Nothing hidden.** `flake.nix` imports the folders of `modules/`, and each folder imports what it holds: follow the imports and you have read everything. A check names a file nobody imports.

> [!TIP]
> Fork it, then run `nix run .#init`. It asks a few questions, writes your first host and your person, and removes the examples you do not keep. Then [boot it in a VM](#quick-start).

## Philosophy

- **Proven before trusted.** CI builds every machine of your fork and boots it in a VM before any of them applies a change. A machine with `disk` is also installed on a blank encrypted disk, and goes back to the previous generation (system version) when a new one fails to boot.
- **Fëanor ships mechanisms, your fork chooses policy.** The forge gives you the checks of every host, impermanence (a `/` wiped at every boot), `forge doctor` and `forge update`. Your desktop, terminal, editor or kernel is an import you write, never imposed. [More on this rule](docs/explanation/architecture.md#the-forge-rule).
- **Your fork is sovereign.** After `nix run .#init` it is your distro. You take upstream's releases when you choose, with `nix run .#upstream`. Nothing reaches your machines without passing your own CI.
- **Read it top to bottom.** One file per machine, a plain NixOS module whose `imports` name everything it uses, and one folder per tool. A mistyped name stops the build.
- **Nothing brings anything else.** An app keeps only what it cannot work without. Your terminal, launcher, bar or lock screen is always a line you wrote.
- **Secure by default, never locked in.** Encrypted disk, key-only SSH and signed deploys. Secure Boot and TPM2 when you import them, with a passphrase always kept as a fallback.

## A machine is one file

```nix
# modules/hosts/my-laptop/default.nix
{ inputs, forge, ... }:

{
  imports = [
    forge.profiles.laptop
    forge.features.disk # LUKS and btrfs, `/` wiped at every boot
    forge.features.secure-boot
    forge.features.greetd

    inputs.nixos-hardware.nixosModules.framework-13-7040-amd
    forge.hardware.firmware
    forge.hardware.audio

    forge.apps.hyprland
    forge.apps.kitty
    forge.apps.firefox

    forge.users.alice
  ];

  nixpkgs.hostPlatform = "x86_64-linux";
  system.stateVersion = "26.05";
  time.timeZone = "Europe/Paris";
}
```

The words this README uses:

- A **host** is one machine: a NixOS module in `modules/hosts/<name>`, named in `modules/hosts/default.nix`. That name is the machine's host name.
- `forge` holds every module of the repository by name: `forge.features.disk` is `modules/features/disk`. Importing one turns it on.
- A **profile** is a role (`desktop`, `laptop`, `server` or `pi`), which sets the kernel, power and memory tuning.
- **Features** are system modules, such as the encrypted `disk` or `secure-boot`; **hardware** modules bring drivers and firmware, next to the profiles of [nixos-hardware](https://github.com/NixOS/nixos-hardware).
- **Apps** are what users run, each with its config.
- A **person** is a module of `modules/users/<name>`, and `forge.users.<name>` in a host gives that person an account there.

`forge.users.alice` above is the module of `modules/users/alice/default.nix`: account, SSH keys, shell, apps and her own home-manager config. Every machine that imports her gets the same person.

```nix
{ forge, pkgs, ... }:

{
  imports = [ forge.apps.zsh.system ];

  users.users.alice = {
    isNormalUser = true;
    description = "Alice Example";
    extraGroups = [ "wheel" ];
    shell = pkgs.zsh;
  };

  home-manager.users.alice = {
    imports = [
      forge.apps.zsh.home
      forge.apps.git.home
      forge.apps.neovim.home
    ];
    home.packages = [ pkgs.ripgrep ];
  };
}
```

That is the whole host. It gets a `nixosConfigurations` entry, a build check and a VM boot test. With `disk`, it also gets an installer ISO (`nix build .#installer-my-laptop`). The disk it erases is picked at install, never written in the host. Everything else in the file is a [NixOS option](https://search.nixos.org/options).

The commented [`example`](modules/hosts/example/default.nix) host lists every profile, feature, hardware module and app Fëanor ships, one line each to uncomment. `example-server` shows a headless machine with `wipe-home`, `example-pi` a Raspberry Pi. Read them top to bottom and keep what you like.

## Quick start

You need Nix with flakes, and an x86_64 Linux machine with KVM to run the tests and the VM. Steps 1 to 4 need no GitHub setting.

1. **Fork and clone** the repo.
2. **Make it yours** with `nix run .#init`. It asks for your host name, which example to start from, login, name, email, time zone, keyboard and locale, then:
   - writes `modules/hosts/<host>/default.nix` from the [example host](modules/hosts/example/default.nix) and `modules/users/<login>/default.nix` from the [example person](modules/users/alice/default.nix);
   - removes the examples you do not keep and stages the result;
   - generates the SSH key that signs your deploy branches: the public key goes in the `update.signers` of your hosts, the private key in a file outside the repository that only you can read, and init prints the `gh secret set` command that stores it and shreds the file ([ci](docs/how-to/ci.md#sign-the-deploy-branches));
   - points the `update.flake` of the example hosts you keep at your fork, read from the `origin` remote. Without an `origin` of your own, `update.flake` and `auto-upgrade` are commented out there, so a kept host never pulls from someone else's repository.

   Then **edit your host**: it is a copy, so it turns on what the example turns on, except [`wipe-home`](docs/how-to/wipe-home.md). Comment out the imports your machine does not need, its hardware first, and uncomment the ones it does.

   `--help` lists a flag for every answer, `--yes` asks nothing. The rest of this README stays upstream's: rewrite it for your fork, and point its badges at your repository ([live badges](docs/how-to/ci.md#live-badges)).

   <details>
   <summary>Rather do it by hand?</summary>

   Copy the example host to `modules/hosts/<host>` and the example person to `modules/users/<login>`, rename `alice`, uncomment what you want, name the two folders in `modules/hosts/default.nix` and `modules/users/default.nix`, and `git add` them: a flake only sees what git tracks.

   </details>

3. **Check it and boot it** in a VM:

   ```sh
   nix develop        # installs a pre-push hook that runs in seconds
   nix fmt
   nix flake check -L # ends with: all checks passed!
   nix build .#nixosConfigurations.<host>.config.system.build.vm
   ./result/bin/run-<host>-vm
   ```

   Log in with your user and the password `test`, set for the VM only. Nothing touches a physical disk.
4. **Install** on a real machine, following [docs/tutorials/install.md](docs/tutorials/install.md) step by step: try the installer in a local VM, then build the ISO, write it to a USB stick and boot it. The assistant asks for the disk, the passphrase and the passwords.

   ```sh
   nix run .#try-install -- <host> # the whole install, in a local VM first
   nix build .#installer-<host>    # result/iso/<host>-installer.iso
   ```

5. **Turn on the CI** of your fork with [docs/how-to/ci.md](docs/how-to/ci.md#turn-ci-on-in-your-fork). Plan about 15 minutes: enabling the workflows is enough for CI on every PR; a GitHub App, three rulesets, one environment and an optional binary cache add the lock PR, deploy branches and signing.

## What CI proves

CI is the heart of the forge. Checks are generated from your hosts, so a machine you add is tested without touching a workflow. Each run ends in one report per machine, in the run summary and as one PR comment. It opens with a verdict and what to do next ([docs/how-to/ci.md](docs/how-to/ci.md#the-ci-report)).

| Check | What it proves |
|---|---|
| `<host>-toplevel` | The system builds with its real revision; this closure is what `auto-upgrade` installs. |
| `<host>-boots` | The machine boots in a VM to `multi-user.target` and every user's home-manager service starts. For a Raspberry Pi, `<host>-sd-image` builds its SD card image instead. |
| `<host>-disk` | With `disk`, it installs on a blank encrypted disk, reboots, wipes `/` and takes a snapshot; with `secure-boot`, it boots under Secure Boot and unlocks the disk with the TPM2. A host without `wipe-home` also gets `<host>-wipe-home`, the same install with `/home` emptied at every boot. |
| `<host>-installer` | For the hosts that set `disk.testInstaller = true`: the installer ISO installs the host without questions and the installed disk boots. |
| `feature-rollback` and its variants | A new generation whose health check fails, or whose service fails after boot, is never blessed: after 3 tries the machine boots the one before. |
| `feature-migration` | A machine installed from the base revision (the PR's base, or the commit before a push) upgrades to this one in place and keeps its state. |
| `rust-tests`, `feature-auto-upgrade-signed` | `deploy/<host>` moves only once every check of that host passed, signed by CI, and a machine applies only a commit signed for it, never an older one replayed. |
| `app-*`, `feature-*`, `profile-*`, `base-*` | Each module with a `check.nix` boots in its own VM test, from the Hyprland session to hibernate and resume, and dual boot with Windows. |

Every PR also gets the package diff of each system ([nvd](https://git.sr.ht/~khumba/nvd)) and its boot time beside the base's. A performance comparison flags regressions without blocking the merge. A `refactor` PR must leave the derivation of every host unchanged, or say why with a `Drv-change:` trailer ([docs/how-to/ci.md](docs/how-to/ci.md#declare-a-derivation-change)). A nightly workflow rebuilds every system and checks it is reproducible. Every check, with when it runs, is in [docs/reference/ci.md](docs/reference/ci.md#checks).

## What your fork gets on day one

Fork it, run `nix run .#init`, [turn CI on](docs/how-to/ci.md#turn-ci-on-in-your-fork), and your repository works the same way for your machines:

- **The same CI on your hosts**: each one built, booted in a VM and, with `disk`, installed on a blank disk with Secure Boot and TPM2.
- **Your own live badges**, published by your CI once it runs on `main` ([docs/how-to/ci.md](docs/how-to/ci.md#live-badges)).
- **A lock PR every Monday** with fresh inputs in `flake.lock`, merged on its own once CI is green.
- **A package diff** on every pull request.
- **Signed deploy branches**: CI signs them with a key `init` generates, and your machines accept nothing else ([docs/how-to/ci.md](docs/how-to/ci.md#sign-the-deploy-branches)).
- **`auto-upgrade`**, which takes only the version CI validated for that machine and, on a host with `disk`, goes back to the previous generation when the new one does not boot ([docs/explanation/updates.md](docs/explanation/updates.md)).
- **`nix run .#upstream`**, which shows what upstream changed and prepares the merge of its release when you choose ([docs/explanation/updates.md](docs/explanation/updates.md#your-fork-follows-upstream)).

## What you get

| | |
|---|---|
| **Disk** | [disko](https://github.com/nix-community/disko) layout with LUKS and btrfs, `/` wiped at every boot with [impermanence](https://github.com/nix-community/impermanence), hourly btrbk snapshots, opt-in empty `/home` at every boot, opt-in hibernation to an encrypted swap file. [install](docs/tutorials/install.md), [wipe-home](docs/how-to/wipe-home.md), [hibernate](docs/how-to/hibernate.md) |
| **Boot** | opt-in Secure Boot with [lanzaboote](https://github.com/nix-community/lanzaboote); the disk then unlocks with the TPM2, enrolled on its own, passphrase kept as a fallback; opt-in FIDO2 security key to log in, run `sudo` and unlock the disk. [install](docs/tutorials/install.md), [fido2](docs/how-to/fido2.md) |
| **Variants** | `specialisation.<name>` adds features, apps and hardware to a host as a boot menu entry, switched to without a reboot by `forge update -s <name>`; `steam`, `gamemode` and `mangohud` for a gaming one. [specialisations](docs/how-to/specialisations.md) |
| **Dual boot** | opt-in Windows in the systemd-boot menu, started by the firmware so Secure Boot and BitLocker stay intact, on its own disk or beside NixOS on the same disk, readable from NixOS read-only. [dual-boot](docs/how-to/dual-boot.md) |
| **Install** | `nix build .#installer-<host>` makes an offline ISO of your host: pick a disk, type a passphrase and the passwords, reboot. [install](docs/tutorials/install.md) |
| **Shell** | zsh, starship, git, delta, neovim, fzf, zoxide, eza, bat, btop through home-manager in the XDG layout, each its own app; your dotfiles with [stow](https://www.gnu.org/software/stow/). [apps](docs/reference/apps.md) |
| **Desktop** | Plymouth, greetd with tuigreet, [Hyprland](https://hypr.land), and as apps of their own waybar, fuzzel, kitty, mako, hyprlock with hypridle, Firefox with telemetry off: no app brings another, you import each one. [desktop](docs/reference/desktop.md) |
| **Performance** | `desktop`, `laptop`, `server` and `pi` profiles (kernel, sched-ext, power, zram, oomd), each bringing only what its role needs. [performance](docs/reference/performance.md) |
| **Hardware** | firmware with CPU microcode, PipeWire, Bluetooth, NVIDIA, AMD and Intel GPUs, any [nixos-hardware](https://github.com/NixOS/nixos-hardware) profile, Raspberry Pi 4 and 5. [raspberry-pi](docs/how-to/raspberry-pi.md) |
| **Services and dev** | systemd-resolved, key-only SSH, driverless printing, [sops-nix](https://github.com/Mic92/sops-nix) secrets, [nh](https://github.com/nix-community/nh), offline `nix-locate`, rootless Docker, libvirt, nix-ld, direnv. [services](docs/reference/services.md), [dev](docs/reference/dev.md) |
| **Updates** | a weekly lock PR, upstream's releases merged when you choose, `forge update` on a desktop, `auto-upgrade` daily on its own with only what CI validated for that machine (and, with `update.signers`, signed for it), and a desktop notification of what changed. [updates](docs/explanation/updates.md) |
| **Doctor** | `sudo forge doctor` checks Secure Boot, the TPM2 token, snapshots, failed units, disk space, your checkout, the last auto-upgrade, signed deploys and rollbacks, and lists what the next boot erases from `/`. [doctor](docs/how-to/doctor.md) |
| **CI** | every host builds and boots in a VM, the install is tested on a blank disk, each PR gets a package diff, only what the cache lacks is built ([above](#what-ci-proves)). [ci](docs/how-to/ci.md) |

## Make it yours

| Line of a host | What it does |
|---|---|
| `forge.profiles.<name>` | the role: `desktop`, `laptop`, `server` or `pi` |
| `forge.features.<name>` | a system module: `disk` (the encrypted layout, on the disk picked at install), `secure-boot`, `fido2`, `wipe-home`, `hibernate`, `dual-boot`, `greetd`, `plymouth`, `printing`, `ssh`, `secrets`, `docker`, `libvirt`, `nix-ld`, `auto-upgrade`, yours |
| `forge.apps.<name>` | an app of `modules/apps/<name>` with its config, for every user: `hyprland`, `direnv`, `firefox`, `stow`, ... |
| `forge.hardware.<name>` | drivers and firmware: `firmware`, `audio`, `bluetooth`, `nvidia`, `amd-gpu`, `raspberry-pi-5`, ... |
| `inputs.nixos-hardware.nixosModules.<name>` | a nixos-hardware profile |
| `forge.users.<name>` | an account for the person of `modules/users/<name>` |
| `environment.systemPackages` | any nixpkgs package, for every user |
| `hardware.facter.reportPath` | the hardware report the installer saves in `/persist/facter.json`, copied next to the host file: `./facter.json` |
| `update.flake` | where the machine updates from: your checkout or `github:<you>/<fork>` |
| anything else | a plain NixOS option |

A person (`modules/users/<name>`) sets their account in `users.users.<name>`, and in `home-manager.users.<name>` their apps (`forge.apps.<name>.home`), packages and own config, on every machine that imports them.

> [!NOTE]
> A mistyped name stops the evaluation (Nix says `attribute 'dsk' missing` and often suggests the right one), so a typo never builds a machine without what you asked for. An unfree package you add yourself needs its name in `nixpkgs.config.allowUnfreePackages`.

**Add a feature.** Write a plain NixOS module in `modules/features/<name>/default.nix`, add its line to `features` in [`modules/default.nix`](modules/default.nix) and import `forge.features.<name>` in your host. Another desktop, Plasma or GNOME, plugs in as an app, a sibling of `hyprland`.

```nix
{ pkgs, ... }:

{
  environment.systemPackages = [ pkgs.hello ];
}
```

**Add an app with its config** ([docs/reference/apps.md](docs/reference/apps.md)). Write its home-manager module in `modules/apps/<name>/home.nix`, its NixOS module in `system.nix` if it needs one, add its line to `apps` in `modules/default.nix` and import `forge.apps.<name>`. An app brings no other app; it reads their home-manager options to fit with them when they are there. A `check.nix` with `appCheck` (`lib/testing`), listed in `modules/checks.nix`, gives it a VM test, `app-<name>`. [`modules/apps/firefox`](modules/apps/firefox/home.nix) is the model to copy.

```nix
{
  programs.<name>.enable = true;
}
```

**Add your home config.** `home-manager.users.<you>` in `modules/users/<you>` is home-manager config that follows you on every machine ([docs/reference/apps.md](docs/reference/apps.md#change-a-default)). Every setting a shipped app writes, its `enable` flags aside, is a default you override there without `mkForce`.

**Change your system.** Edit the checkout, try it with `nh os test`, switch with `nh os switch`, then commit and push so your other machines follow ([docs/explanation/updates.md](docs/explanation/updates.md#the-edit-loop)).

## Layout

`features/`, `apps/`, `users/` and `hosts/` hold plain NixOS and home-manager modules. `modules/default.nix` lists the first two by name, `users/default.nix` and `hosts/default.nix` your people and machines; `flake.nix` turns those lists into systems. `flake/` holds [flake-parts](https://flake.parts) modules, which `flake.nix` imports along with `modules/checks.nix`, the list of the module tests. Add a file, add its line: the `imports` check names one you forgot. A file starting with `_` is not a module but a value its neighbours import. `lib/` holds the functions modules share, imported by path where they are used, and `lib/testing/` those of the tests.

```text
lib/           functions shared by modules: defaults, home persistence, forge wrappers, mkHost
└── testing/   functions of the tests: module checks, test machines, disk tests

modules/
├── default.nix   the index: every feature, profile, hardware module and app, by name
├── checks.nix    the list of the module tests
├── flake/     flake wiring: checks of the hosts, installer ISO, init, upstream,
│              formatter, dev shell, CI scripts, rust/ (builds and checks crates/, the
│              forge command)
├── features/  the system: base/ (nix, home-manager, accounts, impermanence, resolved,
│              journald, doctor, update, forge), profiles/ (desktop, laptop, server, pi),
│              hardware/ (firmware, audio, bluetooth, GPUs, Raspberry Pi), and disk,
│              wipe-home, hibernate, secure-boot, fido2, dual-boot, ssh, secrets,
│              auto-upgrade, docker, libvirt, nix-ld, greetd, plymouth, printing
├── apps/      everything a user runs, with its config: hyprland, waybar, fuzzel, kitty, mako,
│              lock, zsh, starship, git, delta, neovim, fzf, zoxide, eza, bat, btop, direnv,
│              stow, firefox, upgrade-notify, steam, gamemode, mangohud, nix-index, gh
├── users/     one folder per person: name, email, SSH and security keys, apps, home config
└── hosts/     one file per machine, giving accounts to people
```

## Docs

[docs/README.md](docs/README.md) lists every page. Where to start:

| Read | When you want to |
|---|---|
| [install](docs/tutorials/install.md) | put a host on real hardware, step by step: VM rehearsal, ISO, Secure Boot, TPM2, rollback |
| [install without the ISO](docs/how-to/install-without-iso.md) | install over SSH with nixos-anywhere, or by hand with disko-install |
| [updates](docs/explanation/updates.md) | follow upstream, edit and switch, let machines upgrade on their own, sign deploys |
| [ci](docs/how-to/ci.md) | turn CI on in your fork, read the report, rename the bot, mirror to a second forge |
| [ci reference](docs/reference/ci.md) | every workflow and check, and the CI scripts you can run locally |
| [apps](docs/reference/apps.md) | add an app, change a default, set up the shell, bring your dotfiles |
| [desktop](docs/reference/desktop.md) | Hyprland and its neighbours, keybinds, monitors, themes |
| [specialisations](docs/how-to/specialisations.md) | switch one machine between variants, such as work and games, Steam included |
| [dual-boot](docs/how-to/dual-boot.md) | keep Windows, with Secure Boot and BitLocker intact |
| [wipe-home](docs/how-to/wipe-home.md) | start `/home` empty at every boot and keep only what you declare |
| [hibernate](docs/how-to/hibernate.md) | hibernate to an encrypted swap file |
| [fido2](docs/how-to/fido2.md) | log in, run `sudo` and unlock the disk with a security key |
| [services](docs/reference/services.md) | DNS, SSH, secrets, printing, snapshots |
| [dev](docs/reference/dev.md) | nh, nix-index, Docker, libvirt, nix-ld, direnv |
| [performance](docs/reference/performance.md) | what each profile tunes |
| [raspberry-pi](docs/how-to/raspberry-pi.md) | flash and update a Pi |
| [doctor](docs/how-to/doctor.md) | ask a machine how it is doing |
| [options](docs/reference/options.md) | every option Fëanor adds to NixOS and home-manager, generated from the code |

## Releases

Versions come from Conventional Commits through [release-please](https://github.com/googleapis/release-please). Fëanor is in alpha. It stays in `0.x`, every release is a pre-release, and your fork takes each one when you run `nix run .#upstream` ([docs/explanation/updates.md](docs/explanation/updates.md#your-fork-follows-upstream)). Shipped lots and their CI guardrails are in [ROADMAP.md](ROADMAP.md).

## License

[MIT](LICENSE)

<sub>Why the name: Celebrimbor, the smith of Eregion, forged and taught others to forge their own. You forge your own NixOS from this one. The Nix snowflake in the door comes from [nixos-icons](https://github.com/NixOS/nixos-artwork), under [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/).</sub>
