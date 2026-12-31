{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) appCheck;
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
