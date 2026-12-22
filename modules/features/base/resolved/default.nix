{ config, ... }:

let
  inherit (config.helpers) mkDefaults;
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
