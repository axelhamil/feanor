{ feanor, ... }:

{
  imports = [
    feanor.profiles.pi # server tuned for a Raspberry Pi
    feanor.features.ssh # key-only SSH server
    # feanor.features.auto-upgrade # daily, no automatic rollback on a Pi
    feanor.hardware.raspberry-pi-5 # Raspberry Pi 5
    feanor.users.alice
  ];

  nixpkgs.hostPlatform = "aarch64-linux";

  time.timeZone = "UTC"; # such as "Europe/Paris"
  i18n.defaultLocale = "en_US.UTF-8"; # such as "fr_FR.UTF-8"
  services.xserver.xkb.layout = "us"; # such as "fr"
  console.keyMap = "us"; # such as "fr"

  # update.flake = "github:alice/nixos";
  # update.signers = [ "ssh-ed25519 AAAA... deploy" ]; # keys signing deploy/<host>; init writes yours
}
