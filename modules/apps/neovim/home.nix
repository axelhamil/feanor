{
  lib,
  pkgs,
  config,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults relativeToHome;
in
{
  programs.neovim =
    mkDefaults {
      enable = true;
      defaultEditor = true;
      viAlias = true;
      vimAlias = true;
      sideloadInitLua = true;
    }
    // {
      extraPackages = with pkgs; [
        gcc
        tree-sitter
        ripgrep
        fd
      ];
    };

  home.persistence."/persist".directories = map (relativeToHome config) [
    "${config.xdg.dataHome}/nvim"
    "${config.xdg.stateHome}/nvim"
  ];
}
