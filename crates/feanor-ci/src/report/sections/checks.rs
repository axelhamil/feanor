use super::OWN_TEST;
use crate::model::Status;
use crate::report::markdown::{code, escape_cell, push_line, push_paragraph};
use crate::report::view::{MachineChecks, Row};

const COUNTED: [Status; 4] = [
    Status::Passed,
    Status::Failed,
    Status::DidNotFinish,
    Status::Skipped,
];

pub(super) fn render(machines: &[MachineChecks], modules: &[Row], out: &mut String) {
    for machine in machines {
        push_paragraph(out, &format!("### {}", machine.host));
        table(&machine.rows, out);
        push_line(out, "");
    }
    render_modules(modules, out);
}

fn render_modules(modules: &[Row], out: &mut String) {
    if modules.is_empty() {
        return;
    }

    let open = if modules.iter().any(Row::is_bad) {
        "<details open>"
    } else {
        "<details>"
    };
    push_line(out, open);
    push_paragraph(
        out,
        &format!("<summary>Module checks: {}</summary>", counts(modules)),
    );
    table(modules, out);
    push_line(out, "");
    push_paragraph(out, "</details>");
}

fn counts(rows: &[Row]) -> String {
    COUNTED
        .iter()
        .filter_map(|status| {
            let count = rows.iter().filter(|row| row.status == *status).count();
            (count > 0).then(|| format!("{count} {status}"))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn table(rows: &[Row], out: &mut String) {
    push_line(out, "| Check | What it proves | Result |");
    push_line(out, "|---|---|---|");
    for row in rows {
        let place = if row.on_several_systems {
            format!(" ({})", row.system)
        } else {
            String::new()
        };
        push_line(
            out,
            &format!(
                "| {}{place} | {} | {} |",
                escape_cell(&code(row.check)),
                escape_cell(row.description.unwrap_or(OWN_TEST)),
                result(row)
            ),
        );
    }
}

fn result(row: &Row) -> String {
    if row.status != Status::Skipped {
        return row.status.to_string();
    }

    let why = if row.cached {
        "already passed"
    } else {
        "runs after the merge"
    };
    format!("skipped: {why}")
}
