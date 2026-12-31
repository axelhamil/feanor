#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    pub header: String,
    pub title: String,
    pub position: Option<(usize, usize)>,
    pub intro: String,
    pub blocks: Vec<Block>,
    pub message: String,
    pub help: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    List {
        rows: Vec<Row>,
        selected: Option<usize>,
    },
    Field {
        label: String,
        value: String,
        focused: bool,
    },
    Gauge(u16),
    Text(Vec<String>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub detail: String,
}

impl Row {
    pub(crate) fn new(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: detail.into(),
        }
    }
}
