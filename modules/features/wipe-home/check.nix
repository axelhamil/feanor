{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib; }) testRevision diskTest;
  inherit (import ../../flake/hosts/_queries.nix { inherit lib config; }) hostsOn hasDisk;
  inherit (config.features) wipe-home;

  hostConfig = name: config.flake.nixosConfigurations.${name};

  installsKeepingHome = name: hasDisk name && !(hostConfig name).config.impermanence.wipeHome;
in
{
  perSystem =
    { system, ... }:
    {
      checks = lib.concatMapAttrs (name: _: {
        "${name}-wipe-home" =
          diskTest 1500
            ((hostConfig name).extendModules {
              modules = [
                wipe-home
                testRevision
              ];
            }).config.system.build.installTest;
      }) (lib.filterAttrs (name: _: installsKeepingHome name) (hostsOn system));
    };
}
