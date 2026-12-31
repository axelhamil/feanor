# One person, one file. A host gives them an account by importing `feanor.users.alice`.
{ feanor, pkgs, ... }:

{
  imports = [ feanor.apps.zsh.system ];

  users.users.alice = {
    isNormalUser = true;
    description = "Alice Example";
    extraGroups = [ "wheel" ];
    shell = pkgs.zsh;
    openssh.authorizedKeys.keys = [ ]; # such as "ssh-ed25519 AAAA... alice@laptop"
  };

  home-manager.users.alice = {
    imports = [
      feanor.apps.zsh.home # zsh with suggestions
      feanor.apps.git.home # git
    ];

    programs.git.settings.user = {
      name = "Alice Example";
      email = "alice@example.org";
    };
  };
}
