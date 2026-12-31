{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) appCheck;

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
        feanor.features.greetd
        feanor.apps.lock.system
      ];
      users.users.tester.password = "test";
      home-manager.users.tester.imports = map (app: feanor.apps.${app}.home) desktopApps;
      virtualisation = {
        memorySize = 4096;
        cores = 2;
        qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      };
    };
    testScripts = [ ./test.py ];
  };
}
