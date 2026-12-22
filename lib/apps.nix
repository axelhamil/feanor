{ lib }:

{
  appPart = apps: name: part: {
    key = "nixos-forge/apps/${name}/${part}";
    _class = part;
    imports = lib.optional (apps.${name}.${part} != null) apps.${name}.${part};
  };
}
