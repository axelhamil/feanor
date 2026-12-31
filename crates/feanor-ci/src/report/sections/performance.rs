use serde_json::Number;

use crate::report::inputs::Unmeasured;
use crate::report::markdown::{code, plural, push_line, push_paragraph};
use crate::report::metrics::METRICS;
use crate::report::view::{Measured, Performance};

const INTRO_START: &str = "The base revision and this change, each booted ";
const INTRO_MIDDLE: &str =
    " times in turn in one VM job. Boot times and idle RAM compare the best of the ";
const INTRO_END: &str = " boots of each side; running services and the benchmarks run after each boot (CPU, memory bandwidth, disk) their median; the closure that of the real system. A metric is flagged only past both its relative and its absolute threshold, a benchmark when it drops. The benchmark thresholds come from the noise of local runs and a shared CI runner is noisier: read their trend over several runs, not one value. Informational: it never blocks the merge.";

pub(super) fn render(performance: &Performance, out: &mut String) {
    let Performance {
        machines,
        unmeasured,
    } = performance;
    if machines.is_empty() && unmeasured.is_empty() {
        return;
    }

    push_paragraph(out, "### Performance against the base");
    if !machines.is_empty() {
        render_intro(machines, out);
        render_flags(machines, out);
    }
    for machine in machines {
        table(machine, out);
    }
    render_unmeasured(unmeasured, out);
}

fn render_intro(machines: &[Measured], out: &mut String) {
    let boots = machines
        .iter()
        .find_map(|machine| machine.rounds)
        .map_or_else(|| "several".to_owned(), Number::to_string);
    push_paragraph(
        out,
        &format!("{INTRO_START}{boots}{INTRO_MIDDLE}{boots}{INTRO_END}"),
    );
}

fn render_flags(machines: &[Measured], out: &mut String) {
    let flags: Vec<String> = machines.iter().flat_map(flags).collect();
    if flags.is_empty() {
        push_paragraph(out, "No metric crossed its threshold.");
        return;
    }

    let what = plural(
        flags.len(),
        "metric crossed its threshold",
        "metrics crossed their threshold",
    );
    push_paragraph(out, &format!("{} {what}:", flags.len()));
    for flag in &flags {
        push_line(out, flag);
    }
    push_line(out, "");
}

fn flags(machine: &Measured) -> Vec<String> {
    METRICS
        .iter()
        .filter_map(|metric| {
            let regression = metric.regression(machine.sides)?;
            Some(format!(
                "- {}: {} {}, {} (threshold: {}).",
                code(&machine.name),
                metric.name,
                regression.change,
                regression.difference,
                metric.limit()
            ))
        })
        .collect()
}

fn table(machine: &Measured, out: &mut String) {
    push_paragraph(out, &format!("#### {}", machine.name));
    push_line(out, "| Metric | Base | This change | Change |");
    push_line(out, "|---|---|---|---|");
    for metric in &METRICS {
        let compared = metric.compared(machine.sides);
        push_line(
            out,
            &format!(
                "| {} | {} | {} | {} |",
                metric.label(),
                compared.base,
                compared.current,
                compared.change
            ),
        );
    }
    push_line(out, "");
}

fn render_unmeasured(machines: &[(String, Unmeasured)], out: &mut String) {
    if machines.is_empty() {
        return;
    }

    let what = plural(machines.len(), "machine is", "machines are");
    push_paragraph(out, &format!("{} {what} not measured:", machines.len()));
    for (name, reason) in machines {
        let reason = match reason {
            Unmeasured::Absent => "not on the base revision, so nothing to compare it with",
            Unmeasured::NoVm => "it does not boot in a VM on the base revision",
            Unmeasured::Unknown => "not measured",
        };
        push_line(out, &format!("- {}: {reason}.", code(name)));
    }
    push_line(out, "");
}
