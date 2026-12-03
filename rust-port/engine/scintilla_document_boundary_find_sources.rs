use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let movement = source
        .find("\nbool Document::InGoodUTF8(")
        .expect("original Scintilla character boundary methods");
    let next = movement
        + source[movement..]
            .find("\nbool Document::NextCharacter(")
            .expect("original Scintilla character stepping");
    let movement_end = next
        + source[next..]
            .find("\n}\n")
            .expect("end of original Scintilla character stepping")
        + 2;
    let method = source
        .find("\nSci::Position Document::FindText(")
        .expect("original Scintilla literal search");
    let description = source[..method]
        .rfind("\n/**\n * Find text in document")
        .expect("original Scintilla literal search comment");
    let first = method
        + source[method..]
            .find("\n\t\t\twhile (forward ? (pos < endSearch) : (pos >= endSearch)) {")
            .expect("original Scintilla boundary-aware exact search");
    let last = first
        + source[first..]
            .find("\n\t\t}\n\t} else if (CpUtf8 == dbcsCodePage)")
            .expect("end of original Scintilla boundary-aware exact search");
    for (name, contents) in [
        (
            "notex_reference_boundary_find_movement.inc",
            &source[movement..movement_end],
        ),
        (
            "notex_reference_boundary_find_loop.inc",
            &source[first..last],
        ),
    ] {
        fs::write(output.join(name), contents)
            .expect("write Scintilla boundary-aware search fixture");
    }
    source.replace_range(first..last, "\n\t\t\treturn NotexDocumentFind::AtBoundaries(cbView, dbcsCodePage, pos, endSearch, limitPos, forward,\n\t\t\t\tstd::string_view(search, lengthFind), *this, word, wordStart);");
    source.insert_str(description, "\nnamespace NotexDocumentFind {\nSci::Position AtBoundaries(const SplitView &, int, Sci::Position, Sci::Position, Sci::Position, bool,\n\tstd::string_view, const Document &, bool, bool);\n}\n");
}
