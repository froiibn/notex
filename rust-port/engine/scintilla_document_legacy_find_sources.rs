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
    let dbcs_branch = method
        + source[method..]
            .find("\n\t} else if (dbcsCodePage) {\n\t\tconstexpr size_t maxBytesCharacter = 2;")
            .expect("original Scintilla folded DBCS branch");
    let dbcs_first = dbcs_branch
        + source[dbcs_branch..]
            .find("\n\t\twhile (forward ? (pos < endPos) : (pos >= endPos)) {")
            .expect("original Scintilla folded DBCS loop");
    let sbcs_branch = dbcs_first
        + source[dbcs_first..]
            .find("\n\t} else {\n\t\tconst Sci::Position endSearch")
            .expect("end of original Scintilla folded DBCS loop");
    let sbcs_first = sbcs_branch
        + source[sbcs_branch..]
            .find("\n\t\twhile (forward ? (pos < endSearch) : (pos >= endSearch)) {")
            .expect("original Scintilla folded SBCS loop");
    let last = sbcs_first
        + source[sbcs_first..]
            .find("\n\t}\n\t//Platform::DebugPrintf(\"Not found")
            .expect("end of original Scintilla folded SBCS loop");
    for (name, contents) in [
        (
            "notex_reference_legacy_find_movement.inc",
            &source[movement..movement_end],
        ),
        (
            "notex_reference_legacy_find_dbcs.inc",
            &source[dbcs_first..sbcs_branch],
        ),
        (
            "notex_reference_legacy_find_sbcs.inc",
            &source[sbcs_first..last],
        ),
    ] {
        fs::write(output.join(name), contents)
            .expect("write Scintilla folded legacy search fixture");
    }
    source.replace_range(sbcs_first..last, "\n\t\treturn NotexDocumentFind::FoldedLegacy(cbView, dbcsCodePage, pos, endSearch, limitPos, forward,\n\t\t\tstd::string_view(searchThing.data(), searchThing.size()), lengthFind, *pcf, *this, word, wordStart, *length);");
    source.replace_range(dbcs_first..sbcs_branch, "\n\t\treturn NotexDocumentFind::FoldedLegacy(cbView, dbcsCodePage, pos, endPos, limitPos, forward,\n\t\t\tstd::string_view(searchThing.data(), searchThing.size()), lenSearch, *pcf, *this, word, wordStart, *length);");
    source.insert_str(description, "\nnamespace NotexDocumentFind {\nSci::Position FoldedLegacy(const SplitView &, int, Sci::Position, Sci::Position, Sci::Position, bool,\n\tstd::string_view, size_t, CaseFolder &, const Document &, bool, bool, Sci::Position &);\n}\n");
}
