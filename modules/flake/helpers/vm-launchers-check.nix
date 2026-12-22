{ lib, self, ... }:

let
  runScripts = [ "flake/hosts/perf-test.py" ];
in
{
  perSystem =
    {
      pkgs,
      self',
      system,
      ...
    }:
    {
      checks = lib.optionalAttrs (system == "x86_64-linux") {
        vm-launchers = pkgs.runCommand "vm-launchers" { } ''
          ${lib.getExe self'.packages.forge-ci} check-vm-launchers ${self}/modules ${lib.escapeShellArgs runScripts}
          touch $out
        '';
      };
    };
}
