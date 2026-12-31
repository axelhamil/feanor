# AGENTS.md

One folder per person, named by its line in `default.nix`: that name is the login.

- **A person is defined once**: account and home-manager config, with `feanor.apps.<name>.system` and `.home`. What differs on one machine is an option in that host.
- `modules/base/accounts` completes every normal user (password file, `networkmanager`, VM password, `u2fKeys`): do not repeat it here.
- `alice`, upstream's example, is commented for a forker. `feanor init` rewrites by line the index, `description`, `name`, `email`, and `alice` everywhere: keep each on one line with its indentation (`hosts/AGENTS.md` says how it is checked).
