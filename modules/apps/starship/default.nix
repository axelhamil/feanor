{ config, ... }:

let
  inherit (config.helpers) mkDefaults;
in
{
  imports = [ ./check.nix ];

  apps.starship.homeManager.programs.starship = mkDefaults {
    enable = true;
    presets = [ "plain-text-symbols" ];
  };
}
