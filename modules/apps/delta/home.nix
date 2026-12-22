{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  programs.delta = mkDefaults {
    enable = true;
    enableGitIntegration = true;
    options.navigate = true;
  };
}
