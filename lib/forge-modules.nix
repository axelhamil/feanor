{ lib }:

let
  published = class: namespace: name: module: {
    key = "nixos-forge/${namespace}/${name}";
    _class = class;
    imports = [ module ];
  };

  publishedApp =
    name: parts:
    let
      system = published "nixos" "apps" "${name}/system" parts.system;
      home = published "homeManager" "apps" "${name}/home" parts.home;

      forEveryUser = {
        key = "nixos-forge/apps/${name}";
        _class = "nixos";
        imports = lib.optional (parts ? system) parts.system;
        home-manager.sharedModules = lib.optional (parts ? home) home;
      };
    in
    {
      __functor = _: _: forEveryUser;
    }
    // lib.optionalAttrs (parts ? system) { inherit system; }
    // lib.optionalAttrs (parts ? home) { inherit home; };
in
{
  forgeModules =
    { modules, users }:
    {
      base = {
        key = "nixos-forge/base";
        _class = "nixos";
        imports = modules.base;
      };

      profiles = lib.mapAttrs (published "nixos" "profiles") modules.profiles;
      features = lib.mapAttrs (published "nixos" "features") modules.features;
      hardware = lib.mapAttrs (published "nixos" "hardware") modules.hardware;
      apps = lib.mapAttrs publishedApp modules.apps;
      users = lib.mapAttrs (published "nixos" "users") users;
    };
}
