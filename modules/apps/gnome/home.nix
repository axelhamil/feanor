{ lib, config, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  home.persistence."/persist".directories = [
    (relativeToHome config "${config.xdg.configHome}/dconf")
    (relativeToHome config "${config.xdg.dataHome}/keyrings")
  ];
}
