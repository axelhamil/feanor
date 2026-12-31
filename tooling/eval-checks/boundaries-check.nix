{ lib, ... }:

let
  inherit (import ./_paths.nix { inherit lib; }) targetsOf;

  root = ../..;

  exceptions = {
    "modules/features/auto-upgrade/default.nix" = [ "crates/feanor-contracts/mirror-urls.json" ];
    "modules/features/auto-upgrade/sources-check.nix" = [
      "crates/feanor-contracts/tests/fixtures/mirror-urls-examples.json"
    ];
  };

  indexes = [
    "modules/default.nix"
    "modules/checks.nix"
  ];

  filesUnder =
    folder:
    lib.concatLists (
      lib.mapAttrsToList (
        name: type:
        let
          path = "${folder}/${name}";
        in
        if type == "directory" then filesUnder path else lib.optional (lib.hasSuffix ".nix" name) path
      ) (builtins.readDir (root + "/${folder}"))
    );

  isIn = folder: path: path == folder || lib.hasPrefix "${folder}/" path;
  isInAny = folders: path: lib.any (folder: isIn folder path) folders;

  isTest = file: lib.hasSuffix "check.nix" file || lib.hasSuffix "-test.nix" file;

  folderOfModule = path: lib.concatStringsSep "/" (lib.take 3 (lib.splitString "/" path));

  crossesModules =
    file: target:
    isIn "modules" target
    && !lib.elem file indexes
    && folderOfModule target != folderOfModule file
    && !(isIn "modules/profiles" file && lib.hasPrefix "modules/profiles/" target);

  rules = [
    {
      from = [ "modules" ];
      says = "modules/ imports only modules/ and lib/";
      breaks =
        _: target:
        !isInAny [
          "modules"
          "lib"
        ] target;
    }
    {
      from = [ "modules" ];
      says = "a module folder imports no other, except a profile built on a profile";
      breaks = crossesModules;
    }
    {
      from = [ "modules" ];
      says = "only a test (check.nix, *-check.nix, *-test.nix) imports lib/testing";
      breaks = file: target: !isTest file && isIn "lib/testing" target;
    }
    {
      from = [ "modules" ];
      says = "only modules/checks.nix or a test imports a test";
      breaks = file: target: !isTest file && file != "modules/checks.nix" && isTest target;
    }
    {
      from = [ "lib" ];
      says = "lib/ imports nothing outside lib/";
      breaks = _: target: !isIn "lib" target;
    }
    {
      from = [
        "hosts"
        "users"
      ];
      says = "hosts/ and users/ import nothing of tooling/";
      breaks = _: isIn "tooling";
    }
  ];

  offendersOf =
    rule: file:
    map (target: "${file} imports ${target}: ${rule.says}") (
      lib.filter (rule.breaks file) (lib.subtractLists (exceptions.${file} or [ ]) (targetsOf root file))
    );

  offenders = lib.concatMap (
    rule: lib.concatMap (offendersOf rule) (lib.concatMap filesUnder rule.from)
  ) rules;
in
{
  evalChecks.boundaries = {
    text = "modules/ imports lib/, lib/ imports itself, hosts/ and users/ import no tooling/\n";
    expect = lib.genAttrs offenders (_: false);
  };
}
