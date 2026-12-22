{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) hostMachine;

  nixos = hostMachine "facter-fixture" {
    hardware.facter.reportPath = "${inputs.nixpkgs}/nixos/tests/facter/facter.json";
  };
in
{
  evalChecks.facter = {
    text = nixos.hardware.facter.report.system;
    expect = {
      "hardware.facter is off although `hardware.facter.reportPath` is set" =
        nixos.hardware.facter.enable;
      "the kvm virtualisation of the report did not add virtio_gpu to the initrd" =
        lib.elem "virtio_gpu" nixos.boot.initrd.kernelModules;
    };
  };
}
