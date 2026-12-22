{ lib, options }:

let
  inherit (import ./pins.nix { inherit lib; }) testStateVersion;
  hostType = options.configurations.nixos.type.nestedTypes.elemType;
in
{
  registryHost =
    name: modules:
    (lib.evalModules {
      modules =
        hostType.getSubModules
        ++ [
          {
            _module.args.name = name;
            stateVersion = testStateVersion;
          }
        ]
        ++ modules;
    }).config;
}
