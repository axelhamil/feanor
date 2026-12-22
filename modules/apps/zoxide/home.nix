{ lib, config, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  programs.zoxide.enable = lib.mkDefault true;

  home.persistence."/persist".directories = [
    (relativeToHome config "${config.xdg.dataHome}/zoxide")
  ];
}
