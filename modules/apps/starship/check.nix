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
  perSystem = appCheck "starship" {
    machine =
      { pkgs, ... }:
      {
        imports = [ feanor.apps.zsh.system ];
        users.users.tester.shell = pkgs.zsh;
        home-manager.users.tester.imports = [ feanor.apps.zsh.home ];
      };
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
