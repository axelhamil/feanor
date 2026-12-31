{ lib, options, ... }:

let
  hasGreetd = options ? greetd;
in
{
  config = lib.mkMerge [
    {
      services.desktopManager.plasma6.enable = true;
      services.displayManager.plasma-login-manager.enable = lib.mkDefault (!hasGreetd);
      environment.persistence."/persist".directories = [ "/var/lib/AccountsService" ];
    }
    (lib.optionalAttrs hasGreetd { greetd.command = lib.mkDefault "startplasma-wayland"; })
  ];
}
