//! Retains Hollywood's native options and keyword ABI around Rust lexing/folding.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let original = fs::read_to_string(original)
        .expect("read Hollywood metadata")
        .replace("\r\n", "\n");
    let includes = &original[..original
        .find("/* Bits:")
        .expect("Hollywood helper boundary")];
    let start = original
        .find("struct OptionsHollywood")
        .expect("Hollywood options");
    let end = original
        .find("void SCI_METHOD LexerHollywood::Lex(")
        .expect("Hollywood lexer body");
    let metadata = original[start..end].replace(
        "new LexerHollywood(CheckHollywoodFoldPoint,",
        "new LexerHollywood(nullptr,",
    );
    let generated = output.join("notex_hollywood_lexer.cxx");
    fs::write(&generated, format!("{includes}\n#include \"Accessor.h\"\n{metadata}\n{WRAPPER}\nextern const LexerModule lmHollywood(SCLEX_HOLLYWOOD, LexerHollywood::LexerFactoryHollywood, \"hollywood\", hollywoodWordListDesc);\n")).expect("write Hollywood Rust adapter");
    generated
}
const WRAPPER: &str = r#"
extern "C" void notex_hollywood_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_hollywood_fold(void *, size_t, size_t, bool, bool);
void LexerHollywood::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length < 0 || start > size || static_cast<Sci_PositionU>(length) > size - start) return;
    WordList *words[] = {&keywordlists[0], &keywordlists[1], &keywordlists[2], &keywordlists[3]};
    notex_hollywood_lex(&accessor, words, start, static_cast<size_t>(length), init);
}
void LexerHollywood::Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_hollywood_fold(&accessor, start, static_cast<size_t>(length), options.fold, options.foldCompact);
}
"#;
