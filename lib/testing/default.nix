{
  lib,
  inputs ? throw "lib/testing: this helper needs the argument inputs",
  config ? throw "lib/testing: this helper needs the argument config, the flake-parts config",
  options ? throw "lib/testing: this helper needs the argument options, the flake-parts options",
}:

{
  inherit
    (import ./app-machine.nix {
      inherit
        lib
        inputs
        config
        options
        ;
    })
    appMachine
    ;
  inherit (import ./base-flake.nix { inherit inputs; }) baseFlake;
  inherit (import ./layer-machine.nix { inherit lib inputs config; }) layerMachine;
  inherit (import ./module-check.nix { inherit lib inputs config; })
    moduleCheck
    baseCheck
    featureCheck
    profileCheck
    appCheck
    ;
  inherit (import ./pins.nix { inherit lib; }) testRevision testStateVersion;
  inherit (import ./registry-host.nix { inherit lib options; }) registryHost;
  inherit (import ./test-machine.nix { inherit lib; })
    qemuBinary
    testMachineScript
    secureMachineScript
    storeOnDiskTest
    diskTest
    ;
  inherit (import ./vm-check.nix { inherit lib inputs; }) vmCheck;
}
