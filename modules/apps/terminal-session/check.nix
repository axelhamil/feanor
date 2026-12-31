{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) appCheck;
in
{
  perSystem = appCheck "terminal-session" {
    machine = {
      imports = [ feanor.features.greetd ];
      users.users.tester.password = "test";
      services.xserver.xkb.layout = "fr";
      home-manager.users.tester.imports = [
        feanor.apps.kitty.home
        feanor.apps.tmux.home
      ];
      virtualisation = {
        memorySize = 2048;
        cores = 2;
        qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      };
    };
    testScripts = [ ./test.py ];
  };
}
