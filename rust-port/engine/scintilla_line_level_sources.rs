pub fn strip(source: &mut String) {
    for (start, end) in [
        (
            "\nvoid LineLevels::RemoveLine(",
            "\nvoid LineLevels::ExpandLevels(",
        ),
        (
            "\nSci::Line LineLevels::GetFoldParent(",
            "\nvoid LineState::Init(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated Scintilla line levels");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated Scintilla line levels");
        source.replace_range(first..last, "");
    }
    let add = source
        .find("\nbool LineTabstops::AddTabstop(")
        .expect("start of Scintilla tab stops");
    let next = add
        + source[add..]
            .find("\nint LineTabstops::GetNextTabstop(")
            .expect("Scintilla tab stop lookup");
    let end = next
        + source[next..]
            .find("\n}")
            .expect("end of Scintilla tab stop lookup")
        + "\n}".len();
    source.replace_range(add..end, "");
}
