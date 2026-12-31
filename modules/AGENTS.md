# AGENTS.md

What a machine can run. `default.nix` is the index: names and paths, sorted, except `base`, whose order decides how lists set by several tools merge. `checks.nix` lists the `*check.nix` files, the only flake-parts modules here.

- **A module is plain**: a NixOS or home-manager module with nothing around it. It takes `inputs` and `self` as arguments (`moduleArgs` of `lib/`), never `feanor` (its test fails if it does) nor the flake-parts `config`. Its `default.nix` imports its own parts (`disk/rollback.nix`). An app has no `default.nix`: `system.nix` is its NixOS part, `home.nix` its home-manager part, each optional.
- **No app imports another app or a feature.** An app keeps only what it cannot start without; every choice (terminal, launcher, bar, prompt, editor...) is an app or feature the host or person imports. An app fits its neighbours by reading their home-manager options. Tools with nothing to configure are nixpkgs packages, not apps.
- **Shipped modules stay generic**: no user name, host name, path or personal value. Those belong in `hosts/` and `users/`, or behind an option with a neutral default.
- **An option of ours has a description**, and a `defaultText` when its default reads `config`: a new option enters `docs/reference/options.md` by itself (`tooling/options-doc/`), and the `options-doc` check names one without a description and fails on a stale page.
- App values go through `mkDefaults`; lists meant to be extended stay plain. A package of the flake is `self.packages.${pkgs.stdenv.hostPlatform.system}.<name>`.
- **Unfree packages go through `nixpkgs.config.allowUnfreePackages`**: a module adds its `lib.getName`; never `allowUnfree = true`.

## State

- **`/` is wiped at every boot.** State outside `/nix`, `/home`, `/persist` and `/.snapshots` goes in `environment.persistence."/persist"`, declared by the module that owns it, never in a central list; state meant to vanish in `doctor.ephemeralPaths`.
- **Home state** goes through `home.persistence."/persist".directories` (relative to the home, `relativeToHome`), or `persistInEveryHome` from a NixOS module; it only applies on hosts with `wipe-home`.
- **State read during activation lives under `config.impermanence.persistPrefix`.** Activation scripts (sops-nix) run before the bind mounts exist, as `ssh` and `secrets` show.

## Disk and boot

- **No key file next to `tpm2-device`**: systemd-cryptsetup then reads it as a TPM token. Tests type the passphrase on the console (`features/disk/unlock-disk.py`).
- **The volume key of an open LUKS2 device is not readable** through dm-crypt. `feanor enroll tpm2` uses the `user` copy the initrd links with `link-volume-key=` (`%user:<name>`); the initrd drops it once a token exists, else after 300 s.
- **nixos-raspberrypi's kernels are rebuilt from our `pkgs`** (`mkOverride 900`): its cache has no hit.
