use super::TO_FIX;
use crate::report::markdown::{plural, push_paragraph};
use crate::report::view::{Breakage, Verdict};

const READY: &str = "Nothing to fix: this commit is ready for the machines.";

pub(super) fn render(verdict: &Verdict, out: &mut String) {
    let Verdict::Broken {
        checks,
        how,
        machines,
    } = verdict
    else {
        push_paragraph(
            out,
            "**Everything works: every machine builds, boots and passed its tests.**",
        );
        push_paragraph(out, READY);
        return;
    };

    let what = match how {
        Breakage::Failed => "failed",
        Breakage::DidNotFinish => "did not finish",
        Breakage::Both => "failed or did not finish",
    };
    let affected = if machines.is_empty() {
        "no machine is affected, but CI stays red until it is fixed.".to_owned()
    } else {
        format!("{} would not get this change.", names(machines))
    };
    push_paragraph(
        out,
        &format!(
            "**{checks} {} {what}: {affected}**",
            plural(*checks, "check", "checks")
        ),
    );
    push_paragraph(out, TO_FIX);
}

fn names(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
