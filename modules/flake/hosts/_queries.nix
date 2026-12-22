{ lib, config }:

let
  hostsOn = system: lib.filterAttrs (_: host: host.system == system) config.configurations.nixos;

  hasDisk = name: config.flake.nixosConfigurations.${name}.config.system.build ? installTest;
in
{
  inherit hostsOn hasDisk;

  installerHostsOn = system: lib.filterAttrs (name: _: hasDisk name) (hostsOn system);
}
