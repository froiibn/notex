use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let helpers = source
        .find("\n// Equivalent of memchr over the split view")
        .expect("original Scintilla forward exact search helpers");
    let helpers_namespace = source[..helpers]
        .rfind("\nnamespace {\n")
        .expect("original Scintilla search helper namespace");
    let helpers_end = helpers
        + source[helpers..]
            .find("\n}\n\n/**\n * Find text in document")
            .expect("end of original Scintilla search helpers");
    let first = source
        .find("\n\t\t\tconst std::string_view suffix(search + 1, lengthFind - 1);")
        .expect("original Scintilla forward exact search loop");
    let last = first
        + source[first..]
            .find("\n\t\t} else {")
            .expect("end of original Scintilla forward exact search loop");
    fs::write(
        output.join("notex_reference_document_find_helpers.inc"),
        &source[helpers..helpers_end],
    )
    .expect("write original Scintilla search helpers");
    fs::write(
        output.join("notex_reference_document_find_loop.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla search loop");
    source.replace_range(first..last, "\n\t\t\treturn NotexDocumentFind::Forward(cbView, pos, limitPos, std::string_view(search, lengthFind), *this, word, wordStart);");
    source.replace_range(helpers_namespace..helpers_end + 3, "\nnamespace NotexDocumentFind {\nSci::Position Forward(const SplitView &, Sci::Position, Sci::Position, std::string_view, const Document &, bool, bool);\n}\n");
    *source = source.replace(
        "\t\t\t\t\t// SplitMatch could be called here but it is slower with g++ -O2\n",
        "",
    );
}
