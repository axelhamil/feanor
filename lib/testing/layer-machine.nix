{
  lib,
  inputs,
  config,
}:

let
  inherit (import ../. { inherit lib; }) moduleArgs;
  inherit (import ./pins.nix { inherit lib; }) testStateVersion;
in
{
  layerMachine =
    system: modules:
    inputs.nixpkgs.lib.nixosSystem {
      specialArgs = moduleArgs inputs;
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
