use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let constructor = source
        .find("\nCharacterExtracted::CharacterExtracted(")
        .expect("original Scintilla character constructor");
    let constructor_end = constructor
        + source[constructor..]
            .find("\nDocument::Document(")
            .expect("end of original Scintilla character constructor");
    let mut reference = source[constructor..constructor_end].to_owned();
    for (start, end) in [
        ("\nint Document::LenChar(", "\nbool Document::InGoodUTF8("),
        (
            "\nCharacterExtracted Document::CharacterAfter(",
            "\nCharacterExtracted Document::CharacterBefore(",
        ),
        (
            "\nint SCI_METHOD Document::GetCharacterAndWidth(",
            "\nint SCI_METHOD Document::CodePage(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated Scintilla character decoding");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated Scintilla character decoding");
        reference.push_str(&source[first..last]);
        source.replace_range(first..last, "");
    }
    fs::write(
        output.join("notex_reference_document_decode.inc"),
        reference,
    )
    .expect("write original Scintilla character decoding fixture");
}
