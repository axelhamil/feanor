use super::OWN_TEST;
use crate::report::causes::Diagnosis;
use crate::report::markdown::{code, longest_backticks, push_line, push_paragraph};
use crate::report::view::{Cause, Failure};

const SHORTEST_FENCE: usize = 3;

const NOT_FINISHED: Diagnosis<'static> = Diagnosis {
    cause: "the job stopped before it wrote a result: it was cancelled or hit its time limit",
    todo: "rerun the job; if it stops again, a test hangs",
};
const NOT_FORMATTED: Diagnosis<'static> = Diagnosis {
    cause: "the code is not formatted or a linter found a problem",
    todo: "run `nix fmt`, then commit the result",
};
const UNKNOWN: Diagnosis<'static> = Diagnosis {
    cause: "no known cause",
    todo: "open the full log",
};

pub(super) fn render(failures: &[Failure], run: Option<&str>, out: &mut String) {
    if failures.is_empty() {
        return;
    }

    push_paragraph(out, "### What went wrong");
    for failure in failures {
        render_failure(failure, run, out);
    }
}

fn render_failure(failure: &Failure, run: Option<&str>, out: &mut String) {
    let Failure { row, cause } = failure;
    let diagnosis = diagnosis(*cause);
    let todo = diagnosis
        .todo
        .replace("<system>", row.system)
        .replace("<check>", row.check);

    push_paragraph(out, &format!("#### {} ({})", code(row.check), row.system));
    push_paragraph(
        out,
        &format!(
            "This check proves that {}.",
            row.description.unwrap_or(OWN_TEST)
        ),
    );
    push_line(out, &format!("- Cause: {}.", diagnosis.cause));
    push_line(out, &format!("- What to do: {todo}."));
    render_excerpt(row.excerpt, out);
    if let Some(run) = run {
        push_line(out, "");
        push_line(out, &format!("[Open the full log]({run})"));
    }
    push_line(out, "");
}

fn diagnosis(cause: Cause) -> Diagnosis<'static> {
    match cause {
        Cause::NotFinished => NOT_FINISHED,
        Cause::NotFormatted => NOT_FORMATTED,
        Cause::Known(diagnosis) => diagnosis,
        Cause::Unknown => UNKNOWN,
    }
}

fn render_excerpt(excerpt: &[String], out: &mut String) {
    if excerpt.is_empty() {
        return;
    }

    let length = excerpt
        .iter()
        .map(|line| longest_backticks(line) + 1)
        .fold(SHORTEST_FENCE, usize::max);
    let fence = "`".repeat(length);
    push_line(out, "");
    push_line(out, &fence);
    for line in excerpt {
        push_line(out, line);
    }
    push_line(out, &fence);
}
