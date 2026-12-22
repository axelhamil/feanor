{ lib }:

let
  header = ''
    # Options

    Every option this flake adds, next to [those of NixOS](https://search.nixos.org/options) and [home-manager](https://home-manager-options.extranix.com). Set one in a host, `modules/hosts/<host>/default.nix`. One marked home-manager goes in `home-manager.users.<you>`, in your person's file.

    An option exists once the module that declares it is imported; every host imports those of `modules/features/base`.

    Generated from the modules by `nix run .#options-doc`: do not edit by hand.
  '';

  isUnder = root: file: lib.hasPrefix "${root}/" (toString file);

  declaredUnder =
    root: option:
    let
      written = lib.filter (file: file != null) (
        map (position: position.file) option.declarationPositions
      );
    in
    option.declarations != [ ] && lib.all (isUnder root) (option.declarations ++ written);

  isAlias = option: lib.hasPrefix "Alias of " (option.description or "");

  showsSubOptions =
    option:
    lib.elem (option.visible or true) [
      true
      "transparent"
    ];

  subOptionsOf =
    option:
    lib.optionalAttrs (!isAlias option && showsSubOptions option) (
      option.type.getSubOptions option.loc
    );

  documentationOf = option: lib.head (lib.optionAttrSetToDocList { inherit option; });

  ownOptions =
    root: options:
    lib.concatMap (
      option:
      lib.optional (declaredUnder root option) (documentationOf option)
      ++ ownOptions root (subOptionsOf option)
    ) (lib.collect lib.isOption options);

  withoutUserName =
    option:
    let
      loc = lib.tail option.loc;
    in
    option
    // {
      inherit loc;
      name = lib.showOption loc;
    };

  described =
    options:
    let
      silent = lib.filter (option: option.description == null) options;
    in
    lib.throwIf (silent != [ ]) "options-doc: no description for ${
      lib.concatMapStringsSep ", " (option: option.name) silent
    }; write one where the option is declared" options;

  isShown = option: option.visible && !option.internal;

  indented = line: lib.optionalString (lib.trim line != "") "  ${line}";

  code =
    text:
    if lib.hasInfix "\n" text then
      "\n\n  ```nix\n${
        lib.concatMapStringsSep "\n" indented (lib.splitString "\n" (lib.trim text))
      }\n  ```\n"
    else
      " `${text}`";

  shown = value: if value._type == "literalMD" then " ${value.text}" else code value.text;

  valueLine =
    label: option: field:
    lib.optional (option ? ${field}) "- ${label}:${shown option.${field}}";

  linkTo =
    root: file:
    let
      path = lib.removePrefix "${root}/" (toString file);
    in
    "[`${path}`](../../${path})";

  section = root: option: ''
    ### `${option.name}`

    ${lib.trim option.description}

    ${lib.concatStringsSep "\n" (
      [
        "- Type: `${
          lib.replaceStrings [ "\n" ] [ "\\n" ] option.type
        }`${lib.optionalString option.readOnly ", read-only"}"
      ]
      ++ valueLine "Default" option "default"
      ++ valueLine "Example" option "example"
      ++ [ "- Declared in ${lib.concatMapStringsSep ", " (linkTo root) option.declarations}" ]
    )}
  '';

  group =
    root: suffix: prefix: options:
    "## `${prefix}.*`${suffix}\n\n${lib.concatMapStringsSep "\n" (section root) options}";

  groups =
    root: suffix: options:
    lib.mapAttrsToList (group root suffix) (
      lib.groupBy (option: lib.head option.loc) (lib.filter isShown (described options))
    );
in
{
  referenceOf =
    { root, options }:
    let
      system = ownOptions root options;
      home = map withoutUserName (ownOptions root (options.home-manager.users.type.getSubOptions [ ]));
    in
    builtins.unsafeDiscardStringContext (
      lib.concatStringsSep "\n" ([ header ] ++ groups root "" system ++ groups root ", home-manager" home)
    );
}
