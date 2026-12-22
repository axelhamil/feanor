{ lib }:

let
  qemuBinary =
    pkgs:
    (import (pkgs.path + "/nixos/lib/qemu-common.nix") { inherit (pkgs) lib stdenv; }).qemuBinary
      pkgs.qemu_test;

  testMachineScript = pkgs: ''
    qemu = "${qemuBinary pkgs}"
    firmware = "${pkgs.OVMF.firmware}"
    firmware_vars = "${pkgs.OVMF.variables}"
    ${builtins.readFile ./test-machine/test-machine.py}
  '';

  diskoLauncher = ''machine = create_machine(start_command=" ".join(start_command), **kwargs)'';
  launcherWithoutNetworkCard = "machine = create_machine(start_command=machine_command(*start_command), **kwargs)";

  withoutNetworkCard =
    script:
    lib.throwIfNot (lib.hasInfix diskoLauncher script)
      "lib/testing diskTest: disko no longer starts its booted machine with `${diskoLauncher}`, so it may get QEMU's default network card; update the launcher in lib/testing/test-machine.nix"
      (builtins.replaceStrings [ diskoLauncher ] [ launcherWithoutNetworkCard ] script);

  diskTestModule =
    seconds: test:
    { config, ... }:
    {
      globalTimeout = seconds;
      testScript = lib.mkForce (
        { nodes, ... }:
        testMachineScript config.hostPkgs + withoutNetworkCard (test.config.testScript { inherit nodes; })
      );
    };
  secureMachineScript =
    pkgs:
    let
      firmware = pkgs.OVMFFull;

      prepareSecureMachine = pkgs.writeShellApplication {
        name = "prepare-secure-machine";
        runtimeInputs = [ pkgs.swtpm ];
        runtimeEnv.FIRMWARE_VARS = firmware.variables;
        text = builtins.readFile ./test-machine/prepare-secure-machine.sh;
      };

      secureMachine = lib.concatStringsSep " " [
        (qemuBinary pkgs)
        "-m 1024"
        "-machine q35,smm=on"
        "-global driver=cfi.pflash01,property=secure,value=on"
        "-drive if=pflash,format=raw,unit=0,readonly=on,file=${firmware.firmware}"
        "-tpmdev emulator,id=tpm0,chardev=chrtpm"
        "-device tpm-tis,tpmdev=tpm0"
        "-netdev user,id=tpm-wakeup"
      ];
    in
    ''
      secure_machine = "${secureMachine}"
      prepare_secure_machine = "${lib.getExe prepareSecureMachine}"
      ${builtins.readFile ./test-machine/secure-machine.py}
    '';

  secureBootMachine =
    { config, pkgs, ... }:
    {
      disko.tests.extraChecks = lib.mkIf (config.boot.lanzaboote.enable or false) (
        lib.mkOrder 1499 (secureMachineScript pkgs)
      );
    };
in
{
  inherit qemuBinary testMachineScript secureMachineScript;

  storeOnDiskTest =
    { lib, pkgs, ... }:
    {
      disko.tests.extraConfig = {
        fileSystems."/nix/store" = lib.mkOverride 40 {
          device = "nix-store";
          fsType = "9p";
          neededForBoot = true;
          options = [
            "trans=virtio"
            "version=9p2000.L"
            "cache=loose"
            "nofail"
          ];
        };

        boot.initrd.systemd.services.initrd-find-nixos-closure = {
          wants = [ "sysroot-nix-store.mount" ];
          after = [ "sysroot-nix-store.mount" ];
          unitConfig.RequiresMountsFor = lib.mkForce "/sysroot/nix";
        };
      };

      disko.tests.extraChecks = lib.mkBefore ''
        cryptsetup = "${lib.getExe' pkgs.cryptsetup "cryptsetup"}"
        ${builtins.readFile ./test-machine/store-on-disk.py}
      '';
    };

  diskTest =
    seconds: system:
    let
      test = (system.extendModules { modules = [ secureBootMachine ]; }).config.system.build.installTest;
    in
    test.extend { modules = [ (diskTestModule seconds test) ]; };
}
