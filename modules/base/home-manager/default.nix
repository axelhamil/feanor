{
  lib,
  inputs,
  self,
  config,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  imports = [ inputs.home-manager.nixosModules.home-manager ];

  home-manager = {
    extraSpecialArgs = { inherit inputs self; };
    useGlobalPkgs = true;
    useUserPackages = true;

    sharedModules = [
      { home.stateVersion = lib.mkDefault config.system.stateVersion; }
      (
        { lib, config, ... }:
        {
          xdg.enable = lib.mkDefault true;

          home.persistence."/persist".directories =
            map
              (path: {
                directory = relativeToHome config path;
                mode = "0700";
              })
              [
                "${config.home.homeDirectory}/.ssh"
                config.programs.gpg.homedir
              ];
        }
      )
    ];
  };
}
