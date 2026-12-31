# AGENTS.md

Plain Nix functions, one file per topic, indexed in `default.nix`; never flake-parts modules.

- A file that uses one imports it by path: `inherit (import ../../../lib { inherit lib; }) mkDefaults;`. Never pass a function around as an option or a module argument.
- `lib/` reads `lib` alone. What needs the flake takes it as a value: `mkHost inputs feanor <name> <host>`.
- **`feanor` is the index as modules** (`feanor-modules.nix`): `feanor.{base,profiles,features,hardware,apps,users}.<name>`, each with a `key` (imported once however many times it is named) and a `_class` (a home-manager module in `system.nix` throws). `feanor.apps.<name>` serves a host, `.system` and `.home` a person. Only hosts, people and checks receive it.

## `testing/`: what only tests use

- It also takes `inputs` and `feanor` (both flake-parts arguments); pass only those the helper needs, a missing one names itself.
- Module tests use `<namespace>Check` or `vmCheck` (`x86_64-linux` only; `appCheck` uses a `tester` user). A test system comes from `hostMachine` or `layerMachine`, never a hand-built `nixosSystem` (only `other-flake`, which stands for a flake without `lib/`). They pin `configurationRevision` with `testRevision` and the state version with `testStateVersion`, and run with `node.pkgsReadOnly = false` when host `nixpkgs.*` settings must apply.
- **A disko install test goes through `diskTest <seconds> <system>`**, which gives its script the machine launchers, those of Secure Boot when the system has it. The `disko.tests` script of a module only calls them.
- **Time budgets.** Every VM test is bounded by its `globalTimeout`, about 3 times its longest green run in CI (`vmCheck` and its wrappers, a direct `runNixOSTest`, `diskTest`); the derivation and job limits sit above it. A wait that can hang on something outside the test script (console text, a password prompt, the firmware, a long `nix copy` or install) gets an explicit `timeout=` below that budget; no test waits for a fixed delay.
- **VM launchers.** No test machine has a network card (`-nic none` through `machine_command`). A test that starts its own machine uses `create_uefi_machine` or `create_secure_machine`; any other `create_*machine` call must pass `start_command=machine_command(...)`, and no other hand-built QEMU command is allowed (only NixOS run scripts, listed in `tooling/ci/vm-launchers-check.nix`). The `vm-launchers` check names each offender. Details: `docs/reference/ci.md#test-machines`.

### Pitfalls already hit

- **`home-manager-<user>` fails inside `<name>-disk`** (store shared over 9p); `<name>-boots` covers it.
- **Wait for the password agent, not its unit**: `password query on /dev/tty1` (Plymouth: `Please enter passphrase for disk`); earlier keys are lost.
- **No `bootindex` on test disks**: `disks()` sets none, since OVMF then rewrites its boot order and deletes entries of devices without one; only the installer test passes `disk_drive(..., boot_first=True)`.
- **A TPM test machine needs a network backend**: without the `-netdev user` of `create_secure_machine`, OVMF stalls and a TPM2 token enrolled on that boot never unlocks the next.
- **Hyprland needs a DRM device in the VM**: `-vga none -device virtio-gpu-pci`.
