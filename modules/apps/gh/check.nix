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
  perSystem = appCheck "gh" {
    machine.impermanence.wipeHome = true;
    testScripts = [ ./test.py ];
  };
}
