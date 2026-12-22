{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) persistInEveryHome;
in
{
  apps.direnv.nixos = {
    imports = [ (persistInEveryHome (home: "${home.xdg.dataHome}/direnv")) ];

    programs.direnv.enable = true;
  };
}
