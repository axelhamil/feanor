{ forge, ... }:

{
  imports = [
    forge.profiles.server # headless, tuned
    forge.features.disk # LUKS and btrfs, `/` wiped at every boot
    forge.features.wipe-home # an empty /home at every boot, needs disk (docs/how-to/wipe-home.md)
    forge.features.auto-upgrade # daily, the version CI validated
    forge.users.alice
  ];

  nixpkgs.hostPlatform = "x86_64-linux";

  time.timeZone = "UTC"; # such as "Europe/Paris"
  i18n.defaultLocale = "en_US.UTF-8"; # such as "fr_FR.UTF-8"
  services.xserver.xkb.layout = "us"; # such as "fr"
  console.keyMap = "us"; # such as "fr"

  update.flake = "github:alice/nixos";
  # update.mirrors = [ "https://codeberg.org/alice/nixos.git" ]; # other copies of your fork
  # update.signers = [ "ssh-ed25519 AAAA... deploy" ]; # keys signing deploy/<host>; init writes yours
}
