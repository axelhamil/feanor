{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib config; }) appCheck;
in
{
  perSystem = appCheck "git" {
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
