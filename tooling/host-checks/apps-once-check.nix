{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../lib/testing { inherit lib inputs feanor; }) hostMachine;

  hostApps.imports = [
    feanor.apps.hyprland
    feanor.apps.lock
    feanor.apps.zsh
  ];

  personApps = {
    imports = [
      feanor.apps.lock.system
      feanor.apps.zsh.system
    ];
    home-manager.users.tester.imports = [
      feanor.apps.hyprland.home
      feanor.apps.lock.home
      feanor.apps.zsh.home
    ];
  };

  machineOf = hostMachine "apps-once";
  toplevelOf = machine: machine.system.build.toplevel.drvPath;

  once = machineOf hostApps;
  twice = machineOf {
    imports = [
      feanor.apps.zsh
      hostApps
      personApps
    ];
  };
in
{
  evalChecks.apps-once = {
    text = "an app imported by the host, a profile and a person counts once";
    expect = {
      "an app imported again by a profile and a person (hyprland, lock, zsh) changes the system" =
        toplevelOf once == toplevelOf twice;
      "lock gives no hyprlock PAM service" = once.security.pam.services ? hyprlock;
    };
  };
}
