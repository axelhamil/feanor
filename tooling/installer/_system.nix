{
  lib,
  inputs,
  self,
  accountsToInstall,
}:

let
  inherit (import ../../lib { inherit lib; }) wrapFeanor;

  targetLink = "/run/install-host/disk";

  isoModule =
    target:
    {
      lib,
      pkgs,
      config,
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

      unwrapped = self.packages.${pkgs.stdenv.hostPlatform.system}.feanor;

      feanor = wrapFeanor pkgs unwrapped {
        runtimeInputs = [
          pkgs.coreutils
          pkgs.util-linux
          pkgs.cryptsetup
          pkgs.mkpasswd
          pkgs.nixos-facter
          config.system.build.nixos-install
        ];
        environment.FEANOR_INSTALL_CONFIG = "${installConfig}";
      };
    in
    {
      environment.systemPackages = [ feanor ];

      console.keyMap = target.config.console.keyMap;

      programs.bash.loginShellInit = ''
        if [ "$(tty)" = /dev/tty1 ] && [ "$(id -u)" -ne 0 ]; then
          feanor install || echo "Run feanor install to start again."
        fi
      '';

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
