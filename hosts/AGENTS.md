# AGENTS.md

One folder per machine, named by its line in `default.nix`: that name is the host name.

- **A host is a plain NixOS module** built by `mkHost` (`lib/hosts.nix`): `feanor.base`, the host name, the host. It takes `inputs`, `self` and `feanor`, imports what it uses and sets NixOS options. No resolver, no field of ours between the file and the system: a new need is a NixOS option of the module that owns it, never a new layer.
- **Only a host sets `nixpkgs.hostPlatform`**, never a module or a person. **No example names a device**: the disk is chosen at install, the system mounts by partlabel.
- What differs for a person on one machine is an option in that host.

## The examples (upstream only, a fork has none after `init`)

- They are commented for a forker, with one line per shipped profile, feature, hardware module and app, enabled or commented out.
- **A change that adds or renames one of those updates all three hosts in the same commit**, as `feanor.<namespace>.<name> # what it gives`. A commented line never changes what the host builds. The `example-hosts` check names a missing line.
- **`feanor init` rewrites them by line** (`crates/feanor-init/src/domain/render.rs`): the `  <name> = ./<name>;` lines of the index, and in a host `nixpkgs.hostPlatform`, `time.timeZone`, `i18n.defaultLocale`, `services.xserver.xkb.layout`, `console.keyMap`, `update.flake`, `# update.signers` and `feanor.features.auto-upgrade #`. Keep each on one line with its indentation. The `init` check runs it on copies of the flake (`tooling/init/_call-fork.nix`, locked inputs, no fetch) and evaluates every remaining host's `toplevel.drvPath`.
