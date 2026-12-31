{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) hostMachine;

  machineOf = hostMachine "hyprland-alone";

  homeOf = machine: machine.home-manager.users.tester;

  bindsOf = machine: builtins.toJSON (homeOf machine).wayland.windowManager.hyprland.settings.bind;

  warningsOf = machine: (homeOf machine).warnings;

  hasTerminalWarning = machine: lib.any (lib.hasInfix "no default terminal") (warningsOf machine);

  alone = machineOf feanor.apps.hyprland;
  silent = machineOf {
    imports = [ feanor.apps.hyprland ];
    services.pipewire.enable = false;
  };
  desktop = machineOf {
    imports = [
      feanor.apps.hyprland
      feanor.apps.kitty
      feanor.apps.fuzzel
      feanor.apps.lock
      feanor.hardware.audio
    ];
  };

  bindsNeeding = machine: {
    fuzzel = (homeOf machine).programs.fuzzel.enable;
    clipboard-history = (homeOf machine).programs.fuzzel.enable;
    lock-session = (homeOf machine).programs.hyprlock.enable;
    wpctl = machine.services.pipewire.wireplumber.enable;
  };

  strayBinds =
    machine:
    lib.attrNames (
      lib.filterAttrs (word: enabled: !enabled && lib.hasInfix word (bindsOf machine)) (
        bindsNeeding machine
      )
    );

  missingBinds = lib.filter (word: !lib.hasInfix word (bindsOf desktop)) (
    lib.attrNames (bindsNeeding desktop)
  );
in
{
  evalChecks.hyprland-alone = {
    text = "hyprland works alone, warns without a terminal and binds only the apps and audio it has";
    expect = {
      "hyprland alone binds a key to a program it lacks: ${toString (strayBinds alone)}" =
        strayBinds alone == [ ];
      "hyprland without PipeWire binds a key to a program it lacks: ${toString (strayBinds silent)}" =
        strayBinds silent == [ ] && !lib.hasInfix "wpctl" (bindsOf silent);
      "the terminal key does not go through xdg-terminal-exec" =
        !lib.hasInfix "kitty" (bindsOf alone) && lib.hasInfix "xdg-terminal-exec" (bindsOf alone);
      "xdg-terminal-exec is not installed" = (homeOf alone).xdg.terminal-exec.enable;
      "hyprland alone does not warn that Super+Return opens nothing" = hasTerminalWarning alone;
      "with fuzzel, lock and audio, hyprland lacks the binds for ${toString missingBinds}" =
        missingBinds == [ ];
      "with kitty, hyprland still warns that no terminal is registered" = !hasTerminalWarning desktop;
      "kitty is not the default terminal of xdg-terminal-exec" =
        lib.hasInfix "kitty.desktop"
          (homeOf desktop).xdg.configFile."xdg-terminals.list".text;
    };
  };
}
