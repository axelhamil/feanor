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
  perSystem = appCheck "delta" {
    machine.home-manager.users.tester.imports = [ forge.apps.git.home ];
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
