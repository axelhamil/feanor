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
  perSystem = appCheck "starship" {
    machine =
      { pkgs, ... }:
      {
        imports = [ forge.apps.zsh.system ];
        users.users.tester.shell = pkgs.zsh;
        home-manager.users.tester.imports = [ forge.apps.zsh.home ];
      };
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
