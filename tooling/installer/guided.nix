{
  lib,
  inputs,
  self,
  config,
  feanor,
  ...
}:

let
  inherit (import ../host-checks/_queries.nix { inherit lib config; })
    installerHostsOn
    accountsToInstall
    ;
  guidedSystem = import ./_guided-system.nix {
    inherit
      lib
      inputs
      self
      feanor
      accountsToInstall
      ;
    hosts = installerHostsOn "x86_64-linux";
  };

  sizeBudget = 1600 * 1024 * 1024;
in
{
  perSystem =
    { pkgs, system, ... }:
    let
      guided = guidedSystem { };
      iso = guided.config.system.build.isoImage;
    in
    lib.optionalAttrs (system == "x86_64-linux") {
      packages.installer = iso;

      checks.guided-installer-size = pkgs.runCommand "guided-installer-size" { } ''
        size=$(stat -c %s ${iso}/iso/${guided.config.image.fileName})
        echo "the guided ISO takes $size bytes, out of ${toString sizeBudget}"
        [ "$size" -le ${toString sizeBudget} ]
        echo "$size" > $out
      '';
    };
}
