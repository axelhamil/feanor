# One person, one file: a plain NixOS module with their account and what follows them on every
# machine. A host gives them an account by importing `forge.users.alice`, whose name is its line
# in modules/users/default.nix.
{ forge, pkgs, ... }:

{
  # The system part of the apps below that have one.
  imports = [
    forge.apps.zsh.system # zsh, allowed as a login shell
  ];

  users.users.alice = {
    isNormalUser = true;

    # Full name, shown by the greeter.
    description = "Alice Example";

    # Groups on every machine: "wheel" may run sudo.
    extraGroups = [ "wheel" ];

    # Login shell; bash without this line.
    shell = pkgs.zsh;

    # Public SSH keys allowed to log in as alice, on every machine that imports this person.
    openssh.authorizedKeys.keys = [ ]; # such as "ssh-ed25519 AAAA... alice@laptop"

    # Security keys that log alice in and run sudo without a password on hosts with `fido2`,
    # one line of `pamu2fcfg -n -o pam://nixos-forge -i pam://nixos-forge` each (docs/how-to/fido2.md).
    # u2fKeys = [ ":owBYz...,pSJ7...,es256,+presence" ];
  };

  # Own home-manager config, on every machine (https://home-manager-options.extranix.com).
  home-manager.users.alice = {
    # Apps with their config, modules/apps/<name>. Each app stands alone and brings no other.
    imports = [
      forge.apps.zsh.home # zsh with suggestions, syntax highlighting and a shared history (docs/reference/apps.md)
      forge.apps.starship.home # the starship prompt in plain-text symbols (docs/reference/apps.md)
      forge.apps.git.home # git with the settings git's own developers use (docs/reference/apps.md)
      forge.apps.delta.home # delta, a pager for git diffs and blame (docs/reference/apps.md)
      forge.apps.neovim.home # neovim as $EDITOR, with the compiler, tree-sitter, ripgrep and fd most configs expect (docs/reference/apps.md)
      forge.apps.fzf.home # fuzzy finder on Ctrl+T, Ctrl+R, Alt+C, listed by fd so .gitignore is respected (docs/reference/apps.md)
      forge.apps.zoxide.home # `z` jumps to a directory you visited (docs/reference/apps.md)
      forge.apps.eza.home # file listings with git status, as ll, la, lt (docs/reference/apps.md)
      forge.apps.bat.home # bat, a `cat` with syntax highlighting (docs/reference/apps.md)
      forge.apps.btop.home # a resource monitor (docs/reference/apps.md)
      # forge.apps.stow.home # links your dotfiles repository, ~/dotfiles by default, into your home at each switch (docs/reference/apps.md)
    ];

    # Any other nixpkgs package.
    home.packages = [
      pkgs.ripgrep # `rg`, a fast grep
      pkgs.fd # a fast find
      pkgs.jq # a JSON processor
    ];

    # Author of the git commits; without an email, git asks for one.
    programs.git.settings.user = {
      name = "Alice Example";
      email = "alice@example.org";
    };
  };
}
