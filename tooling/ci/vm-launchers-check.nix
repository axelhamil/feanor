{ lib, self, ... }:

let
  runScripts = [ "tooling/host-checks/perf-test.py" ];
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
          ${lib.getExe self'.packages.feanor-ci} check-vm-launchers ${self} ${lib.escapeShellArgs runScripts}
          touch $out
        '';
      };
    };
}
