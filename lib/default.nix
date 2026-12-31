{ lib }:

{
  inherit (import ./defaults.nix { inherit lib; }) mkDefaults;
  inherit (import ./feanor-modules.nix { inherit lib; }) feanorModules;
  inherit (import ./feanor.nix { inherit lib; }) feanorCommand wrapFeanor;
  inherit (import ./home.nix { inherit lib; }) persistInEveryHome relativeToHome;
  inherit (import ./hosts.nix) hostArgs hostModule mkHost;
  inherit (import ./module-args.nix) moduleArgs;
}
