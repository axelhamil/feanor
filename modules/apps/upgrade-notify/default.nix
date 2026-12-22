{ lib, self, ... }:

let
  inherit (import ../../../lib { inherit lib; }) relativeToHome;
in
{
  imports = [ ./check.nix ];

  apps.upgrade-notify.homeManager =
    {
      lib,
      pkgs,
      config,
      ...
    }:
    let
      forge-apps = self.packages.${pkgs.stdenv.hostPlatform.system}.forge-apps;

      upgrade-notify = pkgs.writeShellApplication {
        name = "upgrade-notify";
        runtimeInputs = [ pkgs.libnotify ];
        text = ''exec ${lib.getExe' forge-apps "upgrade-notify"} "$@"'';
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
    };
}
