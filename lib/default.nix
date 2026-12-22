{ lib }:

{
  inherit (import ./apps.nix { inherit lib; }) appPart;
  inherit (import ./defaults.nix { inherit lib; }) mkDefaults;
  inherit (import ./forge.nix { inherit lib; }) forgeCommand wrapForge;
  inherit (import ./home.nix { inherit lib; }) persistInEveryHome relativeToHome;
  inherit (import ./module-args.nix) moduleArgs;
  inherit (import ./registry.nix) registryMachine;
  inherit (import ./update-options.nix { inherit lib; }) updateOptions;
}
