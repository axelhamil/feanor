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
  perSystem = appCheck "starship" {
    machine =
      { pkgs, ... }:
      {
        imports = [ (appPart config.apps "zsh" "nixos") ];
        users.users.tester.shell = pkgs.zsh;
        home-manager.users.tester.imports = [ (appPart config.apps "zsh" "homeManager") ];
      };
    testScripts = [
      ../../../lib/testing/as-tester.py
      ./test.py
    ];
  };
}
