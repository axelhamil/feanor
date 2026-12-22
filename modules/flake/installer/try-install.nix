{ lib, config, ... }:

let
  inherit (config.helpers) forgeCommand installerHostsOn;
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
        try-install = forgeCommand pkgs self'.packages.forge-ci "try-install" {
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
