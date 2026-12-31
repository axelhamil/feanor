{ lib, options, ... }:

let
  hasGreetd = options ? greetd;
in
{
  config = lib.mkMerge [
    {
      services.desktopManager.cosmic.enable = true;
      services.displayManager.cosmic-greeter.enable = lib.mkDefault (!hasGreetd);
      environment.persistence."/persist".directories = [ "/var/lib/AccountsService" ];
    }
    (lib.optionalAttrs (!hasGreetd) {
      environment.persistence."/persist".directories = [ "/var/lib/cosmic-greeter" ];
    })
    (lib.optionalAttrs hasGreetd { greetd.command = lib.mkDefault "start-cosmic"; })
  ];
}
