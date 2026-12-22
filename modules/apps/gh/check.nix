{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib config; }) appCheck;
in
{
  perSystem = appCheck "gh" {
    machine.impermanence.wipeHome = true;
    testScripts = [ ./test.py ];
  };
}
