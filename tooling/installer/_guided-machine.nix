{
  inputs,
  feanor,
  installed,
}:

let
  inherit (import ../../lib/hosts.nix) mkHost;

  person =
    { feanor, pkgs, ... }:
    let
      example = import ../../users/alice { inherit feanor pkgs; };
      home = example.home-manager.users.alice;
    in
    {
      inherit (example) imports;

      users.users.bob = example.users.users.alice // {
        description = "Bob Martin";
      };

      home-manager.users.bob = home // {
        programs.git.settings.user.name = "Bob Martin";
      };
    };

  host =
    { lib, ... }:
    {
      imports = [ ../../hosts/example ];

      disabledModules = map (name: { key = "feanor/${name}"; }) [
        "features/wipe-home"
        "features/docker"
        "features/ssh"
        "features/auto-upgrade"
        "hardware/nvidia"
      ];

      update.flake = lib.mkForce "/home/bob/feanor";
    };

  withPerson = feanor // {
    users.alice = person;
  };
in
mkHost inputs withPerson "feanor" {
  imports = [
    installed
    host
  ];
}
