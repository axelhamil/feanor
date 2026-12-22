{
  registryMachine =
    inputs: host: modules:
    inputs.nixpkgs.lib.nixosSystem {
      modules = [
        host.module
        { nixpkgs.hostPlatform = host.system; }
      ]
      ++ modules;
    };
}
