{
  lib,
  inputs,
  config,
  feanor,
  ...
}:

let
  inherit (import ../../lib/testing { inherit lib inputs feanor; }) hostMachine;
  inherit (import ../host-checks/_queries.nix { inherit lib config; }) accountsToInstall;

  machine = hostMachine "installer-accounts" {
    environment.persistence."/persist".enable = true;

    users.users = {
      backup-bot = {
        isNormalUser = true;
        hashedPassword = "!";
      };
      secret-holder = {
        isNormalUser = true;
        hashedPasswordFile = "/run/secrets-for-users/secret-holder-password";
      };
    };
  };

  asked = accountsToInstall { config = machine; };
in
{
  evalChecks.installer-accounts = {
    text = "the installer asks the password of the users who log in with /persist/passwords/<user>, and of no other";
    expect."the installer asks a password for ${toString asked}, expected tester alone" =
      asked == [ "tester" ];
  };
}
