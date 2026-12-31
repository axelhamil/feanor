{
  lib,
  inputs,
  self,
  config,
  feanor,
  ...
}:

let
  inherit (import ../../lib/testing { inherit lib; }) testRevision testMachineScript;
  inherit (import ../host-checks/_queries.nix { inherit lib config; }) accountsToInstall;

  guidedSystem = import ./_guided-system.nix {
    inherit
      lib
      inputs
      self
      feanor
      accountsToInstall
      ;
    hosts = { };
  };

  expected = import ./_guided-machine.nix {
    inherit inputs feanor;
    installed = ./_installed.nix;
  };

  cacheAddress = "192.168.1.1";
  cacheUrl = "http://${cacheAddress}:5000";

  cache = {
    virtualisation = {
      memorySize = 1024;
      vlans = [ 1 ];
      additionalPaths = [ expected.config.system.build.toplevel ];
    };

    networking.firewall.enable = false;
    services.harmonia.cache.enable = true;
    services.dnsmasq = {
      enable = true;
      settings = {
        interface = "eth1";
        dhcp-range = "192.168.1.100,192.168.1.110";
        dhcp-option = [
          "option:router"
          "option:dns-server"
        ];
      };
    };
  };

  live =
    { modulesPath, ... }:
    {
      imports = [
        "${modulesPath}/testing/test-instrumentation.nix"
        "${modulesPath}/profiles/qemu-guest.nix"
        testRevision
      ];

      isoImage.squashfsCompression = "zstd -Xcompression-level 3";
      users.users.root.initialHashedPassword = lib.mkForce null;
      nix.settings = {
        substituters = lib.mkForce [ cacheUrl ];
        always-allow-substitutes = true;
        require-sigs = false;
      };
    };
in
{
  perSystem =
    { pkgs, system, ... }:
    let
      source = pkgs.runCommand "feanor-under-test" { } ''
        cp -r --no-preserve=mode ${self} $out
        cp ${./_installed.nix} $out/lib/_installed.nix
        substituteInPlace $out/lib/hosts.nix \
          --replace-fail "feanor.base" "feanor.base ./_installed.nix"
      '';

      iso = guidedSystem {
        inherit source;
        onlineCheck = "${cacheUrl}/nix-cache-info";
        modules = [ live ];
      };
    in
    {
      checks = lib.optionalAttrs (system == "x86_64-linux" && builtins.pathExists ../../hosts/example) {
        guided-installer = pkgs.testers.runNixOSTest {
          name = "guided-installer";
          globalTimeout = 2400;
          nodes = { inherit cache; };
          testScript = ''
            ${testMachineScript pkgs}
            qemu_img = "${pkgs.qemu_test}/bin/qemu-img"
            iso = "${iso.config.system.build.isoImage}/iso/${iso.config.image.fileName}"
            expected_system = "${expected.config.system.build.toplevel}"
            upstream = ${builtins.toJSON (import ./_repository.nix)}

            ${expected.config.disk.unlockTestScript}
            ${builtins.readFile ./guided-test.py}
          '';
        };
      };
    };
}
