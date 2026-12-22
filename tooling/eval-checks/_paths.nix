{ lib }:

let
  withoutComment = line: lib.head (lib.splitString "#" line);

  pathsIn = line: lib.filter lib.isString (builtins.split "[^A-Za-z0-9_./+-]+" (withoutComment line));

  resolve =
    folder: path:
    lib.concatStringsSep "/" (
      lib.foldl' (
        parts: part:
        if part == ".." then
          lib.dropEnd 1 parts
        else if
          lib.elem part [
            ""
            "."
          ]
        then
          parts
        else
          parts ++ [ part ]
      ) (lib.remove "." (lib.splitString "/" folder)) (lib.splitString "/" path)
    );

  roots = [
    "crates"
    "hosts"
    "lib"
    "modules"
    "tooling"
    "users"
  ];

  namesRoot = path: lib.any (name: lib.hasPrefix "/${name}/" "${path}/") roots;

  isRelative = path: lib.hasPrefix "./" path || lib.hasPrefix "../" path;

  fromSelf = line: lib.hasInfix "self" (withoutComment line);

  targetsOnLine =
    folder: line:
    map (resolve folder) (lib.filter isRelative (pathsIn line))
    ++ lib.optionals (fromSelf line) (map (resolve ".") (lib.filter namesRoot (pathsIn line)));
in
{
  pathsWrittenIn = file: lib.concatMap pathsIn (lib.splitString "\n" (builtins.readFile file));

  targetsOf =
    root: file:
    lib.unique (
      lib.concatMap (targetsOnLine (dirOf file)) (
        lib.splitString "\n" (builtins.readFile (root + "/${file}"))
      )
    );
}
