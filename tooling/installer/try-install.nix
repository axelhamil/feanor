{ lib, config, ... }:

let
  inherit (import ../../lib { inherit lib; }) feanorCommand;
  inherit (import ../host-checks/_queries.nix { inherit lib config; }) installerHostsOn;
in
{
  perSystem =
    {
      pkgs,
      self',
      system,
      ...
    }:
    {
      packages = lib.optionalAttrs (system == "x86_64-linux") {
        try-install = feanorCommand pkgs self'.packages.feanor-ci "try-install" {
          command = "try-install";
          runtimeInputs = [
            pkgs.nix
            pkgs.qemu_kvm
            pkgs.swtpm
          ];
          runtimeEnv = {
            INSTALLER_HOSTS = lib.concatStringsSep " " (lib.attrNames (installerHostsOn system));
            KVM_DEVICE = "/dev/kvm";
            FIRMWARE = pkgs.OVMFFull.firmware;
            FIRMWARE_VARS = pkgs.OVMFFull.variables;
          };
        };
      };
    };
}
