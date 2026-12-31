{
  lib,
  inputs,
  feanor,
}:

let
  inherit (import ../. { inherit lib; }) mkHost;
  inherit (import ./pins.nix { inherit lib; }) testStateVersion;

  bootable = {
    nixpkgs.hostPlatform = lib.mkDefault "x86_64-linux";
    system.stateVersion = testStateVersion;
    boot.loader.grub.enable = false;
    fileSystems."/" = lib.mkDefault {
      device = "/dev/disk/by-label/root";
      fsType = "ext4";
    };
    users.users.tester.isNormalUser = true;
    home-manager.users.tester = { };
  };
in
{
  hostMachine =
    name: host:
    (mkHost inputs feanor name {
      imports = [
        bootable
        host
      ];
    }).config;
}
