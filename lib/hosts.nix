let
  inherit (import ./module-args.nix) moduleArgs;
in
rec {
  hostArgs = inputs: forge: moduleArgs inputs // { inherit forge; };

  hostModule = forge: name: host: {
    imports = [
      forge.base
      host
    ];
    networking.hostName = name;
  };

  mkHost =
    inputs: forge: name: host:
    inputs.nixpkgs.lib.nixosSystem {
      specialArgs = hostArgs inputs forge;
      modules = [ (hostModule forge name host) ];
    };
}
