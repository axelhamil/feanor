{ lib, config, ... }:

let
  inherit (lib) mkOption types;

  persistent = config.environment.persistence."/persist".enable;
  networkManager = config.networking.networkmanager.enable;

  accountDefaults =
    { name, config, ... }:
    let
      hasPassword = lib.any (password: password != null) [
        config.password
        config.hashedPassword
        config.initialPassword
        config.initialHashedPassword
      ];
    in
    {
      options.u2fKeys = mkOption {
        type = types.listOf (types.strMatching ":?[^:\n]+");
        default = [ ];
        example = [ ":owBYz...,pSJ7...,es256,+presence" ];
        description = "Security keys that log the user in and run `sudo` without a password on a host with the `fido2` feature, one line of `pamu2fcfg -n -o pam://nixos-forge -i pam://nixos-forge` each. Without a key plugged in, the password still works.";
      };

      config = lib.mkIf config.isNormalUser {
        extraGroups = lib.optional networkManager "networkmanager";
        hashedPasswordFile = lib.mkIf (persistent && !hasPassword) (
          lib.mkDefault "/persist/passwords/${name}"
        );
      };
    };

  vmPassword =
    { config, ... }:
    {
      config = lib.mkIf config.isNormalUser {
        password = lib.mkForce "test";
        hashedPassword = lib.mkForce null;
        hashedPasswordFile = lib.mkForce null;
        initialPassword = lib.mkForce null;
        initialHashedPassword = lib.mkForce null;
      };
    };

  extendUsers =
    module:
    mkOption {
      type = types.attrsOf (types.submodule module);
    };
in
{
  options.users.users = extendUsers accountDefaults;

  config.virtualisation.vmVariant.options.users.users = extendUsers vmPassword;
}
