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
  perSystem = featureCheck "printing" {
    machine.environment.persistence."/persist".enable = true;
    testScripts = [ ./test.py ];
  };
}
