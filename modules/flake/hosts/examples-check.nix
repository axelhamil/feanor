{
  lib,
  hosts,
  forge,
  ...
}:

let
  exampleHosts = lib.filterAttrs (name: _: lib.hasPrefix "example" name) hosts;

  shipped =
    lib.concatMap
      (namespace: map (name: "forge.${namespace}.${name}") (lib.attrNames forge.${namespace}))
      [
        "profiles"
        "features"
        "hardware"
        "apps"
      ];

  hasLine =
    lines: module:
    lib.any (line: builtins.match " *(# +)?${lib.escapeRegex module} # .+" line != null) lines;

  missingIn =
    name: host:
    let
      lines = lib.splitString "\n" (builtins.readFile (host + "/default.nix"));
    in
    map (module: "modules/hosts/${name}/default.nix lacks a line for ${module}") (
      lib.filter (module: !hasLine lines module) shipped
    );

  missing = lib.concatLists (lib.mapAttrsToList missingIn exampleHosts);
in
{
  evalChecks = lib.mkIf (exampleHosts != { }) {
    example-hosts = {
      text = lib.concatLines (lib.attrNames exampleHosts);
      expect.${
        "every example host has a line `forge.<namespace>.<name> # description`, enabled or commented out, for every profile, feature, hardware module and app:\n"
        + lib.concatStringsSep "\n" missing
      } =
        missing == [ ];
    };
  };
}
