{
  lib,
  inputs,
  self,
  feanor,
  hosts,
  accountsToInstall,
}:

let
  inherit (import ../../lib { inherit lib; }) mkHost;
  assistant = import ./_assistant.nix { inherit lib self; };
  sources = import ../init/_sources.nix { inherit lib self; };

  version = (lib.importJSON ../../.release-please-manifest.json).".";
  caches = (import ../../flake.nix).nixConfig or { };

  targetLink = "/run/feanor-setup/disk";

  blankMachine = mkHost inputs feanor "blank" {
    imports = [
      feanor.features.disk
      feanor.profiles.desktop
    ];
    disk.device = targetLink;
    nixpkgs.hostPlatform = "x86_64-linux";
    system.stateVersion = lib.trivial.release;
  };

  carried = name: host: {
    inherit name;
    users = accountsToInstall host;
    locale = host.config.i18n.defaultLocale;
    keymap = toString host.config.console.keyMap;
    dualBoot = host.options ? dualBoot;
  };

  setupModule =
    { source, onlineCheck }:
    { pkgs, modulesPath, ... }:
    let
      setupConfig = pkgs.writeText "feanor-setup.json" (
        builtins.toJSON {
          inherit version onlineCheck;
          source = "${source}";
          upstream = import ./_repository.nix;
          minimumMemory = 2800;
          minimumMemoryBesideWindows = 14000;
          hosts = lib.mapAttrsToList carried hosts;
        }
      );
    in
    {
      imports = [
        "${modulesPath}/installer/cd-dvd/iso-image.nix"
        "${modulesPath}/installer/scan/not-detected.nix"
        "${modulesPath}/profiles/minimal.nix"
        (assistant {
          command = "setup";
          environment.FEANOR_SETUP_CONFIG = "${setupConfig}";
          runtimeInputs = pkgs: [
            pkgs.git
            pkgs.curl
            pkgs.kbd
          ];
        })
      ];

      image.baseName = lib.mkForce "feanor-${version}-x86_64";
      isoImage = {
        volumeID = "feanor-${version}";
        makeEfiBootable = true;
        makeUsbBootable = true;
        storeContents = [
          blankMachine.config.system.build.destroyFormatMount
          blankMachine.config.services.scx-loader.package
        ]
        ++ map (source: source.path) (lib.attrValues sources);
      };

      nixpkgs.hostPlatform = "x86_64-linux";
      system.stateVersion = lib.trivial.release;
      hardware.enableAllHardware = true;
      boot.supportedFilesystems = [
        "btrfs"
        "vfat"
      ];

      fileSystems."/nix/.rw-store" = lib.mkImageMediaOverride { options = [ "size=100%" ]; };
      zramSwap = {
        enable = true;
        memoryPercent = 100;
      };
      boot.kernel.sysctl."vm.overcommit_memory" = "1";
      boot.consoleLogLevel = lib.mkDefault 3;
      environment.variables.GC_INITIAL_HEAP_SIZE = "1M";

      fonts.fontconfig.enable = false;
      console.font = "eurlatgr";
      networking.hostName = "feanor-installer";
      networking.networkmanager.enable = true;

      nix.settings = {
        experimental-features = [
          "nix-command"
          "flakes"
        ];
        substituters = lib.toList (caches.extra-substituters or [ ]);
        trusted-public-keys = lib.toList (caches.extra-trusted-public-keys or [ ]);
      };

      services.getty.autologinUser = "nixos";
      security.sudo.wheelNeedsPassword = false;
      security.polkit.enable = true;
      users.users.nixos = {
        isNormalUser = true;
        extraGroups = [
          "wheel"
          "networkmanager"
        ];
        initialHashedPassword = "";
      };
      users.users.root.initialHashedPassword = "";
    };
in
{
  source ? self,
  onlineCheck ? "https://cache.nixos.org/nix-cache-info",
  modules ? [ ],
}:
inputs.nixpkgs.lib.nixosSystem {
  modules = [ (setupModule { inherit source onlineCheck; }) ] ++ modules;
}
