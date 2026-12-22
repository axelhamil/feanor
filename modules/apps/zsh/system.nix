{ lib, ... }:

{
  programs.zsh = {
    enable = true;
    enableGlobalCompInit = lib.mkDefault false;
  };
}
