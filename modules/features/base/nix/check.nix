{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../../lib/testing { inherit lib inputs forge; }) baseCheck;
in
{
  perSystem = baseCheck "nix" {
    machine.specialisation.forked.configuration = {
      nix.optimise.automatic = false;
      programs.nh.clean.extraArgs = "--keep 3";
    };
    testScripts = [ ./test.py ];
  };
}
