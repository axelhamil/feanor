{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) featureCheck;
in
{
  perSystem = featureCheck "nix-ld" { testScripts = [ ./test.py ]; };
}
