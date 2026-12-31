{
  lib,
  inputs,
  self,
  config,
  ...
}:

let
  inherit (import ../host-checks/_queries.nix { inherit lib config; })
    installerHostsOn
    accountsToInstall
    ;
  installerSystem = import ./_system.nix {
    inherit
      lib
      inputs
      self
      accountsToInstall
      ;
  };

  keyMapOf = system: toString system.config.console.keyMap;
  typesAnotherKeyboard = _: host: keyMapOf (installerSystem host [ ]) != keyMapOf host;
  wrong = lib.attrNames (lib.filterAttrs typesAnotherKeyboard (installerHostsOn "x86_64-linux"));
in
{
  evalChecks.installer-keyboard = {
    text = "the installer types with the keyboard layout of the host it installs, so its disk passphrase opens the disk at boot";
    expect."the installer of ${toString wrong} uses another keyboard layout than the installed system" =
      wrong == [ ];
  };
}
