{ lib, config, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  home.persistence."/persist".directories = [
    ".steam"
    (relativeToHome config "${config.xdg.dataHome}/Steam")
  ];
}
