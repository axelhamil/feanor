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
  perSystem = appCheck "gh" {
    machine.impermanence.wipeHome = true;
    testScripts = [ ./test.py ];
  };
}
