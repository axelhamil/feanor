{
  lib,
  inputs,
  config,
}:

let
  inherit (import ./pins.nix { inherit lib; }) testStateVersion;
in
{
  layerMachine =
    system: modules:
    inputs.nixpkgs.lib.nixosSystem {
      modules = [
        config.base
        {
          nixpkgs.hostPlatform = system;
          system.stateVersion = testStateVersion;
        }
      ]
      ++ modules;
    };
}
