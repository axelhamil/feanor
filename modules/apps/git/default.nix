{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  imports = [ ./check.nix ];

  apps.git.homeManager.programs.git = mkDefaults {

    enable = true;
    settings = {
      init.defaultBranch = "main";
      column.ui = "auto";
      branch.sort = "-committerdate";
      tag.sort = "version:refname";
      fetch.prune = true;
      push = {
        autoSetupRemote = true;
        followTags = true;
      };
      diff = {
        algorithm = "histogram";
        colorMoved = "plain";
      };
      commit.verbose = true;
      merge.conflictStyle = "zdiff3";
      rebase = {
        autoSquash = true;
        autoStash = true;
        updateRefs = true;
      };
      rerere.enabled = true;
      help.autocorrect = "prompt";
    };
  };
}
