# One machine, one file: a plain NixOS module, read top to bottom. Uncomment a line to turn
# something on, comment it out to turn it off. `feanor.features.disk` is modules/features/disk,
# `feanor.apps.git` is modules/apps/git, and so on; anything else is a NixOS option
# (https://search.nixos.org/options). Its name is its line in hosts/default.nix.
{ inputs, feanor, ... }:

{
  imports = [
    # Role of the machine: keep one line.
    feanor.profiles.desktop # NetworkManager, latest kernel, responsive scheduler (docs/reference/performance.md)
    # feanor.profiles.laptop # desktop with a power-aware scheduler (docs/reference/performance.md)
    # feanor.profiles.server # headless, tuned (docs/reference/performance.md)
    # feanor.profiles.pi # server tuned for a Raspberry Pi, with a hardware watchdog and a small journal (docs/reference/performance.md)

    # What the machine does.
    feanor.features.disk # LUKS and btrfs, `/` wiped at every boot, hourly snapshots; the disk is picked at install (docs/tutorials/install.md)
    # feanor.features.secure-boot # lanzaboote with its own keys enrolled at first boot, then the TPM2 unlocks the disk (docs/tutorials/install.md)
    # feanor.features.fido2 # a security key logs in and runs sudo without a password and, once enrolled, unlocks the disk (docs/how-to/fido2.md)
    feanor.features.wipe-home # an empty /home at every boot, needs disk (docs/how-to/wipe-home.md)
    # feanor.features.hibernate # hibernation to an encrypted swap file, suspend-then-hibernate on lid close; needs disk (docs/how-to/hibernate.md)
    # feanor.features.dual-boot # Windows in the boot menu, Secure Boot kept, its disk read-only, needs disk (docs/how-to/dual-boot.md)
    feanor.features.plymouth # graphical boot splash, quiet boot and the passphrase prompt on it (docs/reference/desktop.md)
    feanor.features.greetd # the tuigreet login screen, which starts the desktop imported below, else the terminal session (docs/reference/desktop.md)
    feanor.features.docker # rootless Docker, with a weekly prune of what is unused (docs/reference/dev.md)
    # feanor.features.libvirt # virtual machines with virt-manager, a virtual TPM and USB redirection (docs/reference/dev.md)
    feanor.features.nix-ld # run binaries not built for NixOS, and AppImages (docs/reference/dev.md)
    feanor.features.ssh # key-only SSH server, no root login, its host key kept (docs/reference/services.md)
    feanor.features.printing # CUPS with driverless network printers found through Avahi (docs/reference/services.md)
    # feanor.features.secrets # sops-nix secrets, decrypted with an age key kept in /persist (docs/reference/services.md)
    feanor.features.auto-upgrade # daily, the version CI validated: applied at next boot, rolled back if it does not start (docs/explanation/updates.md)

    # Hardware: a module of this repository, or any profile of nixos-hardware
    # (https://github.com/NixOS/nixos-hardware), such as `framework-13-7040-amd`. Keep the
    # lines of the parts this machine has.
    inputs.nixos-hardware.nixosModules.common-pc-ssd # weekly TRIM
    inputs.nixos-hardware.nixosModules.common-cpu-intel-cpu-only # microcode of an Intel CPU
    # inputs.nixos-hardware.nixosModules.common-cpu-amd # microcode of an AMD CPU
    feanor.hardware.firmware # redistributable firmware, CPU microcode and fwupd
    feanor.hardware.audio # PipeWire with ALSA and PulseAudio support, and realtime scheduling
    feanor.hardware.bluetooth # Bluetooth, powered on at boot, paired devices kept
    feanor.hardware.nvidia # NVIDIA GPU with the open kernel module and power management
    # feanor.hardware.amd-gpu # AMD GPU, loaded early in the initrd
    # feanor.hardware.intel-gpu # Intel GPU with video decoding, for an Intel GPU that drives the screens
    # feanor.hardware.raspberry-pi-4 # Raspberry Pi 4, aarch64-linux (docs/how-to/raspberry-pi.md)
    # feanor.hardware.raspberry-pi-5 # Raspberry Pi 5, aarch64-linux (docs/how-to/raspberry-pi.md)

    # Apps for every user, each with its config. An app stands alone and brings no other: import
    # every one you want. Shell tools usually go in the person's file (users/alice).
    # feanor.apps.firefox # Firefox with telemetry off, profile kept (docs/reference/desktop.md)
    # feanor.apps.upgrade-notify # a desktop notification saying what the last auto-upgrade changed (docs/explanation/updates.md)
    feanor.apps.terminal-session # one full screen terminal after the login, no desktop; any desktop below replaces it (docs/reference/desktop.md)
    feanor.apps.tmux # a terminal multiplexer, opened by terminal-session (docs/reference/desktop.md)
    # feanor.apps.hyprland # Hyprland through uwsm, with a polkit agent, a Nerd Font and binds for the apps below (docs/reference/desktop.md)
    # feanor.apps.plasma # KDE Plasma (docs/reference/desktop.md)
    # feanor.apps.gnome # GNOME with its own login screen: remove greetd (docs/reference/desktop.md)
    # feanor.apps.cosmic # COSMIC (docs/reference/desktop.md)
    # feanor.apps.waybar # a top bar: workspaces, clock, tray, volume, network, battery (docs/reference/desktop.md)
    # feanor.apps.fuzzel # an app launcher on Super+D, and the clipboard history on Super+C (docs/reference/desktop.md)
    feanor.apps.kitty # a terminal, the default one of Super+Return (docs/reference/desktop.md)
    # feanor.apps.mako # a notification daemon (docs/reference/desktop.md)
    # feanor.apps.lock # hyprlock and hypridle: a lock screen on Super+L and after 5 minutes idle (docs/reference/desktop.md)
    feanor.apps.direnv # per-project dev shells with nix-direnv (docs/reference/dev.md)
    # feanor.apps.zsh # zsh with suggestions, syntax highlighting and a shared history (docs/reference/apps.md)
    # feanor.apps.starship # the starship prompt in plain-text symbols (docs/reference/apps.md)
    # feanor.apps.git # git with the settings git's own developers use (docs/reference/apps.md)
    # feanor.apps.delta # delta, a pager for git diffs and blame (docs/reference/apps.md)
    # feanor.apps.neovim # neovim as $EDITOR, with the compiler, tree-sitter, ripgrep and fd most configs expect (docs/reference/apps.md)
    # feanor.apps.fzf # fuzzy finder on Ctrl+T, Ctrl+R, Alt+C, listed by fd so .gitignore is respected (docs/reference/apps.md)
    # feanor.apps.zoxide # `z` jumps to a directory you visited (docs/reference/apps.md)
    # feanor.apps.eza # file listings with git status, as ll, la, lt (docs/reference/apps.md)
    # feanor.apps.agents # AI coding agents for `feanor agent`, none until agents.installed names one (docs/reference/agents.md)
    # feanor.apps.bat # bat, a `cat` with syntax highlighting (docs/reference/apps.md)
    # feanor.apps.btop # a resource monitor (docs/reference/apps.md)
    # feanor.apps.stow # links your dotfiles repository, ~/dotfiles by default, into your home at each switch (docs/reference/apps.md)
    feanor.apps.nix-index # nix-locate finds the package of a file, and `, <command>` runs a command without installing it (docs/reference/dev.md)
    # feanor.apps.gh # the GitHub CLI, its login kept with wipe-home (docs/reference/apps.md)

    # Accounts, one line per person of users/: name, keys, shell, apps and own config.
    # The VM logs in with the password "test"; the installer asks for the real one.
    feanor.users.alice
  ];

  # Platform: "x86_64-linux" for a PC, "aarch64-linux" for a Raspberry Pi (docs/how-to/raspberry-pi.md).
  nixpkgs.hostPlatform = "x86_64-linux";

  # NixOS release the machine was first installed with. Set it once, never change it.
  system.stateVersion = "26.05";

  time.timeZone = "Europe/Paris"; # such as "UTC"
  i18n.defaultLocale = "fr_FR.UTF-8"; # language and formats, such as "en_US.UTF-8"
  services.xserver.xkb.layout = "fr"; # keyboard layout of the desktop, such as "us"
  console.keyMap = "fr"; # keyboard layout of the console, such as "us"

  # Where the machine updates from (docs/explanation/updates.md): your checkout on the machine, which
  # `feanor update` pulls, or a flake reference such as "github:<you>/<fork>". auto-upgrade
  # pulls the deploy/<host> branch of that fork, which CI moves once this host passed.
  update.flake = "/home/alice/nixos";
  # update.mirrors = [ "https://codeberg.org/alice/nixos.git" ]; # other copies of your fork, tried in order when the first is unreachable
  # update.signers = [ "ssh-ed25519 AAAA... deploy" ]; # keys signing deploy/<host>: auto-upgrade applies only their commits; init writes yours

  # Hardware report saved by the installer in /persist/facter.json: copy it next to this file and
  # uncomment, nixpkgs then loads the drivers that machine needs (docs/tutorials/install.md).
  # hardware.facter.reportPath = ./facter.json;

  # Any nixpkgs package, for every user; add `pkgs` to the first line of the module, as in
  # `{ inputs, feanor, pkgs, ... }:`. An unfree one also needs its name allowed.
  # environment.systemPackages = [ pkgs.vlc ];
  # nixpkgs.config.allowUnfreePackages = [ "obsidian" ];

  # What differs for a person on this machine only is a plain option too.
  # users.users.alice.extraGroups = [ "libvirtd" ]; # one more group

  # Variants of the machine (docs/how-to/specialisations.md): each one is this host plus its own
  # imports and options, an entry of the boot menu, and a switch without reboot by
  # `feanor update -s <name>` (back with `feanor update -S`).
  # specialisation.gaming.configuration.imports = [
  #   feanor.apps.steam # Steam with Proton-GE and protontricks, its library kept (docs/how-to/specialisations.md)
  #   feanor.apps.gamemode # Feral GameMode: `gamemoderun %command%` in a game's launch options (docs/how-to/specialisations.md)
  #   feanor.apps.mangohud # an FPS and frame time overlay for `mangohud %command%`, Shift+F2 logs a run (docs/how-to/specialisations.md)
  # ];

  # A bigger VM for `nix build .#nixosConfigurations.<host>.config.system.build.vm`.
  virtualisation.vmVariant.virtualisation = {
    memorySize = 8192;
    cores = 4;
  };

  # Optional, for CI: a `test.py` next to this file is added to this host's boot test and runs
  # against `machine`, such as `machine.wait_for_open_port(22)`.
}
