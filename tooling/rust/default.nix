{ inputs, lib, ... }:

let
  root = ../../crates;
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
          (root + "/feanor-contracts/mirror-urls.json")
          (root + "/feanor-contracts/tests/fixtures")
          (root + "/feanor-init/tests/fixtures")
          (root + "/feanor-ci/tests/fixtures")
          (root + "/feanor-ci/src/report/causes.tsv")
          (root + "/deny.toml")
          (root + "/clippy.toml")
        ];
      };

      commonArgs = {
        inherit src;
        pname = "feanor";
        version = "0.0.0";
        strictDeps = true;
      };

      cargoArtifacts = craneLib.buildDepsOnly commonArgs;

      builtinsMatchReference = pkgs.writeShellApplication {
        name = "feanor-reference";
        runtimeInputs = [ config.packages.feanor ];
        text = ''
          names() { sort -u | grep -vx help; }
          feanor --help | sed -n '/^Commands:$/,/^$/s/^  \([a-z0-9-]*\) .*/\1/p' | names >built-in
          sed -n 's/^| `feanor \([a-z0-9-]*\).*/\1/p' "$1" | names >documented
          diff --label "feanor --help" --label docs/reference/feanor.md -u built-in documented
        '';
      };
    in
    {
      packages.feanor = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          cargoExtraArgs = "--locked -p feanor";
          doCheck = false;
          meta.mainProgram = "feanor";
        }
      );

      packages.feanor-ci = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          pname = "feanor-ci";
          cargoExtraArgs = "--locked -p feanor-ci";
          doCheck = false;
          meta.mainProgram = "feanor-ci";
        }
      );

      packages.feanor-apps = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          pname = "feanor-apps";
          cargoExtraArgs = "--locked -p feanor-apps";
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

        feanor-reference = pkgs.runCommand "feanor-reference" { } ''
          ${lib.getExe builtinsMatchReference} ${../../docs/reference/feanor.md}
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
