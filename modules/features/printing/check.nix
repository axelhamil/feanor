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
  perSystem = featureCheck "printing" {
    machine.environment.persistence."/persist".enable = true;
    testScripts = [ ./test.py ];
  };
}
