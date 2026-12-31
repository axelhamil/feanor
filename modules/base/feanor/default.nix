{
  lib,
  pkgs,
  self,
  config,
  options,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) wrapFeanor;

  enrollConfig = pkgs.writeText "enroll.json" (
    builtins.toJSON {
      inherit (config.feanor) luksDevice;
      inherit (config.feanor.enroll) volumeKeyDescription pcrs;
    }
  );

  feanor = self.packages.${pkgs.stdenv.hostPlatform.system}.feanor;
in
{
  options.feanor.commands = lib.mkOption {
    type = lib.types.listOf lib.types.package;
    default = [ ];
    example = lib.literalExpression "[ pkgs.feanor-backup ]";
    description = "Packages whose `bin/feanor-<name>` programs run as `feanor <name>`, found through `FEANOR_COMMANDS_PATH` before `PATH`, without rebuilding feanor. Each one follows the contract of docs/reference/feanor.md.";
  };

  options.feanor.runtimeInputs = lib.mkOption {
    type = lib.types.listOf lib.types.package;
    default = [ ];
    internal = true;
    description = "Packages whose `bin` the built-in commands of `feanor` find on `PATH`, before the caller's own `PATH`. The modules behind those commands add to the list.";
  };

  options.feanor.environment = lib.mkOption {
    type = lib.types.attrsOf lib.types.str;
    default = { };
    internal = true;
    description = "Variables the built-in commands of `feanor` read, set unless the caller already sets them. They belong to the system `feanor` comes from, so a specialisation's `feanor` reads its own.";
  };

  options.feanor.package = lib.mkOption {
    type = lib.types.package;
    readOnly = true;
    internal = true;
    description = "The `feanor` this system installs, wrapped with its commands, runtime inputs and environment; services run it so they read the same configuration as the command line.";
  };

  options.feanor.luksDevice = lib.mkOption {
    type = lib.types.nullOr lib.types.str;
    default =
      if options ? disko then
        lib.attrByPath [
          "disko"
          "devices"
          "disk"
          "main"
          "content"
          "partitions"
          "luks"
          "device"
        ] null config
      else
        null;
    readOnly = true;
    internal = true;
    description = "LUKS partition of the `disk` feature, null without it. `feanor doctor`, `feanor enroll` and the `tpm2-enroll` service read it.";
  };

  options.feanor.enroll = {
    volumeKeyDescription = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      internal = true;
      description = "Description of the volume key the initrd links in the user keyring for `feanor enroll tpm2`, null when the host does not enroll a TPM2.";
    };

    pcrs = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      internal = true;
      description = "PCRs `feanor enroll tpm2` binds the TPM2 token to, in the syntax of `systemd-cryptenroll --tpm2-pcrs`.";
    };
  };

  config.feanor.environment.FEANOR_ENROLL_CONFIG = "${enrollConfig}";

  config.feanor.package = wrapFeanor pkgs feanor {
    inherit (config.feanor) commands runtimeInputs environment;
  };

  config.environment.systemPackages = [ config.feanor.package ];
}
