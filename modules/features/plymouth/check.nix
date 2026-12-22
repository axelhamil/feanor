{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs config; }) featureCheck;
in
{
  perSystem = featureCheck "plymouth" {
    machine =
      { lib, pkgs, ... }:
      {
        virtualisation = {
          emptyDiskImages = [ 512 ];
          useBootLoader = true;
          useEFIBoot = true;
          mountHostNixStore = true;
        };
        boot.loader.systemd-boot.enable = true;
        environment.systemPackages = [ pkgs.cryptsetup ];

        specialisation.encrypted.configuration = {
          boot.initrd.luks.devices = lib.mkVMOverride { cryptroot.device = "/dev/vdb"; };
          virtualisation.rootDevice = "/dev/mapper/cryptroot";
        };
      };
    globalTimeout = 600;
    testScripts = [ ./test.py ];
  };
}
