use crate::model;
use crate::report::markdown::{escape_cell, push_line, push_paragraph};
use crate::report::view::BootRow;

const INTRO: &str = "`systemd-analyze` in each boot test, on a shared CI VM: read the trend over several runs, not one value.";

pub(super) fn render(rows: &[BootRow], out: &mut String) {
    if rows.is_empty() {
        return;
    }

    push_paragraph(out, "### Boot time");
    push_paragraph(out, INTRO);
    push_line(
        out,
        "| Machine | Total | Total on the base | Userspace | Userspace on the base |",
    );
    push_line(out, "|---|---|---|---|---|");
    for BootRow {
        host,
        current,
        base,
    } in rows
    {
        push_line(
            out,
            &format!(
                "| {} | {} | {} | {} | {} |",
                escape_cell(host),
                seconds(current.total),
                seconds(base.total),
                seconds(current.userspace),
                seconds(base.userspace)
            ),
        );
    }
    push_line(out, "");
}

fn seconds(value: Option<f64>) -> String {
    value.map_or_else(|| "n/a".to_owned(), model::seconds)
}
