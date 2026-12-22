{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs config; }) featureCheck;
in
{
  perSystem = featureCheck "nix-ld" { testScripts = [ ./test.py ]; };
}
