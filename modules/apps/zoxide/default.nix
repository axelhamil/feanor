{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  apps.zoxide.homeManager =
    { config, lib, ... }:
    {
      programs.zoxide.enable = lib.mkDefault true;

      home.persistence."/persist".directories = [
        (relativeToHome config "${config.xdg.dataHome}/zoxide")
      ];
    };
}
