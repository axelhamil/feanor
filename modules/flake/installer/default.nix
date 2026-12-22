{
  lib,
  inputs,
  self,
  config,
  ...
}:

let
  inherit (import ../hosts/_queries.nix { inherit lib config; }) installerHostsOn;
  installerSystem = import ./_system.nix {
    inherit
      lib
      inputs
      self
      config
      ;
  };
in
{
  imports = [
    ./check.nix
    ./try-install.nix
  ];

  options.installer.testedHosts = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    default = [ ];
    example = [ "example-server" ];
    description = "Hosts whose installer ISO gets a `<host>-installer` check: it boots the ISO, installs on a blank disk and boots the result. Each one builds a whole ISO in CI, so keep it to a light host.";
  };

  config.perSystem =
    { system, ... }:
    {
      packages = lib.mapAttrs' (
        name: _:
        lib.nameValuePair "installer-${name}"
          (installerSystem config.flake.nixosConfigurations.${name} [ ]).config.system.build.isoImage
      ) (installerHostsOn system);
    };
}
