{ lib, pkgs, ... }:

{
  nixpkgs.config.allowUnfreePackages = [
    "steam"
    "steam-unwrapped"
  ];

  programs.steam = {
    enable = true;
    protontricks.enable = lib.mkDefault true;
    extraCompatPackages = [ pkgs.proton-ge-bin ];
  };

  boot.kernelModules = [ "ntsync" ];
}
