{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) profileCheck;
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
