{ lib }:

{
  testStateVersion = "26.05";

  testRevision.system.configurationRevision = lib.mkForce "test";
}
