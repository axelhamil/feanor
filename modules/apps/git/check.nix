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
  perSystem = appCheck "git" {
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
