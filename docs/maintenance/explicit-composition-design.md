# Design: explicit composition

Status: shipped, 2026-12-22. It replaced the dendritic layout and the host registry with plain NixOS modules that a host imports. Machines did not change: every lot proved it. The text below is the design as it was written; [architecture.md](../explanation/architecture.md) describes the result, which departs from it here:

- The host name comes from the line of the host in `hosts/default.nix`, not from `networking.hostName` in its file, and `flake.nix` maps that index instead of naming each host.
- The system part of an app is `system.nix`, as `forge.apps.<name>.system`, not `nixos.nix`.
- The update options kept their name, `update.*`, and `apps-once` stayed: it proves an app counts once.
- `tooling/host-checks/` holds the host checks, so it is not confused with `hosts/`.
- Lots 5 and 6 shipped as one PR, since `forge init` could not write the old format on the new one.
- The hotfix lane and the triage lots shipped between lots 3 and 4, not after this series.

## Why

The maintainer cannot tell where a machine enters the flake or how it is assembled. Two facts cause it:

- **No visible entry point.** `flake.nix` hands `modules/` to import-tree; every file publishes into a shared flake-parts config (`features.docker = ...`, the global helpers option, generated checks). Nothing in a file says what it reads or who uses it. A public critique of the dendritic pattern says the same: dependents are found by grep ([Discourse, 2026-10-10](https://discourse.nixos.org/t/notes-from-a-multi-host-config-what-should-the-nix-language-be-able-to-check/80507)).
- **Names as strings, resolved by a home-made registry.** A host lists `features = [ "docker" ]`; about 690 lines (`_fields`, `_resolve`, `_account`, `options`, `namespaces`, `users`) turn names into modules, evaluate it a second time out of the flake for `wrong-namespace`, compute unfree names, split home-manager parts and build accounts. This is a framework on top of the module system, which already composes modules.

The target is the architecture of the maintainer's TypeScript monorepos: three roots with one role each, dependencies pointing inward, the deployable only composing, and boundaries held by a check.

## Goals

- A host file is a plain NixOS module whose `imports` list names every module it uses. Ctrl+click on an import opens the module.
- One explicit composition root: `flake.nix` lists the hosts and the module indexes; no directory scan.
- Three roots, readable from the path:
  - `hosts/` and `users/`: what deploys, owned by the fork. They only compose and set values.
  - `modules/`: the forge's behavior, one plain module per folder (`features/`, `apps/`, `hardware/`, `profiles/`, `base/`), each with its own checks.
  - `lib/`: the technical kit (`mkHost`, persistence helpers, test machines). No NixOS policy.
- Dependencies point inward: `hosts` and `users` import `modules` and `lib`; `modules` import `lib` only; `lib` imports nothing of the flake. A module never imports another module (unchanged rule: no app imports another app or a feature). Held by a `boundaries` check.
- Every machine keeps exactly its current system: the toplevel derivation of each example host is unchanged by every lot, unless the lot says otherwise and shows the closure diff.
- One `AGENTS.md` per root with rules of its own; the root `AGENTS.md` keeps only what is transverse.

## Non-goals

- No change to what a machine does: no feature added, removed or retuned.
- No change to the Rust crates beyond what the new host format forces (`forge init`, `check-docs`, `examples-check` reading example hosts).
- No change to the CI workflows, the release flow or the deploy refs.
- Not a rewrite: the module bodies move, they are not rewritten.

## Anti-goals

- Replacing the registry with another home-made framework (option toggles `forge.docker.enable`, a smarter `mkHost` that resolves names). `mkHost` stays small enough to read in one screen.
- A host that cannot be understood without reading `lib/`.
- A lot that leaves CI red or changes a machine silently.

## Approaches considered

1. **Progressive migration, lot by lot (chosen).** Each lot builds, boots and keeps every host derivation identical. Slower, but the guarantees already proven (rollback, dual boot, Secure Boot, TPM2, install tests) never lapse, and the repo's own rule "each lot builds and boots before the next starts" holds.
2. **Rewrite on a branch.** Faster to reach the shape, but CI stays red for long and the VM tests are reconnected last, where regressions hide.
3. **Restart from a minimal starter.** Lightest to maintain, but throws away working mechanisms (validated upgrades, signed deploys, installer, doctor).

Chosen by the maintainer's delegation: approach 1.

Also considered for the host format:
- **Names resolved by the registry (today).** Clear errors, but needs the registry: rejected, it is the complexity to remove.
- **`enable` options per module.** Lets a module be imported everywhere and toggled, but every module grows an option and a `mkIf`, and the host still does not show where the code lives: rejected.
- **Import to enable (chosen).** The module system's own mechanism; Nix reports an unknown attribute itself. The dendritic README states the same principle: importing a module should enable the feature.

## Target shape

```
flake.nix            inputs, then the explicit composition root
hosts/<host>/        default.nix (a NixOS module), optional test.py, facter.json
users/<person>/      default.nix (a NixOS module: account plus home-manager imports)
modules/
  base/              imposed on every host by mkHost (mechanisms only)
  profiles/<name>/
  features/<name>/   default.nix, check.nix, its scripts
  hardware/<name>/
  apps/<name>/       nixos.nix and/or home.nix, check.nix
  default.nix        the index: every module by name, listed by hand
lib/                 mkHost, persistence helpers, test machines and checks
tooling/             ci, installer, init, options doc, docs check, devshell, formatter
crates/              unchanged
```

A host, read top to bottom:

```nix
{ forge, ... }:
{
  imports = [
    forge.profiles.desktop
    forge.features.disk # LUKS and btrfs, / wiped at every boot
    # forge.features.fido2 # a security key logs in and runs sudo
    forge.hardware.nvidia
    forge.apps.hyprland
    forge.users.alice
  ];

  networking.hostName = "example";
  nixpkgs.hostPlatform = "x86_64-linux";
  system.stateVersion = "26.05";
  time.timeZone = "Europe/Paris";
  forge.update.flake = "github:owner/repo";
}
```

`flake.nix` composes explicitly:

```nix
nixosConfigurations = {
  example = mkHost ./hosts/example;
  example-server = mkHost ./hosts/example-server;
  example-pi = mkHost ./hosts/example-pi;
};
```

`mkHost` calls `nixosSystem` with `base`, the home-manager wiring and `specialArgs.forge` (the index of `modules/` and `users/`), and nothing else. Host checks (`<host>-toplevel`, `-boots`, `-disk`, `-installer`, `-sd-image`) are derived from `nixosConfigurations`, a flake output, not from a directory scan.

## What replaces each registry duty

| Registry duty today | After |
|---|---|
| `features`, `hardware`, `profile` names | imports of `forge.features.*`, `forge.hardware.*`, `forge.profiles.*` |
| `hardware` fallback to nixos-hardware by name | import of `inputs.nixos-hardware.nixosModules.<name>` (passed as `specialArgs`) |
| `apps` fallback to `pkgs.<name>` | `environment.systemPackages` or `home.packages` in the host or person |
| unfree packages by name | each module and host adds its own `allowUnfreePackages` entry (steam and nvidia already do) |
| app split into NixOS and home-manager parts | an app exports `nixos` (system part, adds its home part to `home-manager.sharedModules`) and `home` (for a person's own imports) |
| `system`, `stateVersion`, `timeZone`, `locale`, `keyboard` | plain NixOS options in the host |
| `facter` | `hardware.facter.reportPath` in the host |
| `flake`, `mirrors`, `signers` | `forge.update.*` options, already defined by `base` |
| `specialisations.<name>` | plain `specialisation.<name>.configuration.imports` |
| `users.<person>` and per-host account fields | `users/<person>` module; per-host fields as plain options in the host (`users.users.<p>.extraGroups`) |
| `testScript` | `hosts/<host>/test.py`, passed to `mkHost` |
| `wrong-namespace`, unknown name errors | removed: Nix reports a missing attribute |
| the global helpers option (29 keys) | `lib/`, imported by path; test helpers in `lib/testing/` |

## Decisions

- **Apps for every user, or for one person.** An app exports three modules: `forge.apps.<name>` (system part plus home part for every user, through `home-manager.sharedModules`), `forge.apps.<name>.system` and `forge.apps.<name>.home`. A host imports the first. A person who wants an app for itself only has its module import `.system` and add `.home` to `home-manager.users.<person>.imports`. Verbose, but every effect is visible in the person's file. App bodies are split into `system.nix` and `home.nix`, not rewritten.
- **Person data as plain options.** `users/<person>/default.nix` sets `users.users.<person>` (description, `openssh.authorizedKeys.keys`, `hashedPasswordFile`, `shell`), the fido2 feature's key option, and `programs.git.settings.user` in its home-manager part. No `forge.users.*` schema. The login shell is set in the person's file, not inferred from an app list.
- **`forge init` is reduced.** It copies an example host and the example person under the names given, rewrites the few plain value lines (host name, platform, time zone, locale, keyboard, full name, email, update flake) and removes the examples. It no longer selects features or apps: the fork reads its host file and comments or uncomments `forge.*` imports. The `init` fixtures and snapshots are regenerated for the new format.
- **Unfree packages.** A shipped module that needs an unfree package declares it, as `steam` and `nvidia` do. A package a host or person adds by hand comes with its own visible `nixpkgs.config.allowUnfreePackages` line.
- **The guardrail.** `drv-unchanged` compares the `toplevel.drvPath` of the three example hosts (specialisations included, since they live in the toplevel) against the `develop` revision the lot starts from, with `configurationRevision` pinned on both sides. A lot that moves a source path whose store path ends up in the system (a `facter.json`, a script) declares it and proves instead that `closure-diff` lists no package change.
- **Registry-based checks.** `registryMachine`, `layerMachine`, `featureCheck`, `appCheck` and the checks built on them are rewritten on plain imports in lots 4 and 5. `wrong-namespace`, `flake-modules` and `apps-once` are deleted (Nix reports a missing attribute; an import by path is deduplicated by the module system). `examples-check` is reduced to "every shipped module has a line, enabled or commented, in an example host".
- **Plain value fields.** `keyboard`, `locale` and `timeZone` move as the exact options `_fields.nix` sets today, every one of them, so the derivations stay identical.

## Migration lots

Each lot is one PR into `develop`, CI green, and its guardrail added to `ROADMAP.md`. The transverse guardrail is a `drv-unchanged` check: the toplevel `drvPath` of every example host equals the base revision's, except where the lot declares a change and shows `closure-diff`.

1. **Guardrail first.** `drv-unchanged` against the base revision of the PR, the `develop` commit the lot starts from, not the `migration-base` input (upstream's `main`). It blocks only `refactor` PRs and reports on the others; a change is declared by a `Drv-change: <reason>` commit trailer. No other change.
2. **Explicit composition root.** import-tree removed; `flake.nix` imports an explicit list of flake-parts files, one index per folder. Derivations unchanged.
3. **Kit out of the global config.** the global helpers option becomes `lib/`, imported by path; test-only helpers move to `lib/testing/`. Derivations unchanged.
4. **Modules as plain modules.** Each feature, app, hardware module and profile becomes a plain NixOS (and home-manager) module, exported through the `modules/default.nix` index; the namespaces read that index, so the registry keeps working on top of it.
5. **Hosts and users as modules.** `mkHost`; the three example hosts and `alice` rewritten as plain modules; host checks derived from `nixosConfigurations`. Derivations unchanged.
6. **Fork tooling on the new format.** `forge init` reduced as decided above; `examples-check` and `check-docs` read `forge.<ns>.<name> # description` lines; the `init` check runs on a fork.
7. **Registry removed.** `modules/flake/hosts` mechanism, namespaces, `wrong-namespace`, `flake-modules` and the second evaluation deleted; `options-doc` documents the forge's own options (`forge.*`, `doctor.*`) instead of registry fields.
8. **Layout and boundaries.** Final move to `hosts/`, `users/`, `modules/`, `lib/`, `tooling/`; the `boundaries` check (no import from `modules/` into `hosts/`, `users/` or `tooling/`; no module importing another module; `lib/` importing no module); one `AGENTS.md` per root; `docs/explanation/architecture.md` rewritten.

In `ROADMAP.md` these lots are 57 (shipped) to 64; the hotfix lane and triage lots follow as 65 and 66.

## Left to the builder

- The exact `specialArgs` name (`forge`) and whether the index is a flake output (`forgeModules`) as well.
- How the `boundaries` check is written (Rust `forge check-boundaries` beside `check-docs`, or a Nix eval check with nix-unit); it must name each offender.
- File moves inside a module folder, as long as one folder stays one module.
