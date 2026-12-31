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
  perSystem = appCheck "delta" {
    machine.home-manager.users.tester.imports = [ feanor.apps.git.home ];
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
