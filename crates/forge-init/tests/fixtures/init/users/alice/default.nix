# One person, one file. A host gives them an account by importing `forge.users.alice`.
{ forge, pkgs, ... }:

{
  imports = [ forge.apps.zsh.system ];

  users.users.alice = {
    isNormalUser = true;
    description = "Alice Example";
    extraGroups = [ "wheel" ];
    shell = pkgs.zsh;
    openssh.authorizedKeys.keys = [ ]; # such as "ssh-ed25519 AAAA... alice@laptop"
  };

  home-manager.users.alice = {
    imports = [
      forge.apps.zsh.home # zsh with suggestions
      forge.apps.git.home # git
    ];

    programs.git.settings.user = {
      name = "Alice Example";
      email = "alice@example.org";
    };
  };
}
