use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let movement_start = source
        .find("\nbool Document::InGoodUTF8(")
        .expect("original Scintilla character boundary methods");
    let movement_end = movement_start
        + source[movement_start..]
            .find("\nbool Document::NextCharacter(")
            .expect("end of original Scintilla character boundary methods");
    let tab = source
        .find("\nconstexpr Sci::Position NextTab(")
        .expect("original Scintilla tab arithmetic");
    let tab_end = tab
        + source[tab..]
            .find("\nconstexpr Sci::Position PreviousTab(")
            .expect("end of original Scintilla tab arithmetic");
    let get = source
        .find("\nSci::Position Document::GetColumn(")
        .expect("original Scintilla column lookup");
    let find = source
        .find("\nSci::Position Document::FindColumn(")
        .expect("original Scintilla column position lookup");
    let get_end = source[get..find]
        .find("\nSci::Position Document::CountCharacters(")
        .map_or(find, |offset| get + offset);
    let find_end = find
        + source[find..]
            .find("\nvoid Document::Indent(")
            .expect("end of original Scintilla column lookup");
    let mut reference = source[movement_start..movement_end].to_owned();
    reference.push_str(&source[tab..tab_end]);
    reference.push_str(&source[get..get_end]);
    reference.push_str(&source[find..find_end]);
    fs::write(
        output.join("notex_reference_document_columns.inc"),
        reference,
    )
    .expect("write original Scintilla column lookup fixture");
    source.replace_range(find..find_end, "");
    source.replace_range(get..get_end, "");
}
