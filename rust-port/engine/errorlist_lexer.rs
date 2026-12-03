//! Error-list properties and lexer ABI; diagnostic recognition lives in Rust.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    let text = fs::read_to_string(original)
        .expect("read ErrorList metadata")
        .replace("\r\n", "\n");
    let end = text
        .find("constexpr bool StartsWith(")
        .expect("ErrorList metadata end");
    let path = output.join("notex_errorlist_lexer.cxx");
    fs::write(&path, format!("{}\nextern \"C\" void notex_errorlist_lex(void *, size_t, size_t, bool, bool);\nvoid LexerErrorList::Lex(Sci_PositionU start, Sci_Position length, int, IDocument *document) {{\n Accessor source(document, nullptr);\n const auto size = static_cast<Sci_PositionU>(source.Length());\n if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size-start)\n notex_errorlist_lex(&source, start, static_cast<size_t>(length), options.valueSeparate, options.escapeSequences);\n}}\n}}\nextern const LexerModule lmErrorList(SCLEX_ERRORLIST, LexerErrorList::LexerFactoryErrorList, \"errorlist\", emptyWordListDesc);\n", &text[..end])).expect("write ErrorList adapter");
    path
}
