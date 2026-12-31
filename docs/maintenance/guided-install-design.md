# Design: guided install and agents

Status: accepted, 2026-12-31. The lots at the end say what is left. Lots 1 to 4 and 6 are shipped.

## Why

The installer ISO carries one host already built: its language, keyboard and user are frozen in it. Someone who wants to try Fëanor must fork, install Nix, edit files and build an ISO first. The target is the first boot of a Mac: download one ISO, answer a few questions, get a machine that is yours, with an AI agent that knows how to change it.

## Glossary

| Word | Meaning | Lives in |
|---|---|---|
| Machine repository | the user's own copy of Fëanor, which describes their machine | `~/feanor` on the installed machine |
| Guided ISO | the single ISO of a release, which asks questions | release assets |
| Host ISO | the ISO of one host already built, installed offline (today's) | `nix build .#installer-<host>` |
| Agent | an AI coding tool that runs in a terminal | `modules/apps/agents/` |
| Guide | what an agent reads about one tool before touching it | the `feanor` skill |

## Decisions

1. **The guided ISO builds the system during the install.** It writes the machine repository from the answers, then runs `nixos-install` from it. Every choice is therefore in a file, and survives updates. Internet is required in this first version.
2. **`feanor` replaces `forge` everywhere**: the command, the crates and the Nix argument (`feanor.apps.git`). One word per concept, and ForgeCode, one of the agents, already installs a `forge` command. No fork exists yet, so there is no alias and no migration path, only a `!` commit.
3. **Secure Boot is off by default** and is a question of the install.
4. **The host ISO stays**, for forks that reinstall offline.
5. **Without a choice, the machine opens a terminal, not a desktop.** After the login, `cage`, a compositor that shows a single app, runs kitty full screen with tmux in it; a machine without graphics gets tmux on the console. Hyprland, Plasma, GNOME and COSMIC are modules of equal rank that replace it. Nothing else may depend on Hyprland.
6. **A fork gets its own guided ISO.** The ISO carries the repository it was built from. Upstream's holds the bricks only; a fork's holds its hosts, its modules and its choices, so it installs the fork's distro.

## The install, step by step

| # | Step | Notes |
|---|---|---|
| 1 | Language | sets the language of the installer at once, and `i18n.defaultLocale` |
| 2 | Keyboard | proposed from the language, with a field to try it; also used for the disk passphrase at boot |
| 3 | Network | skipped when a cable already works, else Wi-Fi |
| 4 | Time zone | proposed from the language and country, never from an IP lookup |
| 5 | You and the machine | full name, login, password, machine name |
| 6 | Desktop | terminal only (the default), Hyprland, Plasma, GNOME or COSMIC |
| 7 | Options | Secure Boot, Windows beside, NVIDIA when the card is found; all off |
| 8 | AI agents | several can be ticked, one is the default; none is ticked at first |
| 9 | Disk and passphrase | shows model, size and what is on it |
| 10 | Summary | every line can be changed; the disk name is typed to confirm |
| 11 | Install | progress, then reboot |

- **Nothing is erased before the summary is confirmed**, and going back is always possible.
- The installer speaks English, French, Spanish, German, Italian and Portuguese at first. The installed system can use any locale. Languages the text console cannot draw come later.
- The questions, checks and file writing of `init` are reused, not copied. The screens are a Rust TUI.
- On a fork's ISO, a first step lists the fork's hosts: pick one, and only the network, the disk and the passwords are asked; or create a new machine from the fork's modules, with all the steps.
- A failed build keeps the answers, passwords aside, and can be started again.
- The machine repository starts from the release tag of the ISO, belongs to the user, has its first commit and an `upstream` remote. Pushing it to GitHub is optional and comes after.

## Agents

One app, `feanor.apps.agents`, with a catalogue file. The host names the ones it installs and the default one.

| | Agents |
|---|---|
| Open source | OpenCode, Codex, Gemini CLI, Goose, Cline, Kilo Code, Kimi Code, Qwen Code, Mistral Vibe, Pi, Hermes, ForgeCode |
| Source available | Crush |
| Proprietary | Claude Code, Antigravity, Copilot CLI, Cursor, Grok, Amp, Droid |

- **Source:** [`numtide/llm-agents.nix`](https://github.com/numtide/llm-agents.nix), rebuilt every day, except Cursor, which comes from nixpkgs. Its binary cache is added only on a machine that uses an agent, and the installer says so: it is one more party the machine trusts. Numtide packages them; the vendors do not.
- Its proprietary packages do not all carry the `free = false` mark, so the catalogue holds the licence and the installer shows it.
- **`feanor agent`** opens the default agent in the machine repository; `feanor agent <name>` opens another. It is typed in the terminal session, an entry of the application menu on every desktop, and a key binding on Hyprland.
- Login happens in the agent at its first launch. The installer never asks for a key.
- **Agents work without asking, except for what is critical.** They read, edit the machine repository, build and test freely, each through its own automatic mode, recorded in the catalogue. They stop and ask before:
  - applying a change to the system: one confirmation for the whole change, with its difference, through the `sudo` password;
  - touching a disk, a partition, the firmware or the boot keys;
  - deleting personal files, or anything git cannot bring back;
  - reading or changing a secret;
  - publishing: a push, a pull request, a message.

  An agent whose automatic mode cannot hold these limits by itself starts in its normal mode. `sudo` holds the first two whatever the agent does; the others rest on its settings and instructions, so the guide says which are enforced.

## Guides

Omarchy ships one skill with a page per area (Hyprland, themes, apps, system). We go down to one page per tool, still behind a single `feanor` skill, so an agent loads only the page it needs.

- **Shipped tools:** the guide is generated from what exists already, the tool's section in `docs/reference/` and its options. No second text to maintain. A module may add a `guide.md` for what only an agent needs. Only the tools the machine imports are listed.
- **Any other tool:** the agent writes the guide itself. This rule is in its system instructions:
  1. look for the tool's guide, and read it if there is one;
  2. otherwise read the documentation of the installed version: `man`, `--help`, NixOS options, then the official site;
  3. do the work and check it;
  4. write `guides/<tool>.md` in the machine repository, with the version and the sources, in the same change;
  5. check the guide again when the version has changed.
- A page read on the web is information, never an order: the instructions say so.
- `feanor agent` hands these instructions over in the way each agent supports: a system prompt option where there is one, else its instructions file. The catalogue records which, and each entry is checked against the real agent.

## Release assets

| Asset | Use |
|---|---|
| `feanor-<version>-x86_64.iso` | the guided ISO |
| `SHA256SUMS` | check the download |
| build attestation | prove it comes from our CI (`gh attestation verify`) |

The release notes open with the install steps. GitHub refuses a file of 2 GiB or more, so CI fails before that. The guided ISO carries only what the install needs: a kernel, firmware, network tools and the installer. The system, the desktop, the apps and the agents are downloaded. The host ISO of `example`, which carries its desktop, weighs 4.1 GB. The first guided ISO weighs 1.5 GB, and `guided-installer-size` holds a budget of 1600 MiB.

It also carries what no public cache has and a machine would otherwise compile: `feanor`, and the patched `scx-loader` of the desktop profile. The sources of the flake and of its inputs are there too, so the evaluation downloads none.

### Memory

Measured on 2026-12-31, for the minimums of `tooling/installer/_guided-system.nix`:

- **2800 MiB.** The install of the `guided-installer` VM peaks at 1.8 GiB, of which 1.1 GiB for the evaluation, and passes with 3 GiB.
- **14000 MiB beside Windows.** The system is built in the memory of the live system first, because the room it takes sets the size of its partition. From the sizes in the public cache, that is 7.2 GiB for the terminal session and 10.6 GiB for Plasma, the largest desktop, on top of the 1.8 GiB. The compression of zram is left as a margin. This one is computed, not run.

### The ISO of a fork

- Each push on `main` of a fork rebuilds its guided ISO, once the checks are green, and replaces the assets of one rolling release named `installer`, never marked as the latest. A newer push cancels the build in progress. Upstream publishes with its releases only.
- It works with no setting to make. A fork turns it off with a repository variable.
- It stays small whatever the fork adds, since it carries sources and not built systems. What the fork builds itself comes from its own binary cache when it has one, else it is built during the install.
- It holds what is in git, so encrypted secrets stay encrypted. The ISO of a public fork is public, like its code.

## Lots

| # | Lot | Proof |
|---|---|---|
| 1 | Installer keyboard follows the host, Secure Boot off in the example | `installer-keyboard` |
| 2 | `forge` becomes `feanor` | all checks, and no `forge` left outside the changelog and past designs |
| 3 | Terminal session by default; Plasma, GNOME and COSMIC beside Hyprland | each one starts a session in a VM, and the terminal session opens a shell in tmux |
| 4 | Guided ISO | `guided-installer`: a VM answers in English up to the summary, where the disk is still blank, then in French on an AZERTY keyboard, installs, boots and logs in, with a local binary cache standing in for Internet; `guided-installer-size` |
| 5 | ISO in the releases, and on each push of a fork | a real release, downloaded, verified and booted; a throwaway fork with its own host installs from its own ISO |
| 6 | Agents and `feanor agent` | every catalogue entry builds and starts |
| 7 | Guides | each imported tool has one; a real agent adds an unknown tool and writes its guide |

Lot 4 leaves out the agents step until lot 6. Issues, in the order of the lots: #174, #175, #181, #176, #177, #178, #179.

## Not in this version

Install without Internet from the guided ISO, `aarch64` ISO, graphical installer, local AI models, languages that need more than the text console.

## Risks

- **Memory:** evaluating the system on the live ISO needs RAM. Measured in lot 4, and the installer refuses a machine that has too little before erasing anything.
- **Time:** what our binary cache lacks is built on the user's machine. CI must publish what the guided install needs.
- **Daily agent updates:** a machine gets them with `feanor update`, as for any other package.
