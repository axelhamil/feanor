{
  lib,
  inputs ? throw "lib/testing: this helper needs the argument inputs",
  feanor ? throw "lib/testing: this helper needs the argument feanor, the modules of modules/default.nix",
}:

{
  inherit (import ./base-flake.nix { inherit inputs; }) baseFlake;
  inherit (import ./host-machine.nix { inherit lib inputs feanor; }) hostMachine;
  inherit (import ./layer-machine.nix { inherit lib inputs feanor; }) layerMachine;
  inherit (import ./module-check.nix { inherit lib inputs feanor; })
    moduleCheck
    baseCheck
    featureCheck
    profileCheck
    appCheck
    ;
  inherit (import ./pins.nix { inherit lib; }) testRevision testStateVersion;
  inherit (import ./test-machine.nix { inherit lib; })
    qemuBinary
    testMachineScript
    secureMachineScript
    storeOnDiskTest
    diskTest
    ;
  inherit (import ./vm-check.nix { inherit lib inputs; }) vmCheck;
}
