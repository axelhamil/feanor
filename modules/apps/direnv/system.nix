{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) persistInEveryHome;
in
{
  imports = [ (persistInEveryHome (home: "${home.xdg.dataHome}/direnv")) ];

  programs.direnv.enable = true;
}
