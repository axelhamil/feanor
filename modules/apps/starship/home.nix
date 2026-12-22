{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  programs.starship = mkDefaults {
    enable = true;
    presets = [ "plain-text-symbols" ];
  };
}
