{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) appCheck;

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
        forge.features.greetd
        forge.apps.lock.system
      ];
      users.users.tester.password = "test";
      home-manager.users.tester.imports = map (app: forge.apps.${app}.home) desktopApps;
      virtualisation = {
        memorySize = 4096;
        cores = 2;
        qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      };
    };
    testScripts = [ ./test.py ];
  };
}
