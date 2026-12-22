{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs config; }) appCheck;
in
{
  perSystem = appCheck "nix-index" { testScripts = [ ./test.py ]; };
}
