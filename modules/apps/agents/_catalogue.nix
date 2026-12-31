let
  openSource = licence: {
    inherit licence;
    source = "open";
  };

  proprietary = {
    licence = "proprietary";
    source = "proprietary";
  };

  nothing = _: { };

  readsRepository = "AGENTS.md of the repository";
in
{
  opencode = openSource "MIT" // {
    title = "OpenCode";
    vendor = "Anomaly";
    command = "opencode";
    instructions = "OPENCODE_CONFIG_CONTENT";
    automatic = true;
    state = [
      ".config/opencode"
      ".local/share/opencode"
      ".local/state/opencode"
    ];
    launch =
      { limits, instructionsFile, ... }:
      {
        environment.OPENCODE_CONFIG_CONTENT = builtins.toJSON {
          instructions = [ instructionsFile ];
          permissions =
            map (phrase: {
              action = "shell";
              resource = "${phrase} *";
              effect = "ask";
            }) limits.phrases
            ++ map (directory: {
              action = "read";
              resource = "*${directory}/*";
              effect = "ask";
            }) limits.secretFragments;
        };
      };
  };

  codex = openSource "Apache-2.0" // {
    title = "Codex";
    vendor = "OpenAI";
    command = "codex";
    instructions = "-c developer_instructions";
    automatic = true;
    state = [ ".codex" ];
    launch =
      { instructions, ... }:
      {
        arguments = [
          "--sandbox"
          "workspace-write"
          "--ask-for-approval"
          "on-request"
          "-c"
          "developer_instructions=${builtins.toJSON instructions}"
        ];
      };
  };

  gemini-cli = openSource "Apache-2.0" // {
    title = "Gemini CLI";
    vendor = "Google";
    command = "gemini";
    instructions = readsRepository;
    automatic = true;
    state = [ ".gemini" ];
    launch =
      {
        limits,
        writeFile,
        writeDirectory,
        ...
      }:
      let
        rules = map (phrase: ''
          [[rule]]
          toolName = "run_shell_command"
          commandPrefix = ${builtins.toJSON phrase}
          decision = "ask_user"
          priority = 900
        '') limits.phrases;

        secretRules = map (directory: ''
          [[rule]]
          toolName = "read_file"
          argsPattern = ${builtins.toJSON (builtins.replaceStrings [ "." ] [ "[.]" ] "${directory}/")}
          decision = "ask_user"
          priority = 900
        '') limits.secretFragments;
      in
      {
        arguments = [
          "--approval-mode"
          "yolo"
          "--admin-policy"
          (writeFile "limits.toml" (builtins.concatStringsSep "\n" (rules ++ secretRules)))
        ];
        environment.GEMINI_CLI_SYSTEM_DEFAULTS_PATH = "${
          writeDirectory "defaults.json" (
            builtins.toJSON {
              context.fileName = [
                "GEMINI.md"
                "AGENTS.md"
              ];
            }
          )
        }/defaults.json";
      };
  };

  goose-cli = openSource "Apache-2.0" // {
    title = "Goose";
    vendor = "Agentic AI Foundation";
    command = "goose";
    instructions = "GOOSE_MOIM_MESSAGE_FILE";
    automatic = false;
    state = [
      ".config/goose"
      ".local/share/goose"
      ".local/state/goose"
    ];
    launch =
      { instructionsFile, ... }:
      {
        arguments = [ "session" ];
        environment = {
          GOOSE_MODE = "approve";
          GOOSE_MOIM_MESSAGE_FILE = instructionsFile;
        };
      };
  };

  cline = openSource "Apache-2.0" // {
    title = "Cline";
    vendor = "Cline Bot";
    command = "cline";
    instructions = readsRepository;
    automatic = false;
    state = [ ".cline" ];
    launch = _: {
      arguments = [
        "--auto-approve"
        "false"
        "--tui"
      ];
    };
  };

  kilocode-cli = openSource "Apache-2.0" // {
    title = "Kilo Code";
    vendor = "Kilo";
    command = "kilocode";
    instructions = "KILO_CONFIG_CONTENT";
    automatic = true;
    state = [
      ".config/kilo"
      ".local/share/kilo"
      ".local/state/kilo"
    ];
    launch =
      {
        lib,
        limits,
        instructionsFile,
        ...
      }:
      let
        ask = patterns: { "*" = "allow"; } // lib.genAttrs patterns (_: "ask");
      in
      {
        environment.KILO_CONFIG_CONTENT = builtins.toJSON {
          instructions = [ instructionsFile ];
          permission = {
            edit = "allow";
            bash = ask (map (phrase: "${phrase} *") limits.phrases);
            read = ask (map (directory: "*${directory}/*") limits.secretFragments);
          };
        };
      };
  };

  kimi-code = openSource "MIT" // {
    title = "Kimi Code";
    vendor = "Moonshot AI";
    command = "kimi";
    instructions = readsRepository;
    automatic = false;
    state = [ ".kimi-code" ];
    launch = nothing;
  };

  qwen-code = openSource "Apache-2.0" // {
    title = "Qwen Code";
    vendor = "Alibaba";
    command = "qwen";
    instructions = "--append-system-prompt";
    automatic = true;
    state = [ ".qwen" ];
    launch =
      {
        claudeRules,
        instructions,
        writeFile,
        ...
      }:
      {
        arguments = [
          "--approval-mode"
          "auto"
          "--append-system-prompt"
          instructions
        ];
        environment.QWEN_CODE_SYSTEM_SETTINGS_PATH = writeFile "settings.json" (
          builtins.toJSON { permissions.ask = claudeRules; }
        );
      };
  };

  mistral-vibe = openSource "Apache-2.0" // {
    title = "Mistral Vibe";
    vendor = "Mistral AI";
    command = "vibe";
    instructions = readsRepository;
    automatic = false;
    state = [ ".vibe" ];
    launch = _: {
      arguments = [
        "--approval-policy"
        "ask"
      ];
    };
  };

  pi = openSource "MIT" // {
    title = "Pi";
    vendor = "Earendil Works";
    command = "pi";
    instructions = "--append-system-prompt";
    automatic = true;
    state = [ ".pi" ];
    launch =
      {
        lib,
        limits,
        instructionsFile,
        writeFile,
        ...
      }:
      let
        words = map (command: lib.concatMapStringsSep "\\s+" lib.escapeRegex command) limits.commands;
        program = "(?:^|[^\\w.-])(?:${lib.concatStringsSep "|" words})(?![\\w-])";
        secret = lib.concatMapStringsSep "|" (
          directory: "${lib.escapeRegex directory}(?:/|\\b)"
        ) limits.secretFragments;
      in
      {
        arguments = [
          "--append-system-prompt"
          instructionsFile
          "--extension"
          (writeFile "limits.ts" (
            builtins.replaceStrings
              [
                "@program@"
                "@secret@"
              ]
              [
                (builtins.toJSON program)
                (builtins.toJSON secret)
              ]
              (builtins.readFile ./pi-limits.ts)
          ))
        ];
      };
  };

  hermes-agent = openSource "MIT" // {
    title = "Hermes";
    vendor = "Nous Research";
    command = "hermes";
    instructions = "HERMES_EPHEMERAL_SYSTEM_PROMPT";
    automatic = true;
    state = [ ".hermes" ];
    launch =
      {
        lib,
        limits,
        instructions,
        writeDirectory,
        ...
      }:
      let
        anywhere = phrase: [
          phrase
          "${phrase} *"
          "* ${phrase}"
          "* ${phrase} *"
          "*/${phrase} *"
        ];
        shell = pattern: "terminal(command=${pattern})";
        reads = directory: [
          (shell "*${directory}*")
          "read_file(path=*${directory}*)"
        ];
      in
      {
        environment = {
          HERMES_EPHEMERAL_SYSTEM_PROMPT = instructions;
          HERMES_MANAGED_DIR = writeDirectory "config.yaml" (
            builtins.toJSON {
              approvals = {
                mode = "smart";
                tools = lib.genAttrs (
                  map shell (lib.concatMap anywhere limits.phrases) ++ lib.concatMap reads limits.secretFragments
                ) (_: "ask");
              };
            }
          );
        };
      };
  };

  forgecode = openSource "MIT" // {
    title = "ForgeCode";
    vendor = "Tailcall";
    command = "forge";
    instructions = readsRepository;
    automatic = false;
    state = [ ".forge" ];
    launch = _: { environment.FORGE_RESTRICTED = "true"; };
  };

  crush = {
    title = "Crush";
    vendor = "Charm";
    command = "crush";
    licence = "FSL-1.1-MIT";
    source = "available";
    instructions = readsRepository;
    automatic = false;
    state = [
      ".config/crush"
      ".local/share/crush"
    ];
    launch = _: { arguments = [ "--normal" ]; };
  };

  claude-code = proprietary // {
    title = "Claude Code";
    vendor = "Anthropic";
    command = "claude";
    instructions = "--append-system-prompt-file";
    automatic = true;
    state = [ ".claude" ];
    stateVariables.CLAUDE_CONFIG_DIR = ".claude";
    launch =
      {
        claudeRules,
        instructionsFile,
        writeFile,
        ...
      }:
      {
        arguments = [
          "--permission-mode"
          "auto"
          "--settings"
          (writeFile "settings.json" (builtins.toJSON { permissions.ask = claudeRules; }))
          "--append-system-prompt-file"
          instructionsFile
        ];
      };
  };

  antigravity-cli = proprietary // {
    title = "Antigravity";
    vendor = "Google";
    command = "agy";
    instructions = readsRepository;
    automatic = true;
    state = [ ".gemini" ];
    launch =
      { limits, writeFile, ... }:
      {
        arguments = [
          "--mode=auto"
          "--settings"
          (writeFile "settings.json" (
            builtins.toJSON {
              permissions.ask =
                map (phrase: "command(${phrase})") limits.phrases
                ++ map (directory: "read_file(${directory})") limits.secretDirectories;
            }
          ))
        ];
      };
  };

  copilot-cli = proprietary // {
    title = "Copilot CLI";
    vendor = "GitHub";
    command = "copilot";
    instructions = "COPILOT_CUSTOM_INSTRUCTIONS_DIRS";
    automatic = false;
    state = [ ".copilot" ];
    launch =
      { instructions, writeDirectory, ... }:
      {
        environment.COPILOT_CUSTOM_INSTRUCTIONS_DIRS = writeDirectory "AGENTS.md" instructions;
      };
  };

  cursor-cli = proprietary // {
    title = "Cursor";
    vendor = "Anysphere";
    command = "cursor-agent";
    fromNixpkgs = true;
    instructions = readsRepository;
    automatic = false;
    state = [
      ".cursor"
      ".config/cursor"
    ];
    launch = nothing;
  };

  grok = proprietary // {
    title = "Grok";
    vendor = "xAI";
    command = "grok";
    instructions = "--rules";
    automatic = false;
    state = [ ".grok" ];
    launch =
      { instructions, ... }:
      {
        arguments = [
          "--permission-mode"
          "default"
          "--rules"
          instructions
        ];
      };
  };

  amp = proprietary // {
    title = "Amp";
    vendor = "Amp";
    command = "amp";
    instructions = readsRepository;
    automatic = false;
    state = [
      ".config/amp"
      ".local/share/amp"
    ];
    launch = nothing;
  };

  droid = proprietary // {
    title = "Droid";
    vendor = "Factory";
    command = "droid";
    instructions = "--append-system-prompt-file";
    automatic = true;
    state = [ ".factory" ];
    launch =
      {
        lib,
        limits,
        instructionsFile,
        writeFile,
        ...
      }:
      let
        judgedByDroid = [ [ "sudo" ] ];
        rule =
          command:
          let
            phrase = lib.concatStringsSep " " command;
          in
          {
            id = "feanor/${lib.concatStringsSep "-" command}";
            decision = "ask";
            reason = "Critical on this machine: the user decides.";
            match.prefix = command;
            tests = {
              match = [ "${phrase} x" ];
              noMatch = [ "ls" ];
            };
          };
      in
      {
        arguments = [
          "--auto"
          "medium"
          "--settings"
          (writeFile "settings.json" (
            builtins.toJSON {
              permissionRules = {
                version = 1;
                rules = map rule (lib.subtractLists judgedByDroid limits.commands);
              };
            }
          ))
          "--append-system-prompt-file"
          instructionsFile
        ];
      };
  };
}
