{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib; }) testRevision diskTest;
  inherit (import ./_queries.nix { inherit lib config; }) hostsOn hasDisk;

  hostConfig = name: config.flake.nixosConfigurations.${name};

  testSwap.hibernate.swapSize = lib.mkForce "1G";

  hibernatesOnDisk = name: hasDisk name && (hostConfig name).options ? hibernate;
in
{
  perSystem =
    { system, ... }:
    {
      checks = lib.concatMapAttrs (name: _: {
        "${name}-disk" = lib.mkForce (
          diskTest 1500
            ((hostConfig name).extendModules {
              modules = [
                testSwap
                testRevision
              ];
            }).config.system.build.installTest
        );
      }) (lib.filterAttrs (name: _: hibernatesOnDisk name) (hostsOn system));
    };
}
