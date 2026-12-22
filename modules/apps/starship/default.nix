{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  imports = [ ./check.nix ];

  apps.starship.homeManager.programs.starship = mkDefaults {
    enable = true;
    presets = [ "plain-text-symbols" ];
  };
}
