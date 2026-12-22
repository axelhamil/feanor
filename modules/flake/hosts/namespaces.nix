{ lib, ... }:

let
  inherit (lib) mkOption types;

  index = import ../../default.nix;

  published = field: name: module: {
    key = "nixos-forge/${field}/${name}";
    _class = "nixos";
    imports = [ module ];
  };

  nixosNamespace =
    field: description:
    mkOption {
      type = types.lazyAttrsOf types.deferredModule;
      default = { };
      apply = lib.mapAttrs (published field);
      inherit description;
    };
in
{
  options = {
    base = mkOption {
      type = types.deferredModule;
      default = { };
      apply = published "base" "base";
      description = "NixOS config of every host, the tools `modules/default.nix` lists in `base`.";
    };

    profiles = nixosNamespace "profiles" "Roles a host names in `profile`, one folder each under `modules/features/profiles/<name>`.";

    features = nixosNamespace "features" "NixOS modules a host names in `features`, one folder each under `modules/features/<name>`.";

    hardware = nixosNamespace "hardware" "Hardware modules a host names in `hardware`, one folder each under `modules/features/hardware/<name>`.";

    apps = mkOption {
      type = types.attrsOf (
        types.submodule {
          options = {
            nixos = mkOption {
              type = types.nullOr types.deferredModule;
              default = null;
              description = "NixOS part of the app (`system.nix`), imported once by every host that names it; `null` when the app has none.";
            };

            homeManager = mkOption {
              type = types.nullOr types.deferredModule;
              default = null;
              description = "home-manager part of the app (`home.nix`), imported once for every user who gets it; `null` when the app has none.";
            };
          };
        }
      );
      default = { };
      description = "Apps a host or user names in `apps`, with their config, one folder each under `modules/apps/<name>`.";
    };
  };

  config = {
    base = lib.mkMerge index.base;
    inherit (index) profiles features hardware;
    apps = lib.mapAttrs (_: app: {
      nixos = app.system or null;
      homeManager = app.home or null;
    }) index.apps;
  };
}
