{ lib, config, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  home.persistence."/persist".directories = [
    (relativeToHome config "${config.xdg.configHome}/cosmic")
    (relativeToHome config "${config.xdg.stateHome}/cosmic")
  ];
}
