#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Language {
    English,
    French,
    Spanish,
    German,
    Italian,
    Portuguese,
}

impl Language {
    pub(crate) fn of_locale(locale: &str) -> Self {
        match locale.split('_').next().unwrap_or_default() {
            "fr" => Self::French,
            "es" => Self::Spanish,
            "de" => Self::German,
            "it" => Self::Italian,
            "pt" => Self::Portuguese,
            _ => Self::English,
        }
    }
}

pub(crate) struct Region {
    pub label: &'static str,
    pub locale: &'static str,
    pub keymap: &'static str,
    pub time_zone: &'static str,
}

const fn region(
    label: &'static str,
    locale: &'static str,
    keymap: &'static str,
    time_zone: &'static str,
) -> Region {
    Region {
        label,
        locale,
        keymap,
        time_zone,
    }
}

pub(crate) const AMERICAN: Region = region(
    "English (United States)",
    "en_US.UTF-8",
    "us",
    "America/New_York",
);

pub(crate) const REGIONS: &[Region] = &[
    AMERICAN,
    region(
        "English (United Kingdom)",
        "en_GB.UTF-8",
        "uk",
        "Europe/London",
    ),
    region("Français (France)", "fr_FR.UTF-8", "fr", "Europe/Paris"),
    region(
        "Français (Belgique)",
        "fr_BE.UTF-8",
        "be-latin1",
        "Europe/Brussels",
    ),
    region("Français (Canada)", "fr_CA.UTF-8", "cf", "America/Toronto"),
    region("Español (España)", "es_ES.UTF-8", "es", "Europe/Madrid"),
    region(
        "Español (México)",
        "es_MX.UTF-8",
        "la-latin1",
        "America/Mexico_City",
    ),
    region(
        "Español (Argentina)",
        "es_AR.UTF-8",
        "la-latin1",
        "America/Argentina/Buenos_Aires",
    ),
    region(
        "Deutsch (Deutschland)",
        "de_DE.UTF-8",
        "de",
        "Europe/Berlin",
    ),
    region("Deutsch (Österreich)", "de_AT.UTF-8", "de", "Europe/Vienna"),
    region(
        "Deutsch (Schweiz)",
        "de_CH.UTF-8",
        "de_CH-latin1",
        "Europe/Zurich",
    ),
    region("Italiano (Italia)", "it_IT.UTF-8", "it", "Europe/Rome"),
    region(
        "Português (Portugal)",
        "pt_PT.UTF-8",
        "pt-latin1",
        "Europe/Lisbon",
    ),
    region(
        "Português (Brasil)",
        "pt_BR.UTF-8",
        "br-abnt2",
        "America/Sao_Paulo",
    ),
];

pub(crate) struct Keyboard {
    pub label: &'static str,
    pub keymap: &'static str,
    pub layout: &'static str,
}

const fn keyboard(label: &'static str, keymap: &'static str, layout: &'static str) -> Keyboard {
    Keyboard {
        label,
        keymap,
        layout,
    }
}

pub(crate) const QWERTY: Keyboard = keyboard("English (US)", "us", "us");

pub(crate) const KEYBOARDS: &[Keyboard] = &[
    QWERTY,
    keyboard("English (UK)", "uk", "gb"),
    keyboard("Français (AZERTY)", "fr", "fr"),
    keyboard("Français (Belgique)", "be-latin1", "be"),
    keyboard("Français (Canada)", "cf", "ca"),
    keyboard("Español (España)", "es", "es"),
    keyboard("Español (Latinoamérica)", "la-latin1", "latam"),
    keyboard("Deutsch", "de", "de"),
    keyboard("Deutsch (Schweiz)", "de_CH-latin1", "ch"),
    keyboard("Italiano", "it", "it"),
    keyboard("Português (Portugal)", "pt-latin1", "pt"),
    keyboard("Português (Brasil)", "br-abnt2", "br"),
];
