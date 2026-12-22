{ lib, config, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  programs.fuzzel = mkDefaults {
    enable = true;
    settings.main =
      lib.optionalAttrs config.xdg.terminal-exec.enable { terminal = "xdg-terminal-exec"; }
      // lib.optionalAttrs config.wayland.windowManager.hyprland.enable {
        launch-prefix = "uwsm app --";
      };
  };
}
