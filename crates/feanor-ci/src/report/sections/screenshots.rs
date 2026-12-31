use crate::report::markdown::{code, push_line, push_paragraph};
use crate::report::view::Screenshots;

pub(super) fn render(shots: &[Screenshots], run: Option<&str>, out: &mut String) {
    if shots.is_empty() {
        return;
    }

    let place = run.map_or_else(
        || "this run".to_owned(),
        |run| format!("[this run]({run}#artifacts)"),
    );
    push_paragraph(out, "### Screenshots");
    for Screenshots {
        check,
        system,
        files,
    } in shots
    {
        let files: Vec<String> = files.iter().map(|file| code(file)).collect();
        push_line(
            out,
            &format!(
                "- {} ({system}): {} in the artifact {} of {place}.",
                code(check),
                files.join(", "),
                code(&format!("screenshot-{system}-{check}"))
            ),
        );
    }
    push_line(out, "");
}
