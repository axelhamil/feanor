let
  inherit (import ./module-args.nix) moduleArgs;
in
{
  registryMachine =
    inputs: host: modules:
    inputs.nixpkgs.lib.nixosSystem {
      specialArgs = moduleArgs inputs;
      modules = [
        host.module
        { nixpkgs.hostPlatform = host.system; }
      ]
      ++ modules;
    };
}
