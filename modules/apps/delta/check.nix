{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) appPart;
  inherit (import ../../../lib/testing { inherit lib inputs config; }) appCheck;
in
{
  perSystem = appCheck "delta" {
    machine.home-manager.users.tester.imports = [ (appPart config.apps "git" "homeManager") ];
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
