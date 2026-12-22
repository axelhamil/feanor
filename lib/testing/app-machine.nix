{
  lib,
  inputs,
  config,
  options,
}:

let
  inherit (import ../. { inherit lib; }) registryMachine;
  inherit (import ./registry-host.nix { inherit lib options; }) registryHost;
in
{
  appMachine =
    name: hostFields: personApps:
    (registryMachine inputs (registryHost name [
      {
        users.${lib.head (lib.attrNames config.users)}.apps = personApps;
        module = {
          fileSystems."/" = lib.mkDefault {
            device = "/dev/disk/by-label/${name}";
            fsType = "ext4";
          };
          boot.loader.grub.enable = false;
        };
      }
      hostFields
    ]) [ ]).config;
}
