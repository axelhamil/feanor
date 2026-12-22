{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) appCheck;
in
{
  perSystem = appCheck "gh" {
    machine.impermanence.wipeHome = true;
    testScripts = [ ./test.py ];
  };
}
