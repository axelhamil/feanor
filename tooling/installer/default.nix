{
  lib,
  inputs,
  self,
  config,
  ...
}:

let
  inherit (import ../host-checks/_queries.nix { inherit lib config; })
    installerHostsOn
    accountsToInstall
    ;
  installerSystem = import ./_system.nix {
    inherit
      lib
      inputs
      self
      accountsToInstall
      ;
  };
in
{
  imports = [
    ./accounts-check.nix
    ./check.nix
    ./guided-check.nix
    ./guided.nix
    ./keyboard-check.nix
    ./try-install.nix
  ];

  perSystem =
    { system, ... }:
    {
      packages = lib.mapAttrs' (
        name: _:
        lib.nameValuePair "installer-${name}"
          (installerSystem config.flake.nixosConfigurations.${name} [ ]).config.system.build.isoImage
      ) (installerHostsOn system);
    };
}
