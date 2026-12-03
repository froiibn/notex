use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let eol_mode = source
        .find("\nconstexpr std::string_view EOLForMode(")
        .expect("original Scintilla EOL lookup");
    let eol_mode_end = eol_mode
        + source[eol_mode..]
            .find("\n\n}\n")
            .expect("end of original Scintilla EOL lookup");
    let first = source
        .find("\n// Convert line endings for a piece of text to a particular mode.")
        .expect("original Scintilla clipboard EOL conversion");
    let last = first
        + source[first..]
            .find("\nvoid Document::ConvertLineEnds(")
            .expect("end of original Scintilla clipboard EOL conversion");
    let mut reference = source[eol_mode..eol_mode_end].to_owned();
    reference.push_str(&source[first..last]);
    fs::write(output.join("notex_reference_document_eol.inc"), reference)
        .expect("write original Scintilla clipboard EOL fixture");
    source.replace_range(first..last, "");
}
