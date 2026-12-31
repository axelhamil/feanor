{
  lib,
  pkgs,
  config,
  options,
  ...
}:

let
  inherit (config.services.xserver) xkb;

  terminalSession = pkgs.writeShellApplication {
    name = "terminal-session";
    runtimeInputs = [ pkgs.cage ];
    runtimeEnv = {
      XKB_DEFAULT_LAYOUT = xkb.layout;
      XKB_DEFAULT_VARIANT = xkb.variant;
      XKB_DEFAULT_OPTIONS = xkb.options;
      WLR_RENDERER_ALLOW_SOFTWARE = "1";
    };
    text = builtins.readFile ./terminal-session.sh;
  };

  session = pkgs.writeTextFile {
    name = "terminal-session-entry";
    destination = "/share/wayland-sessions/terminal.desktop";
    text = ''
      [Desktop Entry]
      Name=Terminal
      Comment=One terminal, full screen
      Exec=${lib.getExe terminalSession}
      Type=Application
    '';
    derivationArgs.passthru.providedSessions = [ "terminal" ];
  };

  belowAnyDesktop = lib.mkOverride 1100;
in
{
  config = lib.mkMerge [
    {
      services.displayManager.sessionPackages = [ session ];
      environment.systemPackages = [ terminalSession ];
      hardware.graphics.enable = lib.mkDefault true;

      fonts = {
        enableDefaultPackages = lib.mkDefault true;
        packages = [ pkgs.nerd-fonts.jetbrains-mono ];
        fontconfig.defaultFonts.monospace = lib.mkDefault [ "JetBrainsMono Nerd Font" ];
      };

      virtualisation.vmVariant.virtualisation.qemu.options = lib.mkIf (!config.programs.hyprland.enable) [
        "-vga none -device virtio-gpu-pci"
      ];
    }
    (lib.optionalAttrs (options ? greetd) {
      greetd.command = belowAnyDesktop (lib.getExe terminalSession);
    })
  ];
}
