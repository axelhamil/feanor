# AGENTS.md

**This file is the source of truth for agent instructions.** Claude Code (2.1.277 and later), Cursor, Codex and other AGENTS.md tools read it. Each root folder has its own, with the rules of that folder; a tool that opens a file there loads it (Claude Code when it reads the file), and you read it yourself before touching the folder otherwise. A rule lives in one of them only. Never add a `CLAUDE.md`, which would hide them from Claude Code. Step-by-step recipes (add an app, feature, hardware module, profile, host, person, helper, CI script or input) live in the `extend-flake` skill, `.agents/skills/extend-flake/SKILL.md`, linked from `.claude/skills/<name>` since Claude Code reads skills there only.

## What this is

Fëanor is not a distro: it is the forge where you build your own NixOS distro. Forks rename the example user and host, then grow their own system; CI, its headline strength, tests every machine (build, VM boot, install on a blank disk). The original repository, seen from a fork, is upstream. Desktops and Raspberry Pi hosts are both in scope. User-facing behavior is in `README.md` and `docs/`; this file holds the rules an agent needs to change the code safely.

**On a machine of your user**, when `/etc/feanor/agents/instructions.md` exists and is not already in your system prompt, read it first: it says how to change that machine and when to stop and ask.

## The forge rule

**Fëanor ships mechanisms, forks choose policy.** Before adding or changing any setting, ask whether two forks could choose differently without either being wrong. If not, it is a mechanism and belongs to the feanor (the checks of every host, impermanence, `feanor doctor`, `feanor update`). If so, it is policy: a named profile, app or feature a host imports, or at most a `mkDefault` a fork overrides without `mkForce`. `base` is imposed on every fork, so it holds mechanisms only. A fork that ran `nix run .#init` is a distro and sets whatever policy it wants.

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
| Check the docs (links, anchors, index, names a fork lacks, a section per module) | `nix run .#feanor -- check-docs` |
| Lint and test Rust, from `nix develop` in `crates/` (`INSTA_UPDATE=always` rewrites snapshots: review the `.snap` diff) | `cargo clippy --all-targets && cargo nextest run` |
| Package diff against a revision | `nix run .#closure-diff -- <rev>` |
| Compare every host derivation with a revision, as strict as a `refactor` PR (`Drv-change: <reason>` trailer to declare a change) | `nix run .#drv-unchanged -- <rev>` |
| Show what upstream changed and prepare its merge in a fork | `nix run .#upstream` |
| Evaluate an `aarch64-linux` check | `nix eval --raw .#checks.aarch64-linux.<name>.drvPath` |
| Lint workflows | `nix run nixpkgs#actionlint` |

A flake only sees files tracked by git: `git add` new files (staging is enough) before any `nix` command, or they are silently missing.

## Architecture

| Root | Role | Rules |
|---|---|---|
| `hosts/` | one folder per machine | `hosts/AGENTS.md` |
| `users/` | one folder per person | `users/AGENTS.md` |
| `modules/` | what a machine can run: `base/`, `profiles/`, `features/`, `hardware/`, `apps/` | `modules/AGENTS.md` |
| `lib/` | plain functions: `mkHost`, `feanor`, persistence, and `lib/testing/` for the tests | `lib/AGENTS.md` |
| `tooling/` | flake-parts modules: checks, CI, installer, `init`, options page, dev shell; its rules cover `.github/workflows/` | `tooling/AGENTS.md` |
| `crates/` | the `feanor` command and the CI programs, in Rust | `crates/AGENTS.md` |

- **Imports go one way**, held by the `boundaries` check: a module imports its own folder and `lib/`, a profile also another profile; only a test imports `lib/testing`; `lib/` imports itself; `hosts/` and `users/` import nothing of `tooling/`. A new exception goes by name in `tooling/eval-checks/boundaries-check.nix`, its reason in `docs/explanation/architecture.md`.
- **Everything is imported by hand**, held by the `imports` check: a module by `modules/default.nix`, its test by `modules/checks.nix`, any other file by the `default.nix` of its folder. A file starting with `_` is a value its neighbour imports. One folder per tool, never a loose `.nix` file beside an index.
- `hosts/` and `users/` belong to the fork; upstream keeps them minimal. Details: `docs/explanation/architecture.md`.

## Pitfalls already hit

- **`nix flake check` builds the boot test**; a passing `nix eval` does not mean the system boots.
- **`nix flake check` only evaluates the current system.** Evaluate `aarch64-linux` checks with `nix eval` and let CI build them.
- `warning: unknown flake output 'modules'` is expected and harmless.
- **`let` shadows `with`.** In `with feanor.profiles; [ desktop ]`, a `let desktop = ...` in scope silently wins. Never bind a name that matches a module name.

## Work tracking

Upstream only; a fork works as it likes. The issue history is the project journal, and an untriaged issue tells nothing in it.

1. Before a change, find or open its issue and triage it: one type label (`bug`, `enhancement`, `documentation`, `maintenance`), `accepted`, an assignee.
2. Open the PR with `Closes #N` in its body, a type label and an assignee. Hotfixes into `main` too.

`linked-issue` (`PR policy`) enforces it on everyone, agents and other bots included. Exempt: PRs opened by the release App and Dependabot, listed in `crates/feanor-ci/src/pr_policy/rule.rs`. The policy reads `Closes #N` in the body and `triage` closes the issue on the merge, because GitHub ignores that keyword on a PR into `develop`, which is not the default branch. Never switch it to `pull_request_target`: GitHub blocks that event in public repositories. Details: `docs/maintenance/ci.md#triaged-issues-and-prs`.

## Conventions

- **No comments** in `.nix`, `.sh` and `.rs` files: names carry the intent. Tool directives stay, and the examples of `hosts/` and `users/` are commented for a forker.
- Code, docs, commits and README in English. No em dash or en dash anywhere.
- Conventional Commits (`feat`, `fix`, `refactor`, `docs`, `chore`, `ci`), subject describing the observable effect, lowercase, no trailing period, at most 72 characters; prose body explaining why when not trivial.
- release-please opens the release PR on `develop`, and one on `main` for a hotfix: never set a version, edit `.release-please-manifest.json`, `version.txt` or `CHANGELOG.md`, or create a tag by hand. The project stays in `0.x`, every release a normal GitHub release and never a pre-release, until the maintainer decides on `1.0.0`.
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
