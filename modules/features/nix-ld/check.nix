{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) featureCheck;
in
{
  perSystem = featureCheck "nix-ld" { testScripts = [ ./test.py ]; };
}
