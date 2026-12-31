{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) hostMachine;

  machineOn =
    system:
    hostMachine "agents" {
      imports = [ feanor.apps.agents ];
      nixpkgs.hostPlatform = system;
      update.flake = "/home/tester/nixos";
      agents.installed = lib.attrNames (import ./_catalogue.nix);
    };
in
{
  perSystem =
    { pkgs, system, ... }:
    {
      checks.agents-catalogue =
        pkgs.runCommand "agents-catalogue"
          {
            nativeBuildInputs = [ pkgs.jq ];
            settings = (machineOn system).feanor.environment.FEANOR_AGENT_CONFIG;
          }
          ''
            bash ${./catalogue-check.sh} "$settings"
            touch $out
          '';
    };
}
