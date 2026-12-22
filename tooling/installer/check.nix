{
  lib,
  inputs,
  self,
  config,
  ...
}:

let
  inherit (import ../../lib/testing { inherit lib; }) testRevision testMachineScript;
  inherit (import ../host-checks/_queries.nix { inherit lib config; })
    installerHostsOn
    accountsToInstall
    ;
  installerSystem = import ./_system.nix {
    inherit
      lib
      inputs
      self
      accountsToInstall
      ;
  };

  testedHostsOn =
    system: lib.filterAttrs (_: host: host.config.disk.testInstaller) (installerHostsOn system);

  testing =
    { modulesPath, ... }:
    {
      imports = [
        "${modulesPath}/testing/test-instrumentation.nix"
        "${modulesPath}/profiles/qemu-guest.nix"
        testRevision
      ];
    };
in
{
  perSystem =
    { pkgs, system, ... }:
    let
      installerCheck =
        name:
        let
          nixos = config.flake.nixosConfigurations.${name};
          target = nixos.extendModules { modules = [ testing ]; };
          iso = installerSystem target [
            testing
            {
              isoImage.squashfsCompression = "zstd -Xcompression-level 3";
              users.users.root.initialHashedPassword = lib.mkForce null;
            }
          ];
        in
        pkgs.testers.runNixOSTest {
          name = "${name}-installer";
          globalTimeout = 1400;
          nodes = { };
          testScript = ''
            ${testMachineScript pkgs}
            qemu_img = "${pkgs.qemu_test}/bin/qemu-img"
            iso = "${iso.config.system.build.isoImage}/iso/${iso.config.image.fileName}"
            host_name = ${builtins.toJSON name}
            users = ${builtins.toJSON (accountsToInstall nixos)}
            passphrase_file = ${builtins.toJSON nixos.config.disk.passphraseFile}

            ${nixos.config.disk.unlockTestScript}
            ${builtins.readFile ./installer-test.py}
            ${builtins.readFile ./installed-test.py}
          '';
        };
    in
    {
      checks = lib.mapAttrs' (name: _: lib.nameValuePair "${name}-installer" (installerCheck name)) (
        testedHostsOn system
      );
    };
}
