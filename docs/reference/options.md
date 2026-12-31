# Options

Every option this flake adds, next to [those of NixOS](https://search.nixos.org/options) and [home-manager](https://home-manager-options.extranix.com). Set one in a host, `hosts/<host>/default.nix`. One marked home-manager goes in `home-manager.users.<you>`, in your person's file.

An option exists once the module that declares it is imported; every host imports those of `modules/base`.

Generated from the modules by `nix run .#options-doc`: do not edit by hand.

## `agents.*`

### `agents.default`

Agent that `feanor agent`, the application menu and Super+A on Hyprland open.

- Type: `null or one of "amp", "antigravity-cli", "claude-code", "cline", "codex", "copilot-cli", "crush", "cursor-cli", "droid", "forgecode", "gemini-cli", "goose-cli", "grok", "hermes-agent", "kilocode-cli", "kimi-code", "mistral-vibe", "opencode", "pi", "qwen-code"`
- Default: `the first of agents.installed`
- Example: `"opencode"`
- Declared in [`modules/apps/agents/system.nix`](../../modules/apps/agents/system.nix)

### `agents.installed`

AI coding agents this machine installs, by their name in the catalogue (docs/reference/agents.md). `feanor agent <name>` opens one in the repository of `update.flake`. The first one makes the machine trust the binary cache of Numtide, which builds them all but `cursor-cli`.

- Type: `list of (one of "amp", "antigravity-cli", "claude-code", "cline", "codex", "copilot-cli", "crush", "cursor-cli", "droid", "forgecode", "gemini-cli", "goose-cli", "grok", "hermes-agent", "kilocode-cli", "kimi-code", "mistral-vibe", "opencode", "pi", "qwen-code")`
- Default: `[ ]`
- Example:

  ```nix
  [
    "opencode"
    "claude-code"
  ]
  ```

- Declared in [`modules/apps/agents/system.nix`](../../modules/apps/agents/system.nix)

## `autoUpgrade.*`

### `autoUpgrade.allowLocalBuild`

Whether `auto-upgrade` may build what the binary cache lacks on the machine itself; when false it waits for the cache.

- Type: `boolean`
- Default: `true`
- Declared in [`modules/base/update`](../../modules/base/update)

### `autoUpgrade.operation`

How `auto-upgrade` applies a new version: `boot` makes it the default for the next boot, `switch` also starts it now.

- Type: `one of "boot", "switch"`
- Default: `"boot"`
- Declared in [`modules/base/update`](../../modules/base/update)

## `disk.*`

### `disk.device`

Whole disk that disko wipes and formats at install. The installed system mounts its partitions by label, so this only matters to the install; the installer ISO and `disko-install --disk main` set it there. The default can never exist, so a forgotten device erases nothing.

- Type: `string`
- Default: `"/dev/null/no-disk-chosen"`
- Example: `"/dev/disk/by-id/nvme-Samsung_SSD_990_PRO_2TB_S7DNNJ0X123456A"`
- Declared in [`modules/features/disk`](../../modules/features/disk)

### `disk.passphraseFile`

File disko reads the LUKS passphrase from at install, without a trailing newline.

- Type: `string`, read-only
- Default: `"/tmp/secret.key"`
- Declared in [`modules/features/disk`](../../modules/features/disk)

### `disk.testInstaller`

Whether CI also runs `<host>-installer`: it boots the installer ISO of this host, installs on a blank disk and boots the result. Each one builds a whole ISO, so keep it to a light host.

- Type: `boolean`
- Default: `false`
- Declared in [`modules/features/disk`](../../modules/features/disk)

### `disk.unlockPrompt`

Console text a test waits for before it types the LUKS passphrase of the installed disk.

- Type: `string`, read-only
- Default: `Please enter passphrase for disk` with Plymouth, else `password query on /dev/tty1`
- Declared in [`modules/features/disk`](../../modules/features/disk)

### `disk.unlockTestScript`

Python defining `unlock_disk(machine)` and `test_passphrase` for a test that boots the installed disk and types the passphrase at the prompt this host shows.

- Type: `strings concatenated with "\n"`, read-only
- Default: `unlock-disk.py`, after a line setting `unlock_prompt` to `disk.unlockPrompt`
- Declared in [`modules/features/disk`](../../modules/features/disk)

## `doctor.*`

### `doctor.ephemeralPaths`

Paths on / whose loss at boot is expected: `feanor doctor` leaves what they hold out of the files lost at the next boot. Modules add to the list.

- Type: `list of string`
- Default: `[ ]`
- Example:

  ```nix
  [
    "/root/.cache"
  ]
  ```

- Declared in [`modules/base/doctor`](../../modules/base/doctor)

## `dualBoot.*`

### `dualBoot.windowsMount`

Where `dualBoot.windowsPartition` is mounted.

- Type: `string`
- Default: `"/mnt/windows"`
- Declared in [`modules/features/dual-boot`](../../modules/features/dual-boot)

### `dualBoot.windowsPartition`

Windows partition (`C:`) to mount read-only at `dualBoot.windowsMount` when first read, by label or UUID (`lsblk -o NAME,LABEL,UUID`). Null mounts nothing: the file manager still mounts it on click, read-only too.

- Type: `null or string`
- Default: `null`
- Example: `"/dev/disk/by-uuid/0123456789ABCDEF"`
- Declared in [`modules/features/dual-boot`](../../modules/features/dual-boot)

## `feanor.*`

### `feanor.commands`

Packages whose `bin/feanor-<name>` programs run as `feanor <name>`, found through `FEANOR_COMMANDS_PATH` before `PATH`, without rebuilding feanor. Each one follows the contract of docs/reference/feanor.md.

- Type: `list of package`
- Default: `[ ]`
- Example: `[ pkgs.feanor-backup ]`
- Declared in [`modules/base/feanor`](../../modules/base/feanor)

## `fido2.*`

### `fido2.u2fKeys`

Security keys that log each user in and run `sudo` without a password, as printed by `pamu2fcfg -n -o pam://feanor -i pam://feanor`. Filled from the `users.users.<name>.u2fKeys` of each account.

- Type: `attribute set of list of string matching the pattern :?[^:\n]+`
- Default: `{ }`
- Example:

  ```nix
  {
    "<user>" = [
      ":owBYz...,pSJ7...,es256,+presence"
    ];
  }
  ```

- Declared in [`modules/features/fido2`](../../modules/features/fido2)

### `fido2.unlockLuks`

Unlock every LUKS volume of `boot.initrd.luks.devices` with a security key enrolled by `feanor enroll fido2`. Set it only once every such volume has a key enrolled: systemd-cryptsetup stops the boot on a volume without one.

- Type: `boolean`
- Default: `false`
- Declared in [`modules/features/fido2`](../../modules/features/fido2)

## `greetd.*`

### `greetd.command`

Session the greeter starts when the user picked none and none is remembered.

- Type: `null or string`
- Default: `null`
- Declared in [`modules/features/greetd`](../../modules/features/greetd)

## `hibernate.*`

### `hibernate.delay`

Time `suspend-then-hibernate` (lid closed) stays suspended before it hibernates (`HibernateDelaySec`).

- Type: `string`
- Default: `"2h"`
- Example: `"45min"`
- Declared in [`modules/features/hibernate`](../../modules/features/hibernate)

### `hibernate.swapSize`

Size of the swap file that holds the hibernation image, created by disko at install only. Match the RAM of the machine so a full memory still fits.

- Type: `string matching the pattern [0-9]+[KMGT]`
- Default: `"16G"`
- Example: `"32G"`
- Declared in [`modules/features/hibernate`](../../modules/features/hibernate)

## `impermanence.*`

### `impermanence.persistPrefix`

Prefix for state read before the impermanence bind mounts exist (activation scripts) or kept outside them: `/persist` when persistence is on, empty otherwise.

- Type: `string`, read-only
- Default: `lib.optionalString config.environment.persistence."/persist".enable "/persist"`
- Declared in [`modules/base/impermanence`](../../modules/base/impermanence)

### `impermanence.wipeHome`

Whether /home starts empty at every boot. Set by importing `wipe-home`.

- Type: `boolean`
- Default: `false`
- Declared in [`modules/base/impermanence`](../../modules/base/impermanence)

## `update.*`

### `update.flake`

Where the machine updates from: a git checkout on the machine, which `feanor update` pulls then switches to, or a flake reference such as `github:<owner>/<repo>`. The `auto-upgrade` feature pulls the `deploy/<host>` branch of that fork (of the checkout's `origin` remote, whose URL follows the rule of `update.mirrors`). A checkout is kept across boots on a wiped `/`, and in a wiped home.

- Type: `null or string`
- Default: `null`
- Example: `"/home/<user>/nixos"`
- Declared in [`modules/base/update`](../../modules/base/update)

### `update.mirrors`

Extra git URLs of the fork, tried in order when the first one is unreachable: `https://`, `ssh://`, an scp-like `user@host:path`, `file://` or an absolute path. Any other URL is refused, such as `http://` and `git://`, which are not encrypted. `auto-upgrade` runs as root, so an ssh mirror needs a root SSH key that survives a reboot and the mirror's host in `programs.ssh.knownHosts`, and warns otherwise.

- Type: `list of string`
- Default: `[ ]`
- Example:

  ```nix
  [
    "https://codeberg.org/<owner>/<repo>.git"
  ]
  ```

- Declared in [`modules/base/update`](../../modules/base/update)

### `update.signers`

SSH public keys that sign the deploy commits CI promotes (the secret `DEPLOY_SIGNING_KEY`, which `nix run .#init` generates). When set, `auto-upgrade` applies a `deploy/<host>` commit only when it carries a valid signature from one of them, and skips a source that serves anything else. Empty, it trusts whatever its sources serve, and `feanor doctor` warns.

- Type: `list of SSH public key (an ssh-*, ecdsa-* or sk-* type, the base64 key, an optional comment)`
- Default: `[ ]`
- Example:

  ```nix
  [
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIExampleKeyOfTheDeploySecret deploy"
  ]
  ```

- Declared in [`modules/base/update`](../../modules/base/update)

## `users.*`

### `users.users.<name>.u2fKeys`

Security keys that log the user in and run `sudo` without a password on a host with the `fido2` feature, one line of `pamu2fcfg -n -o pam://feanor -i pam://feanor` each. Without a key plugged in, the password still works.

- Type: `list of string matching the pattern :?[^:\n]+`
- Default: `[ ]`
- Example:

  ```nix
  [
    ":owBYz...,pSJ7...,es256,+presence"
  ]
  ```

- Declared in [`modules/base/accounts`](../../modules/base/accounts)

## `stow.*`, home-manager

### `stow.directory`

Path to your dotfiles clone: a mirror of your home, or one directory per stow package.

- Type: `string`
- Default: `"${config.home.homeDirectory}/dotfiles"`
- Declared in [`modules/apps/stow/home.nix`](../../modules/apps/stow/home.nix)

### `stow.dotfiles`

Pass --dotfiles, so a dot- prefix in your repository becomes a dot.

- Type: `boolean`
- Default: `false`
- Declared in [`modules/apps/stow/home.nix`](../../modules/apps/stow/home.nix)

### `stow.packages`

Stow packages to link; empty links the mirror of your home, or else every top-level directory.

- Type: `list of string`
- Default: `[ ]`
- Declared in [`modules/apps/stow/home.nix`](../../modules/apps/stow/home.nix)
