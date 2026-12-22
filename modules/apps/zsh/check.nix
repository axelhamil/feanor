{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs config; }) appCheck;
in
{
  perSystem = appCheck "zsh" {
    machine =
      { pkgs, ... }:
      {
        users.users.tester.shell = pkgs.zsh;
      };
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
