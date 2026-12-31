# AI agents

The `agents` app installs AI coding agents that know this machine is one git repository. `feanor agent` opens one there, with the limits below.

## Turn it on

In the host file:

```nix
imports = [ feanor.apps.agents ];

update.flake = "/home/<you>/nixos";
agents.installed = [ "opencode" "claude-code" ];
agents.default = "claude-code";
```

- None is installed by default. `agents.default` is the first of the list unless you set it.
- `update.flake` must be a git checkout on the machine: an agent edits files, not a `github:` reference.
- A name outside the catalogue, or a default that is not installed, stops the build.
- You log in to the agent at its first launch. Its login and settings are kept with `wipe-home`; Claude Code then keeps everything in `~/.claude`, through `CLAUDE_CONFIG_DIR`.

## Open one

| How | Opens |
|---|---|
| `feanor agent` | the default agent |
| `feanor agent <name>` | another one |
| `feanor agent --list` | nothing: it lists the installed ones |
| "AI agent" in the application menu | the default one, in your terminal |
| `Super + A` on Hyprland | the default one |

It never runs as root. The plain command of an agent, such as `claude`, starts it with your own settings, without the limits of this page.

## One more party to trust

Every agent but Cursor comes from [`numtide/llm-agents.nix`](https://github.com/numtide/llm-agents.nix), packaged by Numtide, not by the vendors. The first one you install adds its binary cache, `cache.numtide.com`, and its key to the Nix settings of the machine: Numtide can then serve what your machine runs, as `cache.nixos.org` can. Without an agent, or with Cursor alone, nothing is added.

## The catalogue

"Automatic" starts in the agent's own automatic mode, with rules that make it ask. "Normal" asks as the agent does by default, because its automatic mode cannot hold the limits.

| Name | Agent | Licence | Mode | Instructions given through |
|---|---|---|---|---|
| `opencode` | OpenCode | MIT | automatic | `OPENCODE_CONFIG_CONTENT` |
| `codex` | Codex | Apache-2.0 | automatic, in its sandbox | `-c developer_instructions` |
| `gemini-cli` | Gemini CLI | Apache-2.0 | automatic | `AGENTS.md` |
| `goose-cli` | Goose | Apache-2.0 | normal | `GOOSE_MOIM_MESSAGE_FILE` |
| `cline` | Cline | Apache-2.0 | normal | `AGENTS.md` |
| `kilocode-cli` | Kilo Code | Apache-2.0 | automatic | `KILO_CONFIG_CONTENT` |
| `kimi-code` | Kimi Code | MIT | normal | `AGENTS.md` |
| `qwen-code` | Qwen Code | Apache-2.0 | automatic | `--append-system-prompt` |
| `mistral-vibe` | Mistral Vibe | Apache-2.0 | normal | `AGENTS.md` |
| `pi` | Pi | MIT | automatic, with our extension | `--append-system-prompt` |
| `hermes-agent` | Hermes | MIT | automatic | `HERMES_EPHEMERAL_SYSTEM_PROMPT` |
| `forgecode` | ForgeCode | MIT | normal | `AGENTS.md` |
| `crush` | Crush | FSL-1.1-MIT, source available | normal | `AGENTS.md` |
| `claude-code` | Claude Code | proprietary | automatic | `--append-system-prompt-file` |
| `antigravity-cli` | Antigravity | proprietary | automatic | `AGENTS.md` |
| `copilot-cli` | Copilot CLI | proprietary | normal | `COPILOT_CUSTOM_INSTRUCTIONS_DIRS` |
| `cursor-cli` | Cursor | proprietary | normal | `AGENTS.md` |
| `grok` | Grok | proprietary | normal | `--rules` |
| `amp` | Amp | proprietary | normal | `AGENTS.md` |
| `droid` | Droid | proprietary | automatic | `--append-system-prompt-file` |

Everything goes through arguments, variables and files of the Nix store: no file of your home is written, and your own settings stay. `AGENTS.md` is the one of the repository, which sends the agent to `/etc/feanor/agents/instructions.md`.

## What an agent may do

It reads, edits the repository, builds and tests without asking. It asks before it applies a change to the system, touches a disk or the boot, deletes what git cannot bring back, reads a secret, or publishes.

| Limit | Held by |
|---|---|
| Change the system, a disk, the firmware or the boot keys | the `sudo` password, whatever the agent does; no rule ever removes it |
| The commands behind the five limits (`modules/apps/agents/_limits.nix`) | the settings of each automatic agent, which ask first |
| Codex: write outside the repository, reach the network | its sandbox; a Nix build leaves it, so Codex asks for one |
| Everything else, such as a secret read by a script | the instructions alone |

Rules on commands are best effort: they read what the agent types, so a script that hides a `git push` is not seen. Droid refuses a rule on `sudo` itself and judges it with its own risk levels.
