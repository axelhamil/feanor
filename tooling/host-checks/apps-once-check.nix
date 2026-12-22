{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../lib/testing { inherit lib inputs forge; }) hostMachine;

  hostApps.imports = [
    forge.apps.hyprland
    forge.apps.lock
    forge.apps.zsh
  ];

  personApps = {
    imports = [
      forge.apps.lock.system
      forge.apps.zsh.system
    ];
    home-manager.users.tester.imports = [
      forge.apps.hyprland.home
      forge.apps.lock.home
      forge.apps.zsh.home
    ];
  };

  machineOf = hostMachine "apps-once";
  toplevelOf = machine: machine.system.build.toplevel.drvPath;

  once = machineOf hostApps;
  twice = machineOf {
    imports = [
      forge.apps.zsh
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
