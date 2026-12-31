{ lib, feanor, ... }:

let
  prefixed = namespace: lib.mapAttrs' (name: lib.nameValuePair "${namespace}-${name}");

  appParts =
    part: lib.mapAttrs (_: app: app.${part}) (lib.filterAttrs (_: app: app ? ${part}) feanor.apps);
in
{
  flake.modules = {
    nixos = {
      inherit (feanor) base;
    }
    // prefixed "profiles" feanor.profiles
    // prefixed "features" feanor.features
    // prefixed "hardware" feanor.hardware
    // prefixed "apps" (appParts "system");

    homeManager = prefixed "apps" (appParts "home");
  };
}
