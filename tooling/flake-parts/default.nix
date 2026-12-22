{ inputs, ... }:

{
  imports = [
    inputs.flake-parts.flakeModules.modules
    ./modules.nix
    ./other-flake-check.nix
  ];

  systems = [
    "x86_64-linux"
    "aarch64-linux"
  ];
}
