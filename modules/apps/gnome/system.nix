{ lib, options, ... }:

{
  services.desktopManager.gnome.enable = true;
  services.displayManager.gdm.enable = lib.mkDefault true;

  environment.persistence."/persist".directories = [
    "/var/lib/AccountsService"
    "/var/lib/gdm"
  ];

  assertions = [
    {
      assertion = !(options ? greetd);
      message = "gnome locks the screen through its own login screen, GDM: remove the greetd feature from this host";
    }
  ];
}
