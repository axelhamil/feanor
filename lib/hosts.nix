let
  inherit (import ./module-args.nix) moduleArgs;
in
rec {
  hostArgs = inputs: feanor: moduleArgs inputs // { inherit feanor; };

  hostModule = feanor: name: host: {
    imports = [
      feanor.base
      host
    ];
    networking.hostName = name;
  };

  mkHost =
    inputs: feanor: name: host:
    inputs.nixpkgs.lib.nixosSystem {
      specialArgs = hostArgs inputs feanor;
      modules = [ (hostModule feanor name host) ];
    };
}
