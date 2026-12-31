{ lib, modulesPath, ... }:

{
  imports = [
    "${modulesPath}/testing/test-instrumentation.nix"
    "${modulesPath}/profiles/qemu-guest.nix"
  ];

  system.configurationRevision = lib.mkForce "test";
}
