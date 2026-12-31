{
  lib,
  pkgs,
  self,
  config,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;

  feanor-apps = self.packages.${pkgs.stdenv.hostPlatform.system}.feanor-apps;

  upgrade-notify = pkgs.writeShellApplication {
    name = "upgrade-notify";
    runtimeInputs = [ pkgs.libnotify ];
    text = ''exec ${lib.getExe' feanor-apps "upgrade-notify"} "$@"'';
  };
in
{
  systemd.user.services.upgrade-notify = {
    Unit = {
      Description = "Tell the user what the last auto-upgrade changed";
      After = [ "graphical-session.target" ];
    };
    Service = {
      Type = "oneshot";
      ExecStart = lib.getExe upgrade-notify;
    };
    Install.WantedBy = [ "graphical-session.target" ];
  };

  home.persistence."/persist".directories = [
    (relativeToHome config "${config.xdg.stateHome}/upgrade-notify")
  ];
}
