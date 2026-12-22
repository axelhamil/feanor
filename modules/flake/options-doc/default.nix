{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) layerMachine;
  inherit (import ./_reference.nix { inherit lib; }) referenceOf;

  everyModule = lib.concatMap lib.attrValues [
    forge.profiles
    forge.features
    forge.hardware
    forge.apps
  ];

  reference = referenceOf {
    root = inputs.self.outPath;
    inherit (layerMachine "x86_64-linux" everyModule) options;
  };
in
{
  perSystem =
    {
      pkgs,
      system,
      ...
    }:
    let
      page = pkgs.writeText "options.md" reference;
    in
    {
      packages.options-doc = pkgs.writeShellApplication {
        name = "options-doc";
        runtimeInputs = [ pkgs.coreutils ];
        text = ''
          install -m 644 ${page} docs/reference/options.md
        '';
      };

      checks = lib.optionalAttrs (system == "x86_64-linux") {
        options-doc = pkgs.runCommand "options-doc" { } ''
          if ! diff -u ${../../../docs/reference/options.md} ${page}; then
            echo "docs/reference/options.md is stale: run nix run .#options-doc" >&2
            exit 1
          fi
          touch $out
        '';
      };
    };
}
