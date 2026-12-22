{ lib, inputs }:

let
  inherit (import ../. { inherit lib; }) moduleArgs;
  inherit (import ./pins.nix { inherit lib; }) testRevision testStateVersion;
in
{
  vmCheck =
    name:
    {
      nodes,
      qemu ? null,
      globalTimeout ? 400,
      testScripts,
    }:
    {
      lib,
      pkgs,
      system,
      ...
    }:
    lib.mkIf (system == "x86_64-linux") {
      checks.${name} = pkgs.testers.runNixOSTest {
        inherit name nodes globalTimeout;
        node.specialArgs = moduleArgs inputs;
        qemu = lib.optionalAttrs (qemu != null) { package = qemu pkgs; };
        defaults = {
          imports = [ testRevision ];
          system.stateVersion = testStateVersion;
        };
        testScript = lib.concatMapStrings builtins.readFile testScripts;
      };
    };
}
