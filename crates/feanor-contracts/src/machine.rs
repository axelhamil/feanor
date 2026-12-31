#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewMachine {
    pub host: String,
    pub login: String,
    pub full_name: String,
    pub time_zone: String,
    pub locale: String,
    pub layout: String,
    pub keymap: String,
    pub checkout: String,
    pub on: Vec<String>,
    pub off: Vec<String>,
}
