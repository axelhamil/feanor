{ lib, config, ... }:

let
  runners = {
    x86_64-linux = "ubuntu-24.04";
    aarch64-linux = "ubuntu-24.04-arm";
  };

  inherit (import ../../lib { inherit lib; }) feanorCommand;
  inherit (import ../host-checks/_queries.nix { inherit lib config; }) hostsOn;

  outsideBuild = [
    "treefmt"
    "perf-regression"
  ];

  buildChecksOn =
    system: lib.subtractLists outsideBuild (lib.attrNames config.flake.checks.${system});

  jobsOn =
    system:
    map (
      check:
      let
        vm = config.flake.checks.${system}.${check} ? driver;
      in
      {
        inherit check system vm;
        runner = runners.${system};
        baseInput = config.flake.checks.${system}.${check}.baseInput or null;
      }
    ) (buildChecksOn system);

  kernelOf = host: config.flake.nixosConfigurations.${host}.config.boot.kernelPackages.kernel;

  kernelsOn =
    system: lib.unique (lib.mapAttrsToList (name: _: (kernelOf name).drvPath) (hostsOn system));

  kernelPinsOf =
    host:
    map (output: {
      name = "kernel-${host}-${output}";
      path = (kernelOf host).${output}.outPath;
    }) (kernelOf host).outputs;

  kernelPins = lib.concatMap kernelPinsOf (lib.attrNames config.flake.nixosConfigurations);

  hostNamesOn = system: lib.attrNames (hostsOn system);

  systemsWithHosts = lib.filter (system: hostsOn system != { }) config.systems;

  checks = import ./_checks.nix { inherit lib; };

  hostChecks = lib.mapAttrs (
    name: host: checks.hostChecksOf config.flake.checks.${host.config.nixpkgs.hostPlatform.system} name
  ) config.flake.nixosConfigurations;

  matrix = lib.concatMap jobsOn config.systems;

  flakyMatrix = map (job: { inherit (job) check system runner; }) (lib.filter (job: job.vm) matrix);

  descriptions = lib.genAttrs (lib.unique (
    map (job: job.check) matrix
    ++ [
      "treefmt"
      "perf-regression"
    ]
  )) (checks.describe hostChecks);
in
{
  imports = [
    ./sync-develop-check.nix
    ./vm-launchers-check.nix
  ];

  flake.ci = {
    inherit
      matrix
      flakyMatrix
      hostChecks
      descriptions
      kernelPins
      ;
    hosts = lib.genAttrs config.systems hostNamesOn;
    kernels = lib.genAttrs config.systems kernelsOn;
    closureMatrix = map (system: {
      inherit system;
      runner = runners.${system};
    }) systemsWithHosts;
    perfMatrix = map (system: {
      inherit system;
      runner = runners.${system};
      inherit (config.flake.checks.${system}.perf-regression) baseInput timeout;
    }) (lib.filter (system: config.flake.checks.${system} ? perf-regression) config.systems);
  };

  perSystem =
    { pkgs, self', ... }:
    {
      packages =
        lib.mapAttrs (feanorCommand pkgs self'.packages.feanor-ci) {
          ci-plan = {
            command = "plan";
            runtimeInputs = [
              pkgs.nix
              pkgs.nix-eval-jobs
            ];
          };
          ci-build = {
            command = "build";
            runtimeInputs = [ pkgs.nix ];
          };
          ci-report.command = "report";
          ci-badges = {
            command = "badges";
            runtimeInputs = [ pkgs.git ];
          };
          drv-unchanged = {
            command = "drv-unchanged";
            runtimeInputs = [
              pkgs.nix
              pkgs.git
            ];
          };
          ci-flaky = {
            command = "flaky";
            runtimeInputs = [ pkgs.nix ];
          };
          ci-flaky-plan = {
            command = "flaky-plan";
            runtimeInputs = [
              pkgs.nix
              pkgs.nix-eval-jobs
              pkgs.git
            ];
          };
          ci-flaky-report = {
            command = "flaky-report";
            runtimeInputs = [ pkgs.git ];
          };
          reproducibility = {
            command = "reproducibility";
            runtimeInputs = [
              pkgs.nix
              pkgs.diffoscopeMinimal
            ];
          };
          ci-promote = {
            command = "promote";
            runtimeInputs = [
              pkgs.git
              pkgs.openssh
            ];
          };
          closure-diff = {
            command = "closure-diff";
            runtimeInputs = [
              pkgs.git
              pkgs.nvd
            ];
          };
          ci-boot-time = {
            command = "boot-time";
            runtimeInputs = [ pkgs.nix ];
          };
          ci-mirror = {
            command = "mirror";
            runtimeInputs = [ pkgs.git ];
          };
          ci-pr-policy = {
            command = "pr-policy";
            runtimeInputs = [ pkgs.gh ];
          };
          ci-pin-kernels = {
            command = "pin-kernels";
            runtimeInputs = [
              pkgs.nix
              pkgs.cachix
            ];
          };
        }
        // {
          sync-develop = pkgs.writeShellApplication {
            name = "sync-develop";
            runtimeInputs = [ pkgs.git ];
            text = builtins.readFile ./sync-develop.sh;
          };
          close-release-pr = pkgs.writeShellApplication {
            name = "close-release-pr";
            runtimeInputs = [
              pkgs.gh
              pkgs.findutils
            ];
            text = builtins.readFile ./close-release-pr.sh;
          };
        };
    };
}
