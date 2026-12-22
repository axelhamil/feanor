{ lib, config, ... }:

let
  inherit (import ../../../../lib/testing { inherit lib config; }) baseCheck;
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
