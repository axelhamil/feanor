{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) appPart;
  inherit (import ../../../lib/testing { inherit lib inputs config; }) testStateVersion appCheck;
in
{
  perSystem = appCheck "stow" {
    machine =
      { lib, pkgs, ... }:
      let
        users = [
          "tester"
          "mirror"
        ];
      in
      {
        imports = [ (appPart config.apps "zsh" "nixos") ];
        users.users = lib.genAttrs users (_: {
          isNormalUser = true;
          shell = pkgs.zsh;
        });
        home-manager.users = lib.genAttrs users (_: {
          imports = map (app: appPart config.apps app "homeManager") [
            "zsh"
            "git"
            "neovim"
            "stow"
          ];
          home.stateVersion = testStateVersion;
        });
        specialisation.fewer.configuration.home-manager.users.tester.stow.packages = [ "zsh" ];
      };
    testScripts = [ ./test.py ];
  };
}
