{
  lib,
  inputs,
  config,
}:

let
  inherit (import ../. { inherit lib; }) appPart;
  inherit (import ./pins.nix { inherit lib; }) testStateVersion;
  inherit (import ./vm-check.nix { inherit lib inputs; }) vmCheck;
  inherit (config)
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
        (appPart apps app "nixos")
        machine
      ];
      users.users.tester.isNormalUser = true;
      home-manager.users.tester = {
        imports = [ (appPart apps app "homeManager") ];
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
