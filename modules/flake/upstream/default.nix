{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) forgeCommand;
in
{
  perSystem =
    { pkgs, self', ... }:
    {
      packages.upstream = forgeCommand pkgs self'.packages.forge "upstream" {
        command = "upstream";
        runtimeInputs = [ pkgs.git ];
      };
    };
}
