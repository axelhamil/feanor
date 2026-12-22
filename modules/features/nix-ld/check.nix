{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib config; }) featureCheck;
in
{
  perSystem = featureCheck "nix-ld" { testScripts = [ ./test.py ]; };
}
