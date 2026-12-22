{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib config; }) featureCheck;
in
{
  perSystem = featureCheck "printing" {
    machine.environment.persistence."/persist".enable = true;
    testScripts = [ ./test.py ];
  };
}
