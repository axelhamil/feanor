use crate::report::markdown::{plural, push_paragraph};
use crate::report::view::Notices;

pub(super) fn render(notices: &Notices, out: &mut String) {
    if notices.cache_unreachable {
        push_paragraph(
            out,
            "The binary cache was unreachable: everything was built from scratch.",
        );
    }
    if notices.kernels_wait {
        push_paragraph(out, "Checks that compile a kernel run after the merge.");
    }
    if notices.cached > 0 {
        let what = plural(
            notices.cached,
            "check was skipped: it already passed with the same code",
            "checks were skipped: they already passed with the same code",
        );
        push_paragraph(out, &format!("{} {what}.", notices.cached));
    }
}
