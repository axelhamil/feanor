{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  imports = [ ./check.nix ];

  apps.delta.homeManager.programs.delta = mkDefaults {
    enable = true;
    enableGitIntegration = true;
    options.navigate = true;
  };
}
