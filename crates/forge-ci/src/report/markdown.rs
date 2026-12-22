pub(super) fn push_line(out: &mut String, line: &str) {
    out.push_str(line);
    out.push('\n');
}

pub(super) fn push_paragraph(out: &mut String, text: &str) {
    push_line(out, text);
    push_line(out, "");
}

pub(super) fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

pub(super) fn code(text: &str) -> String {
    let delimiter = "`".repeat(longest_backticks(text) + 1);
    if text.starts_with('`') || text.ends_with('`') {
        return format!("{delimiter} {text} {delimiter}");
    }

    format!("{delimiter}{text}{delimiter}")
}

pub(super) fn longest_backticks(text: &str) -> usize {
    text.split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or_default()
}

pub(super) fn escape_cell(text: &str) -> String {
    text.replace('|', "\\|")
}
