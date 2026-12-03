use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let start = source
        .find("\nvoid Document::TrimReplacement(")
        .expect("original Scintilla minimal replacement trimming");
    let end = start
        + source[start..]
            .find("\n// Document only modified by gateways")
            .expect("end of original Scintilla minimal replacement trimming");
    fs::write(
        output.join("notex_reference_document_trim.inc"),
        &source[start..end],
    )
    .expect("write original Scintilla minimal replacement trimming fixture");
    source.replace_range(start..end, "");
}
