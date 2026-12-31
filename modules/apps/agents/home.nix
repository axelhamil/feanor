{
  lib,
  config,
  osConfig,
  ...
}:

let
  chosen = lib.attrValues (lib.getAttrs osConfig.agents.installed (import ./_catalogue.nix));

  stateVariables = lib.mergeAttrsList (map (entry: entry.stateVariables or { }) chosen);
in
{
  xdg.terminal-exec.enable = lib.mkIf (chosen != [ ]) (lib.mkDefault true);

  home.persistence."/persist".directories = lib.unique (lib.concatMap (entry: entry.state) chosen);

  home.sessionVariables = lib.mkIf osConfig.impermanence.wipeHome (
    lib.mapAttrs (_: directory: "${config.home.homeDirectory}/${directory}") stateVariables
  );
}
