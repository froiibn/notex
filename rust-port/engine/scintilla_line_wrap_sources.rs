pub fn parts(source: &str) -> (&str, &str, &str) {
    let start = source
        .find("\nvoid LineLayout::WrapLine(")
        .expect("start of Scintilla line wrap implementation");
    let end = start
        + source[start..]
            .find("\nvoid LineLayout::CalculatePositions(")
            .expect("end of Scintilla line wrap implementation");
    (&source[..start], &source[start..end], &source[end..])
}
