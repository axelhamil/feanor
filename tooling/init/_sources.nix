{ lib, self }:

let
  lock = lib.importJSON (self + "/flake.lock");

  sourceInfo =
    input:
    let
      info = input.sourceInfo or input;
    in
    {
      path = info.outPath;
    }
    // lib.getAttrs (lib.intersectLists (lib.attrNames info) [
      "rev"
      "shortRev"
      "lastModified"
      "lastModifiedDate"
      "narHash"
      "revCount"
    ]) info;

  sourcesFrom =
    key: input:
    lib.foldl' (
      sources: name:
      let
        ref = lock.nodes.${key}.inputs.${name};
      in
      if builtins.isString ref then sources // sourcesFrom ref input.inputs.${name} else sources
    ) { ${key} = sourceInfo input; } (lib.attrNames (lock.nodes.${key}.inputs or { }));
in
removeAttrs (sourcesFrom lock.root self) [ lock.root ]
