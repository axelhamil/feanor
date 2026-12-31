pub(crate) const HOST: &str = r#"{ inputs, feanor, ... }:

{
  imports = [
    feanor.profiles.desktop

    feanor.features.disk
    # feanor.features.secure-boot
    # feanor.features.dual-boot
    feanor.features.greetd

    # inputs.nixos-hardware.nixosModules.common-cpu-intel-cpu-only
    # inputs.nixos-hardware.nixosModules.common-cpu-amd
    feanor.hardware.firmware
    feanor.hardware.audio
    feanor.hardware.bluetooth
    # feanor.hardware.nvidia

    feanor.users.alice
  ];

  nixpkgs.hostPlatform = "x86_64-linux";
  system.stateVersion = "26.05";

  time.timeZone = "UTC";
  i18n.defaultLocale = "en_US.UTF-8";
  services.xserver.xkb.layout = "us";
  console.keyMap = "us";

  update.flake = "/home/alice/feanor";
}
"#;

pub(crate) const PERSON: &str = r#"{
  users.users.alice = {
    isNormalUser = true;
    description = "Alice Example";
    extraGroups = [ "wheel" ];
  };

  home-manager.users.alice = { };
}
"#;
