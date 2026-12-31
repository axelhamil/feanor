{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) appCheck;
in
{
  perSystem = appCheck "nix-index" { testScripts = [ ./test.py ]; };
}
