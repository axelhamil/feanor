{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) mkDefaults;
in
{
  programs.tmux = {
    enable = true;
  }
  // mkDefaults {
    mouse = true;
    escapeTime = 10;
    historyLimit = 50000;
    baseIndex = 1;
    focusEvents = true;
    terminal = "tmux-256color";
    secureSocket = false;
  };
}
