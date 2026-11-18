{ inputs, lib, ... }:

let
  root = ../../../crates;
in
{
  perSystem =
    { pkgs, system, ... }:
    let
      craneLib = inputs.crane.mkLib pkgs;

      src = lib.fileset.toSource {
        inherit root;
        fileset = lib.fileset.unions [
          (craneLib.fileset.commonCargoSources root)
          (lib.fileset.fileFilter (file: file.hasExt "snap") root)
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
