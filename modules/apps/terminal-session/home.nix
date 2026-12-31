{ lib, config, ... }:

let
  hasTerminal = config.xdg.terminal-exec.settings.default or [ ] != [ ];
in
{
  xdg.terminal-exec.enable = lib.mkDefault true;

  warnings =
    lib.optional (!hasTerminal)
      "terminal-session: no default terminal is registered for xdg-terminal-exec, so the session may open nothing; import an app such as kitty";
}
