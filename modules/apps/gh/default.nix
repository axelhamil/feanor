{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  imports = [ ./check.nix ];

  apps.gh.homeManager =
    { lib, config, ... }:
    {
      programs.gh.enable = lib.mkDefault true;

      home.persistence."/persist".directories = [
        {
          directory = relativeToHome config "${config.xdg.configHome}/gh";
          mode = "0700";
        }
      ];
    };
}
