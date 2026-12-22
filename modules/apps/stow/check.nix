{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) testStateVersion appCheck;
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
        imports = [ forge.apps.zsh.system ];
        users.users = lib.genAttrs users (_: {
          isNormalUser = true;
          shell = pkgs.zsh;
        });
        home-manager.users = lib.genAttrs users (_: {
          imports = map (app: forge.apps.${app}.home) [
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
