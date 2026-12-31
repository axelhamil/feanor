{
  lib,
  pkgs,
  inputs,
  config,
  ...
}:

let
  cfg = config.agents;

  catalogue = import ./_catalogue.nix;
  names = lib.attrNames catalogue;
  chosen = lib.getAttrs cfg.installed catalogue;
  fromNumtide = lib.filterAttrs (_: entry: !(entry.fromNixpkgs or false)) chosen;

  repository =
    if config.update.flake != null && lib.hasPrefix "/" config.update.flake then
      config.update.flake
    else
      null;

  inherit
    (import ./_launch.nix {
      inherit lib pkgs repository;
      numtide = inputs.llm-agents.packages.${pkgs.stdenv.hostPlatform.system};
    })
    instructions
    packageOf
    launchOf
    ;

  settings = pkgs.writeText "agent.json" (
    builtins.toJSON {
      inherit (config.update) flake;
      inherit (cfg) default;
      agents = lib.mapAttrsToList (
        name: entry:
        {
          inherit name;
          inherit (entry) title;
          program = lib.getExe' (packageOf name entry) entry.command;
        }
        // launchOf name entry
      ) chosen;
    }
  );

  openAgent = pkgs.writeShellApplication {
    name = "open-agent";
    runtimeInputs = [ config.feanor.package ];
    text = ''
      feanor agent && exit
      read -rp "Press Enter to close. "
    '';
  };

  menuEntry = pkgs.makeDesktopItem {
    name = "feanor-agent";
    desktopName = "AI agent";
    comment = "Open the default AI agent in the repository of this machine";
    icon = "utilities-terminal";
    exec = "xdg-terminal-exec open-agent";
    categories = [ "Development" ];
  };
in
{
  options.agents = {
    installed = lib.mkOption {
      type = lib.types.listOf (lib.types.enum names);
      default = [ ];
      example = [
        "opencode"
        "claude-code"
      ];
      description = "AI coding agents this machine installs, by their name in the catalogue (docs/reference/agents.md). `feanor agent <name>` opens one in the repository of `update.flake`. The first one makes the machine trust the binary cache of Numtide, which builds them all but `cursor-cli`.";
    };

    default = lib.mkOption {
      type = lib.types.nullOr (lib.types.enum names);
      default = if cfg.installed == [ ] then null else lib.head cfg.installed;
      defaultText = lib.literalExpression "the first of agents.installed";
      example = "opencode";
      description = "Agent that `feanor agent`, the application menu and Super+A on Hyprland open.";
    };
  };

  config = lib.mkMerge [
    {
      assertions = [
        {
          assertion = cfg.default == null || lib.elem cfg.default cfg.installed;
          message = "agents.default = ${builtins.toJSON cfg.default} is not installed: add it to agents.installed (${lib.concatStringsSep ", " cfg.installed}), or pick one of them.";
        }
      ];

      feanor.environment.FEANOR_AGENT_CONFIG = "${settings}";
    }

    (lib.mkIf (cfg.installed != [ ]) {
      environment.systemPackages = lib.mapAttrsToList packageOf chosen ++ [
        openAgent
        menuEntry
      ];

      environment.etc."feanor/agents/instructions.md".text = instructions;

      nixpkgs.config.allowUnfreePackages = lib.optional (chosen ? cursor-cli) "cursor-cli";
    })

    (lib.mkIf (fromNumtide != { }) {
      nix.settings = {
        extra-substituters = [ "https://cache.numtide.com" ];
        extra-trusted-public-keys = [
          "niks3.numtide.com-1:DTx8wZduET09hRmMtKdQDxNNthLQETkc/yaX7M4qK0g="
        ];
      };
    })
  ];
}
