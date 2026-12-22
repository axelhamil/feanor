use std::io::{self, Write};

use crate::app::run::Context;
use crate::domain::history::table;

pub(crate) fn show(context: &Context, out: &mut dyn Write) -> io::Result<()> {
    let Some(history) = context.config.upgrade_history() else {
        return writeln!(out, "auto-upgrade is off on this host");
    };

    let text = context
        .system
        .files
        .read(&history)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    if text.is_empty() {
        return writeln!(out, "auto-upgrade never ran yet");
    }

    write!(out, "{}", table(&text))
}
