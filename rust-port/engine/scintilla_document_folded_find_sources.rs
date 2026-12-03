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
    let branch = method
        + source[method..]
            .find("\n\t} else if (CpUtf8 == dbcsCodePage) {")
            .expect("original Scintilla folded UTF-8 branch");
    let first = branch
        + source[branch..]
            .find("\n\t\twhile (forward ? (pos < endPos) : (pos >= endPos)) {")
            .expect("original Scintilla folded UTF-8 loop");
    let last = first
        + source[first..]
            .find("\n\t} else if (dbcsCodePage) {")
            .expect("end of original Scintilla folded UTF-8 loop");
    for (name, contents) in [
        (
            "notex_reference_folded_find_movement.inc",
            &source[movement..movement_end],
        ),
        ("notex_reference_folded_find_loop.inc", &source[first..last]),
    ] {
        fs::write(output.join(name), contents)
            .expect("write Scintilla folded UTF-8 search fixture");
    }
    source.replace_range(first..last, "\n\t\treturn NotexDocumentFind::FoldedUtf8(cbView, pos, endPos, limitPos, forward,\n\t\t\tstd::string_view(searchThing.data(), searchThing.size()), lenSearch, *pcf, *this, word, wordStart, *length);");
    source.insert_str(description, "\nnamespace NotexDocumentFind {\nSci::Position FoldedUtf8(const SplitView &, Sci::Position, Sci::Position, Sci::Position, bool,\n\tstd::string_view, size_t, CaseFolder &, const Document &, bool, bool, Sci::Position &);\n}\n");
}
