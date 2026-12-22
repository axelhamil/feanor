{ lib, self, ... }:

let
  runScripts = [ "modules/flake/hosts/perf-test.py" ];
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
          ${lib.getExe self'.packages.forge-ci} check-vm-launchers ${self} ${lib.escapeShellArgs runScripts}
          touch $out
        '';
      };
    };
}
