{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../lib/testing { inherit lib inputs feanor; }) hostMachine;

  overrides = {
    "hardware.nvidia.open" = false;
    "hardware.nvidia.powerManagement.enable" = false;
    "hardware.bluetooth.powerOnBoot" = false;
    "boot.loader.systemd-boot.bootCounting.tries" = 5;
    "boot.lanzaboote.bootCounting.initialTries" = 5;
    "services.btrbk.instances.snapshots.onCalendar" = "daily";
    "services.btrbk.instances.snapshots.settings.snapshot_preserve" = "7d";
    "services.openssh.settings.PermitRootLogin" = "prohibit-password";
    "services.scx-loader.config.default_sched" = "scx_rusty";
    "systemd.timers.auto-upgrade.timerConfig.OnCalendar" = "daily";
    "virtualisation.docker.rootless.daemon.settings.log-driver" = "journald";
    "services.greetd.settings.default_session.command" = "agreety --cmd sway";
    "greetd.command" = "sway";
    "environment.sessionVariables.NIXOS_OZONE_WL" = "0";
    "programs.zsh.enableGlobalCompInit" = true;
    "programs.steam.protontricks.enable" = false;
    "programs.nix-index-database.comma.enable" = false;
  };

  pathOf = lib.splitString ".";

  forked = hostMachine "fork-overrides" {
    imports = [
      feanor.profiles.desktop
      feanor.features.disk
      feanor.features.secure-boot
      feanor.features.ssh
      feanor.features.auto-upgrade
      feanor.features.docker
      feanor.features.greetd
      feanor.hardware.nvidia
      feanor.hardware.bluetooth
      feanor.apps.hyprland
      feanor.apps.zsh
      feanor.apps.steam
      feanor.apps.nix-index
    ];
    config = lib.foldl' lib.recursiveUpdate { } (
      lib.mapAttrsToList (name: lib.setAttrByPath (pathOf name)) overrides
    );
  };

  ignored = lib.attrNames (
    lib.filterAttrs (name: value: lib.attrByPath (pathOf name) null forked != value) overrides
  );

  device = hostMachine "fork-overrides-device" {
    imports = [
      feanor.hardware.nvidia
      inputs.nixos-hardware.nixosModules.asus-fa507nv
    ];
  };

  pi = hostMachine "fork-overrides-pi" {
    nixpkgs.hostPlatform = "aarch64-linux";
    imports = [
      feanor.profiles.pi
      feanor.features.plymouth
      feanor.hardware.raspberry-pi-5
      feanor.hardware.firmware
    ];
  };
in
{
  evalChecks.fork-overrides = {
    text = "a fork overrides the shipped policy values with plain definitions, a nixos-hardware profile keeps its NVIDIA choice, and firmware and plymouth evaluate on a Raspberry Pi";
    expect = {
      "a plain definition in the host does not take effect: ${lib.concatStringsSep ", " ignored}" =
        ignored == [ ];
      "the nvidia module overrides the open kernel module choice of a nixos-hardware profile" =
        !device.hardware.nvidia.open;
      "firmware and plymouth do not evaluate on a Raspberry Pi" =
        lib.isString pi.system.build.toplevel.drvPath;
    };
  };
}
