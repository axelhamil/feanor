{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs config; })
    testRevision
    storeOnDiskTest
    diskTest
    layerMachine
    ;
  inherit (config) features;

  testSwap.hibernate.swapSize = lib.mkForce "1G";

  resumeTest =
    { lib, ... }:
    {
      imports = [ storeOnDiskTest ];

      disko.tests.extraConfig = {
        powerManagement.powerDownCommands = "systemctl --no-block stop backdoor.service";
        powerManagement.resumeCommands = "systemctl --no-block restart backdoor.service";
      };

      disko.tests.extraChecks = lib.mkAfter (builtins.readFile ./resume-test.py);
    };

  hibernatingMachine =
    system:
    layerMachine system [
      features.disk
      features.hibernate
      testSwap
      resumeTest
      testRevision
      {
        networking.hostName = "hibernate";
        zramSwap.enable = true;
      }
    ];
in
{
  perSystem =
    { system, ... }:
    {
      checks = lib.optionalAttrs (system == "x86_64-linux") {
        feature-hibernate = diskTest 1300 (hibernatingMachine system).config.system.build.installTest;
      };
    };
}
