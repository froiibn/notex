use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let movement_start = source
        .find("\nbool Document::InGoodUTF8(")
        .expect("original Scintilla character boundary methods");
    let movement_end = movement_start
        + source[movement_start..]
            .find("\nbool Document::NextCharacter(")
            .expect("end of original Scintilla character boundary methods");
    let first = source
        .find("\nSci::Position Document::CountCharacters(")
        .expect("original Scintilla character counts");
    let last = first
        + source[first..]
            .find("\nSci::Position Document::FindColumn(")
            .expect("end of original Scintilla character counts");
    let mut reference = source[movement_start..movement_end].to_owned();
    reference.push_str(&source[first..last]);
    fs::write(output.join("notex_reference_document_count.inc"), reference)
        .expect("write original Scintilla character count fixture");
    source.replace_range(first..last, "");
}
