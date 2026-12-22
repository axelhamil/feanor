{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) appPart;
  inherit (import ../../../lib/testing { inherit lib inputs config; }) appCheck;

  desktopApps = [
    "waybar"
    "fuzzel"
    "kitty"
    "mako"
    "lock"
  ];
in
{
  perSystem = appCheck "hyprland" {
    machine = {
      imports = [
        config.features.greetd
        (appPart config.apps "lock" "nixos")
      ];
      users.users.tester.password = "test";
      home-manager.users.tester.imports = map (app: appPart config.apps app "homeManager") desktopApps;
      virtualisation = {
        memorySize = 4096;
        cores = 2;
        qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      };
    };
    testScripts = [ ./test.py ];
  };
}
