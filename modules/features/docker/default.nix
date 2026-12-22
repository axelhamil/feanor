{ lib, ... }:

let
  inherit (import ../../../lib { inherit lib; }) persistInEveryHome;
in
{
  imports = [ ./check.nix ];

  features.docker =
    { lib, ... }:
    {
      imports = [ (persistInEveryHome (home: "${home.xdg.dataHome}/docker")) ];

      virtualisation.docker.rootless = {
        enable = true;
        setSocketVariable = true;
        daemon.settings = {
          features.containerd-snapshotter = true;
          log-driver = lib.mkDefault "local";
        };
        autoPrune = {
          enable = true;
          flags = [
            "--filter"
            "until=168h"
          ];
        };
      };

      systemd.user.services.docker.unitConfig.ConditionGroup = "users";

      systemd.user.services.docker-prune.unitConfig.ConditionGroup = "users";

      systemd.services."user@".serviceConfig.Delegate = "cpu cpuset io memory pids";
    };
}
