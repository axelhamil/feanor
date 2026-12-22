{ lib, ... }:

let
  inherit (import ../../../../lib { inherit lib; }) mkDefaults;
in
{
  services.resolved = {
    enable = true;
    settings.Resolve = mkDefaults {
      FallbackDNS = "";
      LLMNR = false;
    };
  };
}
