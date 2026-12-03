//! Native Progress property and keyword metadata around the Rust implementation.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let original = fs::read_to_string(original)
        .expect("read Progress metadata")
        .replace("\r\n", "\n");
    let includes = &original[..original.find("namespace {").expect("Progress namespace")];
    let start = original
        .find("struct OptionsABL")
        .expect("Progress options");
    let end = original
        .find("void SCI_METHOD LexerABL::Lex(")
        .expect("Progress lexical implementation");
    let metadata = &original[start..end];
    let includes = format!("{includes}\n#include \"Accessor.h\"\n");
    let generated = output.join("notex_progress_lexer.cxx");
    fs::write(&generated, format!("{includes}\nnamespace {{\n{metadata}\n{WRAPPER}\n}}\nextern const LexerModule lmProgress(SCLEX_PROGRESS, LexerABL::LexerFactoryABL, \"abl\", ablWordLists);\n")).expect("write Progress Rust adapter");
    generated
}
const WRAPPER: &str = r#"
extern "C" void notex_progress_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_progress_fold(void *, size_t, size_t, int, int);
void SCI_METHOD LexerABL::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length < 0 || start > size || static_cast<Sci_PositionU>(length) > size - start) return;
    WordList *words[] = {&keywords1, &keywords2, &keywords3, &keywords4};
    notex_progress_lex(&accessor, words, start, static_cast<size_t>(length), init);
}
void LexerABL::Fold(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_progress_fold(&accessor, start, static_cast<size_t>(length), init, (options.fold?1:0)|(options.foldSyntaxBased?2:0)|(options.foldComment?4:0)|(options.foldCommentMultiline?8:0)|(options.foldCompact?16:0));
}
"#;
