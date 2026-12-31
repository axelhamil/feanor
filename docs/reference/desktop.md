# Desktop

Without a desktop, a machine opens one full screen terminal after the login. A desktop is an import: Hyprland, Plasma, GNOME or COSMIC, none of them a default.

This page shows how to import them, what each one brings, the keybinds and how to make it look like yours.

Each piece is its own module with its tool's own look, and you import every one you want: Hyprland without kitty is the kitty line left out.

## The terminal session

What a machine starts when nothing else is chosen: after the login, [cage](https://github.com/cage-kiosk/cage), a compositor that shows a single app, runs the terminal full screen with tmux in it.

```nix
imports = [
  feanor.features.greetd
  feanor.apps.terminal-session
  feanor.apps.kitty
  feanor.apps.tmux
];
```

- The terminal is the default of `xdg-terminal-exec`, kitty here. Without `tmux`, it runs your shell.
- A machine without a graphics device opens tmux on the text console.
- Leaving the shell, or detaching from tmux, goes back to the login screen; tmux keeps running after a detach.
- It shows one app at a time. To use a browser beside the terminal, import a desktop: it takes over at the login.

## Other desktops

| App | Login screen | Good to know |
|---|---|---|
| `plasma` | `greetd` when imported, else Plasma's | its settings are many files of `~/.config`: leave `wipe-home` off, or persist the ones you want |
| `gnome` | its own, GDM, which also locks the screen; the build refuses `greetd` | settings and keyrings are kept with `wipe-home` |
| `cosmic` | `greetd` when imported, else COSMIC's | settings are kept with `wipe-home` |

Each one is nixpkgs' own module with nothing removed or themed.

## Hyprland

A host turns it on with the `desktop` profile and these imports:

```nix
imports = [
  feanor.profiles.desktop

  feanor.features.greetd
  feanor.features.plymouth
  feanor.features.printing

  feanor.hardware.firmware
  feanor.hardware.audio
  feanor.hardware.bluetooth

  feanor.apps.hyprland
  feanor.apps.waybar
  feanor.apps.fuzzel
  feanor.apps.kitty
  feanor.apps.mako
  feanor.apps.lock
  feanor.apps.upgrade-notify
];
```

`hyprland` brings only what it cannot run without: uwsm, its portal, a polkit agent, fonts, a cursor and its keybinds. Everything else is an import of its own, and fits in when it is there:

- `greetd` starts Hyprland by default when both are there.
- `kitty` becomes the terminal of `Super + Return`. Any terminal does, through `xdg-terminal-exec`; with none registered, the build warns that the key opens nothing.
- The keys of the launcher, the clipboard history and the lock exist only with `fuzzel` and `lock`, the volume keys only with PipeWire on.
- Imported by the host, every user of the host gets them. Imported by a person (`.home`, and `.system` when the app has one), only that person gets their home config, while their NixOS part (Hyprland, fonts, the hyprlock PAM service) is on for the whole machine ([apps.md](apps.md)).
- `plymouth` is independent: import it on any host, with or without a desktop.

The `desktop` profile brings NetworkManager and the performance tuning only ([performance.md](performance.md)): sound, Bluetooth and firmware are hardware modules, printing is a feature.

## What is in it

- **Hyprland** started by [UWSM](https://github.com/Vladimir-csp/uwsm), so user services (waybar, mako, hypridle, the polkit agent) start and stop with the session. The config is written in Hyprland's Lua format.
- **waybar**, **fuzzel** (launcher), **kitty** (terminal), **mako** (notifications), **cliphist** (clipboard history).
- **upgrade-notify**: once a session starts after `auto-upgrade` built a new version, mako shows `System updated` with the package diff summary, once per upgrade, and asks for a restart when it applies at next boot ([updates.md](../explanation/updates.md#know-what-it-did)).
- **hyprlock** and **hypridle**: locked after 5 minutes idle and before sleep, screen off after 10.
- **Session environment**: `home.sessionVariables` reach Hyprland and every app through `~/.config/uwsm/env`. `NIXOS_OZONE_WL` runs Chromium and Electron apps on Wayland.
- **Fonts**: NixOS's default set, and JetBrainsMono Nerd Font as monospace.

No theme, keyring or wallpaper: each is the fork's choice (`gtk`, `qt`, `home.pointerCursor`, `services.hyprpaper` in home-manager, `services.gnome.gnome-keyring` in NixOS).

### `greetd`

The login screen: [tuigreet](https://github.com/apognu/tuigreet) on greetd, with the clock, the password masked, the last user and session remembered (kept in `/persist`), and every installed Wayland and X session listed. `greetd.command` is the session started when none was picked or remembered. Pick `Hyprland (uwsm-managed)`, not plain `Hyprland`, which starts without the session services.

### `plymouth`

The boot splash, with the `bgrt` theme (the firmware logo, a `mkDefault`), a quiet kernel and initrd, and the LUKS passphrase asked on the splash.

## Keybinds

| Keys | Action |
|---|---|
| `Super + Return` | terminal, the default of `xdg-terminal-exec` (kitty when it is there) |
| `Super + D` | launcher, with `fuzzel` |
| `Super + A` | the default AI agent, with `agents` |
| `Super + Q` | close the window |
| `Super + F` | fullscreen |
| `Super + V` | toggle floating |
| `Super + C` | clipboard history, with `fuzzel` |
| `Super + L` | lock, with `lock` |
| `Super + Shift + E` | leave the session |
| `Super + arrows`, `Super + Shift + arrows` | move focus, swap windows |
| `Super + 1` to `0`, `Super + Shift + 1` to `0` | go to workspace 1 to 10, move the window there |
| `Super + left drag`, `Super + right drag` | move, resize a window |
| `Print`, `Shift + Print` | screenshot of an area, of the screen, saved to `Screenshots` in the pictures directory (`xdg.userDirs.pictures`, `~/Pictures` by default), kept with `wipe-home`, and copied |
| media and brightness keys | volume and mute (with PipeWire, which nixpkgs turns on for a graphical session), brightness, player, also on the lock screen; volume and brightness repeat while held |

The keyboard layout comes from the host's `services.xserver.xkb.layout`.

## Make it yours

Every value is a default: set the same option in your person's home-manager config to change it ([apps.md](apps.md#change-a-default)).

```nix
programs.kitty.settings.font_size = 12;
programs.kitty.themeFile = "Catppuccin-Mocha";

wayland.windowManager.hyprland.settings = {
  config.general.gaps_out = 4;
  monitor = [
    {
      output = "DP-1";
      mode = "2560x1440@165";
      position = "0x0";
      scale = 1;
    }
    {
      output = "";
      mode = "preferred";
      position = "auto";
      scale = "auto";
    }
  ];
  bind = [
    {
      _args = [
        "SUPER + B"
        (lib.generators.mkLuaInline ''hl.dsp.exec_cmd("uwsm app -- firefox")'')
      ];
    }
  ];
};
```

- `bind` is a list: yours is added to the app's.
- `monitor` is replaced as a whole: keep the catch-all entry (`output = ""`) for screens you did not list.
- Colors and fonts are each tool's own (`programs.waybar.style`, `programs.fuzzel.settings.colors`, `services.mako.settings`, `programs.hyprlock.settings`). For one theme across all of them, add [Stylix](https://github.com/nix-community/stylix) in your fork.
- To drop a piece, turn it off (`programs.waybar.enable = false;`).
- Start apps from your own binds through `uwsm app --`, so they get their own scope.

## Apps

An app with its config lives in `modules/apps/<name>` and is imported by a host or a person. [`modules/apps/firefox`](../../modules/apps/firefox/home.nix) is the example. Telemetry, studies and sponsored content are off and tracking protection is on. Every policy is a default you override, and the profile is persisted with `wipe-home`. Copy it for another browser or app.

## VM

`nix build .#nixosConfigurations.<host>.config.system.build.vm` uses a virtio GPU (`-vga none -device virtio-gpu-pci`), since Hyprland needs a DRM device. VM tests are listed in [ci.md](ci.md#checks-of-the-modules).
