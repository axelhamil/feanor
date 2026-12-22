{ lib, ... }:

let
  root = ../../..;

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

  withoutComment = line: lib.head (lib.splitString "#" line);

  pathsWrittenIn =
    file:
    lib.concatMap (
      line: lib.filter lib.isString (builtins.split "[^A-Za-z0-9_./+-]+" (withoutComment line))
    ) (lib.splitString "\n" (builtins.readFile (root + "/${file}")));

  importedBy =
    index: paths:
    let
      written = pathsWrittenIn index;
      base = if index == "flake.nix" then "" else "${dirOf index}/";
    in
    lib.genAttrs' paths (
      path:
      lib.nameValuePair "${path} is not imported by ${index}" (
        lib.elem "./${lib.removePrefix base path}" written
      )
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

  layers = foldersIn "modules";
  checkLayer = indexed (folder: neighboursIn folder ++ foldersIn folder);
  checkKit = indexed neighboursIn;
in
{
  evalChecks.imports = {
    text = "every file under lib/ and modules/ is imported by its folder\n";
    expect =
      importedBy "flake.nix" (filesIn "modules" ++ layers)
      // lib.mergeAttrsList (map checkLayer layers)
      // checkKit "lib";
  };
}
