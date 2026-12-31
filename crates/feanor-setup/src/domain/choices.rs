#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Desktop {
    #[default]
    Terminal,
    Hyprland,
    Plasma,
    Gnome,
    Cosmic,
}

const GREETER: &str = "feanor.features.greetd";
const SECURE_BOOT: &str = "feanor.features.secure-boot";
const DUAL_BOOT: &str = "feanor.features.dual-boot";
const NVIDIA: &str = "feanor.hardware.nvidia";

const INTEL: &str = "inputs.nixos-hardware.nixosModules.common-cpu-intel-cpu-only";
const AMD: &str = "inputs.nixos-hardware.nixosModules.common-cpu-amd";

const NEVER_ASKED: [&str; 4] = [
    "feanor.features.wipe-home",
    "feanor.features.docker",
    "feanor.features.ssh",
    "feanor.features.auto-upgrade",
];

impl Desktop {
    pub(crate) const ALL: [Self; 5] = [
        Self::Terminal,
        Self::Hyprland,
        Self::Plasma,
        Self::Gnome,
        Self::Cosmic,
    ];

    fn imports(self) -> &'static [&'static str] {
        match self {
            Self::Terminal => &[
                GREETER,
                "feanor.apps.terminal-session",
                "feanor.apps.kitty",
                "feanor.apps.tmux",
            ],
            Self::Hyprland => &[
                GREETER,
                "feanor.apps.hyprland",
                "feanor.apps.waybar",
                "feanor.apps.fuzzel",
                "feanor.apps.mako",
                "feanor.apps.lock",
                "feanor.apps.kitty",
            ],
            Self::Plasma => &[GREETER, "feanor.apps.plasma"],
            Self::Gnome => &["feanor.apps.gnome"],
            Self::Cosmic => &[GREETER, "feanor.apps.cosmic"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Processor {
    Intel,
    Amd,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Options {
    pub secure_boot: bool,
    pub windows: bool,
    pub nvidia: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Toggle {
    SecureBoot,
    Windows,
    Nvidia,
}

impl Options {
    pub(crate) fn is_on(self, toggle: Toggle) -> bool {
        match toggle {
            Toggle::SecureBoot => self.secure_boot,
            Toggle::Windows => self.windows,
            Toggle::Nvidia => self.nvidia,
        }
    }

    pub(crate) fn switch(&mut self, toggle: Toggle) {
        let option = match toggle {
            Toggle::SecureBoot => &mut self.secure_boot,
            Toggle::Windows => &mut self.windows,
            Toggle::Nvidia => &mut self.nvidia,
        };
        *option = !*option;
    }
}

pub(crate) struct Imports {
    pub on: Vec<String>,
    pub off: Vec<String>,
}

pub(crate) fn imports(desktop: Desktop, options: Options, processor: Option<Processor>) -> Imports {
    let mut on = desktop.imports().to_vec();
    let mut off = NEVER_ASKED.to_vec();
    for (import, chosen) in [
        (SECURE_BOOT, options.secure_boot),
        (DUAL_BOOT, options.windows),
        (NVIDIA, options.nvidia),
        (INTEL, processor == Some(Processor::Intel)),
        (AMD, processor == Some(Processor::Amd)),
    ] {
        if chosen { &mut on } else { &mut off }.push(import);
    }

    for import in Desktop::ALL.into_iter().flat_map(Desktop::imports) {
        if !on.contains(import) && !off.contains(import) {
            off.push(import);
        }
    }
    let owned = |names: Vec<&str>| names.into_iter().map(str::to_owned).collect();
    Imports {
        on: owned(on),
        off: owned(off),
    }
}
