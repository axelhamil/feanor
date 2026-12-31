{
  lib,
  inputs,
  self,
  accountsToInstall,
}:

let
  assistant = import ./_assistant.nix { inherit lib self; };

  targetLink = "/run/install-host/disk";

  isoModule =
    target:
    {
      lib,
      pkgs,
      ...
    }:
    let
      name = target.config.networking.hostName;
      chosenDisk = target.extendModules { modules = [ { disk.device = targetLink; } ]; };

      installConfig = pkgs.writeText "feanor-install.json" (
        builtins.toJSON {
          hostName = name;
          system = "${target.config.system.build.toplevel}";
          disko = lib.getExe chosenDisk.config.system.build.destroyFormatMount;
          besideWindows = lib.getExe target.config.system.build.installBesideWindows;
          dualBoot = target.options ? dualBoot;
          inherit targetLink;
          users = accountsToInstall target;
          passphraseFile = target.config.disk.passphraseFile;
          luksName = target.config.disko.devices.disk.main.content.partitions.luks.content.name;
        }
      );
    in
    {
      imports = [
        (assistant {
          command = "install";
          environment.FEANOR_INSTALL_CONFIG = "${installConfig}";
        })
      ];

      console.keyMap = target.config.console.keyMap;

      image.baseName = lib.mkForce "${name}-installer";
    };
in
target: modules:
inputs.nixpkgs.lib.nixosSystem {
  modules = [
    "${inputs.nixpkgs}/nixos/modules/installer/cd-dvd/installation-cd-minimal.nix"
    (isoModule target)
    { nixpkgs.hostPlatform = target.config.nixpkgs.hostPlatform.system; }
  ]
  ++ modules;
}
