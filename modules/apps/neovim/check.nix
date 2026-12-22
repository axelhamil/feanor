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
  perSystem = appCheck "neovim" {
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
