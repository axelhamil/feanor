{
  lib,
  inputs,
  self,
  config,
  ...
}:

let
  inherit (import ../host-checks/_queries.nix { inherit lib config; }) installerHostsOn accountsOf;
  installerSystem = import ./_system.nix {
    inherit
      lib
      inputs
      self
      accountsOf
      ;
  };
in
{
  imports = [
    ./check.nix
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
