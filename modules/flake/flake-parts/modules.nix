{ lib, forge, ... }:

let
  prefixed = namespace: lib.mapAttrs' (name: lib.nameValuePair "${namespace}-${name}");

  appParts =
    part: lib.mapAttrs (_: app: app.${part}) (lib.filterAttrs (_: app: app ? ${part}) forge.apps);
in
{
  flake.modules = {
    nixos = {
      inherit (forge) base;
    }
    // prefixed "profiles" forge.profiles
    // prefixed "features" forge.features
    // prefixed "hardware" forge.hardware
    // prefixed "apps" (appParts "system");

    homeManager = prefixed "apps" (appParts "home");
  };
}
