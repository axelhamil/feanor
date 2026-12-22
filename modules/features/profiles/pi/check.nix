{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../../lib/testing { inherit lib inputs forge; }) profileCheck;
in
{
  perSystem = profileCheck "pi" {
    machine.nix.buildMachines = [
      {
        hostName = "builder.example";
        system = "aarch64-linux";
        sshUser = "builder";
      }
    ];
    testScripts = [
      ../server/test.py
      ./test.py
    ];
  };
}
