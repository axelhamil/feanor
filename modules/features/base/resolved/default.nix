{ lib, ... }:

let
  inherit (import ../../../../lib { inherit lib; }) mkDefaults;
in
{
  imports = [ ./check.nix ];

  base = {
    services.resolved = {
      enable = true;
      settings.Resolve = mkDefaults {
        FallbackDNS = "";
        LLMNR = false;
      };
    };
  };
}
