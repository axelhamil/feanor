# AGENTS.md

**This file is the source of truth for agent instructions.** Claude Code (2.1.277 and later), Cursor, Codex and other AGENTS.md tools read it. Add agent guidance here only; never add a `CLAUDE.md`, which would hide this file from Claude Code. Step-by-step recipes (add an app, feature, hardware module, profile, host, person, helper, CI script or input) live in the `extend-flake` skill, `.agents/skills/extend-flake/SKILL.md`, linked from `.claude/skills/<name>` since Claude Code reads skills there only.

## What this is

Fëanor is not a distro: it is the forge where you build your own NixOS distro. Forks rename the example user and host, then grow their own system; CI, its headline strength, tests every machine (build, VM boot, install on a blank disk). The original repository, seen from a fork, is upstream. Desktops and Raspberry Pi hosts are both in scope. User-facing behavior is in `README.md` and `docs/`; this file holds the rules an agent needs to change the code safely.

## The forge rule

**Fëanor ships mechanisms, forks choose policy.** Before adding or changing any setting, ask whether two forks could choose differently without either being wrong. If not, it is a mechanism and belongs to the forge (the checks of every host, impermanence, `forge doctor`, `forge update`). If so, it is policy: a named profile, app or feature a host imports, or at most a `mkDefault` a fork overrides without `mkForce`. `base` is imposed on every fork, so it holds mechanisms only. A fork that ran `nix run .#init` is a distro and sets whatever policy it wants.

## Commands

| Goal | Command |
|---|---|
| Make a fresh fork yours (`--help` for the flags) | `nix run .#init` |
| Pre-push hook (once per clone), `sops`, `age`, the Rust toolchain | `nix develop` |
| Run the pre-push hook by hand | `nix develop -c pre-commit run --hook-stage pre-push --all-files` |
| Format and lint (nixfmt, statix, deadnix) | `nix fmt` |
| All checks: lint, host builds, boot tests | `nix flake check -L` |
| One check | `nix build -L .#checks.x86_64-linux.<name>` |
| Checks CI runs, with system and runner | `nix eval --json .#ci.matrix` |
| Build the VM, boot it headless | `nix build .#nixosConfigurations.<host>.config.system.build.vm`, then `QEMU_KERNEL_PARAMS=console=ttyS0 ./result/bin/run-<host>-vm -nographic` |
| Build the installer ISO of a host with `disk` | `nix build .#installer-<host>` |
| Full install in a local VM (Secure Boot setup mode, TPM2; `--reset`) | `nix run .#try-install -- <host>` |
| Regenerate `docs/reference/options.md` after adding or changing an option | `nix run .#options-doc` |
| Check the docs (links, anchors, index, names a fork lacks, a section per module) | `nix run .#forge -- check-docs` |
| Lint and test Rust, from `nix develop` in `crates/` (`INSTA_UPDATE=always` rewrites snapshots: review the `.snap` diff) | `cargo clippy --all-targets && cargo nextest run` |
| Package diff against a revision | `nix run .#closure-diff -- <rev>` |
| Compare every host derivation with a revision, as strict as a `refactor` PR (`Drv-change: <reason>` trailer to declare a change) | `nix run .#drv-unchanged -- <rev>` |
| Show what upstream changed and prepare its merge in a fork | `nix run .#upstream` |
| Evaluate an `aarch64-linux` check | `nix eval --raw .#checks.aarch64-linux.<name>.drvPath` |
| Lint workflows | `nix run nixpkgs#actionlint` |

A flake only sees files tracked by git: `git add` new files (staging is enough) before any `nix` command, or they are silently missing.

## Architecture

Everything is imported by hand, and two kinds of module live side by side:

- **NixOS and home-manager modules**, under `modules/features`, `modules/apps`, `modules/users` and `modules/hosts`: plain modules, with nothing around them. `modules/default.nix` is the index of the first two, a set of names and paths, sorted, except `base`: its order decides how lists set by several tools merge. `modules/hosts/default.nix` and `modules/users/default.nix` name the machines and the people.
- **flake-parts modules**: `modules/flake`, and the `*check.nix` files of features and apps, which `modules/checks.nix` lists. `flake.nix` imports those two; a folder's `default.nix` imports what it holds.

A file starting with `_` is a value its neighbour imports. The `imports` check names a file nothing imports, in `lib/` too. Details: `docs/explanation/architecture.md`.

- **A module of the system is plain.** It takes `inputs` and `self` as arguments (`moduleArgs` of `lib/`, given as `specialArgs` and `home-manager.extraSpecialArgs`) and never reads the flake-parts `config`. A folder's `default.nix` imports its own parts (`disk/rollback.nix`) and nothing of another folder, except a profile built on another (`laptop` on `desktop`, `pi` on `server`). An app has no `default.nix`: `system.nix` is its NixOS part, `home.nix` its home-manager part, each optional.
- **`forge` is the index as modules** (`lib/forge-modules.nix`): `forge.{base,profiles,features,hardware,apps,users}.<name>`, each with a `key` (imported once however many times it is named) and a `_class` (a home-manager module in `system.nix` throws). `forge.apps.<name>` serves a host, `.system` and `.home` a person. Only hosts, people and checks receive it: a module of `features/` or `apps/` never takes `forge`, and its test fails if it does. `flake.modules.*` are outputs for other flakes only, mapped from `forge` as `<namespace>-<name>` (`features-disk`), so no two names collide.
- **A host is a plain NixOS module** built by `mkHost` (`lib/hosts.nix`): `forge.base`, the host name from its line in the index, the host. It takes `inputs`, `self` and `forge`, imports what it uses and sets NixOS options. No resolver, no field of ours between the file and the system: a new need is a NixOS option of the module that owns it, never a new layer.
- **An option of ours has a description**, and a `defaultText` when its default reads `config`: `options-doc` reads the evaluated modules (`modules/flake/options-doc/`), so a new option enters `docs/reference/options.md` by itself. The `options-doc` check names one without a description and fails on a stale page.
- **No app imports another app or a feature.** An app keeps only what it cannot start without; every choice (terminal, launcher, bar, prompt, editor...) is an app or feature the host or person imports. An app fits its neighbours by reading their home-manager options. Tools with nothing to configure are nixpkgs packages, not apps.
- **Only a host sets `nixpkgs.hostPlatform`**, never a feature, an app or a person. **No example names a device**: the disk is chosen at install, the system mounts by partlabel.
- **A person is defined once** in `modules/users/<user>`: account and home-manager config. What differs on one machine is an option in that host. `base/accounts` completes every normal user (password file, `networkmanager`, VM password, `u2fKeys`).
- **Checks are generated, not listed** (`docs/reference/ci.md`). Test machines pin `configurationRevision` with `testRevision` and their state version with `testStateVersion`; module tests use `<namespace>Check` or `vmCheck` (`x86_64-linux` only; `appCheck` uses a `tester` user), all from `lib/testing`. A test system comes from `hostMachine` or `layerMachine`, never a hand-built `nixosSystem`.
- **Time budgets.** Every VM test is bounded by its `globalTimeout`, about 3 times its longest green run in CI (`vmCheck` and its wrappers, a direct `runNixOSTest`, a disko `installTest` through `diskTest`); the derivation and job limits sit above it. A wait that can hang on something outside the test script (console text, a password prompt, the firmware, a long `nix copy` or install) gets an explicit `timeout=` below that budget; no test waits for a fixed delay.
- **VM launchers.** No test machine has a network card (`-nic none` through `machine_command`). A test that starts its own machine uses `create_uefi_machine` or `create_secure_machine`; any other `create_*machine` call must pass `start_command=machine_command(...)`, and no other hand-built QEMU command is allowed (only NixOS run scripts, listed in `modules/flake/ci/vm-launchers-check.nix`). disko install tests go through `diskTest`. The `vm-launchers` check names each offender. Details: `docs/reference/ci.md#test-machines`.
- **Helpers** are plain Nix functions of `lib/`, one file per topic, never flake-parts modules. Each file imports what it uses by path: `inherit (import ../../../lib { inherit lib; }) mkDefaults;`. Never pass them around as an option or a module argument.
  - `lib/` reads `lib` alone. What needs the flake takes it as a value: `mkHost inputs forge <name> <host>`.
  - `lib/testing/` holds what only tests use. It also takes `inputs` and `forge` (both flake-parts arguments); pass only those the helper needs, a missing one names itself.
  - Questions about the hosts (`hostsOn`, `hasDisk`, `installerHostsOn`) are `modules/flake/hosts/_queries.nix`. A package of the flake is `self.packages.${pkgs.stdenv.hostPlatform.system}.<name>`.
  - App values go through `mkDefaults`; lists meant to be extended stay plain.
- **Layout.** One folder per tool under `modules/{flake,features,apps,users,hosts}`, never a loose `.nix` file at layer level but an index; shared functions go in `lib/`. `users/` and `hosts/` belong to the fork; upstream keeps them minimal (the person `alice`, the hosts `example`, `example-server`, `example-pi`).
- **`forge init` rewrites the examples by line** (`crates/forge-init/src/domain/render.rs`): the `  <name> = ./<name>;` lines of the two indexes; in a host, the lines `nixpkgs.hostPlatform`, `time.timeZone`, `i18n.defaultLocale`, `services.xserver.xkb.layout`, `console.keyMap`, `update.flake`, `# update.signers` and `forge.features.auto-upgrade #`; in the person, `description`, `name` and `email`; `alice` everywhere. Keep each on one line with its indentation. The `init` check runs it on copies of the flake (`modules/flake/init/_call-fork.nix`, locked inputs, no fetch) and evaluates every remaining host's `toplevel.drvPath`.
- **Rust**: `forge` runs on hosts; `forge-ci` holds the CI scripts and developer tools (`try-install`), never on a host. `crates/` has its own rules in `crates/AGENTS.md`; read it before touching a crate.

Modules shipped by Fëanor stay generic: no user name, host name, path or personal value in them. Personal values belong in `hosts/` and `users/`, or behind an option with a neutral default.

## Pitfalls already hit

- **`let` shadows `with`.** In `with forge.profiles; [ desktop ]`, a `let desktop = ...` in scope silently wins. Never bind a name that matches a module name.
- **`nix flake check` builds the boot test**; a passing `nix eval` does not mean the system boots.
- **`/` is wiped at every boot.** State outside `/nix`, `/home`, `/persist` and `/.snapshots` goes in `environment.persistence."/persist"`, declared by the module that owns it, never in a central list; state meant to vanish in `doctor.ephemeralPaths`.
- **Home state** goes through `home.persistence."/persist".directories` (relative to the home, `relativeToHome`), or `persistInEveryHome` from a NixOS module; it only applies on hosts with `wipe-home`.
- **State read during activation lives under `config.impermanence.persistPrefix`.** Activation scripts (sops-nix) run before the bind mounts exist, as `ssh` and `secrets` show.
- **`home-manager-<user>` fails inside `<name>-disk`** (store shared over 9p); `<name>-boots` covers it.
- **No key file next to `tpm2-device`**: systemd-cryptsetup then reads it as a TPM token. Tests type the passphrase on the console (`modules/features/disk/unlock-disk.py`).
- **The volume key of an open LUKS2 device is not readable** through dm-crypt. `forge enroll tpm2` uses the `user` copy the initrd links with `link-volume-key=` (`%user:<name>`); the initrd drops it once a token exists, else after 300 s.
- **Wait for the password agent, not its unit**: `password query on /dev/tty1` (Plymouth: `Please enter passphrase for disk`); earlier keys are lost.
- **No `bootindex` on test disks**: `disks()` sets none, since OVMF then rewrites its boot order and deletes entries of devices without one; only the installer test passes `disk_drive(..., boot_first=True)`.
- **A TPM test machine needs a network backend**: without the `-netdev user` of `create_secure_machine`, OVMF stalls and a TPM2 token enrolled on that boot never unlocks the next.
- **Hyprland needs a DRM device in the VM**: `-vga none -device virtio-gpu-pci`.
- **nixos-raspberrypi's kernels are rebuilt from our `pkgs`** (`mkOverride 900`): its cache has no hit.
- **`nix flake check` only evaluates the current system.** Evaluate `aarch64-linux` checks with `nix eval` and let CI build them.
- **Unfree packages go through `nixpkgs.config.allowUnfreePackages`**: a module adds its `lib.getName`; never `allowUnfree = true`. The boot test runs with `node.pkgsReadOnly = false` so host `nixpkgs.*` settings apply.
- `warning: unknown flake output 'modules'` is expected and harmless.

## CI

- Workflows in `.github/workflows/` only chain one-line calls. Logic goes into Nix (`flake.ci.*`), into `forge-ci` (`crates/forge-ci`) behind a `forgeCommand` package (`lib/forge.nix`) of `modules/flake/ci/`, or, under about 20 lines, into a `writeShellApplication` script under `modules/flake/ci/` (or its tool's folder) run with `nix run .#<name>`. Never a multi-line script inside a workflow.
- An input update that breaks the flake is fixed by a commit on the `chore/update-flake-lock` branch itself: the PR targets `main`, so a fix on `develop` would wait for the next release and the lock PR stays red every week until then.
- `ci-ok` is the single required status check of the build on `main`; upstream also requires `linked-issue` ([work tracking](#work-tracking)). `release`, `PR policy` and `triage` run upstream only, `sync-upstream` in forks only, all keyed on `github.repository`.
- Every text the CI writes for people is static, in the program that writes it (`crates/forge-ci/src/report/sections/`, `crates/forge-upstream/src/domain/notes.rs`); release-please writes the release notes alone.
- `modules/flake/docs/pending.txt` only shrinks: fix a new docs violation, never list it.
- Details: `docs/reference/ci.md` (workflows, checks, test machines, scripts) and `docs/how-to/ci.md` (fork settings, report).

## Work tracking

Upstream only; a fork works as it likes. The issue history is the project journal, and an untriaged issue tells nothing in it.

1. Before a change, find or open its issue and triage it: one type label (`bug`, `enhancement`, `documentation`, `maintenance`), `accepted`, an assignee.
2. Open the PR with `Closes #N` in its body, a type label and an assignee. Hotfixes into `main` too.

`linked-issue` (`PR policy`) enforces it on everyone, agents and other bots included. Exempt: PRs opened by the release App and Dependabot, listed in `crates/forge-ci/src/pr_policy/rule.rs`. The policy reads `Closes #N` in the body and `triage` closes the issue on the merge, because GitHub ignores that keyword on a PR into `develop`, which is not the default branch. Never switch it to `pull_request_target`: GitHub blocks that event in public repositories. Details: `docs/maintenance/ci.md#triaged-issues-and-prs`.

## Conventions

- **No comments** in `.nix`, `.sh` and `.rs` files: names carry the intent. Tool directives stay.
- **Except the examples** (`example`, `example-server`, `example-pi`, `modules/users/alice`), commented for a forker. Each example host has one line per shipped profile, feature, hardware module and app, enabled or commented out.
- **A change that adds or renames a profile, a feature, a hardware module or an app updates all three example hosts in the same commit**, as `forge.<namespace>.<name> # what it gives`. A commented line never changes what the host builds. The `example-hosts` check names a missing line. This binds upstream only: a fork after `init` has no example host left.
- Code, docs, commits and README in English. No em dash or en dash anywhere.
- Conventional Commits (`feat`, `fix`, `refactor`, `docs`, `chore`, `ci`), subject describing the observable effect, lowercase, no trailing period, at most 72 characters; prose body explaining why when not trivial.
- release-please opens the release PR on `develop`, and one on `main` for a hotfix: never set a version, edit `.release-please-manifest.json`, `version.txt` or `CHANGELOG.md`, or create a tag by hand. The project stays in `0.x`, every release a pre-release, until the maintainer decides on `1.0.0`.
- Branches `feat/`, `fix/`, `refactor/`, `chore/`, `docs/` from `develop`; PR into `develop`. The merged release PR tags the release and `release` moves `main` to it; otherwise `main` moves only through PRs: the weekly lock PR, and a hotfix, from a `hotfix/` branch of `main`, titled `fix:`. `sync-develop` merges both back through a backdated bridge commit; never merge `main` into `develop` by hand, or pending commits miss the changelog (`docs/how-to/ci.md#ship-a-hotfix`).
- `ROADMAP.md` lists shipped lots and their guardrail checks, then the planned lots in order; the next lot is the first planned one. The commit that ships a lot moves its row to Shipped with the checks that actually guard it.
- The pre-push hook runs treefmt, `nix flake check --no-build` and actionlint in seconds; builds and boot tests are left to CI. Never bypass it with `--no-verify`.
- Stage files one by one. Never commit or push without the maintainer's explicit go: show the staged diff and wait.

## Safety

Everything is developed and tested in VMs. Never run disko, `nixos-install`, `nixos-rebuild switch`, `bootctl`, `sbctl` or any partitioning command against a physical disk or the host machine without an explicit request naming the target.

## Done means

1. `nix fmt` leaves nothing to change and `nix flake check -L` ends with `all checks passed!`
2. `nix run nixpkgs#actionlint` is clean when workflows changed
3. A change with an observable effect is shown running: VM boot, `closure-diff`, command output
4. README and `docs/` still match the code
