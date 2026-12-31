{
  lib,
  inputs,
  feanor,
}:

let
  inherit (import ./pins.nix { inherit lib; }) testStateVersion;
  inherit (import ./vm-check.nix { inherit lib inputs; }) vmCheck;
  inherit (feanor)
    base
    profiles
    features
    apps
    ;

  appNode =
    app: machine:
    { lib, ... }:
    {
      imports = [
        base
      ]
      ++ lib.optional (apps.${app} ? system) apps.${app}.system
      ++ [ machine ];
      users.users.tester.isNormalUser = true;
      home-manager.users.tester = {
        imports = lib.optional (apps.${app} ? home) apps.${app}.home;
        home.stateVersion = testStateVersion;
      };
      virtualisation.memorySize = lib.mkDefault 2048;
    };

  layerNode =
    layer: name: machine:
    {
      base.imports = [
        base
        machine
      ];
      feature.imports = [
        base
        features.${name}
        machine
      ];
      profile.imports = [
        base
        profiles.${name}
        { virtualisation.cores = 2; }
        machine
      ];
      app = appNode name machine;
    }
    .${layer}
      or (throw "lib/testing moduleCheck: layer is one of base, feature, profile, app, not ${layer}");

  moduleCheck =
    layer: name:
    {
      machine ? { },
      ...
    }@check:
    vmCheck "${layer}-${name}" (
      removeAttrs check [ "machine" ] // { nodes.machine = layerNode layer name machine; }
    );
in
{
  inherit moduleCheck;

  baseCheck = moduleCheck "base";
  featureCheck = moduleCheck "feature";
  profileCheck = moduleCheck "profile";
  appCheck = moduleCheck "app";
}
