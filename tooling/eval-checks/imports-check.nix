{ lib, ... }:

let
  inherit (import ./_paths.nix { inherit lib; }) pathsWrittenIn;

  root = ../..;

  isLoaded = name: !lib.hasPrefix "_" name;

  entriesOf =
    folder: lib.filterAttrs (name: _: isLoaded name) (builtins.readDir (root + "/${folder}"));

  foldersIn =
    folder:
    lib.filter holdsNix (
      map (name: "${folder}/${name}") (
        lib.attrNames (lib.filterAttrs (_: type: type == "directory") (entriesOf folder))
      )
    );

  filesIn =
    folder:
    map (name: "${folder}/${name}") (
      lib.attrNames (
        lib.filterAttrs (name: type: type != "directory" && lib.hasSuffix ".nix" name) (entriesOf folder)
      )
    );

  holdsNix = folder: filesIn folder != [ ] || foldersIn folder != [ ];

  names =
    index: path:
    let
      base = if index == "flake.nix" then "" else "${dirOf index}/";
    in
    lib.elem "./${lib.removePrefix base path}" written.${index};

  indexes = [
    "flake.nix"
    "modules/checks.nix"
    "modules/default.nix"
  ]
  ++ lib.filter (lib.hasSuffix "/default.nix") (
    lib.concatMap filesUnder ([ "lib" ] ++ indexedRoots ++ moduleLayers)
  );

  written = lib.genAttrs indexes (index: pathsWrittenIn (root + "/${index}"));

  filesUnder = folder: filesIn folder ++ lib.concatMap filesUnder (foldersIn folder);

  importedBy =
    index: paths:
    lib.genAttrs' paths (
      path: lib.nameValuePair "${path} is not imported by ${index}" (names index path)
    );

  indexed =
    listed: folder:
    let
      index = "${folder}/default.nix";
      own =
        if lib.elem index (filesIn folder) then
          importedBy index (listed folder)
        else
          { "${folder} has no default.nix, so nothing imports what it holds" = false; };
    in
    lib.mergeAttrsList ([ own ] ++ map (indexed listed) (foldersIn folder));

  neighboursIn = folder: lib.remove "${folder}/default.nix" (filesIn folder);

  checkRoot = indexed (folder: neighboursIn folder ++ foldersIn folder);
  checkKit = indexed neighboursIn;

  moduleOf = file: if baseNameOf file == "default.nix" then dirOf file else file;

  namedBeside =
    module:
    let
      index = "${dirOf module}/default.nix";
    in
    written ? ${index} && names index module;

  checkModules =
    layer:
    lib.genAttrs' (filesUnder layer) (
      file:
      let
        module = moduleOf file;
      in
      lib.nameValuePair
        "${file} is named neither by modules/default.nix, nor by modules/checks.nix, nor by the default.nix beside it"
        (names "modules/default.nix" module || names "modules/checks.nix" module || namedBeside module)
    );

  looseModules = lib.subtractLists indexes (filesIn "modules");

  moduleLayers = foldersIn "modules";

  indexedRoots = [
    "hosts"
    "users"
    "tooling"
  ];
in
{
  evalChecks.imports = {
    text = "every file under lib/, modules/, hosts/, users/ and tooling/ is imported by hand\n";
    expect =
      importedBy "flake.nix" (
        [
          "lib"
          "modules"
          "modules/checks.nix"
        ]
        ++ indexedRoots
      )
      // lib.mergeAttrsList (map checkRoot indexedRoots)
      // lib.genAttrs' looseModules (
        file: lib.nameValuePair "${file} is loose in modules/: move it to the folder of its tool" false
      )
      // lib.mergeAttrsList (map checkModules moduleLayers)
      // checkKit "lib";
  };
}
