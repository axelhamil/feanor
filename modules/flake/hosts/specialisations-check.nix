{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) hostArgs hostModule;
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) hostMachine testRevision;

  variant =
    { pkgs, ... }:
    {
      imports = [
        forge.features.nix-ld
        forge.hardware.bluetooth
        forge.apps.gamemode
        forge.apps.mangohud
      ];
      environment.systemPackages = [ pkgs.hello ];
      environment.variables.VARIANT_MODULE = "applied";
      boot.kernelModules = [ "ntsync" ];
      home-manager.sharedModules = [ { home.file.variant.text = "gaming"; } ];
    };

  host = {
    users.users.tester.isNormalUser = true;
    home-manager.users.tester = { };
    specialisation.gaming.configuration = variant;
  };

  steamVariant =
    (hostMachine "variants" {
      specialisation.gaming.configuration.imports = [ forge.apps.steam ];
    }).specialisation.gaming.configuration;

  steamKept = lib.any (
    entry: entry.directory == ".steam"
  ) steamVariant.home-manager.users.tester.home.persistence."/persist".directories;
in
{
  perSystem =
    { pkgs, system, ... }:
    lib.mkIf (system == "x86_64-linux") {
      checks.specialisations =
        assert lib.assertMsg steamKept
          "the home part of an app imported by a variant did not reach its users";
        assert lib.assertMsg (lib.elem "ntsync" steamVariant.boot.kernelModules)
          "steam does not load ntsync, so /dev/ntsync is missing for Proton";
        pkgs.testers.runNixOSTest {
          name = "specialisations";
          globalTimeout = 400;
          node.pkgsReadOnly = false;
          node.specialArgs = hostArgs inputs forge;
          nodes.machine = {
            imports = [
              (hostModule forge "variants" host)
              testRevision
            ];
            virtualisation.memorySize = 2048;
          };
          testScript = builtins.readFile ./specialisations-test.py;
        };
    };
}
