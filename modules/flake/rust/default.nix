{ inputs, lib, ... }:

let
  root = ../../../crates;
in
{
  perSystem =
    {
      config,
      pkgs,
      system,
      ...
    }:
    let
      craneLib = inputs.crane.mkLib pkgs;

      src = lib.fileset.toSource {
        inherit root;
        fileset = lib.fileset.unions [
          (craneLib.fileset.commonCargoSources root)
          (lib.fileset.fileFilter (file: file.hasExt "snap") root)
          (root + "/forge-contracts/mirror-urls.json")
          (root + "/forge-contracts/tests/fixtures")
          (root + "/forge-init/tests/fixtures")
          (root + "/forge-ci/tests/fixtures")
          (root + "/forge-ci/src/report/causes.tsv")
          (root + "/deny.toml")
          (root + "/clippy.toml")
        ];
      };

      commonArgs = {
        inherit src;
        pname = "forge";
        version = "0.0.0";
        strictDeps = true;
      };

      cargoArtifacts = craneLib.buildDepsOnly commonArgs;

      builtinsMatchReference = pkgs.writeShellApplication {
        name = "forge-reference";
        runtimeInputs = [ config.packages.forge ];
        text = ''
          names() { sort -u | grep -vx help; }
          forge --help | sed -n '/^Commands:$/,/^$/s/^  \([a-z0-9-]*\) .*/\1/p' | names >built-in
          sed -n 's/^| `forge \([a-z0-9-]*\).*/\1/p' "$1" | names >documented
          diff --label "forge --help" --label docs/reference/forge.md -u built-in documented
        '';
      };
    in
    {
      packages.forge = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          cargoExtraArgs = "--locked -p forge";
          doCheck = false;
          meta.mainProgram = "forge";
        }
      );

      packages.forge-ci = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          pname = "forge-ci";
          cargoExtraArgs = "--locked -p forge-ci";
          doCheck = false;
          meta.mainProgram = "forge-ci";
        }
      );

      packages.forge-apps = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          pname = "forge-apps";
          cargoExtraArgs = "--locked -p forge-apps";
          doCheck = false;
        }
      );

      checks = lib.optionalAttrs (system == "x86_64-linux") {
        rust-clippy = craneLib.cargoClippy (
          commonArgs
          // {
            inherit cargoArtifacts;
            cargoClippyExtraArgs = "--all-targets -- --deny warnings";
          }
        );

        rust-fmt = craneLib.cargoFmt { inherit (commonArgs) src pname version; };

        rust-deny = craneLib.cargoDeny { inherit (commonArgs) src pname version; };

        rust-audit = craneLib.cargoAudit {
          inherit (commonArgs) src pname version;
          inherit (inputs) advisory-db;
        };

        rust-machete = craneLib.mkCargoDerivation {
          inherit (commonArgs) src pname version;
          pnameSuffix = "-machete";
          cargoArtifacts = null;
          doInstallCargoArtifacts = false;
          nativeBuildInputs = [ pkgs.cargo-machete ];
          buildPhaseCargoCommand = "cargo machete";
        };

        forge-reference = pkgs.runCommand "forge-reference" { } ''
          ${lib.getExe builtinsMatchReference} ${../../../docs/reference/forge.md}
          touch $out
        '';

        rust-tests = craneLib.cargoNextest (
          commonArgs
          // {
            inherit cargoArtifacts;
            nativeCheckInputs = [
              pkgs.git
              pkgs.openssh
            ];
            INSTA_UPDATE = "no";
          }
        );
      };
    };
}
