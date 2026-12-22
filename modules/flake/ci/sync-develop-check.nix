{ lib, ... }:

{
  perSystem =
    {
      pkgs,
      self',
      system,
      ...
    }:
    let
      test = pkgs.writeShellApplication {
        name = "sync-develop-test";
        runtimeInputs = [
          self'.packages.sync-develop
          pkgs.git
          pkgs.gnugrep
          pkgs.gnused
          pkgs.coreutils
        ];
        text = builtins.readFile ./sync-develop-test.sh;
      };
    in
    {
      checks = lib.optionalAttrs (system == "x86_64-linux") {
        sync-develop = pkgs.runCommand "sync-develop" { } ''
          HOME=$TMPDIR ${lib.getExe test}
          touch $out
        '';
      };
    };
}
