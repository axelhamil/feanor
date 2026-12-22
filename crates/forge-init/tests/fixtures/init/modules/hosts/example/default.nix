# One machine, one file, named by its line in modules/hosts/default.nix.
{ inputs, forge, ... }:

{
  imports = [
    forge.profiles.desktop # NetworkManager, latest kernel
    # forge.profiles.laptop # desktop with a power-aware scheduler

    forge.features.disk # LUKS and btrfs, `/` wiped at every boot
    forge.features.wipe-home # an empty /home at every boot, needs disk (docs/how-to/wipe-home.md)
    # forge.features.fido2 # a security key logs in and runs sudo
    forge.features.auto-upgrade # daily, the version CI validated

    inputs.nixos-hardware.nixosModules.common-pc-ssd # weekly TRIM
    forge.hardware.nvidia # NVIDIA GPU with the open kernel module

    # Shell tools usually go in the person's file (modules/users/alice).
    forge.apps.firefox # Firefox with telemetry off
    # forge.apps.zsh # zsh with suggestions

    forge.users.alice
  ];

  nixpkgs.hostPlatform = "x86_64-linux";
  system.stateVersion = "26.05";

  time.timeZone = "Europe/Paris"; # such as "UTC"
  i18n.defaultLocale = "fr_FR.UTF-8"; # such as "en_US.UTF-8"
  services.xserver.xkb.layout = "fr"; # such as "us"
  console.keyMap = "fr"; # such as "us"

  update.flake = "/home/alice/nixos";
  # update.mirrors = [ "https://codeberg.org/alice/nixos.git" ]; # other copies of your fork
  # update.signers = [ "ssh-ed25519 AAAA... deploy" ]; # keys signing deploy/<host>; init writes yours

  # users.users.alice.extraGroups = [ "libvirtd" ]; # one more group
}
