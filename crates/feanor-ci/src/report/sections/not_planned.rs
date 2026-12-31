use super::TO_FIX;
use crate::report::markdown::{push_line, push_paragraph};
use crate::report::view::NotPlanned;

pub(super) fn render(why: &NotPlanned, out: &mut String) {
    push_paragraph(out, headline(why.plan_failed));
    push_paragraph(out, TO_FIX);
    push_line(out, &pointer(why));
}

fn headline(plan_failed: bool) -> &'static str {
    if plan_failed {
        return "**The flake did not evaluate, so nothing was built or tested.**";
    }
    "**CI could not plan this run, so nothing was built.**"
}

fn pointer(why: &NotPlanned) -> String {
    match (why.plan_failed, why.run) {
        (true, None) => "The `plan` job log names the file and line.".to_owned(),
        (true, Some(run)) => format!(
            "The `plan` job log names the file and line: [open the run]({run}), then the `plan` job."
        ),
        (false, None) => "Open the full log to see why.".to_owned(),
        (false, Some(run)) => format!("[Open the full log]({run}) to see why."),
    }
}
