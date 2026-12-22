{ lib, inputs, ... }:

let
  inherit (import ../../lib/testing { inherit lib; }) testStateVersion;

  fork = inputs.self;

  otherFlake = inputs.nixpkgs.lib.nixosSystem {
    specialArgs = {
      inherit (fork) inputs;
      self = fork;
    };
    modules = [
      fork.modules.nixos.base
      {
        nixpkgs.hostPlatform = "x86_64-linux";
        system.stateVersion = testStateVersion;
        users.users.tester.isNormalUser = true;
        home-manager.users.tester.imports = [
          fork.modules.homeManager.apps-stow
          fork.modules.homeManager.apps-upgrade-notify
        ];
      }
    ];
  };

  home = otherFlake.config.home-manager.users.tester.home.activationPackage;
in
{
  evalChecks.other-flake = {
    text = "another flake imports base, stow and upgrade-notify with the arguments docs/explanation/architecture.md gives";
    expect."the home of a user with stow and upgrade-notify does not evaluate in another flake" =
      lib.isString home.drvPath;
  };
}
