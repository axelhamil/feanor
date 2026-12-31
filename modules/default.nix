{
  base = [
    ./base/update
    ./base/accounts
    ./base/doctor
    ./base/feanor
    ./base/home-manager
    ./base/impermanence
    ./base/journald
    ./base/nix
    ./base/resolved
  ];

  profiles = {
    desktop = ./profiles/desktop;
    laptop = ./profiles/laptop;
    pi = ./profiles/pi;
    server = ./profiles/server;
  };

  features = {
    auto-upgrade = ./features/auto-upgrade;
    disk = ./features/disk;
    docker = ./features/docker;
    dual-boot = ./features/dual-boot;
    fido2 = ./features/fido2;
    greetd = ./features/greetd;
    hibernate = ./features/hibernate;
    libvirt = ./features/libvirt;
    nix-ld = ./features/nix-ld;
    plymouth = ./features/plymouth;
    printing = ./features/printing;
    secrets = ./features/secrets;
    secure-boot = ./features/secure-boot;
    ssh = ./features/ssh;
    wipe-home = ./features/wipe-home;
  };

  hardware = {
    amd-gpu = ./hardware/amd-gpu;
    audio = ./hardware/audio;
    bluetooth = ./hardware/bluetooth;
    firmware = ./hardware/firmware;
    intel-gpu = ./hardware/intel-gpu;
    nvidia = ./hardware/nvidia;
    raspberry-pi-4 = ./hardware/raspberry-pi/raspberry-pi-4.nix;
    raspberry-pi-5 = ./hardware/raspberry-pi/raspberry-pi-5.nix;
  };

  apps = {
    agents = {
      system = ./apps/agents/system.nix;
      home = ./apps/agents/home.nix;
    };
    bat.home = ./apps/bat/home.nix;
    btop.home = ./apps/btop/home.nix;
    cosmic = {
      system = ./apps/cosmic/system.nix;
      home = ./apps/cosmic/home.nix;
    };
    delta.home = ./apps/delta/home.nix;
    direnv.system = ./apps/direnv/system.nix;
    eza.home = ./apps/eza/home.nix;
    firefox.home = ./apps/firefox/home.nix;
    fuzzel.home = ./apps/fuzzel/home.nix;
    fzf.home = ./apps/fzf/home.nix;
    gamemode.system = ./apps/gamemode/system.nix;
    gh.home = ./apps/gh/home.nix;
    git.home = ./apps/git/home.nix;
    gnome = {
      system = ./apps/gnome/system.nix;
      home = ./apps/gnome/home.nix;
    };
    hyprland = {
      system = ./apps/hyprland/system.nix;
      home = ./apps/hyprland/home.nix;
    };
    kitty.home = ./apps/kitty/home.nix;
    lock = {
      system = ./apps/lock/system.nix;
      home = ./apps/lock/home.nix;
    };
    mako.home = ./apps/mako/home.nix;
    mangohud.home = ./apps/mangohud/home.nix;
    neovim.home = ./apps/neovim/home.nix;
    nix-index.system = ./apps/nix-index/system.nix;
    plasma.system = ./apps/plasma/system.nix;
    starship.home = ./apps/starship/home.nix;
    steam = {
      system = ./apps/steam/system.nix;
      home = ./apps/steam/home.nix;
    };
    stow.home = ./apps/stow/home.nix;
    terminal-session = {
      system = ./apps/terminal-session/system.nix;
      home = ./apps/terminal-session/home.nix;
    };
    tmux.home = ./apps/tmux/home.nix;
    upgrade-notify.home = ./apps/upgrade-notify/home.nix;
    waybar.home = ./apps/waybar/home.nix;
    zoxide.home = ./apps/zoxide/home.nix;
    zsh = {
      system = ./apps/zsh/system.nix;
      home = ./apps/zsh/home.nix;
    };
  };
}
