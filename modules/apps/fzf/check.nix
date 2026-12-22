{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) appCheck;
in
{
  perSystem = appCheck "fzf" {
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
