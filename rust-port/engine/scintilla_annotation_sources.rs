pub fn strip(source: &mut String) {
    for (start, end) in [
        (
            "\nsize_t NumberLines(",
            "\n}\n\nbool LineAnnotation::Empty(",
        ),
        (
            "\nvoid LineAnnotation::SetText(",
            "\nvoid LineAnnotation::ClearAll(",
        ),
        (
            "\nvoid LineAnnotation::SetStyle(",
            "\nint LineAnnotation::Length(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated Scintilla annotation operations");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated Scintilla annotation operations");
        source.replace_range(first..last, "");
    }
}
