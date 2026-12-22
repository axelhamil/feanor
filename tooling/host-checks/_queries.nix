{ lib, config }:

let
  hostsOn =
    system:
    lib.filterAttrs (
      _: host: host.config.nixpkgs.hostPlatform.system == system
    ) config.flake.nixosConfigurations;

  hasDisk = name: config.flake.nixosConfigurations.${name}.config.system.build ? installTest;
in
{
  inherit hostsOn hasDisk;

  installerHostsOn = system: lib.filterAttrs (name: _: hasDisk name) (hostsOn system);

  accountsOf =
    nixos: lib.attrNames (lib.filterAttrs (_: user: user.isNormalUser) nixos.config.users.users);

  accountsToInstall =
    nixos:
    lib.attrNames (
      lib.filterAttrs (
        name: user: user.isNormalUser && user.hashedPasswordFile == "/persist/passwords/${name}"
      ) nixos.config.users.users
    );
}
