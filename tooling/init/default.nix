{ lib, self, ... }:

let
  inherit (import ../../lib { inherit lib; }) feanorCommand;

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

  sources = removeAttrs (sourcesFrom lock.root self) [ lock.root ];

  forkFlake = pkgs: ''
    (import ${./_call-fork.nix} {
      lockFile = fork + "/flake.lock";
      sources = builtins.fromJSON (builtins.readFile ${pkgs.writeText "fork-sources.json" (builtins.toJSON sources)});
      inherit fork;
    })
  '';

  forkToplevels =
    pkgs:
    pkgs.writeText "fork-toplevels.nix" ''
      fork:
      builtins.mapAttrs (_: host: host.config.system.build.toplevel.drvPath) ${forkFlake pkgs}.nixosConfigurations
    '';

  forkPerfSystems =
    pkgs:
    pkgs.writeText "fork-perf-systems.nix" ''
      fork:
      map (job: job.system) ${forkFlake pkgs}.ci.perfMatrix
    '';
in
{
  perSystem =
    {
      pkgs,
      config,
      system,
      ...
    }:
    {
      packages.init = feanorCommand pkgs config.packages.feanor "init" {
        command = "init";
        runtimeInputs = [
          pkgs.git
          pkgs.openssh
        ];
      };

      checks = lib.optionalAttrs (system == "x86_64-linux" && builtins.pathExists ../../hosts/example) {
        init =
          let
            test = pkgs.writeShellApplication {
              name = "init-test";
              runtimeInputs = [
                config.packages.init
                config.packages.feanor
                pkgs.git
                pkgs.gnugrep
                pkgs.gnused
                pkgs.coreutils
                pkgs.openssh
                pkgs.nixfmt
              ];
              runtimeEnv = {
                SOURCE = "${self}";
                NIX_INSTANTIATE = lib.getExe' pkgs.nix "nix-instantiate";
                FORK_TOPLEVELS = "${forkToplevels pkgs}";
                FORK_PERF_SYSTEMS = "${forkPerfSystems pkgs}";
              };
              text = builtins.readFile ./init-test.sh;
            };
          in
          pkgs.runCommand "init" { } ''
            HOME=$TMPDIR ${lib.getExe test}
            touch $out
          '';
      };
    };
}
