{ lib, ... }:

let
  inherit (import ../../lib { inherit lib; }) feanorCommand;
in
{
  perSystem =
    { pkgs, self', ... }:
    {
      packages.upstream = feanorCommand pkgs self'.packages.feanor "upstream" {
        command = "upstream";
        runtimeInputs = [ pkgs.git ];
      };
    };
}
