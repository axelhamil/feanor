use crate::report::markdown::{push_line, push_paragraph};

pub(in crate::report) fn render(derivations: &str, closures: &str, out: &mut String) {
    out.push_str(derivations);
    if closures.is_empty() {
        return;
    }

    push_line(out, "<details>");
    push_paragraph(out, "<summary>Package changes per machine</summary>");
    out.push_str(closures);
    push_line(out, "</details>");
}
